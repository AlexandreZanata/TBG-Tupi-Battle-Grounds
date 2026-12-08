//! Bounded session ingress channels, sequencing validation, and public session handles.

mod attires;
mod ledger;
mod looks;
mod mount_styles;
mod player_identities;
mod projection;
mod stable;
mod state;

#[cfg(test)]
mod capacity;
#[cfg(test)]
mod tests;

pub(super) use looks::Look;
pub(super) use projection::ProjectionPass;
pub(super) use state::SessionState;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tbg_world_core::{
    ClientSeq, Direction, EntityHandle, LoadoutCommand, Pace, RegionEpoch, RideCommand,
    SessionBinding,
};
use tbg_world_protocol::{ClientMsg, ClientSequence, RegionBegin, ResultCode, Snapshot, Welcome};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, watch};
use tokio::time::Instant;

use super::{AdmissionGate, CredentialExpiry};

pub(super) const MAX_PENDING: usize = 8;
pub(super) const RELIABLE_CAPACITY: usize = 16;
pub(super) const CONTROL_RESERVE: usize = 4;
/// Credits held by unsolicited Chronicles views alone (ADR-0067), so a push can never take the
/// control credit a request's answer needs.
pub(super) const CHRONICLE_VIEWS: usize = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmitError {
    Busy,
    Closed,
    Closing(CloseReason),
    Sequence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloseReason {
    Superseded,
    CredentialExpired,
    Detached,
    Draining,
}

pub struct Reliable {
    pub message: tbg_world_protocol::ServerMsg,
    pub queued_at: Instant,
    pub(super) _slot: OwnedSemaphorePermit,
}

pub struct Session {
    pub(crate) hot_frozen: watch::Receiver<Option<u64>>,
    pub welcome: Welcome,
    pub begin: RegionBegin,
    pub reliable: mpsc::Receiver<Reliable>,
    pub snapshots: watch::Receiver<Option<Arc<Snapshot>>>,
    pub(crate) climate: watch::Receiver<Option<super::ClimateNotice>>,
    pub revoked: watch::Receiver<Option<CloseReason>>,
    pub input: SessionInput,
}

#[derive(Clone)]
pub struct SessionInput {
    inner: Arc<InputBinding>,
}

struct InputBinding {
    session: SessionBinding,
    expires_at: CredentialExpiry,
    closed: Arc<AtomicBool>,
    gate: Arc<AdmissionGate>,
    sender: mpsc::Sender<QueuedInput>,
    sequence: Mutex<ClientSequence>,
    pending: Arc<Semaphore>,
    receipts: Arc<Semaphore>,
    controls: Arc<Semaphore>,
}

impl SessionInput {
    pub fn expires_at(&self) -> Instant {
        self.inner.expires_at.monotonic
    }

    /// Closes this connection generation, independent of its current entity.
    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::Release);
    }

    pub fn submit(&self, message: ClientMsg) -> Result<(), SubmitError> {
        let inner = &self.inner;
        if inner.closed.load(Ordering::Acquire) {
            return Err(SubmitError::Closed);
        }
        if inner.expires_at.expired(Instant::now()) {
            return Err(SubmitError::Closing(CloseReason::CredentialExpired));
        }
        if inner.gate.is_draining() {
            return Err(SubmitError::Closing(CloseReason::Draining));
        }
        let mut sequence = inner.sequence.lock().map_err(|_| SubmitError::Closed)?;
        let mut observed = sequence.clone();
        observed
            .observe(&message)
            .map_err(|_| SubmitError::Sequence)?;
        let (seq, request, control) = match message {
            ClientMsg::Intent(intent) => (intent.client_seq, Request::Intent(intent), None),
            ClientMsg::Resync(resync) => (
                resync.client_seq,
                Request::Resync(resync),
                Some(reserve(&inner.controls)?),
            ),
            _ => return Err(SubmitError::Sequence),
        };
        let input = QueuedInput {
            session: inner.session,
            seq: ClientSeq::new(seq).ok_or(SubmitError::Sequence)?,
            overloaded: inner.gate.is_overloaded(),
            request,
            receipt: reserve(&inner.receipts)?,
            control,
            _pending: reserve(&inner.pending)?,
        };
        inner.sender.try_send(input).map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => SubmitError::Busy,
            mpsc::error::TrySendError::Closed(_) => SubmitError::Closed,
        })?;
        *sequence = observed;
        Ok(())
    }
}

