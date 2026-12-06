//! Tick-boundary migration of the live authority, retaining sessions and exactly-once input watermarks.

mod image;
mod store;
use super::{Owner, Session, WorldHandle};
pub(crate) use image::Image;
pub(in crate::runtime) use image::SessionImage;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::Instant,
};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Peer {
    pub ticket: [u8; 32],
    pub credential: [u8; 32],
}
pub(crate) struct Ready {
    pub session: Session,
    pub attached: Arc<AtomicBool>,
    pub credential: [u8; 32],
    pub processed: u64,
}
pub(crate) enum Request {
    Freeze(oneshot::Sender<bool>),
    Abort(oneshot::Sender<bool>),
    Activate(oneshot::Sender<bool>),
    Status(oneshot::Sender<AuthorityStatus>),
    Resume([u8; 32], u64, oneshot::Sender<Option<Ready>>),
}
#[derive(Clone, Copy)]
pub(crate) enum AuthorityStatus {
    Live,
    Sealed,
    Restoring,
    Preparing,
}

enum Phase {
    Live,
    Preparing {
        reply: oneshot::Sender<bool>,
        deadline: Instant,
    },
    Sealed,
    Restoring,
}
pub(super) struct Cutover {
    phase: Phase,
    requests: mpsc::Receiver<Request>,
    path: Option<PathBuf>,
    awaiting: BTreeMap<[u8; 32], Ready>,
    activated: bool,
}
impl Cutover {
    pub(super) fn new(requests: mpsc::Receiver<Request>, path: Option<PathBuf>) -> Self {
        Self {
            requests,
            path,
            phase: Phase::Live,
            awaiting: BTreeMap::new(),
            activated: false,
        }
    }
}

pub(crate) fn read(path: &Path) -> Option<(Image, Vec<u8>)> {
    let (meta, world) = store::read(path).ok()?;
    Some((serde_json::from_slice(&meta).ok()?, world))
}

impl WorldHandle {
    pub(crate) async fn authority_status(&self) -> Option<AuthorityStatus> {
        let (tx, rx) = oneshot::channel();
        self.hot.try_send(Request::Status(tx)).ok()?;
        rx.await.ok()
    }
    pub(crate) async fn freeze(&self) -> bool {
        self.hot_control(Request::Freeze).await
    }
    pub(crate) async fn abort_freeze(&self) -> bool {
        self.hot_control(Request::Abort).await
    }
    pub(crate) async fn activate(&self) -> bool {
        self.hot_control(Request::Activate).await
    }
    async fn hot_control(&self, command: fn(oneshot::Sender<bool>) -> Request) -> bool {
        let (tx, rx) = oneshot::channel();
        self.hot.try_send(command(tx)).is_ok() && rx.await.unwrap_or(false)
    }
    pub(crate) async fn resume_edge(&self, ticket: [u8; 32], generation: u64) -> Option<Ready> {
        let (tx, rx) = oneshot::channel();
        self.hot
            .try_send(Request::Resume(ticket, generation, tx))
            .ok()?;
        rx.await.ok().flatten()
    }
}

impl Owner {
    pub(super) fn start_restored(&mut self, image: Image) -> Option<()> {
        // An old reader may have enqueued a packet after the final tick was sealed.
        // Its uncommitted suffix belongs to the edge. New channels on ABORT give the original
        // process the same replay semantics as a newly started destination.
        (self.ingress, self.input_rx) = mpsc::channel(super::INPUTS);
        self.pending.clear();
        let now = Instant::now();
        if let (Some(climate), Some(config), Some(floor)) = (
            &mut self.climate,
            self.catalog.climate(),
            image.climate_utc_floor_ms,
        ) {
            climate.restore_floor(floor, now, config);
        }
        self.rebuild_sessions(image, now)?;
        self.hot.phase = Phase::Restoring;
        self.gate.hot_paused.store(true, Ordering::Release);
        Some(())
    }
    pub(super) fn sealed(&self) -> bool {
        matches!(self.hot.phase, Phase::Sealed | Phase::Restoring)
    }

