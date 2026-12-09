//! ECO06 life on a resident (ADR-0041): store what the region lives through in batches on the
//! single writer lane, settle falls and deaths (PvP loot into escrow), run the explorer's
//! recoveries, consumption and loot claims as authority transactions and apply their effect to
//! the actor, page the wanted board, and keep the owner's life view current.
use std::collections::BTreeMap;
use std::time::Duration;

use tbg_world_backend::content::QuestObjectiveKind;
use tbg_world_backend::quests::ANY;

use tbg_world_core::{
    CharacterId, EntityHandle, LifeEvent, RegionState, Reputation, WorldState,
    content::{Catalog, ContentId, DefinitionKind},
};
use tbg_world_protocol::{
    DeathSummary, LifeAction, LifeResult, LifeView, LootOffer, MAX_STABLE_ROWS, MountLife, Record,
    ResultCode, ServerMsg, WantedRow, WantedView,
};
use tokio::sync::{
    OwnedSemaphorePermit,
    oneshot::{self, error::TryRecvError},
};
use tokio::time::Instant;

use super::{
    CloseReason, Owner, Resident, detach,
    hunting::GroundState,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{
    Database, StorageError,
    life::{self, Effect, Outcome, Snapshot, StoredLife},
};

type Received<T> = oneshot::Receiver<Result<T, StorageError>>;

/// A quiet change is stored at most this often; a fall, a death or leaving at once.
const WRITE_PERIOD: Duration = Duration::from_secs(5);
const RETRY_PERIOD: Duration = Duration::from_secs(1);
/// The owner's view follows health at most this often.
const VIEW_PERIOD: Duration = Duration::from_millis(250);
/// Unclaimed loot is returned this often.
const EXPIRY_PERIOD: Duration = Duration::from_secs(5);

/// A life request (or an internal refresh) waiting for PostgreSQL.
pub(super) struct Pending {
    input: Option<(QueuedInput, OwnedSemaphorePermit)>,
    receiver: Received<Outcome>,
}

/// A wanted board page waiting for PostgreSQL.
pub(super) struct Board {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    page: u8,
    receiver: Received<(u8, Vec<life::Bandit>)>,
}

/// A resident's life: the batched writer, the request in flight and the authority's answers.
pub(crate) struct LifeState {
    saved: Option<Snapshot>,
    flight: Option<(Snapshot, Received<()>)>,
    dirty_since: Option<Instant>,
    urgent: bool,
    retry_at: Option<Instant>,
    pub(super) pending: Option<Pending>,
    pub(super) board: Option<Board>,
    /// An inspection is owed (after a login from a cutover image, a death or loot).
    refresh: bool,
    revision: u64,
    human_ready: Option<Instant>,
    mount_ready: Option<Instant>,
    protected_until: Option<Instant>,
    fallen_due: BTreeMap<u64, Instant>,
    loot: Vec<(LootOffer, Instant)>,
    death: Option<DeathSummary>,
    result: LifeResult,
    sent: Option<LifeView>,
    sent_at: Option<Instant>,
}

impl Default for LifeState {
    fn default() -> Self {
        Self {
            saved: None,
            flight: None,
            dirty_since: None,
            urgent: false,
            retry_at: None,
            pending: None,
            board: None,
            refresh: true,
            revision: 0,
            human_ready: None,
            mount_ready: None,
            protected_until: None,
            fallen_due: BTreeMap::new(),
            loot: Vec::new(),
            death: None,
            result: LifeResult::Ready,
            sent: None,
            sent_at: None,
        }
    }
}

fn deadline(now: Instant, seconds: u32) -> Option<Instant> {
    (seconds > 0).then(|| now + Duration::from_secs(u64::from(seconds)))
}

fn left(now: Instant, at: Option<Instant>) -> u32 {
    at.map_or(0, |at| {
        u32::try_from(at.saturating_duration_since(now).as_secs_f64().ceil() as u64)
            .unwrap_or(u32::MAX)
    })
}

impl LifeState {
    /// A new session on a resident that never left has seen no view yet.
    pub(super) fn forget_sent(&mut self) {
        self.sent = None;
        self.sent_at = None;
    }

    /// The authority's answer: revision, cooldowns, fallen timers, loot and the last death.
    fn learn(&mut self, now: Instant, stored: &StoredLife) {
        self.revision = stored.revision;
        self.human_ready = deadline(now, stored.human_ready_s);
        self.mount_ready = deadline(now, stored.mount_ready_s);
        self.protected_until = deadline(now, stored.protected_s);
        self.fallen_due = stored
            .fallen_s
            .iter()
            .map(|(m, s)| (*m, now + Duration::from_secs(u64::from(*s))))
            .collect();
        self.refresh = false;
    }

    fn learn_outcome(&mut self, now: Instant, outcome: &Outcome) {
        self.learn(now, &outcome.stored);
        self.loot = outcome
            .loot
            .iter()
            .map(|o| {
                let at = now + Duration::from_secs(u64::from(o.expires_in_s));
                (o.clone(), at)
            })
            .collect();
        self.death = outcome.death.clone();
        self.result = outcome.result;
    }

    /// Whether a player's request waits for PostgreSQL: their later inputs wait behind it,
    /// because results resolve strictly in order. An internal refresh holds nothing.
    pub(super) fn holds_input(&self) -> bool {
        self.board.is_some() || self.pending.as_ref().is_some_and(|p| p.input.is_some())
    }

    /// Whether every life change is stored (a clean drain needs it).
    pub(super) fn settled(&self, live: Option<&Snapshot>) -> bool {
        self.flight.is_none() && self.pending.is_none() && live == self.saved.as_ref()
    }
}

/// What the region lives through now, as the writer stores it.
fn snapshot(
    region: &RegionState,
    handle: EntityHandle,
    character: CharacterId,
) -> Option<Snapshot> {
    let who = i64::try_from(character.get()).ok()?;
    Some(Snapshot::new(
        who,
        i64::try_from(region.id().get()).ok()?,
        region.life(handle).ok()?,
        region.lives(handle),
        region.standing(handle).ok()?,
    ))
}

fn record(region: &RegionState, handle: EntityHandle) -> Record {
    let standing = region.standing(handle).unwrap_or_default();
    Record {
        reputation: standing.reputation as u8,
        notoriety: standing.notoriety(),
        remaining_s: if standing.reputation == Reputation::Citizen {
            0
        } else {
            standing.remaining_seconds()
        },
        combat_s: u8::try_from(region.combat_seconds(handle)).unwrap_or(u8::MAX),
        illegal_kills: standing.illegal_kills,
        justice_kills: standing.justice_kills,
        pvp_deaths: standing.pvp_deaths,
    }
}

/// The owner's life view: both bodies live, the authority's timers, record, loot and death.
fn view(
    region: &RegionState,
    handle: EntityHandle,
    catalog: &Catalog,
    state: &LifeState,
    (epoch, now): (u64, Instant),
) -> Option<LifeView> {
    let (human, pools) = region.life(handle).ok()?;
    let owned = region.owned_mounts(handle).ok()?;
    let mounts = owned
        .iter()
        .take(MAX_STABLE_ROWS)
        .filter_map(|v| {
            let mount_ref = catalog.content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: &v.mount_key,
            })?;
            let instance = v.individual.instance;
            let max_hp = v.stats.max_hp.max(1);
            let health = pools.get(&instance).copied().unwrap_or_default();
            Some(MountLife {
                instance,
                mount_ref,
                hp: if health.incapacitated {
                    0
                } else {
                    health.hp.unwrap_or(max_hp).min(max_hp)
                },
                max_hp,
                incapacitated: health.incapacitated,
                recover_in_s: if health.incapacitated {
                    u16::try_from(left(now, state.fallen_due.get(&instance).copied()))
                        .unwrap_or(u16::MAX)
                } else {
                    0
                },
            })
        })
        .collect();
    let loot = state
        .loot
        .iter()
        .filter(|(_, at)| *at > now)
        .map(|(offer, at)| LootOffer {
            expires_in_s: u8::try_from(left(now, Some(*at))).unwrap_or(u8::MAX),
            ..offer.clone()
        })
        .collect();
    let short = |at| u16::try_from(left(now, at)).unwrap_or(u16::MAX);
    Some(LifeView {
        epoch,
        revision: state.revision.saturating_add(1),
        result: state.result,
        human_hp: human.hp.min(human.max_hp.max(1)),
        human_max: human.max_hp.max(1),
        life: region.lives(handle),
        active_mount: region.selected_mount(handle).unwrap_or(0),
        mounts,
        human_ready_s: short(state.human_ready),
        mount_ready_s: short(state.mount_ready),
        protected_s: short(state.protected_until),
        record: record(region, handle),
        loot,
        death: state.death.clone(),
    })
}

