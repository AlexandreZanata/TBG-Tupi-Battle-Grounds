//! Ordered view application, local prediction, and delayed remote projection.

mod appearance_book;
mod attire_book;
mod budget;
mod climate;
mod climate_clock;
mod contact;
mod huntable;
mod inbound;
mod intents;
mod lead;
mod life;
mod playback;
mod prediction;
mod remote;
mod stats;
mod types;

#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod climate_tests;
#[cfg(test)]
mod crowd_bench;
#[cfg(test)]
mod life_tests;
#[cfg(test)]
pub(super) mod tests;

pub(crate) use appearance_book::AppearanceBook;
pub(crate) use attire_book::AttireBook;
pub(super) use climate::ClimateFrame;
pub(super) use huntable::huntable_life;
pub(in crate::game) use stats::SyncStats;
pub(super) use types::{
    ACTION_DISMOUNTING, ACTION_DUAL_ATTACK, ACTION_MOUNTING, ACTION_RELOAD, ACTION_SHOOT,
    decode_facing,
};

use std::{
    collections::{BTreeMap, VecDeque},
    f32::consts::FRAC_PI_4,
    time::Duration,
};

use tbg_world_core::{
    MoveProfile, Position, RegionId,
    content::{Catalog, DefinitionKind, RegionDefinition},
};
use tbg_world_protocol::{
    ClientSequence, ClientView, EntityLife, EntityRow, ResultCode, RewardNotice, ServerMsg,
    TransferNotice,
};

use super::{ClientStatus, GameFrame, RenderEntity};
use budget::SendBudget;
use climate::ClientClimate;
use playback::PlaybackClock;
use prediction::LocalMotion;
use remote::RemoteTrack;
use types::{EntityKey, PendingMove, SyncError, VIEW_DEADLINE};

/// Chronicles views held between two journal drains (ADR-0067).
const CHRONICLE_INBOX: usize = 32;

