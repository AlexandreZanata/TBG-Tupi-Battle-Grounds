//! The "Crônicas da Fronteira" journal (`ADR-0067` §7, C-J01): opened with the configurable key
//! (default T) or closed with Esc, it lists the campaign chapters, quests by state, the contract
//! board and trust with titles. Its nodes spawn on open and despawn on close (F8); an open journal
//! repaints only when the journal, the selection, the language or a countdown minute changed.

mod detail;
pub(in crate::game) mod model;
#[cfg(test)]
mod tests;
mod trust;
mod view;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::ChronicleAction;

use super::{
    catalog::{catalog, text},
    clock::ServerClock,
    npcs::NpcDirectory,
    outbox::ChronicleOutbox,
    state::Chronicles,
};
use crate::game::{
    GameFrame,
    city::ServiceContext,
    counter_kit::Ui,
    hud,
    hunter_bag::HunterBagState,
    i18n::{self, Locale},
    lawless_ui::LawlessUiState,
    map::TacticalMap,
    outfit::OutfitUi,
    roster::RosterState,
    settings::SettingsState,
    stable::StableUiState,
};
use model::Tab;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum JournalButton {
    Tab(Tab),
    /// Index into the catalog's quests.
    Quest(usize),
    Track,
    Untrack,
    Abandon,
    Accept,
    Claim,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    tab: Tab,
    selected: Option<usize>,
    epoch: u32,
    locale: Locale,
    /// The countdown minute, while a tab shows contract periods.
    minute: Option<u64>,
    refused: Option<&'static str>,
}

#[derive(Resource, Default)]
pub(in crate::game) struct JournalUi {
    pub open: bool,
    tab: Tab,
    /// Index into the catalog's quests.
    selected: Option<usize>,
    acted: bool,
    root: Option<Entity>,
    shown: Option<Shown>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Blocking<'w> {
    settings: Res<'w, SettingsState>,
    services: Res<'w, ServiceContext>,
    bag: Res<'w, HunterBagState>,
    outfit: Res<'w, OutfitUi>,
    stable: Res<'w, StableUiState>,
    roster: Res<'w, RosterState>,
    map: Res<'w, TacticalMap>,
    help: Res<'w, hud::ControlsHelpOpen>,
    lawless: Res<'w, LawlessUiState>,
}

impl Blocking<'_> {
    /// Another interface owns the keys: the journal neither opens nor stays open over it.
    fn other(&self) -> bool {
        self.settings.open
            || self.services.open
            || self.bag.open
            || self.outfit.open
            || self.stable.open
            || self.roster.open
            || self.map.open
            || self.help.0
            || self.lawless.captures_input()
    }
}

