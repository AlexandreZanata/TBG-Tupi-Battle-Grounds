//! The reusable NPC dialogue (`ADR-0067` §7, C-D01): opens on the `quests` tab of a city counter,
//! speaks the catalog line for each quest's state and turns Accept / Complete / Deliver into
//! intentions. Opening any counter whose NPC has Chronicles business reports a `Talk`. Nodes exist
//! only while the dialogue is open (F8) and repaint only when what they show changed.

pub(in crate::game) mod model;
#[cfg(test)]
mod tests;
mod view;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::ChronicleAction;

use super::{
    catalog::{catalog, text},
    npc_looks,
    npcs::NpcDirectory,
    outbox::ChronicleOutbox,
    state::Chronicles,
};
use crate::game::{
    GameCatalog, city,
    counter_kit::Ui,
    hunter_bag::HunterBagState,
    i18n::{self, Locale},
    lawless_ui::LawlessUiState,
    settings::SettingsState,
};

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum DialogueButton {
    Select(usize),
    Accept,
    Claim,
    Deliver,
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    npc: String,
    selected: usize,
    epoch: u32,
    locale: Locale,
    refused: Option<&'static str>,
    margin: f32,
}

#[derive(Resource, Default)]
pub(in crate::game) struct DialogueUi {
    /// The NPC whose dialogue is open.
    pub npc: Option<String>,
    selected: usize,
    /// An action left this dialogue: the next refusal belongs to it.
    acted: bool,
    shown: Option<Shown>,
}

impl DialogueUi {
    pub(in crate::game) fn open(&self) -> bool {
        self.npc.is_some()
    }
}

#[derive(Component)]
pub(super) struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
        GlobalZIndex(34),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    ));
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Inputs<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    lawless: Res<'w, LawlessUiState>,
    targets: Query<
        'w,
        's,
        (
            &'static DialogueButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
}

impl Inputs<'_, '_> {
    fn pressed(&self) -> Option<DialogueButton> {
        if !self.window.focused || !self.mouse.just_pressed(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            .map(|(button, ..)| *button)
    }

    fn key(&self, key: KeyCode) -> bool {
        self.window.focused && !self.lawless.typing() && self.keys.just_pressed(key)
    }
}

/// The intention a button asks for, given the quest it applies to and the NPC spoken to.
fn intent(button: DialogueButton, quest: &str, npc: &str) -> Option<ChronicleAction> {
    Some(match button {
        DialogueButton::Accept => ChronicleAction::Accept {
            quest: quest.to_owned(),
        },
        DialogueButton::Claim => ChronicleAction::Claim {
            quest: quest.to_owned(),
        },
        DialogueButton::Deliver => ChronicleAction::Deliver {
            npc: npc.to_owned(),
        },
        DialogueButton::Select(_) => return None,
    })
}

/// Report a conversation on the rising edge of any counter whose NPC has Chronicles business.
pub(super) fn talk_on_open(
    city: Res<city::ServiceContext>,
    npcs: Res<NpcDirectory>,
    journal: Res<Chronicles>,
    mut outbox: ResMut<ChronicleOutbox>,
    mut was_open: Local<Option<(tbg_world_core::RegionId, usize)>>,
) {
    let counter = city.counter().filter(|_| city.open);
    if *was_open == counter {
        return;
    }
    *was_open = counter;
    let Some(npc) = counter.and_then(|(region, service)| npcs.at_counter(region, service)) else {
        return;
    };
    if journal.known && model::talks(catalog(), &journal, &npc.id) {
        outbox.push(ChronicleAction::Talk {
            npc: npc.id.clone(),
        });
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Paint<'w, 's> {
    commands: Commands<'w, 's>,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    settings: Res<'w, SettingsState>,
    root: Single<'w, 's, Entity, With<Root>>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut paint: Paint,
    input: Inputs,
    game: Res<GameCatalog>,
    city: Res<city::ServiceContext>,
    npcs: Res<NpcDirectory>,
    journal: Res<Chronicles>,
    mut bag: ResMut<HunterBagState>,
    mut outbox: ResMut<ChronicleOutbox>,
    mut state: ResMut<DialogueUi>,
) {
    let npc = (city.handler(&game) == city::Handler::Quests)
        .then(|| city.counter())
        .flatten()
        .and_then(|(region, service)| npcs.at_counter(region, service));
    let id = npc.map(|n| n.id.clone());
    if id != state.npc {
        state.npc = id;
        state.selected = 0;
        state.acted = false;
    }
    let shown = npc.map(|npc| {
        if bag.open {
            bag.open = false;
        }
        let entries = model::entries(catalog(), &journal, &npc.id);
        let count = entries.len();
        if count > 0 {
            if input.key(KeyCode::ArrowDown) {
                state.selected = (state.selected + 1) % count;
            } else if input.key(KeyCode::ArrowUp) {
                state.selected = (state.selected + count - 1) % count;
            }
        }
        state.selected = state.selected.min(count.saturating_sub(1));
        let entry = entries.get(state.selected);
        let pressed = input.pressed().or_else(|| {
            input
                .key(KeyCode::Enter)
                .then(|| entry.and_then(|e| e.actions.primary()))
                .flatten()
                .map(|p| match p {
                    model::Primary::Accept => DialogueButton::Accept,
                    model::Primary::Claim => DialogueButton::Claim,
                    model::Primary::Deliver => DialogueButton::Deliver,
                })
        });
        match pressed {
            Some(DialogueButton::Select(i)) if i < count => state.selected = i,
            Some(button) => {
                if let Some(action) = entry.and_then(|e| intent(button, &e.quest.id, &npc.id)) {
                    outbox.push(action);
                    state.acted = true;
                }
            }
            None => {}
        }
        let locale = paint.settings.active_locale();
        Shown {
            npc: npc.id.clone(),
            selected: state.selected,
            epoch: journal.journal_epoch,
            locale,
            refused: if state.acted {
                text::refusal(locale, journal.result)
            } else {
                None
            },
            margin: if city.tab_count(&game) > 1 { 68. } else { 0. },
        }
    });
    if shown == state.shown {
        return;
    }
    let root = *paint.root;
    paint.commands.entity(root).despawn_related::<Children>();
    if let (Some(shown), Some(npc)) = (&shown, npc) {
        let entries = model::entries(catalog(), &journal, &npc.id);
        let speaker = view::Speaker {
            npc,
            trust: journal.trust_of(&npc.id),
            custom_look: npc_looks::look(&npc.id).is_some(),
        };
        let mut kit = Ui {
            cmd: &mut paint.commands,
            font: &paint.font,
            assets: &paint.assets,
            l: shown.locale,
        };
        view::paint(
            &mut kit,
            root,
            &speaker,
            &entries,
            shown.selected,
            (shown.margin, shown.refused),
        );
    }
    state.shown = shown;
}