pub(super) struct ClientSync {
    status: ClientStatus,
    view: ClientView,
    player_identities: Option<std::sync::Arc<tbg_world_protocol::PlayerIdentities>>,
    sequence: ClientSequence,
    last_receipt: u64,
    resolved_by_view: u64,
    outstanding: VecDeque<u64>,
    pending_moves: VecDeque<PendingMove>,
    /// Local fixed prediction steps begun, and the one that last sampled movement.
    step: u64,
    last_sample_step: Option<u64>,
    /// The direction and pace the authority held at the baseline: the newest retired sample.
    held: (tbg_world_core::Direction, tbg_world_core::Pace),
    /// ADR-0062: the carrying body's stamina as the newest view reported it (the wire's
    /// reading), and as the replay leaves it at the newest local step with its pool size.
    baseline_stamina: u16,
    stamina: Option<(tbg_world_core::Stamina, u16)>,
    /// The baseline's server tick, and whether the authority keeps the character in place.
    baseline_tick: u64,
    still: bool,
    lead: lead::TickLead,
    motion: Option<LocalMotion>,
    /// Snapshot bodies the local prediction resolves contacts against (ADR-0044).
    contacts: contact::ContactField,
    tracks: BTreeMap<EntityKey, RemoteTrack>,
    anchor: Option<PlaybackClock>,
    climate: ClientClimate,
    server_tick: Option<u64>,
    not_ready_since: Option<Duration>,
    last_snapshot_at: Option<Duration>,
    last_resync_at: Option<Duration>,
    outstanding_resync: Option<u64>,
    passage: Option<TransferNotice>,
    passage_notice_seq: u64,
    arrival: Option<super::Arrival>,
    target: Option<EntityKey>,
    sent_aim: Option<EntityKey>,
    last_attack: Option<u64>,
    /// ECO02: the latest merchant request and its terminal result code.
    last_market: Option<u64>,
    market_result: Option<tbg_world_protocol::ResultCode>,
    market: Option<std::sync::Arc<tbg_world_protocol::MarketView>>,
    /// ECO03: the latest crafting request, its result code and the workshop view.
    last_craft: Option<u64>,
    craft_result: Option<tbg_world_protocol::ResultCode>,
    workshop: Option<std::sync::Arc<tbg_world_protocol::CraftView>>,
    /// ECO05: the latest stable gear request, its result code and the gear view.
    last_gear: Option<u64>,
    gear_result: Option<tbg_world_protocol::ResultCode>,
    gear: Option<std::sync::Arc<tbg_world_protocol::GearView>>,
    /// ADR-0055: cosmetic mount customization view, result code, and public AOI styles.
    last_customization: Option<u64>,
    customization_result: Option<tbg_world_protocol::ResultCode>,
    mount_customization: Option<std::sync::Arc<tbg_world_protocol::MountCustomizationView>>,
    mount_styles: BTreeMap<EntityKey, (u16, u16)>,
    /// ADR-0052: the latest ranch request, its result code, the buyer's private view and the
    /// public stock board the authority pushes inside the ranch's region.
    last_ranch: Option<u64>,
    ranch_result: Option<tbg_world_protocol::ResultCode>,
    ranch: Option<std::sync::Arc<tbg_world_protocol::RanchView>>,
    ranch_board: Option<std::sync::Arc<tbg_world_protocol::RanchBoard>>,
    /// ECO04: the carried weapon instances with live durability, pushed by the authority.
    arsenal: Option<std::sync::Arc<tbg_world_protocol::ArsenalView>>,
    /// ECO06: the latest life request, its result code, the owner's life view (pushed by the
    /// authority whenever it changes) and the last page of the wanted board.
    last_life: Option<u64>,
    life_result: Option<tbg_world_protocol::ResultCode>,
    life: Option<std::sync::Arc<tbg_world_protocol::LifeView>>,
    wanted: Option<std::sync::Arc<tbg_world_protocol::WantedView>>,
    attack_result: Option<ResultCode>,
    attack_ready_tick: u64,
    /// Server tick before which a refused strike is not retried.
    attack_retry_tick: u64,
    /// Outbound share of the server's C008 message rate.
    budget: SendBudget,
    pub(super) farm: Option<tbg_world_protocol::FarmNotice>,
    vault: Option<std::sync::Arc<tbg_world_protocol::VaultView>>,
    forage: Option<tbg_world_protocol::ForageView>,
    wallet: Option<(u64, u64)>,
    /// ADR-0063: server-defined sRGB nameplate colors per standing delivered in `Welcome`.
    nameplate_colors: Option<tbg_world_protocol::NameplatePalette>,
    reward: Option<RewardNotice>,
    experience: u32,
    stable: Vec<tbg_world_protocol::MountExperience>,
    individuals: Vec<tbg_world_protocol::MountInstanceRow>,
    /// ADR-0047: custom looks for this region epoch; a new connection starts empty.
    appearances: AppearanceBook,
    /// ADR-0056: worn pieces of the explorers in view, for the same epoch.
    attires: AttireBook,
    /// ADR-0056: the latest outfit request, its result code and the owner's outfit view (also
    /// pushed after the outfitter changes a piece and when the session attaches).
    last_outfit: Option<u64>,
    outfit_result: Option<tbg_world_protocol::ResultCode>,
    outfit: Option<std::sync::Arc<tbg_world_protocol::OutfitView>>,
    stats: SyncStats,
    /// ADR-0057: Lawless Frontier world events, caravans, clans, parties, loot bags, and chat.
    world_events: Option<std::sync::Arc<tbg_world_protocol::WorldEventsView>>,
    caravan: Option<std::sync::Arc<tbg_world_protocol::CaravanView>>,
    clan: Option<std::sync::Arc<tbg_world_protocol::ClanView>>,
    party: Option<std::sync::Arc<tbg_world_protocol::PartyView>>,
    loot_bags: Option<std::sync::Arc<tbg_world_protocol::LootBagsView>>,
    loot_bag_detail: Option<std::sync::Arc<tbg_world_protocol::LootBagDetail>>,
    chat_log: VecDeque<tbg_world_protocol::ChatNotice>,
    chat_seq: u64,
    /// ADR-0064: authoritative map discovery state and regional chart offers.
    discovery: Option<std::sync::Arc<tbg_world_protocol::DiscoveryView>>,
    /// ADR-0070: the latest arena view.
    arena: Option<std::sync::Arc<tbg_world_protocol::ArenaView>>,
    /// ADR-0067: Chronicles views in arrival order, drained once per frame by the journal.
    chronicles: Vec<tbg_world_protocol::ChroniclesView>,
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
            player_identities: None,
            sequence: ClientSequence::new(),
            last_receipt: 0,
            resolved_by_view: 0,
            outstanding: VecDeque::new(),
            pending_moves: VecDeque::new(),
            step: 0,
            last_sample_step: None,
            held: (
                tbg_world_core::Direction::NEUTRAL,
                tbg_world_core::Pace::Walk,
            ),
            baseline_stamina: 0,
            stamina: None,
            baseline_tick: 0,
            still: false,
            lead: lead::TickLead::default(),
            motion: None,
            contacts: contact::ContactField::default(),
            tracks: BTreeMap::new(),
            anchor: None,
            climate: ClientClimate::default(),
            server_tick: None,
            not_ready_since: None,
            last_snapshot_at: None,
            last_resync_at: None,
            outstanding_resync: None,
            passage: None,
            passage_notice_seq: 0,
            arrival: None,
            target: None,
            sent_aim: None,
            last_attack: None,
            last_market: None,
            market_result: None,
            market: None,
            last_craft: None,
            craft_result: None,
            workshop: None,
            last_gear: None,
            gear_result: None,
            gear: None,
            last_customization: None,
            customization_result: None,
            mount_customization: None,
            mount_styles: BTreeMap::new(),
            last_ranch: None,
            ranch_result: None,
            ranch: None,
            ranch_board: None,
            arsenal: None,
            last_life: None,
            life_result: None,
            life: None,
            wanted: None,
            attack_result: None,
            attack_ready_tick: 0,
            attack_retry_tick: 0,
            budget: SendBudget::default(),
            farm: None,
            vault: None,
            forage: None,
            wallet: None,
            nameplate_colors: None,
            reward: None,
            experience: 0,
            stable: Vec::new(),
            individuals: Vec::new(),
            appearances: AppearanceBook::default(),
            attires: AttireBook::default(),
            last_outfit: None,
            outfit_result: None,
            outfit: None,
            stats: SyncStats::default(),
            world_events: None,
            caravan: None,
            clan: None,
            party: None,
            loot_bags: None,
            loot_bag_detail: None,
            chat_log: VecDeque::new(),
            chat_seq: 0,
            discovery: None,
            arena: None,
            chronicles: Vec::new(),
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

