//! Which blocking interfaces own the pointer and keys this frame, decided once before gameplay
//! input reads them, so the key or click that closes one never also acts in the world.

use bevy::{ecs::system::SystemParam, prelude::*};

use super::{
    city::ServiceContext, farmers, hud, hunter_bag::HunterBagState, lawless_ui::LawlessUiState,
    map::TacticalMap, outfit::OutfitUi, roster::RosterState, settings::SettingsState,
    stable::StableUiState,
};

/// Every interface that takes the pointer from first-person play while open: the counters of
/// every establishment and farmer, the bag, outfit, settings, map, stable, roster, help, the
/// Chronicles journal and the Auto-Farm menu.
#[derive(SystemParam)]
pub(in crate::game) struct Interfaces<'w> {
    settings: Res<'w, SettingsState>,
    services: Res<'w, ServiceContext>,
    bag: Res<'w, HunterBagState>,
    outfit: Res<'w, OutfitUi>,
    stable: Res<'w, StableUiState>,
    roster: Res<'w, RosterState>,
    map: Res<'w, TacticalMap>,
    trader: Res<'w, farmers::InteractionState>,
    help: Res<'w, hud::ControlsHelpOpen>,
    journal: Res<'w, super::chronicles::JournalUi>,
    focus: Res<'w, hud::selector::KeyboardFocus>,
    lawless: Res<'w, LawlessUiState>,
}

impl Interfaces<'_> {
    fn open(&self) -> bool {
        self.settings.open
            || self.services.open
            || self.bag.open
            || self.outfit.open
            || self.stable.open
            || self.roster.open
            || self.map.open
            || self.trader.open
            || self.help.0
            || self.journal.open
            || self.focus.farm_menu()
            || self.lawless.captures_input()
    }
}

/// Whether a blocking interface was open when this frame's input arrived: its Esc, keys and
/// clicks belong to it even if it closes during the frame.
#[derive(Resource, Default)]
pub(in crate::game) struct InterfaceFocus {
    pub open: bool,
}

pub(in crate::game) fn track(interfaces: Interfaces, mut focus: ResMut<InterfaceFocus>) {
    let open = interfaces.open();
    if focus.open != open {
        focus.open = open;
    }
}
