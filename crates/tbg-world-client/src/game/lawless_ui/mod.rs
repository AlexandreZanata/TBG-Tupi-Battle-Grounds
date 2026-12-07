//! Dirty-gated Ancestral Frontier UI suite for ADR-0057: world events, physical PvP loot bags,
//! caravans, clans & bilateral alliances, expedition parties, and AOI/Clan/Party scoped chat.

mod caravan;
mod clan;
mod events;
mod loot_bag;
mod social;

use bevy::{
    ecs::system::SystemParam,
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};
use tbg_world_core::content::Catalog;
use tbg_world_protocol::{
    CaravanAction, ChatAction, ChatChannel, ClanAction, ClientMsg, LootBagAction, MAX_CHAT_BYTES,
    MAX_CLAN_NAME, MAX_CLAN_TAG, PartyAction, WorldEventAction,
};

use super::{
    ClientStatus, GameCatalog, GameFrame, Link, Session, city, hud, hunter_bag,
    i18n::{Locale, UiFont},
    map, outfit, roster, send, settings, stable,
};
use crate::frontier_ui as theme;

pub(super) struct LawlessUiPlugin;

impl Plugin for LawlessUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LawlessUiState>()
            .add_systems(
                Startup,
                (
                    events::setup,
                    loot_bag::setup,
                    caravan::setup,
                    clan::setup,
                    social::setup,
                ),
            )
            .add_systems(
                Update,
                (
                    route_input,
                    events::paint,
                    loot_bag::paint,
                    caravan::paint,
                    clan::paint,
                    social::paint_party_hud,
                    social::paint_party_modal,
                    social::paint_chat_dock,
                )
                    .chain()
                    .after(super::publish)
                    .after(city::route),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum LawlessModal {
    Events,
    Caravan,
    Clan,
    Party,
    LootBag(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum TextField {
    Chat,
    ClanName,
    ClanTag,
    ClanInvite,
    AllianceTag,
    PartyInvite,
}

#[derive(Resource)]
pub(in crate::game) struct LawlessUiState {
    pub modal: Option<LawlessModal>,
    pub text_field: Option<TextField>,
    pub chat_channel: ChatChannel,
    pub chat_draft: String,
    pub clan_name_draft: String,
    pub clan_tag_draft: String,
    pub clan_invite_draft: String,
    pub alliance_tag_draft: String,
    pub party_invite_draft: String,
    pub consumed: bool,
    pub version: u64,
    city_synced: Option<city::Handler>,
}

impl Default for LawlessUiState {
    fn default() -> Self {
        Self {
            modal: None,
            text_field: None,
            chat_channel: ChatChannel::Local,
            chat_draft: String::new(),
            clan_name_draft: String::new(),
            clan_tag_draft: String::new(),
            clan_invite_draft: String::new(),
            alliance_tag_draft: String::new(),
            party_invite_draft: String::new(),
            consumed: false,
            version: 1,
            city_synced: None,
        }
    }
}

impl LawlessUiState {
    pub(in crate::game) fn captures_input(&self) -> bool {
        self.modal.is_some() || self.text_field.is_some()
    }

    pub(in crate::game) fn typing(&self) -> bool {
        self.text_field.is_some()
    }

    fn bump(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    pub(in crate::game) fn close_modal(&mut self) {
        self.modal = None;
        if self.text_field != Some(TextField::Chat) {
            self.text_field = None;
        }
        self.bump();
    }

    pub(in crate::game) fn open_modal(&mut self, modal: LawlessModal) {
        self.modal = Some(modal);
        self.text_field = None;
        self.bump();
    }

    fn draft_mut(&mut self, field: TextField) -> (&mut String, usize, bool) {
        match field {
            TextField::Chat => (&mut self.chat_draft, MAX_CHAT_BYTES, false),
            TextField::ClanName => (&mut self.clan_name_draft, MAX_CLAN_NAME, false),
            TextField::ClanTag => (&mut self.clan_tag_draft, MAX_CLAN_TAG, true),
            TextField::ClanInvite => (&mut self.clan_invite_draft, 32, false),
            TextField::AllianceTag => (&mut self.alliance_tag_draft, MAX_CLAN_TAG, true),
            TextField::PartyInvite => (&mut self.party_invite_draft, 32, false),
        }
    }
}

#[derive(Component, Clone, PartialEq, Eq)]
pub(super) enum LawlessAction {
    CloseModal,
    OpenModal(LawlessModal),
    FocusField(TextField),
    // World events
    RefreshEvents,
    InteractEvent(u64),
    CancelEvent,
    // Physical PvP loot bags
    InspectLootBag(u64),
    TakeAllLoot(u64),
    TakeLootGood(u64, String),
    TakeLootInstance(u64, u64),
    // Caravans
    RefreshCaravan,
    LoadCargo(String, u16),
    UnloadCargo(String, u16),
    AcceptContract(u8),
    DeliverContract(u64),
    CancelContract(u64),
    // Clans & alliances
    RefreshClan,
    CreateClan,
    SendClanInvite,
    RespondClanInvite(u64, bool),
    LeaveClan,
    KickClanMember(u64),
    SetClanRole(u64, u8),
    TransferClanLeader(u64),
    ProposeAlliance,
    RespondAlliance(u64, bool),
    BreakAlliance(u64),
    // Parties
    RefreshParty,
    CreateParty,
    SendPartyInvite,
    RespondPartyInvite(u64, bool),
    LeaveParty,
    KickPartyMember(u64),
    // Scoped chat
    SelectChatChannel(ChatChannel),
    SendChat,
    BlockPeer(u64),
    ReportPeer(u64, ChatChannel, String),
}

pub(super) fn send_msg(
    session: &mut Session,
    catalog: &Catalog,
    link: &mut Link,
    msg: Option<ClientMsg>,
) {
    let Some(msg) = msg else { return };
    let Some(conn) = link.0.as_mut() else { return };
    let now = session.clock.elapsed();
    send(&mut session.sync, catalog, conn, &msg, now);
}

pub(super) fn risk_label(risk_tier: u8, pt: bool) -> (&'static str, Color) {
    match risk_tier {
        0 => (if pt { "VERDE" } else { "GREEN" }, theme::SUCCESS),
        1 => (
            if pt { "ÁREA MISTA" } else { "MIXED AREA" },
            theme::GOLD_BRIGHT,
        ),
        _ => (if pt { "SEM LEI" } else { "LAWLESS" }, theme::DANGER),
    }
}

pub(super) fn region_title(catalog: &Catalog, region_id: u16, locale: Locale) -> String {
    let pt = locale == Locale::PtBr;
    let key = tbg_world_core::RegionId::new(u64::from(region_id))
        .and_then(|id| catalog.region_by_id(id))
        .map(|r| r.key());
    match (key, pt) {
        (Some("capital"), true) => "Cidade dos Exploradores".to_owned(),
        (Some("capital"), false) => "Explorer City".to_owned(),
        (Some("outer-forest"), true) => "Floresta Exterior".to_owned(),
        (Some("outer-forest"), false) => "Outer Forest".to_owned(),
        (Some("river-basin"), true) => "Bacia do Rio".to_owned(),
        (Some("river-basin"), false) => "River Basin".to_owned(),
        (Some("ancient-highlands"), true) => "Planalto Antigo".to_owned(),
        (Some("ancient-highlands"), false) => "Ancient Highlands".to_owned(),
        (Some(other), _) => other.to_owned(),
        (None, true) => format!("Região #{region_id}"),
        (None, false) => format!("Region #{region_id}"),
    }
}

pub(super) fn merchant_title(id: &str, pt: bool) -> &str {
    match (id, pt) {
        ("resource_trader" | "resource_market", true) => "Mercado da Cidade",
        ("resource_trader" | "resource_market", false) => "City Resource Market",
        ("forest_sawyer" | "forest_sawmill", true) => "Serraria da Floresta",
        ("forest_sawyer" | "forest_sawmill", false) => "Forest Sawmill",
        ("basalt_quarryman" | "basalt_quarry", true) => "Pedreira de Basalto",
        ("basalt_quarryman" | "basalt_quarry", false) => "Basalt Quarry",
        ("highland_miner" | "highland_mine", true) => "Mina do Planalto",
        ("highland_miner" | "highland_mine", false) => "Highland Mine",
        ("farm_steward" | "resource_farm", true) => "Fazenda de Recursos",
        ("farm_steward" | "resource_farm", false) => "Resource Farm",
        ("fiber_weaver" | "fiber_workshop", true) => "Oficina de Fibras",
        ("fiber_weaver" | "fiber_workshop", false) => "Fiber Workshop",
        ("frontier_tanner" | "frontier_tannery", true) => "Curtume da Fronteira",
        ("frontier_tanner" | "frontier_tannery", false) => "Frontier Tannery",
        _ => id,
    }
}

pub(super) fn nearest_interactable(frame: &GameFrame) -> Option<NearbyTarget> {
    let local = frame.entities.iter().find(|e| e.local && e.hp > 0)?;
    let lx = local.x_cm;
    let lz = local.z_cm;
    let mut best: Option<(f32, NearbyTarget)> = None;

    if let Some(bags) = frame.loot_bags.as_deref() {
        for bag in &bags.bags {
            let d = ((bag.x_cm as f32 - lx).hypot(bag.z_cm as f32 - lz)) * 0.01;
            if d <= 5.5 && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best = Some((
                    d,
                    NearbyTarget::LootBag(bag.loot_id, bag.risk_tier, bag.item_count),
                ));
            }
        }
    }
    if let Some(rid) = frame.region_id
        && let Some(events) = frame.world_events.as_deref()
    {
        let local_rid = rid.get() as u16;
        for ev in &events.events {
            if ev.region_id != local_rid || ev.state != 2 {
                continue;
            }
            let d = ((ev.x_cm as f32 - lx).hypot(ev.z_cm as f32 - lz)) * 0.01;
            if d <= 6.5 && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best = Some((d, NearbyTarget::WorldEvent(ev.occurrence_id, ev.kind)));
            }
        }
    }
    best.map(|(_, t)| t)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NearbyTarget {
    LootBag(u64, u8, u16),
    WorldEvent(u64, tbg_world_protocol::WorldEventKind),
}

#[derive(SystemParam)]
struct RouteInputs<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    key_events: MessageReader<'w, 's, KeyboardInput>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    buttons: Query<
        'w,
        's,
        (
            &'static LawlessAction,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
            &'static InheritedVisibility,
        ),
    >,
    city: ResMut<'w, city::ServiceContext>,
    map: Res<'w, map::TacticalMap>,
    roster: Res<'w, roster::RosterState>,
    settings: Res<'w, settings::SettingsState>,
    bag: Res<'w, hunter_bag::HunterBagState>,
    outfit: Res<'w, outfit::OutfitUi>,
    stable: Res<'w, stable::StableUiState>,
    help: Res<'w, hud::ControlsHelpOpen>,
    journal: Res<'w, super::chronicles::JournalUi>,
}

#[allow(clippy::too_many_arguments)]
fn route_input(
    mut ui: RouteInputs,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut state: ResMut<LawlessUiState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    state.consumed = false;
    if frame.status != ClientStatus::Active {
        return;
    }

    // Sync Explorer City counter handlers (`clan_hall` Raul and `world_event_center` Sol).
    let handler = ui.city.handler(&catalog);
    if handler != state.city_synced.unwrap_or(city::Handler::Preview) {
        let prev = state.city_synced;
        state.city_synced = Some(handler);
        let now = session.clock.elapsed();
        match handler {
            city::Handler::Clan => {
                state.open_modal(LawlessModal::Clan);
                let rev = frame.clan.as_deref().map_or(0, |c| c.revision);
                let msg = session.sync.prepare_clan(rev, ClanAction::Inspect, now);
                send_msg(&mut session, &catalog.0, &mut link, msg);
            }
            city::Handler::WorldEvents => {
                state.open_modal(LawlessModal::Events);
                let msg = session
                    .sync
                    .prepare_world_event(WorldEventAction::Inspect, now);
                send_msg(&mut session, &catalog.0, &mut link, msg);
            }
            _ if matches!(prev, Some(city::Handler::Clan | city::Handler::WorldEvents)) => {
                state.close_modal();
            }
            _ => {}
        }
    }

    if !ui.window.focused {
        return;
    }

    // 1. Handle button clicks across all Lawless HUD and modal surfaces.
    let clicked = ui.mouse.just_pressed(MouseButton::Left).then(|| {
        ui.buttons
            .iter()
            .find(|(_, pos, node, vis)| vis.get() && !node.is_empty() && pos.cursor_over())
            .map(|(act, ..)| act.clone())
    });
    if let Some(Some(action)) = clicked {
        state.consumed = true;
        apply_action(
            action,
            &frame,
            &catalog,
            &mut ui.city,
            &mut state,
            &mut session,
            &mut link,
        );
        return;
    }

    // 2. Active text input editing (Chat, Clan name/tag, Invite name, Alliance tag, Party invite).
    if let Some(field) = state.text_field {
        state.consumed = true;
        let mut submit_chat = false;
        let mut blur = false;
        let mut cycle_channel = false;
        let events: Vec<KeyboardInput> = ui.key_events.read().cloned().collect();
        for ev in events {
            if ev.state != ButtonState::Pressed {
                continue;
            }
            match ev.key_code {
                KeyCode::Escape => {
                    blur = true;
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if field == TextField::Chat {
                        submit_chat = true;
                    } else {
                        blur = true;
                    }
                }
                KeyCode::Tab if field == TextField::Chat => {
                    cycle_channel = true;
                }
                KeyCode::Backspace => {
                    let (buf, _, _) = state.draft_mut(field);
                    buf.pop();
                    state.bump();
                }
                _ => {
                    if let Some(text) = ev.text.as_deref() {
                        let (buf, max_bytes, upper_alnum) = state.draft_mut(field);
                        for ch in text.chars() {
                            if ch.is_control() {
                                continue;
                            }
                            let c = if upper_alnum {
                                if !ch.is_ascii_alphanumeric() {
                                    continue;
                                }
                                ch.to_ascii_uppercase()
                            } else {
                                ch
                            };
                            if buf.len() + c.len_utf8() <= max_bytes {
                                buf.push(c);
                            }
                        }
                        state.bump();
                    }
                }
            }
        }
        if cycle_channel {
            state.chat_channel = match state.chat_channel {
                ChatChannel::Local => ChatChannel::Clan,
                ChatChannel::Clan => ChatChannel::Party,
                _ => ChatChannel::Local,
            };
            state.bump();
        }
        if submit_chat {
            apply_action(
                LawlessAction::SendChat,
                &frame,
                &catalog,
                &mut ui.city,
                &mut state,
                &mut session,
                &mut link,
            );
            state.text_field = None;
            state.bump();
        } else if blur {
            state.text_field = None;
            state.bump();
        }
        return;
    } else {
        // Drain unread keyboard events so nothing queues up for later.
        for _ in ui.key_events.read() {}
    }

    // 3. Escape closes any open Lawless modal cleanly.
    if state.modal.is_some() && ui.keys.just_pressed(KeyCode::Escape) {
        if matches!(
            ui.city.handler(&catalog),
            city::Handler::Clan | city::Handler::WorldEvents
        ) {
            ui.city.close();
        }
        state.close_modal();
        state.consumed = true;
        return;
    }

    let other_open = ui.map.captures_input()
        || ui.roster.open
        || ui.settings.open
        || ui.bag.open
        || ui.outfit.open
        || ui.stable.open
        || ui.help.0
        || ui.journal.open
        || (ui.city.open
            && !matches!(
                ui.city.handler(&catalog),
                city::Handler::Clan | city::Handler::WorldEvents
            ));
    if other_open {
        return;
    }

    // 4. Lawless Frontier dedicated hotkeys (collision-free: N, L, U, P, Enter, wild G).
    if ui.keys.just_pressed(KeyCode::Enter) && state.modal.is_none() {
        state.text_field = Some(TextField::Chat);
        state.consumed = true;
        state.bump();
        return;
    }

    let toggle = if ui.keys.just_pressed(KeyCode::KeyN) {
        Some(LawlessModal::Events)
    } else if ui.keys.just_pressed(KeyCode::KeyL) {
        Some(LawlessModal::Caravan)
    } else if ui.keys.just_pressed(KeyCode::KeyU) {
        Some(LawlessModal::Clan)
    } else if ui.keys.just_pressed(KeyCode::KeyP) {
        Some(LawlessModal::Party)
    } else {
        None
    };
    if let Some(target_modal) = toggle {
        state.consumed = true;
        if state.modal == Some(target_modal) {
            state.close_modal();
        } else {
            apply_action(
                LawlessAction::OpenModal(target_modal),
                &frame,
                &catalog,
                &mut ui.city,
                &mut state,
                &mut session,
                &mut link,
            );
        }
        return;
    }

    // Wild `[G]` interaction when NOT near any Explorer City service/farmer.
    if state.modal.is_none()
        && ui.city.near.is_none()
        && ui.keys.just_pressed(KeyCode::KeyG)
        && let Some(near) = nearest_interactable(&frame)
    {
        state.consumed = true;
        match near {
            NearbyTarget::LootBag(loot_id, _, _) => apply_action(
                LawlessAction::InspectLootBag(loot_id),
                &frame,
                &catalog,
                &mut ui.city,
                &mut state,
                &mut session,
                &mut link,
            ),
            NearbyTarget::WorldEvent(occ, _) => apply_action(
                LawlessAction::InteractEvent(occ),
                &frame,
                &catalog,
                &mut ui.city,
                &mut state,
                &mut session,
                &mut link,
            ),
        }
    }
}

fn apply_action(
    action: LawlessAction,
    frame: &GameFrame,
    catalog: &GameCatalog,
    city: &mut city::ServiceContext,
    state: &mut LawlessUiState,
    session: &mut Session,
    link: &mut Link,
) {
    let now = session.clock.elapsed();
    let caravan_rev = frame.caravan.as_deref().map_or(0, |c| c.revision);
    let clan_rev = frame.clan.as_deref().map_or(0, |c| c.revision);

    match action {
        LawlessAction::CloseModal => {
            if matches!(
                city.handler(catalog),
                city::Handler::Clan | city::Handler::WorldEvents
            ) {
                city.close();
            }
            state.close_modal();
        }
        LawlessAction::OpenModal(modal) => {
            state.open_modal(modal);
            let msg = match modal {
                LawlessModal::Events => session
                    .sync
                    .prepare_world_event(WorldEventAction::Inspect, now),
                LawlessModal::Caravan => {
                    session
                        .sync
                        .prepare_caravan(caravan_rev, CaravanAction::Inspect, now)
                }
                LawlessModal::Clan => session
                    .sync
                    .prepare_clan(clan_rev, ClanAction::Inspect, now),
                LawlessModal::Party => session.sync.prepare_party(0, PartyAction::Inspect, now),
                LawlessModal::LootBag(loot_id) => session
                    .sync
                    .prepare_loot_bag(LootBagAction::Inspect { loot_id }, now),
            };
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::FocusField(field) => {
            state.text_field = Some(field);
            state.bump();
        }
        LawlessAction::RefreshEvents => {
            let msg = session
                .sync
                .prepare_world_event(WorldEventAction::Inspect, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::InteractEvent(occurrence_id) => {
            let msg = session
                .sync
                .prepare_world_event(WorldEventAction::Interact { occurrence_id }, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::CancelEvent => {
            let msg = session
                .sync
                .prepare_world_event(WorldEventAction::Cancel, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::InspectLootBag(loot_id) => {
            state.open_modal(LawlessModal::LootBag(loot_id));
            let msg = session
                .sync
                .prepare_loot_bag(LootBagAction::Inspect { loot_id }, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::TakeAllLoot(loot_id) => {
            let msg = session
                .sync
                .prepare_loot_bag(LootBagAction::TakeAll { loot_id }, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::TakeLootGood(loot_id, item_id) => {
            let msg = session
                .sync
                .prepare_loot_bag(LootBagAction::TakeItem { loot_id, item_id }, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::TakeLootInstance(loot_id, instance_id) => {
            let msg = session.sync.prepare_loot_bag(
                LootBagAction::TakeInstance {
                    loot_id,
                    instance_id,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::RefreshCaravan => {
            let msg = session
                .sync
                .prepare_caravan(caravan_rev, CaravanAction::Inspect, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::LoadCargo(item_id, qty) => {
            let msg = session.sync.prepare_caravan(
                caravan_rev,
                CaravanAction::LoadCargo { item_id, qty },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::UnloadCargo(item_id, qty) => {
            let msg = session.sync.prepare_caravan(
                caravan_rev,
                CaravanAction::UnloadCargo { item_id, qty },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::AcceptContract(offer_index) => {
            let msg = session.sync.prepare_caravan(
                caravan_rev,
                CaravanAction::AcceptContract { offer_index },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::DeliverContract(contract_id) => {
            let msg = session.sync.prepare_caravan(
                caravan_rev,
                CaravanAction::DeliverContract { contract_id },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::CancelContract(contract_id) => {
            let msg = session.sync.prepare_caravan(
                caravan_rev,
                CaravanAction::CancelContract { contract_id },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::RefreshClan => {
            let msg = session
                .sync
                .prepare_clan(clan_rev, ClanAction::Inspect, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::CreateClan => {
            let name = state.clan_name_draft.trim().to_owned();
            let tag = state.clan_tag_draft.trim().to_ascii_uppercase();
            if name.len() >= 3 && tag.len() >= 2 {
                let msg = session.sync.prepare_clan(
                    clan_rev,
                    ClanAction::Create {
                        name,
                        tag,
                        emblem: 1,
                        description: String::new(),
                    },
                    now,
                );
                send_msg(session, &catalog.0, link, msg);
                state.clan_name_draft.clear();
                state.clan_tag_draft.clear();
                state.bump();
            }
        }
        LawlessAction::SendClanInvite => {
            let target_name = state.clan_invite_draft.trim().to_owned();
            if target_name.len() >= 2 {
                let msg =
                    session
                        .sync
                        .prepare_clan(clan_rev, ClanAction::Invite { target_name }, now);
                send_msg(session, &catalog.0, link, msg);
                state.clan_invite_draft.clear();
                state.bump();
            }
        }
        LawlessAction::RespondClanInvite(guild_id, accept) => {
            let msg = session.sync.prepare_clan(
                clan_rev,
                ClanAction::RespondInvite { guild_id, accept },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::LeaveClan => {
            let msg = session.sync.prepare_clan(clan_rev, ClanAction::Leave, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::KickClanMember(member_character_id) => {
            let msg = session.sync.prepare_clan(
                clan_rev,
                ClanAction::Kick {
                    member_character_id,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::SetClanRole(member_character_id, role) => {
            let msg = session.sync.prepare_clan(
                clan_rev,
                ClanAction::SetRole {
                    member_character_id,
                    role,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::TransferClanLeader(member_character_id) => {
            let msg = session.sync.prepare_clan(
                clan_rev,
                ClanAction::TransferLeadership {
                    member_character_id,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::ProposeAlliance => {
            let target_tag = state.alliance_tag_draft.trim().to_ascii_uppercase();
            if target_tag.len() >= 2 {
                let msg = session.sync.prepare_clan(
                    clan_rev,
                    ClanAction::ProposeAlliance { target_tag },
                    now,
                );
                send_msg(session, &catalog.0, link, msg);
                state.alliance_tag_draft.clear();
                state.bump();
            }
        }
        LawlessAction::RespondAlliance(other_guild_id, accept) => {
            let msg = session.sync.prepare_clan(
                clan_rev,
                ClanAction::RespondAlliance {
                    other_guild_id,
                    accept,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::BreakAlliance(other_guild_id) => {
            let msg = session.sync.prepare_clan(
                clan_rev,
                ClanAction::BreakAlliance { other_guild_id },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::RefreshParty => {
            let msg = session.sync.prepare_party(0, PartyAction::Inspect, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::CreateParty => {
            let msg = session.sync.prepare_party(0, PartyAction::Create, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::SendPartyInvite => {
            let target_name = state.party_invite_draft.trim().to_owned();
            if target_name.len() >= 2 {
                let msg = session
                    .sync
                    .prepare_party(0, PartyAction::Invite { target_name }, now);
                send_msg(session, &catalog.0, link, msg);
                state.party_invite_draft.clear();
                state.bump();
            }
        }
        LawlessAction::RespondPartyInvite(party_id, accept) => {
            let msg =
                session
                    .sync
                    .prepare_party(0, PartyAction::RespondInvite { party_id, accept }, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::LeaveParty => {
            let msg = session.sync.prepare_party(0, PartyAction::Leave, now);
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::KickPartyMember(member_character_id) => {
            let msg = session.sync.prepare_party(
                0,
                PartyAction::Kick {
                    member_character_id,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::SelectChatChannel(channel) => {
            state.chat_channel = channel;
            state.bump();
        }
        LawlessAction::SendChat => {
            let text = state.chat_draft.trim().to_owned();
            if !text.is_empty() {
                let msg = session.sync.prepare_chat(
                    ChatAction::Send {
                        channel: state.chat_channel,
                        text,
                    },
                    now,
                );
                send_msg(session, &catalog.0, link, msg);
                state.chat_draft.clear();
                state.bump();
            }
        }
        LawlessAction::BlockPeer(target_character_id) => {
            let msg = session.sync.prepare_chat(
                ChatAction::Block {
                    target_character_id,
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
        LawlessAction::ReportPeer(target_character_id, channel, excerpt) => {
            let msg = session.sync.prepare_chat(
                ChatAction::Report {
                    target_character_id,
                    channel,
                    excerpt,
                    reason: "player_report".into(),
                },
                now,
            );
            send_msg(session, &catalog.0, link, msg);
        }
    }
}

pub(super) fn ui_kit<'a, 'w, 's>(
    cmd: &'a mut Commands<'w, 's>,
    font: &'a UiFont,
    assets: &'a AssetServer,
    l: Locale,
) -> super::counter_kit::Ui<'a, 'w, 's> {
    super::counter_kit::Ui {
        cmd,
        font,
        assets,
        l,
    }
}
