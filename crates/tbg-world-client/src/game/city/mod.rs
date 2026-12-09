//! Resolve a single nearby establishment or working farmer and route its authorized service.
mod attendants;
mod panel;
mod plumes;
mod previews;
mod work_sounds;

use super::{
    ClientStatus, GameCatalog, GameFrame, farmers, i18n::Locale, map::TacticalMap, orders,
    roster::RosterState, scene::WorldCamera, settings::SettingsState,
};
pub(super) use attendants::update as dress;
use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};
pub(super) use panel::{Button as CounterButton, paint, portrait, setup, text as panel_text};
pub(super) use plumes::update as work_plumes;
use tbg_world_core::{
    Position, RegionId, Reputation,
    content::{MapPlace, RegionDefinition, ServiceAvailability, SettlementService},
};
pub(super) use work_sounds::update as work_sounds;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Target {
    Building(usize),
    Farmer(u8),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Handler {
    Bank,
    Stable,
    Farmer(u8),
    /// ECO02: buy, sell or barter at a merchant counter; ECO07 adds supply orders.
    Market,
    /// ECO03: refine, components or recipes at a workshop counter.
    Workshop,
    /// ECO05: install and remove saddles and armor at Casa da Montaria.
    Gear,
    /// ECO06: both bodies' health, recovery and healing at the stable or the Botica.
    Recovery,
    /// ECO06: the wanted board at the explorer lodge.
    Wanted,
    /// ADR-0064: regional survey charts at the explorer lodge (Joana, Cartographer).
    Charts,
    /// ADR-0052: buy a listed individual dinosaur at the ranch counter.
    Ranch,
    /// ADR-0057: manage clans, invites and bilateral alliances at Salão dos Clãs (Raul).
    Clan,
    /// ADR-0057: inspect active disputable world events at Centro de Eventos Mundiais (Sol).
    WorldEvents,
    /// ADR-0067: the Chronicles dialogue of an NPC that gives or receives quests.
    Quests,
    /// ADR-0070: the Ancestral Arena counter (Arena Master, Duel Organizer).
    Arena,
    /// ECO06: an available capability the explorer's reputation bars (ADR-0041 §8).
    Restricted,
    Preview,
}
#[derive(Resource, Default)]
pub(in crate::game) struct ServiceContext {
    region: Option<RegionId>,
    pub(super) near: Option<Target>,
    pub(in crate::game) open: bool,
    pub(super) tab: usize,
    pub(in crate::game) consumed: bool,
    /// ECO06: the explorer's reputation by the latest life view; counters check it.
    pub(in crate::game) reputation: Reputation,
}
impl ServiceContext {
    /// Whether the explorer stands at a counter or a working farmer, which takes the G key.
    pub(in crate::game) fn engaged(&self) -> bool {
        self.near.is_some()
    }
    pub(in crate::game) fn close(&mut self) {
        self.open = false;
        self.tab = 0;
    }
    pub(in crate::game) fn handler(&self, catalog: &GameCatalog) -> Handler {
        if !self.open {
            return Handler::Preview;
        }
        if let Some(Target::Farmer(n)) = self.near {
            return Handler::Farmer(n);
        }
        let Some(service) = self.building(catalog) else {
            return Handler::Preview;
        };
        let Some(cap) = service.capabilities.get(self.tab) else {
            return Handler::Preview;
        };
        if !matches!(cap.availability, ServiceAvailability::Available) {
            return Handler::Preview;
        }
        // The authority refuses too; this only keeps a barred panel from opening at all.
        if !cap.admits(self.reputation) {
            return Handler::Restricted;
        }
        match (service.id.as_str(), cap.id.as_str()) {
            ("explorer_bank", "bank") => Handler::Bank,
            ("mount_stable", "mounts") => Handler::Stable,
            ("mount_stable", "saddles" | "armor") => Handler::Gear,
            (_, "recovery") => Handler::Recovery,
            (_, "wanted") => Handler::Wanted,
            (_, "charts") => Handler::Charts,
            (_, "quests") => Handler::Quests,
            ("arena_master" | "arena_duels", "arena") => Handler::Arena,
            (_, "mount_trade") => Handler::Ranch,
            ("clan_hall", "my_clan" | "invites" | "alliances") => Handler::Clan,
            ("world_event_center", "active" | "rewards") => Handler::WorldEvents,
            (_, "buy" | "sell" | "barter" | "orders") => Handler::Market,
            (
                _,
                "refine" | "components" | "recipes" | "craft" | "upgrade" | "repair" | "gear"
                | "fitting",
            ) => Handler::Workshop,
            _ => Handler::Preview,
        }
    }
    pub(in crate::game) fn building<'a>(
        &self,
        catalog: &'a GameCatalog,
    ) -> Option<&'a SettlementService> {
        let Target::Building(i) = self.near? else {
            return None;
        };
        catalog
            .0
            .region_by_id(self.region?)?
            .settlement_services()
            .get(i)
    }
    /// The map place of the near establishment: its localized name and map icon.
    pub(in crate::game) fn place<'a>(&self, catalog: &'a GameCatalog) -> Option<&'a MapPlace> {
        let region = catalog.0.region_by_id(self.region?)?;
        region.settlement_place(self.building(catalog)?)
    }
    /// The capability of the open tab, e.g. `buy`.
    pub(in crate::game) fn capability<'a>(&self, catalog: &'a GameCatalog) -> Option<&'a str> {
        self.building(catalog)?
            .capabilities
            .get(self.tab)
            .map(|c| c.id.as_str())
    }
    /// The region and settlement service index of the counter the explorer stands at.
    pub(in crate::game) fn counter(&self) -> Option<(RegionId, usize)> {
        match self.near? {
            Target::Building(index) => Some((self.region?, index)),
            Target::Farmer(_) => None,
        }
    }
    /// The number of capability tabs of the counter the explorer stands at.
    pub(in crate::game) fn tab_count(&self, catalog: &GameCatalog) -> usize {
        self.building(catalog).map_or(0, |s| s.capabilities.len())
    }
    pub(in crate::game) fn near_stable(&self, catalog: &GameCatalog) -> bool {
        self.building(catalog)
            .is_some_and(|b| b.id == "mount_stable")
    }
    pub(in crate::game) fn farmer(&self) -> Option<u8> {
        if let Some(Target::Farmer(n)) = self.near {
            Some(n)
        } else {
            None
        }
    }
}

