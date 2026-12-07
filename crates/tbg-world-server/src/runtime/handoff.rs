//! Reserve, fence, and settle local authority changes at the owner boundary.

use std::{sync::atomic::Ordering, time::Duration};

use tbg_world_core::{
    CharacterId, CharacterReservation, EntityHandle, PassageDestination, PassageEntry, WorldState,
};
use tbg_world_protocol::TransferPhase;
use tokio::sync::{OwnedSemaphorePermit, oneshot};
use tokio::time::Instant;

use crate::persistence::{
    Database, StorageError, StoredCharacter, TransferDecision, TransferPermit, TransferReceipt,
    TransferRequest,
};

use super::checkpoint::Location;
use super::{AdmitError, CloseReason, DISCONNECT_GRACE, Owner, Resident, detach, spawn_admitted};

const SETTLEMENT_DEADLINE: Duration = Duration::from_secs(2);
type TransferReply = oneshot::Receiver<Result<TransferReceipt, StorageError>>;

pub(crate) struct Handoff {
    destination: PassageDestination,
    reservation: Option<CharacterReservation>,
    terminal: Option<OwnedSemaphorePermit>,
    id: u128,
    deadline: Instant,
    stage: Stage,
}

enum Stage {
    SettlingCheckpoint(Option<TransferPermit>),
    Dispatched {
        request: TransferRequest,
        commit: Option<TransferReply>,
        abort: Option<TransferReply>,
        abort_started: bool,
    },
    Unpublished(StoredCharacter),
}

enum Progress {
    Pending,
    Cancelled,
    Settled(TransferReceipt),
}

impl Handoff {
    fn start(
        world: &mut WorldState,
        db: &Database,
        resident: &mut Resident,
        entry: PassageEntry,
        destination: PassageDestination,
        now: Instant,
    ) -> Option<Self> {
        let session = resident.session.as_ref()?;
        let (pending, terminal) = session.reserve_control_pair()?;
        let mut random = [0; 16];
        getrandom::fill(&mut random).ok()?;
        let id = u128::from_le_bytes(random);
        if id == 0 {
            return None;
        }
        let permit = db.try_reserve_transfer().ok()?;
        let reservation = world
            .reserve_character(destination.region, entry.lease.character())
            .ok()?;
        if world.fence_passage(entry).is_err() {
            let _ = world.release_character_reservation(reservation);
            return None;
        }
        let notified =
            session.transfer_notice(destination.region, TransferPhase::Pending, pending, now);
        if !notified {
            // Keep the source neutral until its older checkpoint is known.
            // The unused transfer permit is released without dispatch.
            detach(world, resident, now, CloseReason::Detached);
        }
        Some(Self {
            destination,
            reservation: Some(reservation),
            terminal: Some(terminal),
            id,
            deadline: now + SETTLEMENT_DEADLINE,
            stage: Stage::SettlingCheckpoint(notified.then_some(permit)),
        })
    }

    fn progress(
        &mut self,
        db: &Database,
        location: &Location,
        source: EntityHandle,
        character: CharacterId,
        now: Instant,
        draining: bool,
    ) -> Progress {
        match &mut self.stage {
            Stage::SettlingCheckpoint(permit) => {
                if draining || now >= self.deadline || location.fenced() {
                    *permit = None;
                }
                if location.in_flight() && !location.fenced() {
                    return Progress::Pending;
                }
                let (Some(permit), Some(expected_revision)) =
                    (permit.take(), location.settled_revision())
                else {
                    return Progress::Cancelled;
                };
                let request = TransferRequest {
                    world: source.world,
                    character,
                    transfer_id: self.id,
                    source: source.region,
                    destination: self.destination.region,
                    expected_revision,
                    position: self.destination.position,
                };
                let Ok(result) = permit.dispatch(request, TransferDecision::Commit) else {
                    return Progress::Cancelled;
                };
                self.stage = Stage::Dispatched {
                    request,
                    commit: Some(result),
                    abort: None,
                    abort_started: false,
                };
            }
            Stage::Dispatched {
                request,
                commit,
                abort,
                abort_started,
            } => {
                if let Some(receipt) =
                    read_receipt(commit, *request).or_else(|| read_receipt(abort, *request))
                {
                    return Progress::Settled(receipt);
                }
                if now >= self.deadline
                    && !*abort_started
                    && let Ok(permit) = db.try_reserve_transfer()
                    && let Ok(result) = permit.dispatch(*request, TransferDecision::Abort)
                {
                    // C017-I05/I06: a competing resolution uses the same ID
                    // and request. Neither timeout nor an empty result releases the source.
                    *abort = Some(result);
                    *abort_started = true;
                }
            }
            Stage::Unpublished(_) => {}
        }
        Progress::Pending
    }

