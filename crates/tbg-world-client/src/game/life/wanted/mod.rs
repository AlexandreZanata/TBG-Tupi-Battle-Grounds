//! ECO06 wanted board at the explorer lodge (ADR-0041 §10): a page of bandits by notoriety and
//! time left, with the region last seen and whether they are online, never a position. Pages
//! are asked through the life lane.

mod layout;

use std::sync::Arc;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::{LifeAction, WantedView};

use super::lane::{self, LifeLane, Origin};
use crate::game::{GameCatalog, GameFrame, Link, Session, city, hunter_bag, i18n};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum WantedButton {
    Page(u8),
}

#[derive(Clone, PartialEq)]
struct Shown {
    /// Held, not addressed: a freed page's address may come back for the next one.
    view: Option<Arc<WantedView>>,
    pending: bool,
    serial: u64,
    locale: i18n::Locale,
}

#[derive(Resource, Default)]
pub(in crate::game) struct WantedUi {
    pub open: bool,
    /// The page asked for since arriving; `None` until the first request went out.
    asked: Option<u8>,
    /// The lane's answer count at the latest request: an older refusal is not shown.
    arrived: u64,
    shown: Option<Shown>,
}

#[derive(Component)]
pub(super) struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<WantedUi>();
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
        GlobalZIndex(33),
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
pub(super) struct Controls<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    city: Res<'w, city::ServiceContext>,
    settings: Res<'w, crate::game::settings::SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static WantedButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

impl Controls<'_, '_> {
    fn pressed(&self) -> Option<WantedButton> {
        if !self.window.focused || !self.mouse.just_pressed(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            .map(|(button, ..)| *button)
    }
}

/// The page a press asks for, kept inside the board.
pub(super) fn turn(view: Option<&WantedView>, button: WantedButton) -> Option<u8> {
    let WantedButton::Page(page) = button;
    let pages = view.map_or(1, |v| v.pages.max(1));
    (page < pages).then_some(page)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut lane: ResMut<LifeLane>,
    mut state: ResMut<WantedUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let open = ui.city.handler(&game) == city::Handler::Wanted;
    if open != state.open {
        state.open = open;
        state.asked = None;
        state.arrived = lane.serial;
    }
    let page = if state.open && state.asked.is_none() {
        Some(0)
    } else if state.open {
        ui.pressed().and_then(|b| turn(frame.wanted.as_deref(), b))
    } else {
        None
    };
    if state.open {
        ui.bag.open = false;
    }
    if let Some(page) = page {
        let parts = (&mut *session, &mut *link, &*game);
        let action = LifeAction::Wanted { page };
        if lane::request(&mut lane, parts, &frame, Origin::Wanted, action) {
            state.asked = Some(page);
            state.arrived = lane.serial;
        }
    }
    let shown = state.open.then(|| Shown {
        view: frame.wanted.clone(),
        pending: lane.busy(),
        serial: lane.serial,
        locale: ui.settings.active_locale(),
    });
    if shown == state.shown {
        return;
    }
    commands.entity(*ui.root).despawn_related::<Children>();
    if let Some(shown) = &shown {
        let refused = (lane.serial != state.arrived)
            .then(|| lane.answer_for(Origin::Wanted))
            .flatten();
        let mut kit = crate::game::counter_kit::Ui {
            cmd: &mut commands,
            font: &ui.font,
            assets: &ui.assets,
            l: shown.locale,
        };
        let board = layout::Board {
            view: frame.wanted.as_deref(),
            pending: shown.pending,
            refused,
            palette: frame.nameplate_palette(),
        };
        layout::paint(&mut kit, *ui.root, &board, &game, &ui.city);
    }
    state.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0041_paging_stays_inside_the_board() {
        let view = WantedView {
            epoch: 1,
            page: 0,
            pages: 3,
            rows: Vec::new(),
        };
        assert_eq!(turn(Some(&view), WantedButton::Page(2)), Some(2));
        assert_eq!(turn(Some(&view), WantedButton::Page(3)), None);
        assert_eq!(turn(None, WantedButton::Page(0)), Some(0));
    }
}
