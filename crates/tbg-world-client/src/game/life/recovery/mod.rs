//! ECO06 Recuperação tab at Casa da Montaria and at the Botica: both bodies' health and
//! cooldowns from the life view, the free recovery of a fallen dinosaur (stable only), the
//! healing consumables in the bag, and the loot of fights the explorer won. Every request
//! goes through the life lane at the view's revision.

mod layout;

use std::sync::Arc;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::{LifeAction, LifeView};

use super::{
    bag::{Remedy, remedies},
    lane::{self, LifeLane, Origin},
};
use crate::game::{GameCatalog, GameFrame, Link, Session, city, hunter_bag, i18n};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum RecoveryButton {
    /// Stand this fallen dinosaur up at the stable.
    Recover(u64),
    /// Use the consumable in this bag slot on the explorer (0) or this dinosaur.
    Consume {
        slot: u8,
        mount: u64,
    },
    Claim(u64),
}

impl RecoveryButton {
    fn action(self) -> (Origin, LifeAction) {
        match self {
            Self::Recover(mount) => (Origin::Recovery, LifeAction::RecoverMount { mount }),
            Self::Consume { slot, mount } => {
                (Origin::Recovery, LifeAction::Consume { slot, mount })
            }
            Self::Claim(loot) => (Origin::Loot, LifeAction::ClaimLoot { loot }),
        }
    }
}

/// Everything the panel is drawn from; a change repaints it.
#[derive(Clone, PartialEq)]
struct Shown {
    stable: bool,
    /// Held, not addressed: a freed view's address may come back for the next one.
    view: Option<Arc<LifeView>>,
    remedies: Vec<Remedy>,
    pending: bool,
    serial: u64,
    locale: i18n::Locale,
}

#[derive(Resource, Default)]
pub(in crate::game) struct RecoveryUi {
    pub open: bool,
    /// Asked for a fresh view since arriving.
    asked: bool,
    /// The lane's answer count at arrival or the latest request: older answers are not shown.
    arrived: u64,
    shown: Option<Shown>,
}

#[derive(Component)]
pub(super) struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<RecoveryUi>();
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
            &'static RecoveryButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

impl Controls<'_, '_> {
    fn pressed(&self) -> Option<RecoveryButton> {
        if !self.window.focused || !self.mouse.just_pressed(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            .map(|(button, ..)| *button)
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut lane: ResMut<LifeLane>,
    mut state: ResMut<RecoveryUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let open = ui.city.handler(&game) == city::Handler::Recovery;
    if open != state.open {
        state.open = open;
        state.asked = false;
        state.arrived = lane.serial;
    }
    // Ask on arrival: the timers and health shown are the authority's, never a cached view.
    if state.open && !state.asked {
        let parts = (&mut *session, &mut *link, &*game);
        state.asked = lane::request(
            &mut lane,
            parts,
            &frame,
            Origin::Recovery,
            LifeAction::Inspect,
        );
    }
    if state.open {
        ui.bag.open = false;
        if let Some(button) = ui.pressed().filter(|_| !lane.busy()) {
            let (origin, action) = button.action();
            let parts = (&mut *session, &mut *link, &*game);
            if lane::request(&mut lane, parts, &frame, origin, action) {
                state.arrived = lane.serial;
            }
        }
    }
    let shown = state.open.then(|| Shown {
        stable: ui.city.near_stable(&game),
        view: frame.life.clone(),
        remedies: remedies(frame.inventory.as_ref(), frame.vault.as_deref()),
        pending: lane.busy(),
        serial: lane.serial,
        locale: ui.settings.active_locale(),
    });
    if shown == state.shown {
        return;
    }
    commands.entity(*ui.root).despawn_related::<Children>();
    if let Some(shown) = &shown {
        let answer = (lane.serial != state.arrived)
            .then(|| lane.answer_for(Origin::Recovery))
            .flatten();
        let mut kit = crate::game::counter_kit::Ui {
            cmd: &mut commands,
            font: &ui.font,
            assets: &ui.assets,
            l: shown.locale,
        };
        let page = layout::Page {
            stable: shown.stable,
            view: frame.life.as_deref(),
            remedies: &shown.remedies,
            pending: shown.pending,
            answer,
        };
        layout::paint(&mut kit, *ui.root, &page, &game, &ui.city);
    }
    state.shown = shown;
}

/// The dinosaurs a mount remedy may be used on: standing ones, the selected first.
pub(super) fn standing_mounts(
    view: &LifeView,
) -> impl Iterator<Item = &tbg_world_protocol::MountLife> {
    let active = view.active_mount;
    let selected = view.mounts.iter().filter(move |m| m.instance == active);
    let others = view.mounts.iter().filter(move |m| m.instance != active);
    selected.chain(others).filter(|m| !m.incapacitated)
}