    fn release_reservation(&mut self, world: &mut WorldState) {
        if let Some(reservation) = self.reservation.take() {
            let _ = world.release_character_reservation(reservation);
        }
    }

    pub fn unconfirmed(&self) -> bool {
        !matches!(self.stage, Stage::Unpublished(_))
    }

    pub fn can_progress(&self) -> bool {
        match &self.stage {
            Stage::SettlingCheckpoint(_) => true,
            Stage::Dispatched {
                commit,
                abort,
                abort_started,
                ..
            } => commit.is_some() || abort.is_some() || !abort_started,
            Stage::Unpublished(_) => false,
        }
    }

    fn unpublished(&self) -> Option<StoredCharacter> {
        match self.stage {
            Stage::Unpublished(stored) => Some(stored),
            _ => None,
        }
    }
}

fn read_receipt(
    receiver: &mut Option<TransferReply>,
    request: TransferRequest,
) -> Option<TransferReceipt> {
    let result = receiver.as_mut()?.try_recv();
    if matches!(result, Err(oneshot::error::TryRecvError::Empty)) {
        return None;
    }
    *receiver = None;
    result
        .ok()?
        .ok()
        .filter(|receipt| matches_request(*receipt, request))
}

fn matches_request(receipt: TransferReceipt, request: TransferRequest) -> bool {
    let current = receipt.current;
    let terminal_matches = match receipt.disposition {
        TransferDecision::Commit => {
            receipt.region == request.destination && receipt.position == request.position
        }
        TransferDecision::Abort => receipt.region == request.source,
    };
    terminal_matches
        && receipt.transfer_id == request.transfer_id
        && request.expected_revision.checked_next() == Some(receipt.revision)
        && current.world == request.world
        && current.character == request.character
        && current.region == receipt.region
        && current.position == receipt.position
        && current.revision == receipt.revision
}

impl Owner {
    pub(super) fn collect_passages(&mut self, entries: Vec<PassageEntry>) {
        for entry in entries {
            if let Some(resident) = self.residents.get_mut(&entry.lease.character()) {
                resident.passage = Some(entry);
            }
        }
    }

    pub(super) fn start_passages(&mut self, now: Instant) {
        let ready = self.gate.accepting();
        for resident in self.residents.values_mut() {
            let Some(entry) = resident.passage.take() else {
                continue;
            };
            if resident.transfer.is_some()
                || resident.location.fenced()
                || !resident
                    .session
                    .as_ref()
                    .is_some_and(|s| s.lease == entry.lease)
            {
                continue;
            }
            let Ok(destination) = self.world.passage_destination(entry) else {
                continue;
            };
            // ADR-0067: the passage whose trigger holds the explorer feeds `use_passage`
            // once the destination region is observed.
            let crossing = self
                .world
                .region(resident.handle.region)
                .and_then(|region| {
                    let at = region.entity_view(resident.handle).ok()?.pose.position;
                    region
                        .definition()
                        .passages()
                        .iter()
                        .find(|p| p.trigger().contains(at))
                        .map(|p| p.key().to_string())
                });
            if ready {
                resident.transfer =
                    Handoff::start(&mut self.world, &self.db, resident, entry, destination, now);
            }
            if resident.transfer.is_some() && crossing.is_some() {
                resident.chronicles.note_passage(crossing);
            }
            if resident.transfer.is_none() {
                self.health.transfers_rejected = self.health.transfers_rejected.saturating_add(1);
                if resident
                    .session
                    .as_ref()
                    .is_some_and(|session| !session.reject_transfer(destination.region, now))
                {
                    detach(&mut self.world, resident, now, CloseReason::Detached);
                }
            }
        }
    }

    pub(super) fn advance_transfers(&mut self, now: Instant) {
        let draining = self.gate.draining.load(Ordering::Acquire);
        for (&character, resident) in &mut self.residents {
            let Some(mut transfer) = resident.transfer.take() else {
                continue;
            };
            match transfer.progress(
                &self.db,
                &resident.location,
                resident.handle,
                character,
                now,
                draining,
            ) {
                Progress::Pending => resident.transfer = Some(transfer),
                Progress::Cancelled => {
                    self.health.transfers_rejected =
                        self.health.transfers_rejected.saturating_add(1);
                    cancel(&mut self.world, resident, transfer, now);
                }
                Progress::Settled(receipt) => {
                    let published = match receipt.disposition {
                        TransferDecision::Commit => {
                            self.health.transfers_committed =
                                self.health.transfers_committed.saturating_add(1);
                            let arrived = publish_arrival(
                                &mut self.world,
                                resident,
                                &mut transfer,
                                receipt.current,
                                now,
                            );
                            if arrived && let Some(session) = resident.session.as_mut() {
                                session.publish_climate(self.climate.as_ref());
                            }
                            arrived
                        }
                        TransferDecision::Abort => {
                            self.health.transfers_aborted =
                                self.health.transfers_aborted.saturating_add(1);
                            restore_source(
                                &mut self.world,
                                resident,
                                &mut transfer,
                                receipt.current,
                                now,
                            )
                        }
                    };
                    if !published {
                        // Durable outcome is known, but the old actor must
                        // not be reopened while publication is repaired.
                        detach(&mut self.world, resident, now, CloseReason::Detached);
                        let _ = self.world.despawn(resident.handle);
                        transfer.release_reservation(&mut self.world);
                        transfer.stage = Stage::Unpublished(receipt.current);
                        resident.transfer = Some(transfer);
                    }
                }
            }
        }
    }