fn resolve(region: &RegionDefinition, at: Position, farmer: Option<(f32, u8)>) -> Option<Target> {
    let farmer = farmer.filter(|_| {
        region.settlement_services().iter().any(|s| {
            s.id == "resource_farm"
                && s.capabilities
                    .iter()
                    .any(|c| c.id == "farmer" && c.availability == ServiceAvailability::Available)
        })
    });
    let building = region.settlement_at(at).and_then(|s| {
        let index = region
            .settlement_services()
            .iter()
            .position(|v| v.id == s.id)?;
        let p = region.settlement_place(s)?;
        let dx = (at.x_cm - p.x_cm) as f32;
        let dz = (at.z_cm - p.z_cm) as f32;
        Some((dx * dx + dz * dz, index))
    });
    match (building, farmer) {
        (Some((a, i)), Some((b, n))) => Some(if b <= a {
            Target::Farmer(n)
        } else {
            Target::Building(i)
        }),
        (Some((_, i)), _) => Some(Target::Building(i)),
        (_, Some((_, id))) => Some(Target::Farmer(id)),
        _ => None,
    }
}

#[derive(SystemParam)]
pub(in crate::game) struct Inputs<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    cameras: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<WorldCamera>>,
    controls: Query<
        'w,
        's,
        (
            &'static panel::Button,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
            &'static InheritedVisibility,
        ),
    >,
    map: Res<'w, TacticalMap>,
    settings: Res<'w, SettingsState>,
    bag: Res<'w, super::hunter_bag::HunterBagState>,
    outfit: Res<'w, super::outfit::OutfitUi>,
    help: Res<'w, super::hud::ControlsHelpOpen>,
    journal: Res<'w, super::chronicles::JournalUi>,
    roster: Res<'w, RosterState>,
    lawless: Res<'w, super::lawless_ui::LawlessUiState>,
    ground: Res<'w, super::world_dressing::Dressing>,
}
pub(super) fn route(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    ui: Inputs,
    mut context: ResMut<ServiceContext>,
) {
    context.consumed = false;
    context.reputation = frame.life.as_ref().map_or(Reputation::Citizen, |view| {
        super::life::standing::reputation(view.record.reputation)
    });
    let region = frame.region_id.and_then(|id| catalog.0.region_by_id(id));
    let near = if frame.status == ClientStatus::Active
        && !ui.map.captures_input()
        && !ui.roster.open
        && !ui.settings.open
        && !ui.bag.open
        && !ui.outfit.open
        && !ui.help.0
        && !ui.journal.open
        && !ui.lawless.typing()
    {
        frame
            .entities
            .iter()
            .find(|e| e.local && e.hp > 0)
            .zip(region)
            .and_then(|(p, r)| {
                resolve(
                    r,
                    Position::new(p.x_cm.round() as i32, p.z_cm.round() as i32),
                    farmers::nearby(&frame, &catalog),
                )
            })
    } else {
        None
    };
    if context.region != frame.region_id || context.near != near {
        context.close();
        context.region = frame.region_id;
        context.near = near;
    }
    let Some(target) = near else {
        return;
    };
    if !ui.window.focused {
        return;
    }
    let click = ui.mouse.just_pressed(MouseButton::Left);
    let button = click
        .then(|| {
            ui.controls
                .iter()
                .find(|(_, pos, n, v)| v.get() && !n.is_empty() && pos.cursor_over())
                .map(|(b, ..)| *b)
        })
        .flatten();
    if context.open
        && (ui.keys.just_pressed(KeyCode::Tab)
            || ui.keys.just_pressed(KeyCode::ArrowLeft)
            || ui.keys.just_pressed(KeyCode::ArrowRight))
        && let Some(count) = context
            .building(&catalog)
            .map(|s| s.capabilities.len())
            .filter(|n| *n > 1)
    {
        let reverse = ui.keys.just_pressed(KeyCode::ArrowLeft)
            || ui
                .keys
                .any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        context.tab = (context.tab + if reverse { count - 1 } else { 1 }) % count;
        context.consumed = true;
        return;
    }
    if let Some(panel::Button::Tab(index)) = button
        && context.open
    {
        context.tab = index;
        context.consumed = true;
        return;
    }
    if context.open
        && (ui.keys.just_pressed(KeyCode::Escape) || button == Some(panel::Button::Close))
    {
        context.close();
        context.consumed = true;
        return;
    }
    let actor_click = click
        && !context.open
        && ui
            .window
            .cursor_position()
            .zip(ui.cameras.single().ok())
            .and_then(|(cursor, (cam, transform))| {
                orders::ground_point(cam, transform, cursor, &ui.ground)
            })
            .is_some_and(|p| match target {
                Target::Building(_) => context.building(&catalog).is_some_and(|s| {
                    let dx = i64::from(p.x_cm - s.npc.x_cm);
                    let dz = i64::from(p.z_cm - s.npc.z_cm);
                    dx * dx + dz * dz <= 240 * 240
                }),
                Target::Farmer(n) => farmers::hit_worker(&frame, &catalog, n, p),
            });
    if ui.keys.just_pressed(KeyCode::KeyG)
        || (matches!(target, Target::Farmer(_)) && ui.keys.just_pressed(KeyCode::KeyE))
        || button == Some(panel::Button::Prompt)
        || actor_click
    {
        context.open = !context.open;
        context.tab = 0;
        context.consumed = true;
    }
}
fn localized<'a>(l: Locale, pt: &'a str, en: &'a str) -> &'a str {
    if l == Locale::PtBr { pt } else { en }
}
