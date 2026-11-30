//! Actor-owned location samples and revision fences for the external storage worker.

use std::time::Duration;

use tbg_world_core::{CharacterId, CharacterRevision, EntityHandle, Position, WorldState};
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::persistence::{Checkpoint, Database, StorageError, StoredCharacter};

const CHECKPOINT_PERIOD: Duration = Duration::from_secs(5);
const RETRY_PERIOD: Duration = Duration::from_secs(1);

pub(super) struct Location {
    pub position: Position,
    revision: CharacterRevision,
    sample: Instant,
    due: Instant,
    retry_at: Instant,
    flight: Option<Flight>,
    fenced: bool,
    final_write_rejected: bool,
}

enum Flight {
    Write(
        Sample,
        oneshot::Receiver<Result<CharacterRevision, StorageError>>,
    ),
    Reconcile(oneshot::Receiver<Result<StoredCharacter, StorageError>>),
}

#[derive(Clone, Copy)]
struct Sample {
    position: Position,
    time: Instant,
    final_write: bool,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Dispatch {
    Periodic,
    Departure,
    Drain,
}

impl Location {
    pub fn new(character: &StoredCharacter, now: Instant) -> Self {
        Self {
            position: character.position,
            revision: character.revision,
            sample: now,
            due: now + CHECKPOINT_PERIOD,
            retry_at: now,
            flight: None,
            fenced: false,
            final_write_rejected: false,
        }
    }

    pub fn in_flight(&self) -> bool {
        self.flight.is_some()
    }

    pub fn fenced(&self) -> bool {
        self.fenced
    }

    pub fn settled_revision(&self) -> Option<CharacterRevision> {
        (!self.fenced && !self.in_flight()).then_some(self.revision)
    }

    pub fn confirm_passage_abort(&mut self, stored: &StoredCharacter, now: Instant) {
        if self.position != stored.position {
            self.sample = now;
        }
        self.position = stored.position;
        self.revision = stored.revision;
    }

    pub fn unconfirmed(&self, position: Position) -> bool {
        self.in_flight() || self.fenced || position != self.position
    }

    pub fn eligible_final_write(&self, position: Position) -> bool {
        !self.fenced && !self.final_write_rejected && position != self.position
    }

    pub fn dirty_age(&self, position: Position, now: Instant) -> Duration {
        if self.unconfirmed(position) {
            now.saturating_duration_since(self.sample)
        } else {
            Duration::ZERO
        }
    }

    pub fn can_reattach(&self, revision: CharacterRevision) -> bool {
        !self.fenced
            && (revision <= self.revision
                || (self.in_flight() && self.revision.checked_next() == Some(revision)))
    }

    pub fn poll(
        &mut self,
        world: &mut WorldState,
        character: CharacterId,
        handle: EntityHandle,
        now: Instant,
    ) -> Completion {
        match self.flight.as_mut() {
            Some(Flight::Write(sample, result)) => {
                let Some(result) = ready(result) else {
                    return Completion::Idle;
                };
                let sample = *sample;
                self.flight = None;
                self.complete_write(world, character, handle, sample, result, now)
            }
            Some(Flight::Reconcile(result)) => {
                let Some(result) = ready(result) else {
                    return Completion::Idle;
                };
                self.flight = None;
                let recovered = result.ok().and_then(|value| {
                    self.rebuild_confirmed(world, character, handle, &value, now)
                });
                if let Some(entity) = recovered {
                    Completion::Recovered(entity)
                } else {
                    self.retry_at = now + RETRY_PERIOD;
                    Completion::Failed
                }
            }
            None => Completion::Idle,
        }
    }

    fn complete_write(
        &mut self,
        world: &mut WorldState,
        character: CharacterId,
        handle: EntityHandle,
        sample: Sample,
        result: Result<CharacterRevision, StorageError>,
        now: Instant,
    ) -> Completion {
        match result {
            Ok(revision)
                if world
                    .confirm_checkpoint(handle, character, self.revision, revision)
                    .is_ok() =>
            {
                self.revision = revision;
                self.position = sample.position;
                self.sample = sample.time;
                return Completion::Committed;
            }
            Err(StorageError::Busy | StorageError::Unavailable) => {
                self.retry_at = now + RETRY_PERIOD
            }
            Err(StorageError::RejectedOperation) => {
                self.final_write_rejected = sample.final_write;
                self.retry_at = now + RETRY_PERIOD;
            }
            _ => self.fenced = true,
        }
        Completion::Failed
    }

    fn rebuild_confirmed(
        &mut self,
        world: &mut WorldState,
        character: CharacterId,
        handle: EntityHandle,
        stored: &StoredCharacter,
        now: Instant,
    ) -> Option<EntityHandle> {
        if stored.world != handle.world
            || stored.character != character
            || stored.region != handle.region
            || stored.revision < self.revision
            || (stored.revision == self.revision && stored.position != self.position)
        {
            return None;
        }
        let entity = world
            .rehydrate_character(handle, character, stored.revision, stored.position)
            .ok()?;
        *self = Self::new(stored, now);
        Some(entity)
    }

    pub fn dispatch(
        &mut self,
        db: &Database,
        character: CharacterId,
        handle: EntityHandle,
        position: Position,
        now: Instant,
        mode: Dispatch,
    ) -> bool {
        if self.flight.is_some() || now < self.retry_at {
            return true;
        }
        if self.fenced {
            return mode == Dispatch::Drain
                || self.dispatch_reconciliation(db, character, handle, now);
        }
        let final_write = mode == Dispatch::Drain;
        if position == self.position
            || (mode == Dispatch::Periodic && now < self.due)
            || (final_write && self.final_write_rejected)
        {
            return true;
        }
        let job = Checkpoint {
            world: handle.world,
            character,
            region: handle.region,
            expected_revision: self.revision,
            position,
        };
        match db.try_checkpoint(job) {
            Ok(result) => {
                self.due = now + CHECKPOINT_PERIOD;
                self.flight = Some(Flight::Write(
                    Sample {
                        position,
                        time: now,
                        final_write,
                    },
                    result,
                ));
                true
            }
            Err(StorageError::Busy) => true,
            Err(StorageError::RejectedOperation) => {
                self.final_write_rejected = final_write;
                self.retry_at = now + RETRY_PERIOD;
                false
            }
            Err(StorageError::Unavailable) => {
                self.retry_at = now + RETRY_PERIOD;
                false
            }
            Err(_) => {
                self.fenced = true;
                false
            }
        }
    }

    fn dispatch_reconciliation(
        &mut self,
        db: &Database,
        character: CharacterId,
        handle: EntityHandle,
        now: Instant,
    ) -> bool {
        // C015-I03 and C018-I05: only the ordered writer may establish what
        // survived an uncertain write. A fresh login may race that write.
        match db.try_reconcile_location(handle.world, character) {
            Ok(result) => {
                self.flight = Some(Flight::Reconcile(result));
                true
            }
            Err(StorageError::Busy) => true,
            Err(_) => {
                self.retry_at = now + RETRY_PERIOD;
                false
            }
        }
    }
}

fn ready<T>(
    receiver: &mut oneshot::Receiver<Result<T, StorageError>>,
) -> Option<Result<T, StorageError>> {
    match receiver.try_recv() {
        Ok(result) => Some(result),
        Err(oneshot::error::TryRecvError::Closed) => Some(Err(StorageError::UnknownOutcome)),
        Err(oneshot::error::TryRecvError::Empty) => None,
    }
}

pub(super) enum Completion {
    Idle,
    Committed,
    Recovered(EntityHandle),
    Failed,
}