    /// ADR-0067: hand the Chronicles views received since the last call to the journal, in order.
    pub(in crate::game) fn drain_chronicles(
        &mut self,
    ) -> std::vec::Drain<'_, tbg_world_protocol::ChroniclesView> {
        self.chronicles.drain(..)
    }

    pub(in crate::game) fn has_chronicles(&self) -> bool {
        !self.chronicles.is_empty()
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
        self.expire_readiness(now);
        if matches!(self.status, ClientStatus::Closed(_)) {
            return Ok(());
        }
        self.stats.messages += 1;
        match message {
            ServerMsg::Welcome(welcome) if matches!(self.status, ClientStatus::Connecting) => {
                self.wallet = Some((welcome.wallet_balance, welcome.wallet_revision));
                self.nameplate_colors = Some(welcome.nameplate_colors);
                self.climate.enter_world(welcome.world_id);
                self.status = ClientStatus::AwaitingRegion;
                self.not_ready_since = Some(now);
            }
            ServerMsg::Welcome(_) => return Err(SyncError::UnexpectedControl),
            ServerMsg::RegionBegin(begin) => self.begin(catalog, begin, now)?,
            ServerMsg::Snapshot(snapshot) => self.snapshot(catalog, snapshot, now),
            ServerMsg::PlayerIdentities(identities) => {
                if self
                    .view
                    .region()
                    .is_some_and(|region| region.region_epoch == identities.epoch)
                {
                    self.player_identities = Some(std::sync::Arc::new(identities));
                }
            }
            ServerMsg::ClimateSync(sync) => self.climate.receive(self.view.region(), sync, now),
            ServerMsg::IntentResult(result) => self.receipt(catalog, result, now)?,
            ServerMsg::TransferNotice(notice) => self.passage_notice(catalog, notice, now)?,
            ServerMsg::Forage(mut view) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == view.epoch)
                {
                    if let Some(vault) = self
                        .vault
                        .as_ref()
                        .filter(|v| v.revision > view.inventory.carriage_revision)
                    {
                        super::vault::reconcile(&mut view.inventory, vault);
                    }
                    self.forage = Some(view);
                }
            }
            ServerMsg::Vault(view) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == view.epoch)
                {
                    if self
                        .wallet
                        .is_none_or(|(_, revision)| revision <= view.wallet_revision)
                    {
                        self.wallet = Some((view.wallet, view.wallet_revision));
                    }
                    if let Some(forage) = self
                        .forage
                        .as_mut()
                        .filter(|f| f.inventory.carriage_revision <= view.revision)
                    {
                        super::vault::reconcile(&mut forage.inventory, &view);
                    }
                    self.vault = Some(std::sync::Arc::new(view));
                }
            }
            ServerMsg::Market(view) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == view.epoch)
                {
                    // Only a confirmed view moves the purse; the client never adds coins.
                    if self
                        .wallet
                        .is_none_or(|(_, revision)| revision <= view.wallet_revision)
                    {
                        self.wallet = Some((view.wallet, view.wallet_revision));
                    }
                    self.market = Some(std::sync::Arc::new(view));
                }
            }
            ServerMsg::Workshop(view) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == view.epoch)
                {
                    if self
                        .wallet
                        .is_none_or(|(_, revision)| revision <= view.wallet_revision)
                    {
                        self.wallet = Some((view.wallet, view.wallet_revision));
                    }
                    self.workshop = Some(std::sync::Arc::new(view));
                }
            }
            ServerMsg::Arsenal(view) => self.arsenal = Some(std::sync::Arc::new(view)),
            // ECO06: the life view follows the character, not the region, so no epoch gate.
            ServerMsg::Life(view) => self.life = Some(std::sync::Arc::new(view)),
            ServerMsg::Wanted(view) => self.wanted = Some(std::sync::Arc::new(view)),
            ServerMsg::Gear(view) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == view.epoch)
                {
                    self.gear = Some(std::sync::Arc::new(view));
                }
            }
            ServerMsg::MountCustomization(view) => {
                self.mount_customization = Some(std::sync::Arc::new(view));
            }
            ServerMsg::MountStyles(styles) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == styles.region_epoch)
                {
                    for row in styles.rows {
                        let key = (row.entity_id, row.entity_generation);
                        if (row.skin, row.saddle_skin) == (0, 0) {
                            self.mount_styles.remove(&key);
                        } else {
                            self.mount_styles.insert(key, (row.skin, row.saddle_skin));
                        }
                    }
                }
            }
            ServerMsg::Ranch(view) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == view.epoch)
                {
                    // Only a confirmed view moves the purse; the client never adds coins.
                    if self
                        .wallet
                        .is_none_or(|(_, revision)| revision <= view.wallet_revision)
                    {
                        self.wallet = Some((view.wallet, view.wallet_revision));
                    }
                    self.ranch = Some(std::sync::Arc::new(view));
                }
            }
            // The public board is the same for every visitor; a newer revision replaces it.
            ServerMsg::RanchBoard(board) => {
                if self
                    .ranch_board
                    .as_ref()
                    .is_none_or(|known| known.revision <= board.revision)
                {
                    self.ranch_board = Some(std::sync::Arc::new(board));
                }
            }
            ServerMsg::Stable(view) => {
                self.stable = view.mounts;
                self.individuals = view.individuals;
            }
            ServerMsg::FarmNotice(notice) => self.farm = Some(notice),
            ServerMsg::RewardNotice(notice) => self.reward_notice(notice)?,
            ServerMsg::Ping { .. } => {}
            ServerMsg::Appearance(notice) => {
                let tracks = &self.tracks;
                self.appearances
                    .record(catalog, notice, |key| tracks.contains_key(key));
            }
            ServerMsg::Attire(notice) => {
                let tracks = &self.tracks;
                self.attires.record(&notice, |key| tracks.contains_key(key));
            }
            // ADR-0056: the outfit follows the character, so a pushed view is kept across
            // regions; a request's answer replaces it.
            ServerMsg::Outfit(view) => self.outfit = Some(std::sync::Arc::new(view)),
            ServerMsg::WorldEvents(view) => self.world_events = Some(std::sync::Arc::new(view)),
            ServerMsg::Caravan(view) => self.caravan = Some(std::sync::Arc::new(view)),
            ServerMsg::Clan(view) => self.clan = Some(std::sync::Arc::new(view)),
            ServerMsg::Party(view) => self.party = Some(std::sync::Arc::new(view)),
            ServerMsg::Discovery(view) => {
                if let Some(balance) = view.wallet_balance {
                    let rev = self.wallet.map_or(1, |(_, r)| r);
                    self.wallet = Some((balance, rev));
                }
                self.discovery = Some(std::sync::Arc::new(view));
            }
            // ADR-0067: patches must apply in order, so every view is kept until the journal
            // drains them; a paying claim carries the new wallet balance, as discovery does.
            ServerMsg::Chronicles(view) => {
                if let Some(balance) = view.wallet_balance {
                    let rev = self.wallet.map_or(1, |(_, r)| r);
                    self.wallet = Some((balance, rev));
                }
                // The journal drains every frame; a backlog this deep means frames stalled, and
                // the full view the journal then requests replaces whatever was dropped.
                if self.chronicles.len() == CHRONICLE_INBOX {
                    self.chronicles.clear();
                }
                self.chronicles.push(view);
            }
            ServerMsg::Arena(view) => self.arena = Some(std::sync::Arc::new(view)),
            ServerMsg::LootBags(view) => self.loot_bags = Some(std::sync::Arc::new(view)),
            ServerMsg::LootBagDetail(detail) => {
                self.loot_bag_detail = Some(std::sync::Arc::new(detail));
            }
            ServerMsg::Chat(notice) => {
                if self.chat_log.len() >= 60 {
                    self.chat_log.pop_front();
                }
                self.chat_log.push_back(notice);
                self.chat_seq = self.chat_seq.saturating_add(1);
            }
            ServerMsg::ProtocolError(_) => self.close("Server rejected the connection"),
        }
        Ok(())
    }

    /// ADR-0047: the recipes behind rows that show the custom appearance ordinal.
    pub(in crate::game) const fn appearances(&self) -> &AppearanceBook {
        &self.appearances
    }

    /// ADR-0056: what the explorers in view wear.
    pub(in crate::game) const fn attires(&self) -> &AttireBook {
        &self.attires
    }

    /// Counters for the opt-in frame timeline.
    pub(in crate::game) const fn stats(&self) -> SyncStats {
        self.stats
    }

    /// A fixed step wanted to steer and the client's own gates refused it.
    pub(in crate::game) fn note_gated_move(&mut self) {
        self.stats.moves_gated += 1;
    }

    /// Unacknowledged predicted moves, the remote playback rate, and the ticks the local
    /// prediction runs ahead of its baseline.
    pub(in crate::game) fn timeline_probe(&self) -> (usize, f32, i64) {
        let signed = |value: u64| i64::try_from(value).unwrap_or(i64::MAX);
        let ahead = self
            .lead
            .offset()
            .map_or(signed(self.pending_moves.len() as u64), |offset| {
                signed(self.step) + offset - signed(self.baseline_tick)
            });
        (
            self.pending_moves.len(),
            self.anchor.map_or(1.0, PlaybackClock::velocity_scale),
            ahead,
        )
    }

    /// Latest authoritative sample time and the exact cursor used by active presentation.
    pub(in crate::game) fn timeline_remote_clock(&self, now: Duration) -> Option<(u128, f64)> {
        self.anchor
            .filter(|_| matches!(self.status, ClientStatus::Active))
            .map(|clock| (clock.latest_ms, clock.playback_ms(now)))
    }

    /// The carrying body's stamina at the newest local step, when the catalog has running
    /// (ADR-0062).
    fn stamina_gauge(&self) -> Option<crate::game::StaminaGauge> {
        let (stamina, max) = self.stamina?;
        Some(crate::game::StaminaGauge {
            left: stamina.left(max),
            max,
            winded: stamina.winded(),
        })
    }

    pub(super) fn local_position(&self) -> Option<Position> {
        self.motion.as_ref().map(|motion| motion.predicted.position)
    }

    pub(super) fn local_baseline_position(&self) -> Option<Position> {
        self.motion.as_ref().map(|motion| motion.baseline.position)
    }

    pub(super) const fn target(&self) -> Option<EntityKey> {
        self.target
    }

    pub(super) fn clear_target(&mut self) {
        self.target = None;
    }

    pub(super) fn row(&self, key: EntityKey) -> Option<EntityRow> {
        self.combat_row(key)
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = EntityRow> + '_ {
        self.tracks
            .values()
            .filter_map(|track| track.samples.back().map(|sample| sample.row))
    }

    pub(super) fn own_parked(&self) -> Option<EntityKey> {
        self.tracks
            .get(&self.local_key()?)?
            .samples
            .back()?
            .rider
            .parked
    }

    /// The weapon in the explorer's hand, if it can fire: none on the claw slot (ADR-0049) and
    /// none while the armed instance is broken, whatever the row still shows.
    pub(in crate::game) fn usable_weapon(&self) -> Option<u8> {
        let held = self
            .local_row()
            .map(|row| row.weapon_id)
            .filter(|id| *id != tbg_world_core::NO_WEAPON)?;
        let broken = self.arsenal.as_deref().is_some_and(|belt| {
            belt.weapons
                .get(usize::from(belt.armed))
                .is_some_and(|card| card.durability == 0)
        });
        (!broken).then_some(held)
    }

    pub(super) fn local_key(&self) -> Option<EntityKey> {
        let region = self.view.region()?;
        Some((region.self_entity_id, region.self_entity_generation))
    }

    /// The next auto-strike may go: the server's cooldown has elapsed and a view has
    /// resolved the previous attempt, so `attack_ready_tick` already carries its answer.
    /// A receipt alone arrives before that view and would retry on a stale ready tick.
    pub(super) fn attack_ready(&self) -> bool {
        self.server_tick
            .is_some_and(|tick| tick >= self.attack_ready_tick && tick >= self.attack_retry_tick)
            && self
                .last_attack
                .is_none_or(|seq| self.resolved_by_view >= seq)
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

    pub(in crate::game) fn needs_turn_for_shot(&self, catalog: &Catalog, target: Position) -> bool {
        let Some(motion) = self.motion.as_ref() else {
            return false;
        };
        self.local_row()
            .and_then(|row| catalog.definition_id(row.content_ref))
            .is_some_and(|id| id.kind == DefinitionKind::Mount)
            && !catalog
                .mount()
                .rider()
                .mounted_shot_in_arc(motion.predicted, target)
    }

    pub(in crate::game) fn can_target(&self, catalog: &Catalog, key: EntityKey) -> bool {
        let Some(target) = self.combat_row(key) else {
            return false;
        };
        if !huntable_life(catalog, target.content_ref, target.life) || Some(key) == self.local_key()
        {
            return false;
        }
        match catalog
            .definition_id(target.content_ref)
            .map(|entry| entry.kind)
        {
            Some(DefinitionKind::Creature) => true,
            Some(DefinitionKind::Mount | DefinitionKind::Rider) => {
                let (Some(local), Some((region, _))) =
                    (self.local_row(), self.movement_context(catalog))
                else {
                    return false;
                };
                local.pvp_flags & 2 == 0
                    && target.pvp_flags & 2 == 0
                    && !region.is_protected_zone(Position::new(local.x_cm, local.z_cm))
                    && (!region.is_protected_zone(Position::new(target.x_cm, target.z_cm))
                        || target.pvp_flags & 1 != 0)
            }
            _ => false,
        }
    }

    pub(super) fn select_pointer_target(
        &mut self,
        catalog: &Catalog,
        target: Option<EntityKey>,
        now: Duration,
    ) {
        if self.can_act(now) {
            self.target = target.filter(|&key| self.can_target(catalog, key));
        }
    }

    /// The frame at the end of the current fixed step; tests present whole steps.
    #[cfg(test)]
    pub(super) fn frame(&self, now: Duration) -> GameFrame {
        self.present(now, 1.0)
    }

    /// The frame `alpha` of the way through the current local fixed step. `now` drives the
    /// remote playback clock and must be the same instant for the whole rendered frame.
    pub(super) fn present(&self, now: Duration, alpha: f32) -> GameFrame {
        let region = self.view.region();
        let local_key = region.map(|begin| (begin.self_entity_id, begin.self_entity_generation));
        let sample_time = if matches!(self.status, ClientStatus::ResyncPending) {
            self.not_ready_since.unwrap_or(now)
        } else {
            now
        };
        let target_ms = self
            .anchor
            .map_or(0.0, |clock| clock.playback_ms(sample_time));
        let entities = self
            .tracks
            .iter()
            .filter_map(|(&key, track)| {
                if Some(key) == local_key {
                    let motion = self.motion.as_ref()?;
                    let (pose, (draw_x_cm, draw_z_cm)) =
                        if matches!(self.status, ClientStatus::Active) {
                            (motion.predicted, motion.shown(alpha, now))
                        } else {
                            let position = motion.baseline.position;
                            (
                                motion.baseline,
                                (position.x_cm as f32, position.z_cm as f32),
                            )
                        };
                    let sample = track.samples.back()?;
                    let row = sample.row;
                    return Some(RenderEntity {
                        id: key.0,
                        generation: key.1,
                        content_ref: row.content_ref,
                        x_cm: pose.position.x_cm as f32,
                        z_cm: pose.position.z_cm as f32,
                        draw_x_cm,
                        draw_z_cm,
                        travel: motion.travel_at(alpha),
                        facing_radians: pose.facing as u8 as f32 * FRAC_PI_4,
                        local: true,
                        hp: row.hp,
                        max_hp: row.max_hp,
                        life: row.life,
                        action: row.action,
                        weapon_id: row.weapon_id,
                        action_seq: row.action_seq,
                        confirmed_shot: sample.shot(),
                        pvp_flags: row.pvp_flags,
                        appearance: row.appearance,
                        level: row.level,
                        standing: row.standing,
                        rider: track.samples.back()?.rider_at(
                            self.anchor
                                .map_or(0.0, |a| a.estimated_server_ms(sample_time)),
                        ),
                    });
                }
                let mut rendered = track.render_at(target_ms)?;
                rendered.travel.velocity_mps *= if matches!(self.status, ClientStatus::Active) {
                    self.anchor.map_or(1.0, PlaybackClock::velocity_scale)
                } else {
                    0.0
                };
                Some(rendered)
            })
            .collect();
        GameFrame {
            region_id: region.and_then(|begin| RegionId::new(begin.region_id)),
            epoch: region.map_or(0, |begin| begin.region_epoch),
            climate: self.climate.sample(now),
            entities,
            player_identities: self.player_identities.clone(),
            status: self.status,
            server_tick: self.server_tick,
            interpolation_underrun: matches!(self.status, ClientStatus::Active)
                && self.tracks.len() > 1
                && self.anchor.is_some_and(|clock| clock.starved(sample_time)),
            passage: self.passage,
            passage_notice_seq: self.passage_notice_seq,
            arrival: self.arrival,
            target: self.target,
            attack_result: self.attack_result,
            attack_ready_tick: self.attack_ready_tick,
            vault: self.vault.clone(),
            market: self.market.clone(),
            market_result: self.market_result,
            workshop: self.workshop.clone(),
            workshop_result: self.craft_result,
            gear: self.gear.clone(),
            gear_result: self.gear_result,
            mount_customization: self.mount_customization.clone(),
            customization_result: self.customization_result,
            mount_styles: self.mount_styles.clone(),
            ranch: self.ranch.clone(),
            ranch_result: self.ranch_result,
            ranch_board: self.ranch_board.clone(),
            outfit: self.outfit.clone(),
            outfit_result: self.outfit_result,
            arsenal: self.arsenal.clone(),
            life: self.life.clone(),
            wanted: self.wanted.clone(),
            nameplate_colors: self.nameplate_colors,
            inventory: self.forage.as_ref().map(|v| v.inventory.clone()),
            drops: self
                .forage
                .as_ref()
                .map(|v| v.drops.clone())
                .unwrap_or_default(),
            wallet_balance: self.wallet.map(|wallet| wallet.0),
            reward: self.reward,
            experience: self.experience,
            stamina: self.stamina_gauge(),
            mount_experience: self.stable.clone(),
            mount_individuals: self.individuals.clone(),
            world_events: self.world_events.clone(),
            caravan: self.caravan.clone(),
            clan: self.clan.clone(),
            party: self.party.clone(),
            loot_bags: self.loot_bags.clone(),
            loot_bag_detail: self.loot_bag_detail.clone(),
            chat_log: self.chat_log.iter().cloned().collect(),
            chat_seq: self.chat_seq,
            discovery: self.discovery.clone(),
            arena: self.arena.clone().filter(|view| {
                region.is_some_and(|begin| begin.region_id == u64::from(view.region_id))
            }),
        }
    }

    pub(super) fn movement_context<'a>(
        &self,
        catalog: &'a Catalog,
    ) -> Option<(&'a RegionDefinition, MoveProfile)> {
        let row = self.local_row();
        let (geometry, profile) = self.context_for(catalog, row)?;
        // ADR-0035: the ridden individual's step comes from the authority, so prediction
        // matches a dinosaur whose agility differs from its species.
        let mounted = row.is_some_and(|row| {
            catalog
                .definition_id(row.content_ref)
                .is_some_and(|id| id.kind == DefinitionKind::Mount)
        });
        let active = self
            .individuals
            .iter()
            .find(|individual| individual.flags & tbg_world_protocol::INSTANCE_ACTIVE != 0);
        match active.filter(|_| mounted) {
            Some(individual) => Some((
                geometry,
                MoveProfile::new(i32::from(individual.step_cm), profile.half_extent_cm())
                    .unwrap_or(profile),
            )),
            None => Some((geometry, profile)),
        }
    }

    fn context_for<'a>(
        &self,
        catalog: &'a Catalog,
        row: Option<EntityRow>,
    ) -> Option<(&'a RegionDefinition, MoveProfile)> {
        let region = RegionId::new(self.view.region()?.region_id)?;
        let geometry = catalog.region_by_id(region)?;
        let mount = catalog.mount();
        let on_foot = row.is_some_and(|row| {
            catalog
                .definition_id(row.content_ref)
                .is_some_and(|id| id.kind == DefinitionKind::Rider)
        });
        let profile = if on_foot {
            let rider = mount.rider();
            // ADR-0056: the outfit's walking step, as the authority computed it.
            let step = self
                .outfit
                .as_ref()
                .map_or(rider.step_cm(), |view| i32::from(view.step_cm));
            MoveProfile::new(step, rider.footprint_half_extent_cm())?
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
