//! The Tokio owner for both authoritative regions and their bounded ingress.

mod checkpoint;
mod drain;
mod handoff;
mod life;
mod progress;
mod reward;
mod session;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use checkpoint::{Completion, Dispatch, Location};
use drain::Drain;
use handoff::Handoff;
use life::{COMBAT_RETENTION, finish_respawn};
use progress::Progress;
use reward::{MAX_PENDING_REWARDS, PendingReward, ReservedReward};
pub use session::{CloseReason, Reliable, Session, SubmitError};
use session::{Operation, Projection, QueuedInput, SessionState};
use tbg_world_core::{
    AttackCandidate, AttackKind, AttackOutcome, CharacterId, ClientSeq, CombatAction, ControlLease,
    EncounterEvent, EntityHandle, EntityLife, PassageEntry, Position, RegionId, RegionState,
    TICK_DURATION_MS, WorldError, WorldId, WorldState, content::Catalog,
};
use tbg_world_protocol::ResultCode;
use tokio::sync::{OwnedSemaphorePermit, mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

use crate::metrics::StepTiming;
use crate::persistence::{AuthenticatedCharacter, Database, StoredCharacter, Wallet};

const STEP: Duration = Duration::from_millis(TICK_DURATION_MS as u64);
const CATCH_UP_STEPS: usize = 2;
const OVERLOAD_TICKS: u64 = 8;
const ADMISSIONS: usize = 16;
const INPUTS: usize = 128 * 8;
const APPLICATIONS_PER_SESSION: usize = 2;
const DISCONNECT_GRACE: Duration = Duration::from_secs(10);
const OVERLOAD_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdmitError {
    Busy,
    Unavailable,
    InvalidLocation,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeHealth {
    pub accepting: bool,
    pub draining: bool,
    pub overloaded: bool,
    pub ticks: u64,
    pub delayed_ticks: u64,
    /// Completed owner steps and their processing time, apart from scheduling lag.
    pub steps: u64,
    pub step_micros_total: u64,
    pub step_micros_max: u64,
    pub lag_micros_total: u64,
    pub lag_micros_max: u64,
    pub(crate) owner_timing: StepTiming,
    pub(crate) region_timings: Vec<(String, StepTiming)>,
    pub sessions: usize,
    /// Resident characters, including those retained after a disconnect.
    pub residents: usize,
    pub reserved_characters: usize,
    pub public_entities: usize,
    pub queued_commands: usize,
    pub input_backlog_max: usize,
    pub rejected_commands: u64,
    pub overload_rejections: u64,
    /// Complete views produced, the largest row count and fail-closed projections.
    pub views_projected: u64,
    pub view_rows_total: u64,
    pub view_rows_max: usize,
    pub view_failures: u64,
    /// Reliable controls awaiting writers now, and the deepest single queue seen.
    pub reliable_backlog: usize,
    pub reliable_backlog_max: usize,
    pub checkpoint_failures: u64,
    pub checkpoint_recoveries: u64,
    pub transfers_pending: usize,
    pub transfers_committed: u64,
    pub transfers_rejected: u64,
    pub transfers_aborted: u64,
    pub rewards_pending: usize,
    pub rewards_committed: u64,
    pub rewards_unavailable: u64,
    pub player_respawns: u64,
    pub creature_oldest_spawn_due_ticks: u64,
    encounter_events: [u64; EncounterEvent::COUNT],
    pub checkpoint_in_flight: usize,
    pub oldest_dirty_checkpoint_ms: u64,
}

impl RuntimeHealth {
    pub fn encounter_event_count(&self, event: EncounterEvent) -> u64 {
        self.encounter_events[event as usize]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrainReport {
    pub clean: bool,
    pub unconfirmed_checkpoints: usize,
    pub unconfirmed_transfers: usize,
    pub unconfirmed_rewards: usize,
}

#[derive(Default)]
struct AdmissionGate {
    draining: AtomicBool,
    overloaded: AtomicBool,
}

impl AdmissionGate {
    fn accepting(&self) -> bool {
        !self.draining.load(Ordering::Acquire) && !self.overloaded.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy)]
struct CredentialExpiry {
    wall: SystemTime,
    monotonic: Instant,
}

impl CredentialExpiry {
    fn expired(self, now: Instant) -> bool {
        now >= self.monotonic || SystemTime::now() >= self.wall
    }
}

#[derive(Clone)]
pub struct WorldHandle {
    digest: [u8; 32],
    admissions: mpsc::Sender<Admission>,
    shutdown: watch::Sender<bool>,
    health: watch::Receiver<RuntimeHealth>,
    gate: Arc<AdmissionGate>,
}

impl WorldHandle {
    pub fn spawn(
        world: WorldState,
        catalog: Catalog,
        db: Database,
    ) -> (Self, JoinHandle<DrainReport>) {
        let (admissions, admission_rx) = mpsc::channel(ADMISSIONS);
        let (ingress, input_rx) = mpsc::channel(INPUTS);
        let (shutdown, shutdown_rx) = watch::channel(false);
        let digest = world.catalog_digest();
        let regions: Vec<RegionId> = world.regions().map(|region| region.id()).collect();
        let region_timings: Vec<(String, StepTiming)> = world
            .regions()
            .map(|region| {
                (
                    region.definition().key().replace('-', "_"),
                    StepTiming::default(),
                )
            })
            .collect();
        let (reporter, health) = watch::channel(RuntimeHealth {
            accepting: true,
            region_timings: region_timings.clone(),
            ..RuntimeHealth::default()
        });
        let gate = Arc::new(AdmissionGate::default());
        let owner = Owner {
            db,
            world,
            catalog,
            regions,
            residents: BTreeMap::new(),
            rewards: Vec::new(),
            gate: Arc::clone(&gate),
            admissions: admission_rx,
            ingress,
            input_rx,
            pending: VecDeque::new(),
            reporter,
            health: RuntimeHealth {
                region_timings,
                ..RuntimeHealth::default()
            },
        };
        let handle = Self {
            digest,
            admissions,
            shutdown,
            health,
            gate,
        };
        (handle, tokio::spawn(owner.run(shutdown_rx)))
    }

    pub const fn catalog_digest(&self) -> [u8; 32] {
        self.digest
    }

    pub fn health(&self) -> RuntimeHealth {
        let mut health = self.health.borrow().clone();
        health.accepting = self.gate.accepting();
        health.draining = self.gate.draining.load(Ordering::Acquire);
        health
    }

    pub fn begin_shutdown(&self) {
        self.gate.draining.store(true, Ordering::Release);
        self.shutdown.send_replace(true);
    }

    pub async fn attach(
        &self,
        authenticated: AuthenticatedCharacter,
    ) -> Result<Session, AdmitError> {
        if !self.gate.accepting() {
            return Err(AdmitError::Busy);
        }
        let remaining = authenticated
            .expires_at
            .duration_since(SystemTime::now())
            .map_err(|_| AdmitError::Unavailable)?;
        let expires_at = CredentialExpiry {
            wall: authenticated.expires_at,
            monotonic: Instant::now()
                .checked_add(remaining)
                .ok_or(AdmitError::Unavailable)?,
        };
        let (reply, result) = oneshot::channel();
        self.admissions
            .try_send(Admission {
                stored: authenticated.character,
                wallet: authenticated.wallet,
                expires_at,
                reply,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => AdmitError::Busy,
                mpsc::error::TrySendError::Closed(_) => AdmitError::Unavailable,
            })?;
        result.await.map_err(|_| AdmitError::Unavailable)?
    }
}

struct Admission {
    stored: StoredCharacter,
    wallet: Wallet,
    expires_at: CredentialExpiry,
    reply: oneshot::Sender<Result<Session, AdmitError>>,
}

struct Resident {
    handle: EntityHandle,
    location: Location,
    session: Option<SessionState>,
    retired_at: Option<Instant>,
    passage: Option<PassageEntry>,
    transfer: Option<Handoff>,
    wallet: Wallet,
    combat_retained_until: Option<Instant>,
    respawn_control: Option<OwnedSemaphorePermit>,
    progress: Progress,
}

struct Staged {
    input: QueuedInput,
    operation: Operation,
    route: ControlLease,
}

struct Owner {
    world: WorldState,
    catalog: Catalog,
    regions: Vec<RegionId>,
    db: Database,
    residents: BTreeMap<CharacterId, Resident>,
    rewards: Vec<PendingReward>,
    gate: Arc<AdmissionGate>,
    admissions: mpsc::Receiver<Admission>,
    ingress: mpsc::Sender<QueuedInput>,
    input_rx: mpsc::Receiver<QueuedInput>,
    pending: VecDeque<QueuedInput>,
    reporter: watch::Sender<RuntimeHealth>,
    health: RuntimeHealth,
}

impl Owner {
    async fn run(mut self, mut shutdown: watch::Receiver<bool>) -> DrainReport {
        let mut next_tick = Instant::now() + STEP;
        let mut drain = Drain::Running;
        let mut overloaded_since = None;
        loop {
            if drain.running() {
                tokio::select! {
                    biased;
                    _ = shutdown.changed() => {
                        self.start_drain();
                        drain = Drain::start(Instant::now());
                    }
                    _ = sleep_until(next_tick) => {}
                }
            } else {
                sleep_until(next_tick).await;
            }

            let now = Instant::now();
            let debt = now.saturating_duration_since(next_tick).as_millis() / STEP.as_millis();
            if debt >= u128::from(OVERLOAD_TICKS) {
                self.gate.overloaded.store(true, Ordering::Release);
                let since = *overloaded_since.get_or_insert(now);
                if drain.running() && now.duration_since(since) >= OVERLOAD_LIMIT {
                    self.start_drain();
                    drain = Drain::start(now);
                }
            } else {
                self.gate.overloaded.store(false, Ordering::Release);
                overloaded_since = None;
            }

            for _ in 0..CATCH_UP_STEPS {
                let now = Instant::now();
                if now < next_tick {
                    break;
                }
                self.confirm_checkpoints(now);
                self.advance_transfers(now);
                self.advance_rewards(now);
                self.expire_combat_retention(now);
                self.dispatch_respawns(now);
                self.freeze_for_checkpoints(&mut drain, now);
                if !drain.checkpointing() && !self.advance_timed(next_tick) {
                    return self.finish(false, now);
                }
                let now = Instant::now();
                self.freeze_for_checkpoints(&mut drain, now);
                if !drain.checkpoints_expired(now) {
                    self.dispatch_checkpoints(now, drain.checkpointing());
                }
                self.publish_health(now);
                if drain.checkpointing() {
                    let confirmed = self.unconfirmed_count() == 0
                        && self.unconfirmed_transfers() == 0
                        && self.rewards.is_empty();
                    if let Some(clean) =
                        drain.outcome(now, confirmed, self.checkpoints_can_progress())
                    {
                        return self.finish(clean, now);
                    }
                    next_tick = now + STEP;
                    break;
                }
                next_tick += STEP;
            }
            tokio::task::yield_now().await;
        }
    }

    fn start_drain(&mut self) {
        self.gate.draining.store(true, Ordering::Release);
        self.admissions.close();
        self.input_rx.close();
        while let Ok(admission) = self.admissions.try_recv() {
            let _ = admission.reply.send(Err(AdmitError::Busy));
        }
    }

    fn finish(&mut self, clean: bool, now: Instant) -> DrainReport {
        self.start_drain();
        self.stop_sessions(now);
        self.publish_health(now);
        DrainReport {
            clean,
            unconfirmed_checkpoints: self.unconfirmed_count(),
            unconfirmed_transfers: self.unconfirmed_transfers(),
            unconfirmed_rewards: self.rewards.len(),
        }
    }

    fn freeze_for_checkpoints(&mut self, drain: &mut Drain, now: Instant) {
        if drain.begin_checkpoints(now, self.ingress_drained()) {
            // Held directions cannot advance the world while storage settles the final samples.
            self.stop_sessions(now);
        }
    }

    fn advance_timed(&mut self, next_tick: Instant) -> bool {
        let now = Instant::now();
        let lag = now.saturating_duration_since(next_tick);
        if lag >= STEP {
            self.health.delayed_ticks = self.health.delayed_ticks.saturating_add(1);
        }
        let succeeded = self.advance(now, next_tick);
        if succeeded {
            self.record_step(next_tick, now);
        }
        succeeded
    }

    /// C024-I01: processing time for one completed step, including its outputs.
    fn record_step(&mut self, due: Instant, started: Instant) {
        let timing = &mut self.health.owner_timing;
        timing.record(due, started, Instant::now());
        self.health.steps = timing.processing.samples;
        self.health.step_micros_total = timing.processing.total_micros;
        self.health.step_micros_max = timing.processing.max_micros;
        self.health.lag_micros_total = timing.lag.total_micros;
        self.health.lag_micros_max = timing.lag.max_micros;
    }

    fn ingress_drained(&self) -> bool {
        self.pending.is_empty() && self.input_rx.is_empty()
    }

    fn advance(&mut self, now: Instant, due: Instant) -> bool {
        self.revoke_closed(now);
        self.start_passages(now);
        self.admit_ready(now);
        self.take_inputs();
        let staged = self.stage_inputs(now);
        let Some((results, defeats)) = self.advance_regions(&staged, due) else {
            return false;
        };
        self.resolve(staged, &results, now);
        self.dispatch_defeats(defeats, now);
        self.project(now);
        true
    }

    fn admit_ready(&mut self, now: Instant) {
        for _ in 0..ADMISSIONS {
            let Ok(admission) = self.admissions.try_recv() else {
                break;
            };
            let Admission {
                stored,
                wallet,
                expires_at,
                reply,
            } = admission;
            if reply.is_closed() {
                continue;
            }
            let result = if self.gate.accepting() && !expires_at.expired(now) {
                self.admit(stored, wallet, expires_at, now)
            } else {
                Err(AdmitError::Busy)
            };
            let _ = reply.send(result);
        }
    }

    fn admit(
        &mut self,
        stored: StoredCharacter,
        wallet: Wallet,
        expires_at: CredentialExpiry,
        now: Instant,
    ) -> Result<Session, AdmitError> {
        if stored.world != WorldId::FIRST || !self.db.is_available() {
            return Err(AdmitError::Unavailable);
        }
        self.rebuild_landing(&stored, now)?;
        let already_resident = self.residents.get(&stored.character);
        let wallet = already_resident.map_or(wallet, |resident| {
            if resident.wallet.revision > wallet.revision {
                resident.wallet
            } else {
                wallet
            }
        });
        let handle = match already_resident {
            Some(resident) => {
                if stored.region != resident.handle.region
                    || !resident.location.can_reattach(stored.revision)
                {
                    return Err(AdmitError::InvalidLocation);
                }
                resident.handle
            }
            None => spawn_admitted(&mut self.world, &stored)?,
        };
        let tick = self
            .world
            .region(handle.region)
            .ok_or(AdmitError::InvalidLocation)?
            .tick();
        let lease = match self.world.attach_control(handle) {
            Ok(lease) => lease,
            Err(_) => {
                if already_resident.is_none() {
                    let _ = self.world.despawn(handle);
                }
                return Err(AdmitError::Unavailable);
            }
        };
        let (state, session) = SessionState::open(
            lease,
            wallet,
            expires_at,
            tick,
            Arc::clone(&self.gate),
            self.ingress.clone(),
        );
        let resident = self
            .residents
            .entry(stored.character)
            .or_insert_with(|| Resident {
                handle,
                location: Location::new(&stored, now),
                session: None,
                retired_at: None,
                passage: None,
                transfer: None,
                wallet,
                combat_retained_until: None,
                respawn_control: None,
                progress: Progress::new(stored.experience, now),
            });
        if let Some(previous) = resident.session.replace(state) {
            previous.revoke(CloseReason::Superseded);
        }
        resident.retired_at = None;
        resident.wallet = wallet;
        resident.combat_retained_until = None;
        Ok(session)
    }

    fn revoke_closed(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            if let Some(reason) = resident
                .session
                .as_ref()
                .and_then(|session| session.close_reason(now))
            {
                detach(&mut self.world, resident, now, reason);
            }
        }
    }

    fn stop_sessions(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            detach(&mut self.world, resident, now, CloseReason::Draining);
        }
    }

    fn take_inputs(&mut self) {
        for _ in self.pending.len()..INPUTS {
            let Ok(input) = self.input_rx.try_recv() else {
                break;
            };
            self.pending.push_back(input);
        }
        self.record_input_backlog();
    }

    fn stage_inputs(&mut self, now: Instant) -> Vec<Staged> {
        let mut staged = Vec::new();
        let mut counts = BTreeMap::new();
        for _ in 0..self.pending.len() {
            let Some(input) = self.pending.pop_front() else {
                break;
            };
            let character = input.session.character();
            let Some(resident) = self.residents.get_mut(&character) else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            let route = session.lease;
            if route.binding() != input.session {
                continue;
            }
            let count = counts.entry(character).or_insert(0);
            if *count >= APPLICATIONS_PER_SESSION {
                self.pending.push_back(input);
                continue;
            }
            let tick = self
                .world
                .region(resident.handle.region)
                .and_then(|region| region.tick().checked_next());
            let operation =
                tick.and_then(|tick| session.prepare(&input, tick, resident.transfer.is_some()));
            if let Some(operation) = operation {
                let operation = queue_movement(&mut self.world, route, input.seq, operation);
                staged.push(Staged {
                    input,
                    operation,
                    route,
                });
                *count += 1;
            } else {
                self.health.rejected_commands = self.health.rejected_commands.saturating_add(1);
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
        staged
    }

    fn advance_regions(
        &mut self,
        staged: &[Staged],
        due: Instant,
    ) -> Option<(Applied, Vec<ReservedReward>)> {
        let mut results = BTreeMap::new();
        let mut passages = Vec::new();
        let mut reserved = Vec::new();
        let mut defeats = Vec::new();
        let mut oldest_spawn_due_ticks = 0;
        for (index, &region) in self.regions.iter().enumerate() {
            let started = Instant::now();
            let tick = self.world.region(region)?.tick().checked_next()?;
            let actions = staged
                .iter()
                .filter_map(|item| match item.operation {
                    Operation::Attack(target) if item.route.entity().region == region => {
                        Some(CombatAction {
                            candidate: AttackCandidate {
                                lease: item.route,
                                seq: item.input.seq,
                                target,
                            },
                            kind: AttackKind::Melee,
                        })
                    }
                    Operation::Shoot(target) if item.route.entity().region == region => {
                        Some(CombatAction {
                            candidate: AttackCandidate {
                                lease: item.route,
                                seq: item.input.seq,
                                target,
                            },
                            kind: AttackKind::Ranged,
                        })
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let step = self
                .world
                .step_with_combat(region, tick, &actions, &mut |event| {
                    if self.rewards.len() + reserved.len() >= MAX_PENDING_REWARDS {
                        return false;
                    }
                    let Some(job) = self
                        .residents
                        .get(&event.lease.character())
                        .and_then(|resident| resident.session.as_ref())
                        .and_then(|session| {
                            ReservedReward::reserve(&self.db, &self.catalog, session, event)
                        })
                    else {
                        return false;
                    };
                    reserved.push(job);
                    true
                })
                .ok()?;
            if let Some(event) = step.encounter_event {
                let counter = &mut self.health.encounter_events[event as usize];
                *counter = counter.saturating_add(1);
            }
            oldest_spawn_due_ticks = oldest_spawn_due_ticks.max(step.oldest_spawn_due_ticks);
            passages.extend(step.passage_entries);
            defeats.extend(step.defeats);
            self.health.ticks = self.health.ticks.saturating_add(1);
            for item in step.movement_results {
                let result = if item.resolution.is_ok() {
                    ResultCode::Accepted
                } else {
                    ResultCode::RuleRejected
                };
                results.insert((item.lease, item.client_seq), result);
            }
            for result in step.attack_results {
                let code = match result.outcome {
                    AttackOutcome::Applied => ResultCode::Accepted,
                    AttackOutcome::Busy => ResultCode::Busy,
                    AttackOutcome::UnknownTarget => ResultCode::UnknownTarget,
                    AttackOutcome::RuleRejected => ResultCode::RuleRejected,
                };
                results.insert((result.candidate.lease, result.candidate.seq), code);
            }
            if let Some((_, timing)) = self.health.region_timings.get_mut(index) {
                timing.record(due, started, Instant::now());
            }
        }
        self.health.creature_oldest_spawn_due_ticks = oldest_spawn_due_ticks;
        self.collect_passages(passages);
        reserved.retain(|job| defeats.contains(&job.event));
        Some((results, reserved))
    }

    fn resolve(&mut self, staged: Vec<Staged>, applied: &Applied, now: Instant) {
        for Staged {
            input,
            operation,
            route,
        } in staged
        {
            let character = input.session.character();
            let Some(resident) = self.residents.get_mut(&character) else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if session.lease != route {
                continue;
            }
            let result = match operation {
                Operation::Move { .. }
                | Operation::Ride { .. }
                | Operation::Attack(_)
                | Operation::Shoot(_) => applied.get(&(route, input.seq)).copied(),
                Operation::Resolve(result) => Some(result),
                Operation::Resync(_) => Some(ResultCode::Accepted),
            };
            if result != Some(ResultCode::Accepted) {
                self.health.rejected_commands = self.health.rejected_commands.saturating_add(1);
            }
            if input.overloaded && result == Some(ResultCode::Busy) {
                self.health.overload_rejections = self.health.overload_rejections.saturating_add(1);
            }
            if !result.is_some_and(|result| session.resolve(input, operation, result, now)) {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }

    fn project(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            let projection = match self.world.region(resident.handle.region) {
                Some(region) => session.publish(region, &self.catalog),
                None => Projection::Failed,
            };
            match projection {
                Projection::Idle => {}
                Projection::Published(rows) => {
                    self.health.views_projected = self.health.views_projected.saturating_add(1);
                    self.health.view_rows_total =
                        self.health.view_rows_total.saturating_add(rows as u64);
                    self.health.view_rows_max = self.health.view_rows_max.max(rows);
                }
                // C006-I07: never send a partial set. Close and report the fault.
                Projection::Failed => {
                    self.health.view_failures = self.health.view_failures.saturating_add(1);
                    detach(&mut self.world, resident, now, CloseReason::Detached);
                }
            }
        }
    }

    fn confirm_checkpoints(&mut self, now: Instant) {
        for (&character, resident) in &mut self.residents {
            match resident
                .location
                .poll(&mut self.world, character, resident.handle, now)
            {
                Completion::Idle => {}
                Completion::Committed => {
                    if resident.retired_at.is_some() {
                        resident.retired_at = Some(now + DISCONNECT_GRACE);
                    }
                }
                Completion::Recovered(entity) => {
                    resident.handle = entity;
                    resident.retired_at = Some(now + DISCONNECT_GRACE);
                    self.health.checkpoint_recoveries =
                        self.health.checkpoint_recoveries.saturating_add(1);
                }
                Completion::Respawned(stored) => {
                    if finish_respawn(&mut self.world, resident, stored, now) {
                        self.health.player_respawns = self.health.player_respawns.saturating_add(1);
                    } else {
                        self.health.checkpoint_failures =
                            self.health.checkpoint_failures.saturating_add(1);
                    }
                }
                Completion::Failed => {
                    self.health.checkpoint_failures =
                        self.health.checkpoint_failures.saturating_add(1);
                }
            }
            if resident.location.fenced() {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }

    fn dispatch_checkpoints(&mut self, now: Instant, final_checkpoint: bool) {
        let mut retired = Vec::new();
        for (&character, resident) in &mut self.residents {
            if resident.transfer.is_some() {
                continue;
            }
            let Some(region) = self.world.region(resident.handle.region) else {
                continue;
            };
            let Ok(entity) = region.entity_view(resident.handle) else {
                continue;
            };
            resident
                .progress
                .sync(&self.db, character, resident.handle, entity.experience, now);
            let position = entity.pose.position;
            let defeated = entity.life == EntityLife::Defeated;
            let expired = resident.retired_at.is_some_and(|deadline| now >= deadline)
                && !region.retained_combat(resident.handle);
            if expired && !resident.location.unconfirmed(position) {
                retired.push((character, resident.handle));
                continue;
            }
            if defeated && !final_checkpoint && !resident.location.fenced() {
                continue;
            }
            let mode = if final_checkpoint {
                Dispatch::Drain
            } else if expired {
                Dispatch::Departure
            } else {
                Dispatch::Periodic
            };
            if !resident.location.dispatch(
                &self.db,
                character,
                resident.handle,
                position,
                now,
                mode,
            ) {
                self.health.checkpoint_failures = self.health.checkpoint_failures.saturating_add(1);
            }
            if resident.location.fenced() {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
        for (character, handle) in retired {
            if self.world.despawn(handle).is_ok() {
                self.residents.remove(&character);
            }
        }
    }

    fn checkpoints_can_progress(&self) -> bool {
        self.db.checkpoint_authority_available()
            && (self.rewards.iter().any(PendingReward::can_progress)
                || self.residents.values().any(|resident| {
                    if let Some(transfer) = &resident.transfer {
                        transfer.can_progress()
                    } else {
                        resident.location.in_flight()
                            || position(&self.world, resident.handle).is_some_and(|position| {
                                resident.location.eligible_final_write(position)
                            })
                    }
                }))
    }

    fn unconfirmed_count(&self) -> usize {
        self.residents
            .values()
            .filter(|resident| {
                resident.transfer.is_none()
                    && position(&self.world, resident.handle)
                        .is_none_or(|position| resident.location.unconfirmed(position))
            })
            .count()
    }

    fn unconfirmed_transfers(&self) -> usize {
        self.residents
            .values()
            .filter(|resident| resident.transfer.as_ref().is_some_and(Handoff::unconfirmed))
            .count()
    }

    fn record_input_backlog(&mut self) {
        self.health.queued_commands = self.pending.len() + self.input_rx.len();
        self.health.input_backlog_max = self
            .health
            .input_backlog_max
            .max(self.health.queued_commands);
    }

    fn publish_health(&mut self, now: Instant) {
        self.health.accepting = self.gate.accepting();
        self.health.draining = self.gate.draining.load(Ordering::Acquire);
        self.health.overloaded = self.gate.overloaded.load(Ordering::Acquire);
        self.health.sessions = self
            .residents
            .values()
            .filter(|resident| resident.session.is_some())
            .count();
        self.health.residents = self.residents.len();
        self.health.transfers_pending = self.unconfirmed_transfers();
        self.health.rewards_pending = self.rewards.len();
        self.health.public_entities = self.world.regions().map(RegionState::entity_count).sum();
        self.health.reserved_characters = self
            .world
            .regions()
            .map(RegionState::reserved_character_count)
            .sum();
        self.record_input_backlog();
        let backlog = self
            .residents
            .values()
            .filter_map(|resident| resident.session.as_ref())
            .map(SessionState::reliable_backlog);
        let (queued, deepest) = backlog.fold((0, 0), |(sum, max), depth: usize| {
            (sum + depth, max.max(depth))
        });
        self.health.reliable_backlog = queued;
        self.health.reliable_backlog_max = self.health.reliable_backlog_max.max(deepest);
        self.health.checkpoint_in_flight = self
            .residents
            .values()
            .filter(|resident| resident.location.in_flight())
            .count();
        let age = self
            .residents
            .values()
            .filter_map(|resident| {
                let position = position(&self.world, resident.handle)?;
                Some(resident.location.dirty_age(position, now))
            })
            .max()
            .unwrap_or_default();
        self.health.oldest_dirty_checkpoint_ms = u64::try_from(age.as_millis()).unwrap_or(u64::MAX);
        self.reporter.send_replace(self.health.clone());
    }
}

type Applied = BTreeMap<(ControlLease, ClientSeq), ResultCode>;

fn spawn_admitted(
    world: &mut WorldState,
    stored: &StoredCharacter,
) -> Result<EntityHandle, AdmitError> {
    let reservation = world
        .reserve_character(stored.region, stored.character)
        .map_err(admit_error)?;
    world
        .spawn_reserved_experienced(
            reservation,
            stored.revision,
            stored.position,
            stored.experience,
        )
        .map_err(admit_error)
}

fn admit_error(error: WorldError) -> AdmitError {
    match error {
        WorldError::CharacterCapacity | WorldError::EntityCapacity => AdmitError::Busy,
        _ => AdmitError::InvalidLocation,
    }
}

fn queue_movement(
    world: &mut WorldState,
    route: ControlLease,
    seq: ClientSeq,
    operation: Operation,
) -> Operation {
    let queued = match operation {
        Operation::Move { direction, .. } => world.enqueue_movement(route, seq, direction),
        Operation::Ride { command, .. } => world.enqueue_ride(route, seq, command),
        _ => return operation,
    };
    match queued {
        Ok(_) => operation,
        Err(WorldError::CommandCapacity) => Operation::Resolve(ResultCode::Busy),
        Err(_) => Operation::Resolve(ResultCode::RuleRejected),
    }
}

fn detach(world: &mut WorldState, resident: &mut Resident, now: Instant, reason: CloseReason) {
    if let Some(session) = resident.session.take() {
        let _ = world.detach_control(session.lease);
        session.revoke(reason);
        resident.retired_at = Some(now + DISCONNECT_GRACE);
        resident.combat_retained_until = Some(now + COMBAT_RETENTION);
        resident.respawn_control = None;
    }
}

fn position(world: &WorldState, entity: EntityHandle) -> Option<Position> {
    Some(
        world
            .region(entity.region)?
            .entity_view(entity)
            .ok()?
            .pose
            .position,
    )
}
