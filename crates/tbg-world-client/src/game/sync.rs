//! Ordered view application, local prediction, and delayed remote projection.

use std::{
    collections::{BTreeMap, VecDeque},
    f32::consts::FRAC_PI_4,
    time::Duration,
};

use tbg_world_core::{
    Direction, Facing, MovePose, MoveProfile, Position, RegionId, TICK_DURATION_MS,
    content::{Catalog, DefinitionKind, RegionDefinition},
    preview_region_key, step_movement,
};
use tbg_world_protocol::{
    ClientMsg, ClientSequence, ClientView, EntityLife, EntityRow, Intent, IntentKind, IntentResult,
    RegionBegin, ResultCode, Resync, RewardNotice, RewardPhase, ServerMsg, Snapshot,
    TransferNotice, TransferPhase, WireError,
};

use super::{ClientStatus, GameFrame, RenderEntity};

/// Wire row actions of ADR-0027 and ADR-0028.
pub(super) const ACTION_MOUNTING: u8 = 4;
pub(super) const ACTION_DISMOUNTING: u8 = 5;
pub(super) const ACTION_SHOOT: u8 = 6;
pub(super) const ACTION_RELOAD: u8 = 7;

// The wire budget is separate from accepted movement waiting for its baseline.
const IN_FLIGHT_LIMIT: usize = 8;
const MOVEMENT_HISTORY_LIMIT: usize = 64;
/// Twelve views (600 ms) cover the interpolation delay plus network jitter.
const REMOTE_SAMPLES: usize = 12;
/// The view clock follows each arrival by a tenth of its error, so jitter
/// averages out instead of ratcheting the render time forward (ADR-0024).
const CLOCK_GAIN_DIVISOR: i128 = 10;
const CLOCK_SNAP_MS: i128 = 250;
const INTERPOLATION_DELAY: Duration = Duration::from_millis(200);
const VIEW_STALE: Duration = Duration::from_millis(500);
const VIEW_DEADLINE: Duration = Duration::from_secs(2);
const RESYNC_INTERVAL: Duration = Duration::from_secs(1);

type EntityKey = (u64, u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SyncError {
    UnexpectedControl,
    InvalidSequence,
    InvalidPrediction,
    UnsupportedRegion,
}

impl SyncError {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::UnexpectedControl => "Unexpected server control",
            Self::InvalidSequence => "Connection sequence could not be synchronized",
            Self::InvalidPrediction => "Local movement could not be synchronized",
            Self::UnsupportedRegion => "Region is unavailable in this catalog",
        }
    }
}

#[derive(Clone, Copy)]
struct PendingMove {
    seq: u64,
    direction: Direction,
}

pub(super) struct ClientSync {
    status: ClientStatus,
    view: ClientView,
    sequence: ClientSequence,
    last_receipt: u64,
    resolved_by_view: u64,
    outstanding: VecDeque<u64>,
    pending_moves: VecDeque<PendingMove>,
    last_sample_step: Option<u128>,
    motion: Option<LocalMotion>,
    tracks: BTreeMap<EntityKey, RemoteTrack>,
    anchor: Option<ClockAnchor>,
    server_tick: Option<u64>,
    not_ready_since: Option<Duration>,
    last_snapshot_at: Option<Duration>,
    last_resync_at: Option<Duration>,
    outstanding_resync: Option<u64>,
    passage: Option<TransferNotice>,
    target: Option<EntityKey>,
    last_attack: Option<u64>,
    attack_result: Option<ResultCode>,
    attack_ready_tick: u64,
    wallet: Option<(u64, u64)>,
    reward: Option<RewardNotice>,
    experience: u32,
}

impl Default for ClientSync {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientSync {
    pub(super) fn new() -> Self {
        Self {
            status: ClientStatus::Connecting,
            view: ClientView::default(),
            sequence: ClientSequence::new(),
            last_receipt: 0,
            resolved_by_view: 0,
            outstanding: VecDeque::new(),
            pending_moves: VecDeque::new(),
            last_sample_step: None,
            motion: None,
            tracks: BTreeMap::new(),
            anchor: None,
            server_tick: None,
            not_ready_since: None,
            last_snapshot_at: None,
            last_resync_at: None,
            outstanding_resync: None,
            passage: None,
            target: None,
            last_attack: None,
            attack_result: None,
            attack_ready_tick: 0,
            wallet: None,
            reward: None,
            experience: 0,
        }
    }

    pub(super) const fn status(&self) -> ClientStatus {
        self.status
    }

    pub(super) fn close(&mut self, reason: &'static str) {
        *self = Self {
            status: ClientStatus::Closed(reason),
            ..Self::new()
        };
    }

    pub(super) fn advance(&mut self, now: Duration) {
        self.expire_readiness(now);
        if self.view_stalled(now) {
            self.request_recovery(now);
        }
    }

    fn expire_readiness(&mut self, now: Duration) {
        if self
            .not_ready_since
            .is_some_and(|since| now.saturating_sub(since) >= VIEW_DEADLINE)
        {
            self.close("Server view did not become ready");
        }
    }

    pub(super) fn receive(
        &mut self,
        catalog: &Catalog,
        message: ServerMsg,
        now: Duration,
    ) -> Result<(), SyncError> {
        // C009-I07: a fresh complete view may already be queued when a
        // delayed render frame polls the socket. Check staleness after the
        // batch, while enforcing the unready deadline on every message.
        self.expire_readiness(now);
        if matches!(self.status, ClientStatus::Closed(_)) {
            return Ok(());
        }
        match message {
            ServerMsg::Welcome(welcome) if matches!(self.status, ClientStatus::Connecting) => {
                self.wallet = Some((welcome.wallet_balance, welcome.wallet_revision));
                self.status = ClientStatus::AwaitingRegion;
                self.not_ready_since = Some(now);
            }
            ServerMsg::Welcome(_) => return Err(SyncError::UnexpectedControl),
            ServerMsg::RegionBegin(begin) => self.begin(catalog, begin, now)?,
            ServerMsg::Snapshot(snapshot) => self.snapshot(catalog, snapshot, now),
            ServerMsg::IntentResult(result) => self.receipt(catalog, result)?,
            ServerMsg::TransferNotice(notice) => self.passage_notice(catalog, notice)?,
            ServerMsg::RewardNotice(notice) => self.reward_notice(notice)?,
            // The socket driver owns unsequenced heartbeat replies.
            ServerMsg::Ping { .. } => {}
            ServerMsg::ProtocolError(_) => self.close("Server rejected the connection"),
        }
        Ok(())
    }