    pub(super) fn rebuild_landing(
        &mut self,
        stored: &StoredCharacter,
        stabled: &[(String, u32)],
        roster: Option<&[tbg_world_core::RosterEntry]>,
        now: Instant,
    ) -> Result<(), AdmitError> {
        let Some(resident) = self.residents.get_mut(&stored.character) else {
            return Ok(());
        };
        if let Some(transfer) = resident.transfer.as_ref() {
            let durable = transfer.unpublished().ok_or(AdmitError::Unavailable)?;
            // A login read started before settlement must never restore
            // the previous route. Materialize only the committed record.
            if *stored != durable {
                return Err(AdmitError::InvalidLocation);
            }
            resident.handle = spawn_admitted(&mut self.world, stored, stabled, roster)?;
            resident.location = Location::new(stored, now);
            resident.retired_at = Some(now + DISCONNECT_GRACE);
            resident.transfer = None;
        }
        Ok(())
    }
}

fn cancel(world: &mut WorldState, resident: &mut Resident, mut transfer: Handoff, now: Instant) {
    transfer.release_reservation(world);
    if !resident.location.fenced() {
        let _ = world.resume_passage(resident.handle);
    }
    notify_terminal(world, resident, transfer, TransferPhase::Rejected, now);
}

fn restore_source(
    world: &mut WorldState,
    resident: &mut Resident,
    transfer: &mut Handoff,
    stored: StoredCharacter,
    now: Instant,
) -> bool {
    let Some(expected) = resident.location.settled_revision() else {
        return false;
    };
    if world
        .confirm_checkpoint(resident.handle, stored.character, expected, stored.revision)
        .is_err()
        || world.resume_passage(resident.handle).is_err()
    {
        return false;
    }
    resident.location.confirm_passage_abort(&stored, now);
    transfer.release_reservation(world);
    if let (Some(session), Some(slot)) = (resident.session.as_ref(), transfer.terminal.take())
        && !session.transfer_notice(
            transfer.destination.region,
            TransferPhase::Aborted,
            slot,
            now,
        )
    {
        detach(world, resident, now, CloseReason::Detached);
    }
    true
}

fn publish_arrival(
    world: &mut WorldState,
    resident: &mut Resident,
    transfer: &mut Handoff,
    stored: StoredCharacter,
    now: Instant,
) -> bool {
    let Some(reservation) = transfer.reservation.take() else {
        return false;
    };
    let (arrival, lease) = match world.move_reserved_character(
        resident.handle,
        reservation,
        stored.revision,
        stored.position,
    ) {
        Ok(arrival) => arrival,
        Err((_, reservation)) => {
            transfer.reservation = Some(reservation);
            return false;
        }
    };
    resident.handle = arrival;
    resident.location = Location::new(&stored, now);
    resident.lawless.on_session_reattach();
    resident.discovery.on_session_reattach();
    resident.chronicles.on_session_reattach();
    let established = match (
        resident.session.as_mut(),
        lease,
        transfer.terminal.take(),
        world.region(arrival.region),
    ) {
        (Some(session), Some(lease), Some(slot), Some(region)) => {
            session.establish_destination(lease, region.tick(), slot, now)
        }
        _ => false,
    };
    if !established {
        if let Some(lease) = lease {
            let _ = world.detach_control(lease);
        }
        detach(world, resident, now, CloseReason::Detached);
        resident.retired_at = Some(now + DISCONNECT_GRACE);
    }
    true
}

fn notify_terminal(
    world: &mut WorldState,
    resident: &mut Resident,
    transfer: Handoff,
    phase: TransferPhase,
    now: Instant,
) {
    if let (Some(session), Some(slot)) = (resident.session.as_ref(), transfer.terminal)
        && !session.transfer_notice(transfer.destination.region, phase, slot, now)
    {
        detach(world, resident, now, CloseReason::Detached);
    }
}
