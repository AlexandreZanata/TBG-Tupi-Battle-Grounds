//! Ancestral Arena presentation (`ADR-0070`): the arena counter panel at the Arena Master and
//! the Duel Organizer, and a compact status chip while the explorer is in an arena region.
//! Both only send intentions; the authority answers every request with a fresh view.

mod crowd;
mod figures;
mod hud;
mod panel;
mod text;

use std::sync::Arc;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::{ArenaAction, ArenaView};

use crate::game::{
    GameCatalog, GameFrame, Link, Session, city, counter_kit::Ui, hunter_bag, i18n, send,
    settings::SettingsState,
};

/// Every press on the panel or the chip names one arena intention.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum ArenaButton {
    Enter,
    Leave,
    Invites(bool),
    Refresh,
    Accept(u32),
    Dismiss(u32),
    Challenge { character_id: u64, group: bool },
}

impl ArenaButton {
    const fn action(self) -> ArenaAction {
        match self {
            Self::Enter => ArenaAction::Enter,
            Self::Leave => ArenaAction::Leave,
            Self::Invites(accepting) => ArenaAction::SetInvites { accepting },
            Self::Refresh => ArenaAction::Inspect,
            Self::Accept(invite) => ArenaAction::Accept { invite },
            Self::Dismiss(invite) => ArenaAction::Dismiss { invite },
            Self::Challenge {
                character_id,
                group,
            } => ArenaAction::Invite {
                character_id,
                group,
            },
        }
    }
}

/// What the chip shows; repainted only when it changes.
#[derive(Clone, PartialEq)]
struct Shown {
    view: Option<Arc<ArenaView>>,
    locale: i18n::Locale,
    near_field: bool,
}

#[derive(Resource, Default)]
pub(in crate::game) struct ArenaUi {
    pub open: bool,
    asked: bool,
    panel: Option<Shown>,
    chip: Option<Shown>,
}

#[derive(Component)]
struct PanelRoot;

#[derive(Component)]
struct ChipRoot;

pub(super) struct ArenaUiPlugin;

impl Plugin for ArenaUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArenaUi>()
            .add_systems(Startup, setup)
            .add_systems(Update, (update, crowd::update));
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        PanelRoot,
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
    commands.spawn((
        ChipRoot,
        crate::game::map::GameplayHud,
        GlobalZIndex(31),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            top: px(64),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

#[derive(bevy::ecs::system::SystemParam)]
struct Controls<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    city: Res<'w, city::ServiceContext>,
    settings: Res<'w, SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static ArenaButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    panel: Single<'w, 's, Entity, With<PanelRoot>>,
    chip: Single<'w, 's, Entity, With<ChipRoot>>,
}

impl Controls<'_, '_> {
    fn pressed(&self) -> Option<ArenaButton> {
        if !self.window.focused || !self.mouse.just_pressed(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            .map(|(button, ..)| *button)
    }
}

/// Whether the local explorer stands within the arena's entry margin of the field (where
/// `Enter` is accepted) without being on it.
fn near_field(frame: &GameFrame, game: &GameCatalog) -> bool {
    let Some(arena) = frame
        .region_id
        .and_then(|id| game.0.region_by_id(id))
        .and_then(|r| r.arena())
    else {
        return false;
    };
    let Some(me) = frame.entities.iter().find(|e| e.local) else {
        return false;
    };
    let at = tbg_world_core::Position::new(me.x_cm as i32, me.z_cm as i32);
    let field = arena.field();
    !field.contains(at) && field.contains_with_margin(at, arena.tuning().entry_margin_cm())
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<ArenaUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let open = ui.city.handler(&game) == city::Handler::Arena;
    if open != state.open {
        state.open = open;
        state.asked = false;
    }
    if state.open {
        ui.bag.open = false;
    }
    let in_arena = frame.arena.is_some();
    let action = if state.open && !state.asked {
        state.asked = true;
        Some(ArenaAction::Inspect)
    } else if state.open || in_arena {
        ui.pressed().map(ArenaButton::action)
    } else {
        None
    };
    if let Some(action) = action
        && let Some(conn) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_arena(action, now) {
            send(&mut session.sync, &game.0, conn, &msg, now);
        }
    }
    let locale = ui.settings.active_locale();
    let panel = state.open.then(|| Shown {
        view: frame.arena.clone(),
        locale,
        near_field: false,
    });
    if panel != state.panel {
        commands.entity(*ui.panel).despawn_related::<Children>();
        if let Some(shown) = &panel {
            let mut kit = Ui {
                cmd: &mut commands,
                font: &ui.font,
                assets: &ui.assets,
                l: shown.locale,
            };
            panel::paint(&mut kit, *ui.panel, shown.view.as_deref(), &game, &ui.city);
        }
        state.panel = panel;
    }
    let chip = (in_arena && !state.open).then(|| Shown {
        view: frame.arena.clone(),
        locale,
        near_field: near_field(&frame, &game),
    });
    if chip != state.chip {
        commands.entity(*ui.chip).despawn_related::<Children>();
        if let Some(shown) = &chip
            && let Some(view) = shown.view.as_deref()
        {
            let mut kit = Ui {
                cmd: &mut commands,
                font: &ui.font,
                assets: &ui.assets,
                l: shown.locale,
            };
            hud::paint(&mut kit, *ui.chip, view, shown.near_field);
        }
        state.chip = chip;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0070_every_button_names_exactly_one_intention() {
        assert_eq!(ArenaButton::Enter.action(), ArenaAction::Enter);
        assert_eq!(ArenaButton::Leave.action(), ArenaAction::Leave);
        assert_eq!(
            ArenaButton::Invites(false).action(),
            ArenaAction::SetInvites { accepting: false }
        );
        assert_eq!(
            ArenaButton::Challenge {
                character_id: 7,
                group: true
            }
            .action(),
            ArenaAction::Invite {
                character_id: 7,
                group: true
            }
        );
        assert_eq!(
            ArenaButton::Dismiss(3).action(),
            ArenaAction::Dismiss { invite: 3 }
        );
    }
}