    /// Any heading (ADR-0024); keypad vectors keep the C004 step exactly.
    pub(super) fn prepare_movement(&self, x: i8, z: i8, now: Duration) -> Option<ClientMsg> {
        self.can_move(now).then_some(())?;
        Direction::steer(x, z)?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Steer { dir_x: x, dir_z: z },
        }))
    }

    /// The predicted authoritative position of the local character.
    pub(super) fn local_position(&self) -> Option<Position> {
        self.motion.as_ref().map(|motion| motion.predicted.position)
    }

    pub(super) const fn target(&self) -> Option<EntityKey> {
        self.target
    }

    pub(super) fn clear_target(&mut self) {
        self.target = None;
    }

    /// The latest authoritative row of a visible entity.
    pub(super) fn row(&self, key: EntityKey) -> Option<EntityRow> {
        self.combat_row(key)
    }

    /// The latest authoritative row of every visible entity.
    pub(super) fn rows(&self) -> impl Iterator<Item = EntityRow> + '_ {
        self.tracks
            .values()
            .filter_map(|track| track.samples.back().map(|sample| sample.row))
    }

    /// The latest authoritative velocity of an entity in cm per second.
    pub(super) fn velocity(&self, key: EntityKey) -> Option<(f32, f32)> {
        let samples = &self.tracks.get(&key)?.samples;
        let last = samples.back()?;
        let previous = samples.iter().rev().nth(1)?;
        let elapsed = last.server_ms.checked_sub(previous.server_ms)? as f32 / 1000.0;
        (elapsed > 0.0).then(|| {
            (
                (last.row.x_cm - previous.row.x_cm) as f32 / elapsed,
                (last.row.z_cm - previous.row.z_cm) as f32 / elapsed,
            )
        })
    }

    pub(super) fn local_key(&self) -> Option<EntityKey> {
        let region = self.view.region()?;
        Some((region.self_entity_id, region.self_entity_generation))
    }

    pub(super) fn local_row(&self) -> Option<EntityRow> {
        let region = self.view.region()?;
        self.combat_row((region.self_entity_id, region.self_entity_generation))
    }

    pub(super) fn attack_ready(&self) -> bool {
        self.server_tick
            .is_some_and(|tick| tick >= self.attack_ready_tick)
            && self.last_attack.is_none_or(|seq| self.last_receipt >= seq)
    }

    pub(super) fn select_target(&mut self, catalog: &Catalog, now: Duration) {
        if !self.can_act(now) {
            return;
        }
        self.target = self.tracks.iter().find_map(|(&key, track)| {
            let row = track.samples.back()?.row;
            (row.life == EntityLife::Live
                && catalog.definition_id(row.content_ref)?.kind == DefinitionKind::Creature)
                .then_some(key)
        });
    }

    pub(super) fn select_pointer_target(
        &mut self,
        catalog: &Catalog,
        target: Option<EntityKey>,
        now: Duration,
    ) {
        if self.can_act(now) {
            self.target = target.filter(|&key| {
                self.combat_row(key).is_some_and(|row| {
                    row.life == EntityLife::Live
                        && catalog
                            .definition_id(row.content_ref)
                            .is_some_and(|definition| definition.kind == DefinitionKind::Creature)
                })
            });
        }
    }

    /// ADR-0027: climb down (`mount` false) or onto the parked mount.
    pub(super) fn prepare_ride(&self, mount: bool, now: Duration) -> Option<ClientMsg> {
        self.can_act(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: if mount {
                IntentKind::Mount
            } else {
                IntentKind::Dismount
            },
        }))
    }

    /// The local character is climbing onto or off its mount (ADR-0027).
    pub(super) fn local_climbing(&self) -> bool {
        self.local_row()
            .is_some_and(|row| row.action == ACTION_MOUNTING || row.action == ACTION_DISMOUNTING)
    }

    pub(super) fn prepare_attack(&self, now: Duration) -> Option<ClientMsg> {
        self.can_act(now).then_some(())?;
        let (entity_id, entity_generation) = self.target?;
        let target = self.combat_row((entity_id, entity_generation))?;
        (target.life == EntityLife::Live).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::AttackTarget {
                entity_id,
                entity_generation,
            },
        }))
    }

    /// ADR-0028: fire the equipped ranged weapon at the selected target, mounted or on foot.
    pub(super) fn prepare_shoot(&self, now: Duration) -> Option<ClientMsg> {
        self.can_act(now).then_some(())?;
        let (entity_id, entity_generation) = self.target?;
        let target = self.combat_row((entity_id, entity_generation))?;
        (target.life == EntityLife::Live).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::ShootTarget {
                entity_id,
                entity_generation,
            },
        }))
    }

    /// ADR-0030: equip a ranged weapon from the Hunter's Bag (`0` Besta, `1` Bacamarte, `2` Carabina).
    pub(super) fn prepare_select_weapon(&self, weapon_id: u8, now: Duration) -> Option<ClientMsg> {
        self.can_act(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::SelectWeapon { weapon_id },
        }))
    }

    /// ADR-0030: swap dinosaur mount at Casa da Montaria by public mount ordinal.
    pub(super) fn prepare_select_mount(
        &self,
        mount_ordinal: u16,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_act(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::SelectMount { mount_ordinal },
        }))
    }

    pub(super) fn prepare_resync(&self, now: Duration) -> Option<ClientMsg> {
        self.can_resync(now).then_some(())?;
        Some(ClientMsg::Resync(Resync {
            client_seq: self.sequence.next_expected(),
            known_region_epoch: self.view.region().map_or(0, |begin| begin.region_epoch),
            known_view_seq: self.view.last_view_seq(),
        }))
    }

    /// Commit the sequence and prediction only after the transport accepted the message.
    pub(super) fn record_sent(
        &mut self,
        catalog: &Catalog,
        message: &ClientMsg,
        now: Duration,
    ) -> Result<(), SyncError> {
        let seq = self.sequence.next_expected();
        match message {
            ClientMsg::Intent(Intent {
                kind: IntentKind::Steer { dir_x, dir_z },
                ..
            }) if self.prepare_movement(*dir_x, *dir_z, now).as_ref() == Some(message) => {
                let direction =
                    Direction::steer(*dir_x, *dir_z).ok_or(SyncError::InvalidPrediction)?;
                let context = self
                    .movement_context(catalog)
                    .ok_or(SyncError::UnsupportedRegion)?;
                let motion = self.motion.as_mut().ok_or(SyncError::InvalidPrediction)?;
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.pending_moves.push_back(PendingMove { seq, direction });
                self.last_sample_step = Some(prediction_step(now));
                motion.shown_from = motion.shown(now);
                motion.stepped_at = now;
                motion.predicted = step_movement(context.0, motion.predicted, context.1, direction);
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::AttackTarget { .. },
                ..
            }) if self.prepare_attack(now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_attack = Some(seq);
                self.attack_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::ShootTarget { .. },
                ..
            }) if self.prepare_shoot(now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.last_attack = Some(seq);
                self.attack_result = None;
            }
            ClientMsg::Intent(Intent {
                kind: kind @ (IntentKind::Dismount | IntentKind::Mount),
                ..
            }) if self.prepare_ride(*kind == IntentKind::Mount, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::SelectWeapon { weapon_id },
                ..
            }) if self.prepare_select_weapon(*weapon_id, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Intent(Intent {
                kind: IntentKind::SelectMount { mount_ordinal },
                ..
            }) if self.prepare_select_mount(*mount_ordinal, now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
            }
            ClientMsg::Resync(_) if self.prepare_resync(now).as_ref() == Some(message) => {
                self.sequence
                    .observe(message)
                    .map_err(|_| SyncError::InvalidSequence)?;
                self.outstanding_resync = Some(seq);
                self.last_resync_at = Some(now);
            }
            _ => return Err(SyncError::InvalidSequence),
        }
        self.outstanding.push_back(seq);
        Ok(())
    }

    pub(super) fn frame(&self, now: Duration) -> GameFrame {
        let region = self.view.region();
        let local_key = region.map(|begin| (begin.self_entity_id, begin.self_entity_generation));
        let sample_time = if matches!(self.status, ClientStatus::ResyncPending) {
            self.not_ready_since.unwrap_or(now)
        } else {
            now
        };
        let target_ms = self.anchor.map_or(0, |anchor| {
            anchor
                .at(sample_time)
                .saturating_sub(INTERPOLATION_DELAY.as_millis())
        });
        let entities = self
            .tracks
            .iter()
            .filter_map(|(&key, track)| {
                if Some(key) == local_key {
                    let motion = self.motion.as_ref()?;
                    let (pose, (draw_x_cm, draw_z_cm)) =
                        if matches!(self.status, ClientStatus::Active) {
                            (motion.predicted, motion.shown(now))
                        } else {
                            let position = motion.baseline.position;
                            (
                                motion.baseline,
                                (position.x_cm as f32, position.z_cm as f32),
                            )
                        };
                    let row = track.samples.back()?.row;
                    return Some(RenderEntity {
                        id: key.0,
                        generation: key.1,
                        content_ref: row.content_ref,
                        x_cm: pose.position.x_cm as f32,
                        z_cm: pose.position.z_cm as f32,
                        draw_x_cm,
                        draw_z_cm,
                        facing_radians: pose.facing as u8 as f32 * FRAC_PI_4,
                        local: true,
                        hp: row.hp,
                        max_hp: row.max_hp,
                        life: row.life,
                        action: row.action,
                        weapon_id: row.weapon_id,
                        action_seq: row.action_seq,
                    });
                }
                track.render_at(target_ms)
            })
            .collect();
        GameFrame {
            region_id: region.and_then(|begin| RegionId::new(begin.region_id)),
            epoch: region.map_or(0, |begin| begin.region_epoch),
            entities,
            status: self.status,
            server_tick: self.server_tick,
            passage: self.passage,
            target: self.target,
            attack_result: self.attack_result,
            attack_ready_tick: self.attack_ready_tick,
            wallet_balance: self.wallet.map(|wallet| wallet.0),
            reward: self.reward,
            experience: self.experience,
        }
    }

    fn begin(
        &mut self,
        catalog: &Catalog,
        begin: RegionBegin,
        now: Duration,
    ) -> Result<(), SyncError> {
        if matches!(self.status, ClientStatus::Connecting) {
            return Err(SyncError::UnexpectedControl);
        }
        let Some(region) = RegionId::new(begin.region_id).and_then(preview_region_key) else {
            return Err(SyncError::UnsupportedRegion);
        };
        if catalog.region(region).is_none() {
            return Err(SyncError::UnsupportedRegion);
        }
        match self.view.begin(begin) {
            Ok(()) => {}
            Err(WireError::StaleView) => return Ok(()),
            Err(_) => return Err(SyncError::UnexpectedControl),
        }
        // C009-I06: changing the epoch resets view history, not the session sequence.
        self.pending_moves.clear();
        self.last_sample_step = None;
        self.motion = None;
        self.tracks.clear();
        self.anchor = None;
        self.server_tick = None;
        self.last_snapshot_at = None;
        self.outstanding_resync = None;
        self.passage = None;
        self.target = None;
        self.last_attack = None;
        self.attack_result = None;
        self.attack_ready_tick = 0;
        self.not_ready_since.get_or_insert(now);
        self.status = ClientStatus::AwaitingBaseline;
        Ok(())
    }

    fn passage_notice(
        &mut self,
        catalog: &Catalog,
        notice: TransferNotice,
    ) -> Result<(), SyncError> {
        if self.view.region().map(|region| region.region_epoch) != Some(notice.source_epoch) {
            return Ok(());
        }
        if RegionId::new(notice.destination_region_id)
            .and_then(preview_region_key)
            .and_then(|key| catalog.region(key))
            .is_none()
        {
            return Err(SyncError::UnsupportedRegion);
        }
        self.passage = Some(notice);
        if notice.phase == TransferPhase::Pending {
            self.pending_moves.clear();
            if let Some(motion) = &mut self.motion {
                motion.predicted = motion.baseline;
            }
        }
        Ok(())
    }

    fn reward_notice(&mut self, notice: RewardNotice) -> Result<(), SyncError> {
        let Some((balance, revision)) = self.wallet else {
            return Err(SyncError::UnexpectedControl);
        };
        if let RewardPhase::Committed(receipt) = notice.phase {
            if receipt.revision_after == revision && receipt.balance_after != balance {
                return Err(SyncError::UnexpectedControl);
            }
            if receipt.revision_after > revision {
                self.wallet = Some((receipt.balance_after, receipt.revision_after));
            }
        }
        self.reward = Some(notice);
        Ok(())
    }

    fn snapshot(&mut self, catalog: &Catalog, snapshot: Snapshot, now: Duration) {
        if !matches!(
            self.status,
            ClientStatus::AwaitingBaseline | ClientStatus::Active
        ) {
            return;
        }
        let mut progress = self.view.clone();
        match progress.accept(&snapshot, catalog.public_definition_count()) {
            Ok(()) => {}
            Err(WireError::UnestablishedEpoch | WireError::StaleView) => return,
            Err(_) => {
                self.request_recovery(now);
                return;
            }
        }
        if snapshot.last_resolved_client_seq >= self.sequence.next_expected() {
            self.request_recovery(now);
            return;
        }
        let Some(mut motion) = self.next_local_motion(catalog, &snapshot) else {
            self.request_recovery(now);
            return;
        };
        if let Some(previous) = &self.motion {
            motion.shown_from = previous.shown(now);
            motion.stepped_at = previous.stepped_at;
        }
        self.resolved_by_view = snapshot.last_resolved_client_seq;
        self.outstanding.retain(|seq| *seq > self.resolved_by_view);
        let covered = snapshot.last_applied_move_seq.max(self.resolved_by_view);
        self.pending_moves.retain(|movement| movement.seq > covered);
        if let Some((geometry, profile)) = self.movement_context(catalog) {
            motion.replay(&self.pending_moves, geometry, profile);
        }
        self.view = progress;
        self.motion = Some(motion);
        self.attack_ready_tick = snapshot.self_attack_ready_tick;
        self.experience = snapshot.self_experience;
        self.replace_tracks(snapshot, now);
        if self.target.is_some_and(|target| {
            self.combat_row(target)
                .is_none_or(|row| row.life != EntityLife::Live)
        }) {
            self.target = None;
        }
        self.status = ClientStatus::Active;
        self.not_ready_since = None;
        self.last_snapshot_at = Some(now);
    }

    fn next_local_motion(&self, catalog: &Catalog, snapshot: &Snapshot) -> Option<LocalMotion> {
        let begin = self.view.region()?;
        let local = snapshot
            .rows
            .iter()
            .find(|row| row.entity_id == begin.self_entity_id)?;
        // The local character rides a mount or walks as the rider (ADR-0027).
        let kind = catalog.definition_id(local.content_ref)?.kind;
        if kind != DefinitionKind::Mount && kind != DefinitionKind::Rider {
            return None;
        }
        let (geometry, profile) = self.context_for(catalog, Some(*local))?;
        let baseline = MovePose {
            position: Position::new(local.x_cm, local.z_cm),
            facing: decode_facing(local.facing)?,
        };
        geometry
            .is_walkable(baseline.position, profile.half_extent_cm())
            .then_some(LocalMotion {
                baseline,
                predicted: baseline,
                shown_from: (baseline.position.x_cm as f32, baseline.position.z_cm as f32),
                stepped_at: Duration::ZERO,
            })
    }

    fn receipt(&mut self, catalog: &Catalog, result: IntentResult) -> Result<(), SyncError> {
        if result.client_seq <= self.last_receipt {
            return Ok(());
        }
        let covered = self.last_receipt.max(self.resolved_by_view);
        if result.client_seq >= self.sequence.next_expected()
            || result.client_seq > covered.saturating_add(1)
        {
            return Err(SyncError::InvalidSequence);
        }
        self.last_receipt = result.client_seq;
        if self.last_attack == Some(result.client_seq) {
            self.attack_result = Some(result.result_code);
        }
        self.outstanding.retain(|seq| *seq != result.client_seq);
        if result.result_code != ResultCode::Accepted {
            if self.outstanding_resync == Some(result.client_seq) {
                self.outstanding_resync = None;
            }
            self.pending_moves
                .retain(|movement| movement.seq != result.client_seq);
            if let (Some((geometry, profile)), Some(motion)) =
                (self.movement_context(catalog), self.motion.as_mut())
            {
                motion.replay(&self.pending_moves, geometry, profile);
            }
        }
        Ok(())
    }

    fn replace_tracks(&mut self, snapshot: Snapshot, now: Duration) {
        let server_ms = u128::from(snapshot.server_tick) * u128::from(TICK_DURATION_MS);
        let estimated = self.anchor.map_or(server_ms, |anchor| {
            let current = anchor.at(now) as i128;
            let error = server_ms as i128 - current;
            if error.abs() > CLOCK_SNAP_MS {
                server_ms
            } else {
                (current + error / CLOCK_GAIN_DIVISOR).max(0) as u128
            }
        });
        self.anchor = Some(ClockAnchor {
            server_ms: estimated,
            local_at: now,
        });
        self.server_tick = Some(snapshot.server_tick);
        let mut old = std::mem::take(&mut self.tracks);
        self.tracks = snapshot
            .rows
            .into_iter()
            .map(|row| {
                let key = (row.entity_id, row.entity_generation);
                let mut track = old.remove(&key).unwrap_or_default();
                track.observe(RemoteSample { server_ms, row });
                (key, track)
            })
            .collect();
    }

    fn view_stalled(&self, now: Duration) -> bool {
        matches!(self.status, ClientStatus::Active)
            && self
                .last_snapshot_at
                .is_some_and(|since| now.saturating_sub(since) >= VIEW_STALE)
    }

    fn request_recovery(&mut self, now: Duration) {
        self.not_ready_since.get_or_insert(now);
        self.status = ClientStatus::ResyncPending;
    }

    fn combat_row(&self, key: EntityKey) -> Option<EntityRow> {
        self.tracks
            .get(&key)?
            .samples
            .back()
            .map(|sample| sample.row)
    }

    fn can_act(&self, now: Duration) -> bool {
        matches!(self.status, ClientStatus::Active)
            && self
                .passage
                .is_none_or(|notice| notice.phase != TransferPhase::Pending)
            && !self.view_stalled(now)
            && self.outstanding.len() < IN_FLIGHT_LIMIT
            && self.sequence.next_expected() < u64::MAX
            && self.view.region().is_some_and(|region| {
                self.combat_row((region.self_entity_id, region.self_entity_generation))
                    .is_some_and(|row| row.life == EntityLife::Live)
            })
    }

    /// Whether intents are accepted now (diagnostics).
    pub(super) fn can_act_now(&self, now: Duration) -> bool {
        self.can_act(now)
    }

    /// A movement step would be accepted now (one per 50 ms tick).
    pub(super) fn movement_due(&self, now: Duration) -> bool {
        self.can_move(now)
    }

    fn can_move(&self, now: Duration) -> bool {
        self.can_act(now)
            && self.pending_moves.len() < MOVEMENT_HISTORY_LIMIT
            && self
                .last_sample_step
                .is_none_or(|step| prediction_step(now) > step)
    }

    fn can_resync(&self, now: Duration) -> bool {
        matches!(self.status, ClientStatus::ResyncPending)
            && self.outstanding_resync.is_none()
            && self.outstanding.len() < IN_FLIGHT_LIMIT
            && self
                .last_resync_at
                .is_none_or(|at| now.saturating_sub(at) >= RESYNC_INTERVAL)
            && self
                .not_ready_since
                .is_some_and(|since| now.saturating_sub(since) < VIEW_DEADLINE)
            && self.sequence.next_expected() < u64::MAX
    }

    /// The region and the local character's current Evolution form, or the
    /// rider's own movement on foot (ADR-0027).
    pub(super) fn movement_context<'a>(
        &self,
        catalog: &'a Catalog,
    ) -> Option<(&'a RegionDefinition, MoveProfile)> {
        self.context_for(catalog, self.local_row())
    }

    /// The movement context for a given local row (the next snapshot's,
    /// when a dismount or mount changes the profile).
    fn context_for<'a>(
        &self,
        catalog: &'a Catalog,
        row: Option<EntityRow>,
    ) -> Option<(&'a RegionDefinition, MoveProfile)> {
        let region = RegionId::new(self.view.region()?.region_id)?;
        let geometry = catalog.region(preview_region_key(region)?)?;
        let mount = catalog.mount();
        let on_foot = row.is_some_and(|row| {
            catalog
                .definition_id(row.content_ref)
                .is_some_and(|id| id.kind == DefinitionKind::Rider)
        });
        let profile = if on_foot {
            let rider = mount.rider();
            MoveProfile::new(rider.step_cm(), rider.footprint_half_extent_cm())?
        } else if let Some(stable) = row
            .and_then(|r| catalog.definition_id(r.content_ref))
            .filter(|id| id.kind == DefinitionKind::Mount)
            .and_then(|id| mount.stable_mount(id.key))
        {
            MoveProfile::new(stable.step_cm(), stable.footprint_half_extent_cm())?
        } else {
            let extent = row
                .and_then(|row| super::catalog::footprint(catalog, row.content_ref))
                .unwrap_or(mount.footprint_half_extent_cm());
            MoveProfile::new(mount.step_cm(), extent)?
        };
        Some((geometry, profile))
    }
}