pub(super) fn reserve(slots: &Arc<Semaphore>) -> Result<OwnedSemaphorePermit, SubmitError> {
    Arc::clone(slots)
        .try_acquire_owned()
        .map_err(|_| SubmitError::Busy)
}

pub(super) enum Request {
    Intent(tbg_world_protocol::Intent),
    Resync(tbg_world_protocol::Resync),
}

pub(crate) struct QueuedInput {
    pub session: SessionBinding,
    pub seq: ClientSeq,
    pub overloaded: bool,
    pub(super) request: Request,
    pub(super) receipt: OwnedSemaphorePermit,
    pub(super) control: Option<OwnedSemaphorePermit>,
    pub(super) _pending: OwnedSemaphorePermit,
}

/// The outcome of one projection opportunity for a recipient.
pub(in crate::runtime) enum Projection {
    /// No view was due on this tick.
    Idle,
    /// A complete view with this many rows replaced the unsent slot.
    Published(usize),
    /// C006-I07: the complete view could not be represented.
    Failed,
}

pub(crate) enum Operation {
    Vault {
        revision: u64,
        action: tbg_world_protocol::VaultAction,
    },
    /// ECO02: a merchant request at the counter in reach.
    Market {
        revision: u64,
        prices: u32,
        action: tbg_world_protocol::MarketAction,
    },
    /// ADR-0052: a ranch view or purchase at the ranch counter in reach.
    Ranch {
        revision: u64,
        action: tbg_world_protocol::RanchAction,
    },
    /// ECO03: a crafting request; receipts and history are readable anywhere.
    Craft {
        revision: u64,
        catalog: u32,
        action: tbg_world_protocol::CraftAction,
    },
    /// ECO05: a gear request at Casa da Montaria.
    MountGear {
        revision: u64,
        action: tbg_world_protocol::GearAction,
    },
    /// ADR-0055: a per-individual cosmetic skin request at Casa da Montaria.
    MountCustomize(tbg_world_protocol::MountIntent),
    /// ECO06: a recovery, consumption, loot claim, inspection or wanted board page.
    Life {
        revision: u64,
        action: tbg_world_protocol::LifeAction,
    },
    /// ADR-0056: inspect, wear, remove or dye the explorer's outfit.
    Outfit {
        revision: u64,
        action: tbg_world_protocol::OutfitAction,
    },
    /// ADR-0057: Lawless Frontier world events, caravans, clans, chat, loot bags, and parties.
    WorldEvent {
        action: tbg_world_protocol::WorldEventAction,
    },
    Caravan {
        revision: u64,
        action: tbg_world_protocol::CaravanAction,
    },
    Clan {
        revision: u64,
        action: tbg_world_protocol::ClanAction,
    },
    Chat {
        action: tbg_world_protocol::ChatAction,
    },
    LootBag {
        action: tbg_world_protocol::LootBagAction,
    },
    Party {
        _revision: u64,
        action: tbg_world_protocol::PartyAction,
    },
    /// ADR-0064: inspect map discovery or purchase a regional survey chart at Explorer City.
    Discovery {
        revision: u64,
        action: tbg_world_protocol::DiscoveryAction,
    },
    /// ADR-0067: a Chronicles journal request.
    Chronicles {
        revision: u64,
        action: tbg_world_protocol::ChronicleAction,
    },
    /// ADR-0070: an Ancestral Arena request, applied by the region authority after the tick.
    Arena {
        action: tbg_world_protocol::ArenaAction,
    },
    Appearance(u8),
    Farm {
        farmer: u8,
        operation: u8,
        revision: u64,
    },
    Move {
        direction: Direction,
        /// ADR-0062: walk or run, held with the direction.
        pace: Pace,
        epoch: RegionEpoch,
    },
    /// ADR-0027: a mount or dismount request in movement order.
    Ride {
        command: RideCommand,
        epoch: RegionEpoch,
    },
    /// ADR-0030: equip a weapon from the Hunter's Bag or swap dinosaur at Casa da Montaria.
    Loadout {
        command: LoadoutCommand,
        epoch: RegionEpoch,
    },
    Attack(EntityHandle),
    /// ADR-0028: a ranged Besta Tupi shot against a visible target.
    Shoot(EntityHandle),
    Resolve(ResultCode),
    Resync(RegionBegin),
}