/// Open and close the journal; ask for the whole journal when it opens.
pub(super) fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    blocking: Blocking,
    mut state: ResMut<JournalUi>,
    mut outbox: ResMut<ChronicleOutbox>,
) {
    let key = blocking.settings.chronicles.journal_key.code();
    let live = frame.status == crate::game::ClientStatus::Active;
    let open = if !live || blocking.other() {
        false
    } else if window.focused && !blocking.lawless.typing() && keys.just_pressed(key) {
        !state.open
    } else if state.open && keys.just_pressed(KeyCode::Escape) {
        false
    } else {
        state.open
    };
    if open != state.open {
        state.open = open;
        state.acted = false;
        if open {
            outbox.inspect();
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Inputs<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    targets: Query<
        'w,
        's,
        (
            &'static JournalButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
}

impl Inputs<'_, '_> {
    fn pressed(&self) -> Option<JournalButton> {
        if !self.window.focused || !self.mouse.just_pressed(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            .map(|(button, ..)| *button)
    }

    fn key(&self, key: KeyCode) -> bool {
        self.window.focused && self.keys.just_pressed(key)
    }
}

/// Keyboard navigation: Tab cycles tabs, ↑/↓ moves through the listed quests.
fn navigate(input: &Inputs, state: &mut JournalUi, journal: &Chronicles) -> Option<JournalButton> {
    if input.key(KeyCode::Tab) {
        let back = input
            .keys
            .any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        return Some(JournalButton::Tab(state.tab.next(back)));
    }
    let down = input.key(KeyCode::ArrowDown);
    if !(down || input.key(KeyCode::ArrowUp)) || !state.tab.lists() {
        return None;
    }
    let rows = model::rows(catalog(), journal, state.tab);
    let list: Vec<usize> = model::quests(&rows).collect();
    if list.is_empty() {
        return None;
    }
    let at = state
        .selected
        .and_then(|s| list.iter().position(|q| *q == s));
    let next = match (at, down) {
        (None, _) => 0,
        (Some(i), true) => (i + 1) % list.len(),
        (Some(i), false) => (i + list.len() - 1) % list.len(),
    };
    Some(JournalButton::Quest(list[next]))
}

fn act(button: JournalButton, state: &mut JournalUi, outbox: &mut ChronicleOutbox) {
    let quest = state
        .selected
        .and_then(|i| catalog().quests.get(i))
        .map(|q| q.id.clone());
    let action = match (button, quest) {
        (JournalButton::Tab(tab), _) => {
            state.tab = tab;
            state.selected = None;
            return;
        }
        (JournalButton::Quest(index), _) => {
            state.selected = Some(index);
            return;
        }
        (JournalButton::Close, _) => {
            state.open = false;
            return;
        }
        (JournalButton::Untrack, _) => ChronicleAction::Track { quest: None },
        (_, None) => return,
        (JournalButton::Track, Some(q)) => ChronicleAction::Track { quest: Some(q) },
        (JournalButton::Abandon, Some(quest)) => ChronicleAction::Abandon { quest },
        (JournalButton::Accept, Some(quest)) => ChronicleAction::Accept { quest },
        (JournalButton::Claim, Some(quest)) => ChronicleAction::Claim { quest },
    };
    outbox.push(action);
    state.acted = true;
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Paint<'w, 's> {
    commands: Commands<'w, 's>,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    settings: Res<'w, SettingsState>,
    anchor: Res<'w, ServerClock>,
    time: Res<'w, Time<Real>>,
    npcs: Res<'w, NpcDirectory>,
    game: Res<'w, crate::game::GameCatalog>,
}

pub(super) fn update(
    mut paint: Paint,
    input: Inputs,
    journal: Res<Chronicles>,
    mut outbox: ResMut<ChronicleOutbox>,
    mut state: ResMut<JournalUi>,
) {
    if state.open {
        let pressed = input
            .pressed()
            .or_else(|| navigate(&input, &mut state, &journal));
        if let Some(button) = pressed {
            act(button, &mut state, &mut outbox);
        }
    }
    if !state.open {
        if let Some(root) = state.root.take() {
            paint.commands.entity(root).despawn();
        }
        state.shown = None;
        return;
    }
    if state.selected.is_none() && state.tab.lists() {
        // Open on the tracked quest, else the first listed one.
        let rows = model::rows(catalog(), &journal, state.tab);
        let tracked = journal
            .tracked
            .as_deref()
            .and_then(|id| model::quests(&rows).find(|i| catalog().quests[*i].id == id));
        state.selected = tracked.or_else(|| model::quests(&rows).next());
    }
    let locale = paint.settings.active_locale();
    let shown = Shown {
        tab: state.tab,
        selected: state.selected,
        epoch: journal.journal_epoch,
        locale,
        minute: (state.tab == Tab::Contracts || state.tab == Tab::Quests)
            .then(|| paint.anchor.now(&paint.time) / 60),
        refused: if state.acted {
            text::refusal(locale, journal.result)
        } else {
            None
        },
    };
    if state.shown.as_ref() == Some(&shown) {
        return;
    }
    let root = match state.root {
        Some(root) => {
            paint.commands.entity(root).despawn_related::<Children>();
            root
        }
        None => {
            let root = view::spawn_root(&mut paint.commands);
            state.root = Some(root);
            root
        }
    };
    let now = paint.anchor.now(&paint.time);
    let mut kit = Ui {
        cmd: &mut paint.commands,
        font: &paint.font,
        assets: &paint.assets,
        l: locale,
    };
    let context = view::Context {
        journal: &journal,
        npcs: &paint.npcs,
        game: &paint.game,
        now,
        refused: shown.refused,
        key: paint.settings.chronicles.journal_key.label(),
    };
    view::paint(&mut kit, root, &context, state.tab, state.selected);
    state.shown = Some(shown);
}