struct LocalMotion {
    baseline: MovePose,
    predicted: MovePose,
    /// Where the last fixed step started on screen; drawing glides from it
    /// to `predicted` over one tick instead of jumping at 20 Hz.
    shown_from: (f32, f32),
    stepped_at: Duration,
}

impl LocalMotion {
    fn shown(&self, now: Duration) -> (f32, f32) {
        let tick = Duration::from_millis(u64::from(TICK_DURATION_MS)).as_secs_f32();
        let alpha = (now.saturating_sub(self.stepped_at).as_secs_f32() / tick).clamp(0.0, 1.0);
        let to = (
            self.predicted.position.x_cm as f32,
            self.predicted.position.z_cm as f32,
        );
        (
            self.shown_from.0 + (to.0 - self.shown_from.0) * alpha,
            self.shown_from.1 + (to.1 - self.shown_from.1) * alpha,
        )
    }

    fn replay(
        &mut self,
        moves: &VecDeque<PendingMove>,
        geometry: &RegionDefinition,
        profile: MoveProfile,
    ) {
        self.predicted = moves.iter().fold(self.baseline, |pose, movement| {
            step_movement(geometry, pose, profile, movement.direction)
        });
    }
}

fn prediction_step(now: Duration) -> u128 {
    now.as_millis() / u128::from(TICK_DURATION_MS)
}