    /// A freeze with outstanding durable effects times out and leaves the same authority running.
    pub(super) fn poll_hot(&mut self, now: Instant) -> bool {
        while let Ok(request) = self.hot.requests.try_recv() {
            self.hot_request(request, now);
        }
        if !matches!(self.hot.phase, Phase::Preparing { .. }) {
            return self.sealed();
        }
        let timed_out = matches!(
            &self.hot.phase,
            Phase::Preparing { deadline, reply } if now >= *deadline || reply.is_closed()
        );
        if timed_out {
            self.complete_freeze(false);
            return false;
        }
        if !self.pending.is_empty()
            || !self.input_rx.is_empty()
            || !self.admissions.is_empty()
            || self.ground.busy()
            || !self.rewards.is_empty()
            || self.residents.values().any(|r| {
                r.passage.is_some()
                    || r.transfer.is_some()
                    || r.respawn_reservation.is_some()
                    || r.farm.is_some()
                    || r.vault.is_some()
                    || r.customization_pending.is_some()
                    || r.outfit.pending.is_some()
                    || r.appearance.pending()
                    || r.location.fenced()
            })
        {
            return false;
        }
        // With input/outcomes settled the simulation stops at its existing tick. Held steering,
        // AI and cooldowns no longer advance while the revision-fenced PostgreSQL writer settles.
        self.confirm_checkpoints(now);
        self.dispatch_checkpoints(now, true);
        let Some(meta) = self.snapshot_sessions(now) else {
            return true;
        };
        let sealed = self.hot.path.as_deref().is_some_and(|path| {
            let Ok(meta) = serde_json::to_vec(&meta) else {
                return false;
            };
            let Ok(world) = self.world.checkpoint_image() else {
                return false;
            };
            store::publish(path, &meta, &world).is_ok()
        });
        if sealed {
            for r in self.residents.values() {
                if let Some(s) = &r.session {
                    s.freeze_writer();
                }
            }
        }
        self.complete_freeze(sealed);
        sealed
    }
    fn complete_freeze(&mut self, sealed: bool) {
        let next = if sealed { Phase::Sealed } else { Phase::Live };
        if let Phase::Preparing { reply, .. } = std::mem::replace(&mut self.hot.phase, next) {
            let _ = reply.send(sealed);
        }
        self.gate.hot_paused.store(sealed, Ordering::Release);
    }
    fn hot_request(&mut self, request: Request, now: Instant) {
        match request {
            Request::Status(reply) => {
                let state = match self.hot.phase {
                    Phase::Live => AuthorityStatus::Live,
                    Phase::Preparing { .. } => AuthorityStatus::Preparing,
                    Phase::Sealed => AuthorityStatus::Sealed,
                    Phase::Restoring => AuthorityStatus::Restoring,
                };
                let _ = reply.send(state);
            }
            Request::Freeze(reply) => {
                if matches!(self.hot.phase, Phase::Sealed) {
                    let _ = reply.send(true);
                    return;
                }
                let eligible = self.hot.path.is_some()
                    && matches!(self.hot.phase, Phase::Live)
                    && self
                        .residents
                        .values()
                        .all(|r| r.session.as_ref().is_none_or(|s| s.hot_peer.is_some()));
                if !eligible {
                    let _ = reply.send(false);
                    return;
                }
                self.gate.hot_paused.store(true, Ordering::Release);
                self.hot.phase = Phase::Preparing {
                    reply,
                    deadline: now + Duration::from_secs(5),
                };
            }
            Request::Abort(reply) => {
                let ok = match self.hot.phase {
                    Phase::Preparing { .. } => {
                        self.complete_freeze(false);
                        true
                    }
                    Phase::Live => true,
                    Phase::Sealed => self
                        .hot
                        .path
                        .as_deref()
                        .and_then(read)
                        .and_then(|(image, _)| self.start_restored(image))
                        .is_some(),
                    Phase::Restoring => true,
                };
                let _ = reply.send(ok);
            }
            Request::Activate(reply) => {
                if self.hot.activated && matches!(self.hot.phase, Phase::Live) {
                    let _ = reply.send(true);
                    return;
                }
                let ok = matches!(self.hot.phase, Phase::Restoring)
                    && self.hot.awaiting.is_empty()
                    && self
                        .residents
                        .values()
                        .filter_map(|r| r.session.as_ref())
                        .all(|session| {
                            session.hot_attached.load(Ordering::Acquire)
                                && session.close_reason(now).is_none()
                        })
                    && self
                        .hot
                        .path
                        .as_deref()
                        .is_some_and(|path| store::consume(path).is_ok());
                if ok {
                    self.hot.activated = true;
                    self.hot.phase = Phase::Live;
                    self.gate.hot_paused.store(false, Ordering::Release);
                }
                let _ = reply.send(ok);
            }
            Request::Resume(ticket, generation, reply) => {
                let session = if !matches!(self.hot.phase, Phase::Restoring) {
                    None
                } else if let Some(ready) = self.hot.awaiting.get(&ticket) {
                    (ready.session.welcome.session_generation == generation)
                        .then(|| self.hot.awaiting.remove(&ticket))
                        .flatten()
                } else {
                    self.retry_closed_peer(ticket, generation, now)
                };
                if let Err(Some(session)) = reply.send(session) {
                    self.hot.awaiting.insert(ticket, session);
                }
            }
        }
    }
}
