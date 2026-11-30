//! Actor-owned location samples and revision fences for the external storage worker.

use std::time::Duration;

use tbg_world_core::{CharacterId, CharacterRevision, EntityHandle, Position, WorldState};
use tokio::sync::oneshot;
use tokio::time::Instant;

use crate::persistence::{Checkpoint, Database, StorageError, StoredCharacter};

const CHECKPOINT_PERIOD: Duration = Duration::from_secs(5);

pub(super) struct Location {
    pub position: Position,
    revision: CharacterRevision,
    sample: Instant,
    due: Instant,
    retry_at: Instant,
    flight: Option<Flight>,
    fenced: bool,
}

struct Flight {
    position: Position,
    sample: Instant,
    result: oneshot::Receiver<Result<CharacterRevision, StorageError>>,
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
        }
    }

    pub fn in_flight(&self) -> bool {
        self.flight.is_some()
    }

    pub fn unconfirmed(&self, position: Position) -> bool {
        self.in_flight() || self.fenced || position != self.position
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
        let Some(flight) = self.flight.as_mut() else {
            return Completion::Idle;
        };
        let result = match flight.result.try_recv() {
            Ok(result) => result,
            Err(oneshot::error::TryRecvError::Empty) => return Completion::Idle,
            Err(oneshot::error::TryRecvError::Closed) => Err(StorageError::UnknownOutcome),
        };
        let position = flight.position;
        let sample = flight.sample;
        self.flight = None;
        match result {
            Ok(revision) => {
                if world
                    .confirm_checkpoint(handle, character, self.revision, revision)
                    .is_err()
                {
                    self.fenced = true;
                    return Completion::Failed;
                }
                self.revision = revision;
                self.position = position;
                self.sample = sample;
                Completion::Committed
            }
            Err(StorageError::Busy | StorageError::Unavailable) => {
                self.retry_at = now + Duration::from_secs(1);
                Completion::Failed
            }
            Err(_) => {
                self.fenced = true;
                Completion::Failed
            }
        }
    }

    pub fn dispatch(
        &mut self,
        db: &Database,
        character: CharacterId,
        handle: EntityHandle,
        position: Position,
        now: Instant,
        final_checkpoint: bool,
    ) -> bool {
        if !self.unconfirmed(position) || self.flight.is_some() || self.fenced {
            return true;
        }
        if now < self.retry_at || (!final_checkpoint && now < self.due) {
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
                self.flight = Some(Flight {
                    position,
                    sample: now,
                    result,
                });
                true
            }
            Err(StorageError::Busy) => true,
            Err(StorageError::Unavailable) => {
                self.due = now + CHECKPOINT_PERIOD;
                self.retry_at = now + Duration::from_secs(1);
                false
            }
            Err(_) => {
                self.fenced = true;
                false
            }
        }
    }
}

pub(super) enum Completion {
    Idle,
    Committed,
    Failed,
}