fn decode_facing(facing: u8) -> Option<Facing> {
    Some(match facing {
        0 => Facing::North,
        1 => Facing::NorthEast,
        2 => Facing::East,
        3 => Facing::SouthEast,
        4 => Facing::South,
        5 => Facing::SouthWest,
        6 => Facing::West,
        7 => Facing::NorthWest,
        _ => return None,
    })
}

#[derive(Clone, Copy)]
struct ClockAnchor {
    server_ms: u128,
    local_at: Duration,
}

impl ClockAnchor {
    fn at(self, now: Duration) -> u128 {
        self.server_ms
            .saturating_add(now.saturating_sub(self.local_at).as_millis())
    }
}

#[derive(Clone, Copy)]
struct RemoteSample {
    server_ms: u128,
    row: EntityRow,
}

#[derive(Default)]
struct RemoteTrack {
    samples: VecDeque<RemoteSample>,
}

impl RemoteTrack {
    fn observe(&mut self, sample: RemoteSample) {
        if self
            .samples
            .back()
            .is_some_and(|old| old.server_ms == sample.server_ms)
        {
            self.samples.pop_back();
        }
        if self.samples.len() == REMOTE_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    fn render_at(&self, target_ms: u128) -> Option<RenderEntity> {
        let latest = self.samples.back()?.row;
        let mut before = *self.samples.front()?;
        for &after in self.samples.iter().skip(1) {
            if target_ms <= after.server_ms {
                let progress = target_ms.saturating_sub(before.server_ms) as f32
                    / (after.server_ms - before.server_ms) as f32;
                return Some(interpolate(before.row, after.row, latest, progress));
            }
            before = after;
        }
        Some(interpolate(before.row, before.row, latest, 0.0))
    }
}

fn interpolate(
    before: EntityRow,
    after: EntityRow,
    latest: EntityRow,
    progress: f32,
) -> RenderEntity {
    let from_facing = f32::from(before.facing);
    let facing_delta = (f32::from(after.facing) - from_facing + 4.0).rem_euclid(8.0) - 4.0;
    let x_cm = before.x_cm as f32 + (after.x_cm as f32 - before.x_cm as f32) * progress;
    let z_cm = before.z_cm as f32 + (after.z_cm as f32 - before.z_cm as f32) * progress;
    RenderEntity {
        id: before.entity_id,
        generation: before.entity_generation,
        content_ref: after.content_ref,
        x_cm,
        z_cm,
        draw_x_cm: x_cm,
        draw_z_cm: z_cm,
        facing_radians: (from_facing + facing_delta * progress).rem_euclid(8.0) * FRAC_PI_4,
        local: false,
        hp: latest.hp,
        max_hp: latest.max_hp,
        life: latest.life,
        action: latest.action,
        weapon_id: latest.weapon_id,
        action_seq: latest.action_seq,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{fs, path::Path};
    use tbg_world_core::content::ContentFile;
    use tbg_world_protocol::Welcome;

    pub(in crate::game) fn fixture_catalog() -> Catalog {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let manifest = fs::read(root.join("catalog.json")).unwrap();
        let paths = Catalog::definition_paths(&manifest).unwrap();
        let bytes = paths
            .each_ref()
            .map(|path| fs::read(root.join(path)).unwrap());
        let files = paths
            .iter()
            .zip(&bytes)
            .map(|(path, bytes)| ContentFile { path, bytes })
            .collect::<Vec<_>>();
        Catalog::load(&manifest, &files).unwrap()
    }

    pub(in crate::game) fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn begin(epoch: u64) -> ServerMsg {
        ServerMsg::RegionBegin(RegionBegin {
            region_epoch: epoch,
            region_id: 1,
            self_entity_id: 1,
            self_entity_generation: 1,
            begin_tick: 0,
        })
    }

    pub(in crate::game) fn row(id: u64, generation: u64, x_cm: i32) -> EntityRow {
        EntityRow {
            entity_id: id,
            entity_generation: generation,
            content_ref: 2,
            x_cm,
            z_cm: 0,
            facing: 0,
            hp: 100,
            max_hp: 100,
            life: EntityLife::Live,
            action: 0,
            weapon_id: 0,
            action_seq: 0,
        }
    }

    pub(in crate::game) fn snapshot(
        epoch: u64,
        view_seq: u64,
        tick: u64,
        rows: &[EntityRow],
    ) -> Snapshot {
        Snapshot {
            region_epoch: epoch,
            view_seq,
            server_tick: tick,
            last_applied_move_seq: 0,
            last_resolved_client_seq: 0,
            self_attack_ready_tick: 0,
            self_experience: 0,
            rows: rows.to_vec(),
        }
    }

    fn awaiting_baseline(catalog: &Catalog) -> ClientSync {
        let mut sync = ClientSync::new();
        sync.receive(
            catalog,
            ServerMsg::Welcome(Welcome {
                session_generation: 1,
                world_id: 1,
                character_id: 1,
                wallet_balance: 0,
                wallet_revision: 1,
            }),
            Duration::ZERO,
        )
        .unwrap();
        sync.receive(catalog, begin(1), Duration::ZERO).unwrap();
        sync
    }

    pub(in crate::game) fn start(catalog: &Catalog, rows: &[EntityRow]) -> ClientSync {
        let mut sync = awaiting_baseline(catalog);
        sync.receive(
            catalog,
            ServerMsg::Snapshot(snapshot(1, 1, 0, rows)),
            Duration::ZERO,
        )
        .unwrap();
        sync
    }

    fn send_movement(sync: &mut ClientSync, catalog: &Catalog, now: Duration) -> ClientMsg {
        let message = sync.prepare_movement(1, 0, now).unwrap();
        sync.record_sent(catalog, &message, now).unwrap();
        message
    }

    fn x(sync: &ClientSync, id: u64, time: Duration) -> f32 {
        sync.frame(time)
            .entities
            .iter()
            .find(|entity| entity.id == id)
            .unwrap()
            .x_cm
    }

    #[test]
    fn adr0027_on_foot_predicts_with_the_rider_and_rides_in_sequence() {
        let catalog = fixture_catalog();
        let rider = catalog.mount().rider();
        let mut local = row(1, 1, 0);
        // Public definition 9 is the rider on foot (ADR-0027).
        local.content_ref = 9;
        let mut sync = start(&catalog, &[local]);
        let (_, profile) = sync.movement_context(&catalog).unwrap();
        assert_eq!(profile.step_cm(), rider.step_cm());
        assert_eq!(profile.half_extent_cm(), rider.footprint_half_extent_cm());
        let mount = sync.prepare_ride(true, ms(10)).unwrap();
        assert!(matches!(
            mount,
            ClientMsg::Intent(Intent {
                client_seq: 1,
                kind: IntentKind::Mount,
                ..
            })
        ));
        sync.record_sent(&catalog, &mount, ms(10)).unwrap();
        let next = sync.prepare_ride(false, ms(20)).unwrap();
        assert!(matches!(
            next,
            ClientMsg::Intent(Intent {
                client_seq: 2,
                kind: IntentKind::Dismount,
                ..
            })
        ));
    }

    #[test]
    fn c012_i01_attack_has_no_predicted_damage_and_departed_target_is_removed() {
        let catalog = fixture_catalog();
        let local = row(1, 1, 0);
        let creature = EntityRow {
            content_ref: 1,
            hp: 30,
            max_hp: 30,
            ..row(2, 1, 50)
        };
        let mut sync = start(&catalog, &[local, creature]);
        sync.select_target(&catalog, ms(50));
        let attack = sync.prepare_attack(ms(50)).unwrap();
        assert!(matches!(
            attack,
            ClientMsg::Intent(Intent {
                kind: IntentKind::AttackTarget {
                    entity_id: 2,
                    entity_generation: 1
                },
                ..
            })
        ));
        sync.record_sent(&catalog, &attack, ms(50)).unwrap();
        assert_eq!(sync.frame(ms(50)).entities[1].hp, 30);
        let mut hit = snapshot(1, 2, 2, &[local, EntityRow { hp: 20, ..creature }]);
        hit.last_resolved_client_seq = 1;
        hit.self_attack_ready_tick = 22;
        sync.receive(&catalog, ServerMsg::Snapshot(hit), ms(100))
            .unwrap();
        let confirmed = sync.frame(ms(100));
        assert_eq!(confirmed.entities[1].hp, 20);
        assert_eq!(confirmed.attack_ready_tick, 22);
        let mut next = snapshot(1, 3, 4, &[local]);
        next.last_resolved_client_seq = 1;
        sync.receive(&catalog, ServerMsg::Snapshot(next), ms(200))
            .unwrap();
        assert!(sync.frame(ms(200)).target.is_none());
        assert!(sync.prepare_attack(ms(200)).is_none());
    }

    #[test]
    fn c016_i02_pending_notice_keeps_wallet_until_durable_confirmation() {
        use tbg_world_protocol::RewardCommit;

        let catalog = fixture_catalog();
        let mut sync = start(&catalog, &[row(1, 1, 0)]);
        let notice = RewardNotice {
            region_run: [1; 16],
            spawn_ordinal: 1,
            phase: RewardPhase::Pending,
        };
        sync.receive(&catalog, ServerMsg::RewardNotice(notice), ms(20))
            .unwrap();
        assert_eq!(sync.frame(ms(20)).wallet_balance, Some(0));
        sync.receive(
            &catalog,
            ServerMsg::RewardNotice(RewardNotice {
                phase: RewardPhase::Unavailable,
                ..notice
            }),
            ms(30),
        )
        .unwrap();
        assert_eq!(sync.frame(ms(30)).wallet_balance, Some(0));
        let committed = RewardNotice {
            phase: RewardPhase::Committed(RewardCommit {
                delta: 1,
                balance_before: 0,
                balance_after: 1,
                revision_before: 1,
                revision_after: 2,
            }),
            ..notice
        };
        for now in [40, 50] {
            sync.receive(&catalog, ServerMsg::RewardNotice(committed), ms(now))
                .unwrap();
            assert_eq!(sync.frame(ms(now)).wallet_balance, Some(1));
        }
    }

    #[test]
    fn c017_i07_transfer_notice_keeps_authoritative_source_and_fences_local_prediction() {
        let catalog = fixture_catalog();
        let mut sync = start(&catalog, &[row(1, 1, 0), row(2, 1, 50)]);
        let _ = send_movement(&mut sync, &catalog, ms(50));
        assert!(x(&sync, 1, ms(50)) > 0.0);
        let pending = TransferNotice {
            source_epoch: 1,
            destination_region_id: 2,
            phase: TransferPhase::Pending,
        };
        sync.receive(&catalog, ServerMsg::TransferNotice(pending), ms(60))
            .unwrap();
        assert_eq!(sync.frame(ms(60)).entities.len(), 2);
        assert_eq!(x(&sync, 1, ms(60)), 0.0);
        assert!(sync.prepare_movement(1, 0, ms(100)).is_none());
        let aborted = TransferNotice {
            phase: TransferPhase::Aborted,
            ..pending
        };
        sync.receive(&catalog, ServerMsg::TransferNotice(aborted), ms(110))
            .unwrap();
        assert!(sync.prepare_movement(1, 0, ms(120)).is_some());
        sync.receive(&catalog, begin(2), ms(130)).unwrap();
        sync.receive(&catalog, ServerMsg::TransferNotice(pending), ms(140))
            .unwrap();
        assert!(sync.frame(ms(140)).passage.is_none());
        assert!(sync.frame(ms(140)).entities.is_empty());
    }

    #[test]
    fn c009_i01_i02_new_complete_views_remove_departed_generations() {
        let catalog = fixture_catalog();
        let local = row(1, 1, 0);
        let remote = row(2, 1, 50);
        let mut sync = start(&catalog, &[local, remote]);
        let wrongly_established = ServerMsg::Snapshot(snapshot(2, 2, 1, &[local]));
        sync.receive(&catalog, wrongly_established, ms(25)).unwrap();
        assert_eq!(sync.frame(ms(25)).entities.len(), 2);

        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, 4, 2, &[local])),
            ms(100),
        )
        .unwrap();
        assert_eq!(sync.frame(ms(100)).entities.len(), 1);
        let stale = ServerMsg::Snapshot(snapshot(1, 3, 2, &[local, remote]));
        sync.receive(&catalog, stale, ms(110)).unwrap();
        assert_eq!(sync.frame(ms(110)).entities.len(), 1);