/// The targeted body's live health and maximum for a request.
fn target(region: &RegionState, handle: EntityHandle, action: LifeAction) -> (u16, u16) {
    let Ok((human, pools)) = region.life(handle) else {
        return (0, 1);
    };
    let mount = match action {
        LifeAction::Consume { mount, .. } if mount != 0 => mount,
        LifeAction::RecoverMount { mount } => mount,
        _ => return (human.hp, human.max_hp.max(1)),
    };
    let max = region.mount_max_hp(handle, mount).unwrap_or(1).max(1);
    let hp = pools.get(&mount).and_then(|h| h.hp).unwrap_or(max).min(max);
    (hp, max)
}

impl Pending {
    /// Start a recovery, consumption, claim or inspection.
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        (region, ground): (Option<&RegionState>, &GroundState),
        (revision, action): (u64, LifeAction),
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let Some(region) = region else {
            return Err((input, ResultCode::Busy));
        };
        let handle = session.lease.entity();
        let character = session.lease.character();
        // ADR-0070: an arena fighter's pools are temporary; nothing durable heals or spends.
        if action != LifeAction::Inspect && region.arena_entrant(handle) {
            return Err((input, ResultCode::RuleRejected));
        }
        let Some(snapshot) = snapshot(region, handle, character) else {
            return Err((input, ResultCode::RuleRejected));
        };
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        let (target_hp, target_max) = target(region, handle, action);
        let at_stable = region
            .counter_in_reach(session.lease)
            .is_some_and(|s| s.id == "mount_stable" && s.offers("recovery"));
        let request = life::Request {
            character: snapshot.character,
            revision,
            action,
            snapshot,
            hunting: ground.hunting.clone(),
            target_hp,
            target_max,
            in_combat: region.combat_seconds(handle) > 0,
            at_stable,
        };
        match db.try_life(request) {
            Ok(receiver) => Ok(Self {
                input: Some((input, slot)),
                receiver,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

impl Board {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        input: QueuedInput,
        page: u8,
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        match db.try_wanted(page) {
            Ok(receiver) => Ok(Self {
                input,
                slot,
                page,
                receiver,
            }),
            Err(_) => Err((input, ResultCode::Busy)),
        }
    }
}

/// Apply what a committed request granted to the actor.
fn apply(world: &mut WorldState, handle: EntityHandle, effect: Effect) {
    let _ = match effect {
        Effect::None => Ok(()),
        // ponytail: a dinosaur that fell between the commit and this tick loses the heal;
        // the receipt keeps it. Refund through the receipt if players notice.
        Effect::Heal { mount, amount } => world.heal(handle, mount, amount).map(|_| ()),
        Effect::Recover { mount, hp } => world.recover_mount(handle, mount, hp),
    };
}

fn code(result: LifeResult) -> ResultCode {
    match result {
        LifeResult::Ready | LifeResult::Applied => ResultCode::Accepted,
        LifeResult::Stale | LifeResult::Conflict => ResultCode::StaleView,
        _ => ResultCode::RuleRejected,
    }
}

/// Deaths waiting to be settled (loot into escrow), and the loot expiry sweep.
#[derive(Default)]
pub(crate) struct Settlement {
    deaths: Vec<(
        CharacterId,
        Option<CharacterId>,
        Received<Vec<tbg_world_protocol::LootGood>>,
    )>,
    expiry: Option<Received<usize>>,
    next_expiry: Option<Instant>,
}

impl Owner {
    /// Install the life a login read, once the explorer is in the world.
    pub(super) fn install_spawned_life(
        &mut self,
        character: CharacterId,
        stored: StoredLife,
        now: Instant,
    ) {
        let Some(resident) = self.residents.get_mut(&character) else {
            return;
        };
        let _ = self.world.set_life(
            resident.handle,
            stored.human_hp.unwrap_or(u16::MAX),
            stored.mounts.clone(),
            stored.life,
        );
        let _ = self.world.set_standing(resident.handle, stored.standing);
        resident.life.learn(now, &stored);
        resident.life.refresh = true;
    }

    /// Note this tick's falls and deaths: store them at once and settle deaths' loot.
    pub(super) fn settle_life_events(&mut self, events: Vec<LifeEvent>, now: Instant) {
        for event in events {
            match event {
                LifeEvent::MountIncapacitated {
                    character,
                    instance,
                    ..
                } => {
                    if let Some(resident) = self.residents.get_mut(&character) {
                        resident.life.urgent = true;
                        resident.life.fallen_due.insert(
                            instance,
                            now + Duration::from_secs(life::RECOVERY_DELAY_S as u64),
                        );
                    }
                }
                LifeEvent::HumanDefeated {
                    character,
                    life: lost,
                    by,
                    region,
                    position,
                    risk,
                    mount_instance,
                } => {
                    self.cancel_world_event_channel(character, now);
                    if let Some(resident) = self.residents.get_mut(&character) {
                        resident.life.urgent = true;
                    }
                    let (Ok(victim), winner) = (
                        i64::try_from(character.get()),
                        by.and_then(|c| i64::try_from(c.get()).ok()),
                    ) else {
                        continue;
                    };
                    let lawless_cfg = self.catalog.lawless_or_default();
                    let policy = lawless_cfg.policy_for(risk);
                    let seizure = life::Seizure {
                        victim,
                        winner,
                        life: lost,
                        region: region.get() as i64,
                        pos_x_cm: position.x_cm,
                        pos_z_cm: position.z_cm,
                        risk,
                        mount_instance: mount_instance.and_then(|v| i64::try_from(v).ok()),
                        policy,
                        pvp_loot_enabled: lawless_cfg.flags.pvp_loot_enabled,
                        cargo_looting_enabled: lawless_cfg.flags.cargo_looting_enabled,
                    };
                    if let Ok(receiver) = self.db.try_seize(seizure) {
                        self.life_settlement.deaths.push((character, by, receiver));
                    }
                }
            }
        }
    }

    /// Per tick: finish requests, settle deaths and expired loot, store changed life, push views.
    pub(super) fn sync_life(&mut self, now: Instant, draining: bool) {
        self.finish_life(now);
        self.finish_settlement(now);
        for (&character, resident) in &mut self.residents {
            let Some(region) = self.world.region(resident.handle.region) else {
                continue;
            };
            let live = snapshot(region, resident.handle, character);
            let urgent = draining || resident.retired_at.is_some() || resident.transfer.is_some();
            sync_writes(&self.db, &mut resident.life, live, urgent, now);
            if resident.life.refresh && resident.life.pending.is_none() {
                start_refresh(&self.db, &self.ground, region, resident, character);
            }
            push_view(region, &self.catalog, resident, now);
        }
    }

    /// Whether every resident's life is stored (a clean drain needs it).
    pub(super) fn lives_settled(&self) -> bool {
        self.residents.iter().all(|(&character, r)| {
            let live = self
                .world
                .region(r.handle.region)
                .and_then(|region| snapshot(region, r.handle, character));
            r.life.settled(live.as_ref())
        }) && self.life_settlement.deaths.is_empty()
    }

    fn finish_life(&mut self, now: Instant) {
        let online = if self.residents.values().any(|r| r.life.board.is_some()) {
            Some(self.residents_online())
        } else {
            None
        };
        for (&character, resident) in &mut self.residents {
            if let Some(board) = resident.life.board.as_mut() {
                match board.receiver.try_recv() {
                    Err(TryRecvError::Empty) => {}
                    completed => {
                        if let Some(board) = resident.life.board.take() {
                            let rows = completed.ok().and_then(Result::ok);
                            send_board(
                                &self.catalog,
                                online.as_deref().unwrap_or(&[]),
                                resident,
                                board,
                                rows,
                                now,
                            );
                        }
                    }
                }
            }
            let Some(pending) = resident.life.pending.as_mut() else {
                continue;
            };
            let completed = match pending.receiver.try_recv() {
                Err(TryRecvError::Empty) => continue,
                Ok(Ok(outcome)) => Some(outcome),
                _ => None,
            };
            let Some(pending) = resident.life.pending.take() else {
                continue;
            };
            let Some(outcome) = completed else {
                // The outcome may have committed: inspect again before anything else.
                resident.life.refresh = true;
                if let Some((input, _)) = pending.input
                    && let Some(session) = resident.session.as_mut()
                    && input.session == session.lease.binding()
                    && !session.resolve(
                        input,
                        Operation::Resolve(ResultCode::Busy),
                        ResultCode::Busy,
                        now,
                    )
                {
                    detach(&mut self.world, resident, now, CloseReason::Detached);
                }
                continue;
            };
            apply(&mut self.world, resident.handle, outcome.effect);
            // ADR-0067: a committed heal or recovery feeds `use_consumable` / `recover_mount`.
            let kind = match outcome.effect {
                Effect::Heal { .. } => Some(QuestObjectiveKind::UseConsumable),
                Effect::Recover { .. } => Some(QuestObjectiveKind::RecoverMount),
                Effect::None => None,
            };
            if let Some(kind) = kind.filter(|_| outcome.result == LifeResult::Applied) {
                let region = Some(resident.handle.region);
                self.chronicles.emit_kind(character, kind, ANY, 1, region);
            }
            resident.life.learn_outcome(now, &outcome);
            let Some((input, slot)) = pending.input else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if input.session != session.lease.binding() {
                continue;
            }
            let shown = self
                .world
                .region(resident.handle.region)
                .and_then(|region| {
                    view(
                        region,
                        resident.handle,
                        &self.catalog,
                        &resident.life,
                        (session.ground_epoch(), now),
                    )
                });
            let Some(shown) = shown else {
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            };
            let code = code(outcome.result);
            if !session.send(ServerMsg::Life(shown.clone()), slot, now)
                || !session.resolve(input, Operation::Resolve(code), code, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
                continue;
            }
            resident.life.sent = Some(shown);
            resident.life.sent_at = Some(now);
        }
    }

    fn residents_online(&self) -> Vec<CharacterId> {
        self.residents
            .iter()
            .filter(|(_, r)| r.session.is_some())
            .map(|(id, _)| *id)
            .collect()
    }

    fn finish_settlement(&mut self, now: Instant) {
        let mut refresh = Vec::new();
        let mut bags_changed = false;
        let mut zero_cargo_victims = Vec::new();
        self.life_settlement
            .deaths
            .retain_mut(|(victim, winner, receiver)| match receiver.try_recv() {
                Err(TryRecvError::Empty) => true,
                Ok(Ok(taken)) => {
                    if !taken.is_empty() {
                        bags_changed = true;
                        zero_cargo_victims.push(*victim);
                    }
                    refresh.push(*victim);
                    refresh.extend(*winner);
                    false
                }
                _ => {
                    refresh.push(*victim);
                    refresh.extend(*winner);
                    false
                }
            });
        if let Some(receiver) = self.life_settlement.expiry.as_mut() {
            match receiver.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(Ok(returned)) => {
                    self.life_settlement.expiry = None;
                    if returned > 0 {
                        bags_changed = true;
                        refresh.extend(self.residents.keys().copied());
                    }
                }
                _ => self.life_settlement.expiry = None,
            }
        }
        if bags_changed {
            self.mark_loot_bags_dirty();
        }
        for victim in zero_cargo_victims {
            if let Some(resident) = self.residents.get(&victim) {
                let _ = self.world.set_cargo_tier(resident.handle, 0);
            }
        }
        if self.life_settlement.expiry.is_none()
            && self.life_settlement.next_expiry.is_none_or(|at| now >= at)
        {
            self.life_settlement.next_expiry = Some(now + EXPIRY_PERIOD);
            self.life_settlement.expiry = self.db.try_expire_loot().ok();
        }
        for character in refresh {
            if let Some(resident) = self.residents.get_mut(&character) {
                resident.life.refresh = true;
            }
        }
    }
}

fn sync_writes(
    db: &Database,
    state: &mut LifeState,
    live: Option<Snapshot>,
    urgent: bool,
    now: Instant,
) {
    if let Some((written, receiver)) = state.flight.as_mut() {
        match receiver.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(Ok(())) => {
                state.saved = Some(written.clone());
                state.retry_at = None;
            }
            _ => state.retry_at = Some(now + RETRY_PERIOD),
        }
        state.flight = None;
    }
    let Some(live) = live else {
        return;
    };
    // A request records the live state itself; a write after it would race its effect.
    if state.pending.is_some() || state.saved.as_ref() == Some(&live) {
        if state.saved.as_ref() == Some(&live) {
            state.dirty_since = None;
        }
        return;
    }
    if state.retry_at.is_some_and(|at| now < at) {
        return;
    }
    let since = *state.dirty_since.get_or_insert(now);
    if !(urgent || state.urgent || now.duration_since(since) >= WRITE_PERIOD) {
        return;
    }
    if let Ok(receiver) = db.try_record_life(live.clone()) {
        state.flight = Some((live, receiver));
        state.urgent = false;
        state.dirty_since = None;
    }
}

fn start_refresh(
    db: &Database,
    ground: &GroundState,
    region: &RegionState,
    resident: &mut Resident,
    character: CharacterId,
) {
    let Some(snapshot) = snapshot(region, resident.handle, character) else {
        return;
    };
    let request = life::Request {
        character: snapshot.character,
        revision: 0,
        action: LifeAction::Inspect,
        snapshot,
        hunting: ground.hunting.clone(),
        target_hp: 0,
        target_max: 1,
        in_combat: false,
        at_stable: false,
    };
    if let Ok(receiver) = db.try_life(request) {
        resident.life.pending = Some(Pending {
            input: None,
            receiver,
        });
        resident.life.refresh = false;
    }
}

/// Send the owner's view when it changed (health at most four times a second).
fn push_view(region: &RegionState, catalog: &Catalog, resident: &mut Resident, now: Instant) {
    let Some(session) = resident.session.as_ref() else {
        return;
    };
    if resident
        .life
        .sent_at
        .is_some_and(|at| now.duration_since(at) < VIEW_PERIOD)
    {
        return;
    }
    let Some(mut shown) = view(
        region,
        resident.handle,
        catalog,
        &resident.life,
        (session.ground_epoch(), now),
    ) else {
        return;
    };
    // An unsolicited view reports no request's result.
    shown.result = LifeResult::Ready;
    if resident.life.sent.as_ref().is_some_and(|sent| {
        LifeView {
            result: LifeResult::Ready,
            ..sent.clone()
        } == shown
    }) {
        return;
    }
    if let Some(slot) = session.reserve_control()
        && session.send(ServerMsg::Life(shown.clone()), slot, now)
    {
        resident.life.sent = Some(shown);
        resident.life.sent_at = Some(now);
    }
}

fn send_board(
    catalog: &Catalog,
    online: &[CharacterId],
    resident: &mut Resident,
    board: Board,
    rows: Option<(u8, Vec<life::Bandit>)>,
    now: Instant,
) {
    let Some(session) = resident.session.as_mut() else {
        return;
    };
    if board.input.session != session.lease.binding() {
        return;
    }
    let Some((pages, bandits)) = rows else {
        let _ = session.resolve(
            board.input,
            Operation::Resolve(ResultCode::Busy),
            ResultCode::Busy,
            now,
        );
        return;
    };
    let rows = bandits
        .into_iter()
        .map(|b| WantedRow {
            name: b
                .name
                .chars()
                .take(tbg_world_protocol::MAX_WANTED_NAME)
                .collect(),
            notoriety: tbg_world_core::Standing {
                reputation: b.reputation,
                streak_kills: b.streak_kills,
                ..Default::default()
            }
            .notoriety(),
            remaining_s: b.remaining_s,
            last_region: catalog
                .regions()
                .iter()
                .find(|r| {
                    catalog
                        .region_id(r.key())
                        .is_some_and(|id| i64::try_from(id.get()) == Ok(b.region))
                })
                .and_then(|r| catalog.region_id(r.key()))
                .and_then(|id| u16::try_from(id.get()).ok())
                .unwrap_or(0),
            illegal_kills: b.illegal_kills,
            online: CharacterId::new(b.character).is_some_and(|c| online.contains(&c)),
        })
        .collect();
    let shown = WantedView {
        epoch: session.ground_epoch(),
        page: board.page.min(pages.saturating_sub(1)),
        pages,
        rows,
    };
    if session.send(ServerMsg::Wanted(shown), board.slot, now) {
        let _ = session.resolve(
            board.input,
            Operation::Resolve(ResultCode::Accepted),
            ResultCode::Accepted,
            now,
        );
    }
}