        let new_lifetime = row(2, 2, 100);
        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, 5, 4, &[local, new_lifetime])),
            ms(200),
        )
        .unwrap();
        let visible = &sync.frame(ms(200)).entities[1];
        assert_eq!(visible.generation, 2);
        assert_eq!(visible.x_cm, 100.0);

        let incomplete = ServerMsg::Snapshot(snapshot(1, 6, 5, &[new_lifetime]));
        sync.receive(&catalog, incomplete, ms(250)).unwrap();
        assert!(matches!(sync.status(), ClientStatus::ResyncPending));
        assert_eq!(sync.frame(ms(250)).entities.len(), 2);
    }

    #[test]
    fn c009_i04_i05_receipts_and_snapshot_watermarks_cover_different_work() {
        let catalog = fixture_catalog();
        let stride = catalog.mount().step_cm() as f32;
        let mut sync = start(&catalog, &[row(1, 1, 0)]);
        send_movement(&mut sync, &catalog, ms(50));
        assert!(sync.prepare_movement(0, 1, ms(59)).is_none());
        let accepted = ServerMsg::IntentResult(IntentResult {
            client_seq: 1,
            result_code: ResultCode::Accepted,
        });
        sync.receive(&catalog, accepted, ms(70)).unwrap();
        assert_eq!(x(&sync, 1, ms(70)), stride);
        assert_eq!(sync.pending_moves.len(), 1);

        send_movement(&mut sync, &catalog, ms(100));
        let rejected = ServerMsg::IntentResult(IntentResult {
            client_seq: 2,
            result_code: ResultCode::Busy,
        });
        sync.receive(&catalog, rejected, ms(125)).unwrap();
        assert_eq!(x(&sync, 1, ms(125)), stride);
        send_movement(&mut sync, &catalog, ms(150));

        let mut new = snapshot(1, 2, 3, &[row(1, 1, 120)]);
        new.last_applied_move_seq = 1;
        new.last_resolved_client_seq = 2;
        sync.receive(&catalog, ServerMsg::Snapshot(new), ms(175))
            .unwrap();
        assert_eq!(x(&sync, 1, ms(175)), 120.0 + stride);
        assert_eq!(sync.pending_moves.len(), 1);

        sync.receive(&catalog, begin(2), ms(210)).unwrap();
        assert!(sync.frame(ms(210)).entities.is_empty());
        let mut new = snapshot(2, 1, 4, &[row(1, 1, 300)]);
        new.last_resolved_client_seq = 3;
        sync.receive(&catalog, ServerMsg::Snapshot(new), ms(230))
            .unwrap();
        assert_eq!(x(&sync, 1, ms(230)), 300.0);
        let Some(ClientMsg::Intent(continued)) = sync.prepare_movement(1, 0, ms(235)) else {
            panic!("newly established view should admit input");
        };
        assert_eq!(continued.client_seq, 4);
        assert_eq!(continued.region_epoch, 2);
    }

    #[test]
    fn c009_i03_i07_delayed_remote_view_holds_and_heartbeat_cannot_extend_recovery() {
        let catalog = fixture_catalog();
        let local = row(1, 1, 0);
        let mut sync = start(&catalog, &[local, row(2, 1, 0)]);
        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, 2, 2, &[local, row(2, 1, 100)])),
            ms(100),
        )
        .unwrap();
        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, 3, 4, &[local, row(2, 1, 200)])),
            ms(200),
        )
        .unwrap();
        assert_eq!(x(&sync, 2, ms(225)), 25.0);
        assert_eq!(x(&sync, 2, ms(250)), 50.0);
        assert_eq!(x(&sync, 2, ms(499)), 200.0);

        sync.advance(ms(700));
        assert!(sync.prepare_movement(1, 0, ms(700)).is_none());
        let resync = sync.prepare_resync(ms(700)).unwrap();
        sync.record_sent(&catalog, &resync, ms(700)).unwrap();
        assert!(sync.prepare_resync(ms(2_000)).is_none());
        sync.receive(&catalog, begin(2), ms(2_100)).unwrap();
        sync.receive(&catalog, ServerMsg::Ping { nonce: 99 }, ms(2_600))
            .unwrap();
        assert!(matches!(sync.status(), ClientStatus::AwaitingBaseline));
        sync.advance(ms(2_700));
        assert!(matches!(sync.status(), ClientStatus::Closed(_)));
    }

    #[test]
    fn c009_i07_queued_fresh_view_is_applied_after_a_delayed_render_pump() {
        let catalog = fixture_catalog();
        let local = row(1, 1, 0);
        let mut sync = start(&catalog, &[local]);

        // The renderer stalled, but the transport kept receiving complete
        // snapshots and presents the newest one to the next frame.
        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, 5, 14, &[local])),
            ms(750),
        )
        .unwrap();
        sync.advance(ms(750));
        assert!(matches!(sync.status(), ClientStatus::Active));
        assert_eq!(sync.frame(ms(750)).server_tick, Some(14));
        assert!(sync.prepare_resync(ms(750)).is_none());

        sync.advance(ms(1_250));
        assert!(matches!(sync.status(), ClientStatus::ResyncPending));
    }

    #[test]
    fn c009_i07_initial_and_resync_baselines_obey_the_same_readiness_deadline() {
        let catalog = fixture_catalog();
        let local = row(1, 1, 0);
        let mut sync = awaiting_baseline(&catalog);
        sync.advance(ms(750));
        assert!(matches!(sync.status(), ClientStatus::AwaitingBaseline));
        sync.receive(
            &catalog,
            ServerMsg::Snapshot(snapshot(1, 1, 10, &[local])),
            ms(750),
        )
        .unwrap();
        assert!(matches!(sync.status(), ClientStatus::Active));

        sync.advance(ms(1_250));
        let resync = sync.prepare_resync(ms(1_250)).unwrap();
        sync.record_sent(&catalog, &resync, ms(1_250)).unwrap();
        sync.receive(&catalog, begin(2), ms(2_000)).unwrap();
        let mut baseline = snapshot(2, 1, 40, &[local]);
        baseline.last_resolved_client_seq = 1;
        sync.receive(&catalog, ServerMsg::Snapshot(baseline), ms(2_000))
            .unwrap();
        sync.advance(ms(2_000));
        assert!(matches!(sync.status(), ClientStatus::Active));
        assert_eq!(sync.frame(ms(2_000)).epoch, 2);
    }

    #[test]
    fn c008_i05_client_does_not_send_a_ninth_unresolved_message() {
        let catalog = fixture_catalog();
        let mut sync = start(&catalog, &[row(1, 1, 0)]);
        for step in 1..=8 {
            send_movement(&mut sync, &catalog, ms(step * 50));
        }
        assert_eq!(sync.outstanding.len(), 8);
        assert!(sync.prepare_movement(1, 0, ms(450)).is_none());
    }
}
