//! The update notice: a full-screen panel that tells the player the game has to be updated, in the
//! launcher (a newer release exists) and in the running game (the server refused this version).
//!
//! It is in the UI tree only while it is open (`docs/perf/RULES.md`, F8). Its main button is the
//! updater's own control, so the three steps (check, download, restart) run in one place.

mod live;
mod text;
mod view;

use super::Captions;
use crate::game::{i18n::UiFont, settings::SettingsState};
use bevy::{prelude::*, ui::RelativeCursorPosition};

/// Why the panel is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Notice {
    #[default]
    Closed,
    /// The launcher found a newer release; the player may turn it away for this launch.
    Available,
    /// The server refused this version; nothing else works until the player updates.
    Required,
}

#[derive(Resource, Default)]
pub(crate) struct Gate {
    notice: Notice,
    /// The player turned the offer away; it stays closed until the next launch.
    dismissed: bool,
    /// The game restarts into itself, the launcher into the launcher.
    in_game: bool,
    /// The panel wants the updater to look for a release.
    check: bool,
}

impl Gate {
    /// The launcher looks for a release on its first frame; the game waits for a refusal.
    pub(super) fn new(in_game: bool) -> Self {
        Self {
            in_game,
            check: !in_game,
            ..default()
        }
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(in_game: bool) -> Self {
        Self::new(in_game)
    }

    pub(crate) fn is_open(&self) -> bool {
        self.notice != Notice::Closed
    }

    pub(crate) fn is_required(&self) -> bool {
        self.notice == Notice::Required
    }

    /// The server refused this version: block the screen and look for the release that fixes it.
    pub(crate) fn require(&mut self) {
        if self.notice != Notice::Required {
            self.notice = Notice::Required;
            self.check = true;
        }
    }

    /// The connection recovered, so the refusal no longer holds.
    pub(crate) fn release(&mut self) {
        if self.notice == Notice::Required {
            self.notice = Notice::Closed;
        }
    }

    /// A release newer than this copy exists. Only the launcher offers, and only until the
    /// player turns it away.
    pub(super) fn offer(&mut self) {
        if self.notice == Notice::Closed && !self.dismissed && !self.in_game {
            self.notice = Notice::Available;
        }
    }

    pub(super) fn dismiss(&mut self) {
        if self.notice == Notice::Available {
            self.notice = Notice::Closed;
            self.dismissed = true;
        }
    }

    pub(super) fn in_game(&self) -> bool {
        self.in_game
    }

    pub(super) fn wants_check(&self) -> bool {
        self.check
    }

    pub(super) fn checked(&mut self) {
        self.check = false;
    }
}

/// Enter pressed while the panel is open: the same as a click on its main button.
#[derive(Message)]
pub(super) struct GateActivation;

#[derive(Component)]
struct Overlay(Notice);

#[derive(Component)]
struct Secondary;

fn open(gate: Res<Gate>) -> bool {
    gate.is_open()
}

pub(super) fn install(app: &mut App, in_game: bool) {
    app.insert_resource(Gate::new(in_game))
        .add_message::<GateActivation>()
        .add_systems(Startup, view::preload)
        .add_systems(
            Update,
            sync.run_if(resource_changed::<Gate>).before(Captions),
        )
        .add_systems(
            Update,
            (
                keys,
                secondary,
                live::refresh,
                live::progress,
                live::spin,
                live::hover,
            )
                .run_if(open)
                .before(Captions),
        );
}

/// Spawns the panel when it opens and despawns it when it closes or changes reason.
fn sync(
    mut commands: Commands,
    gate: Res<Gate>,
    art: Res<view::Art>,
    font: Res<UiFont>,
    settings: Res<SettingsState>,
    overlay: Query<(Entity, &Overlay)>,
) {
    let wanted = gate.notice;
    for (entity, shown) in &overlay {
        if shown.0 != wanted {
            commands.entity(entity).despawn();
        }
    }
    if wanted != Notice::Closed && !overlay.iter().any(|(_, shown)| shown.0 == wanted) {
        view::spawn(&mut commands, &art, &font, settings.active_locale(), wanted);
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut gate: ResMut<Gate>,
    mut activate: MessageWriter<GateActivation>,
) {
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
        activate.write(GateActivation);
    }
    if keys.just_pressed(KeyCode::Escape) && gate.notice == Notice::Available {
        gate.dismiss();
    }
}

/// "Not now" closes an offer; on a required update the same place quits the game.
fn secondary(
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<&RelativeCursorPosition, With<Secondary>>,
    mut gate: ResMut<Gate>,
    mut exit: MessageWriter<AppExit>,
) {
    if !mouse.just_pressed(MouseButton::Left) || !buttons.iter().any(|c| c.cursor_over()) {
        return;
    }
    if gate.is_required() {
        exit.write(AppExit::Success);
    } else {
        gate.dismiss();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::i18n::UiFont;
    use bevy::ecs::system::RunSystemOnce;

    fn world(in_game: bool) -> World {
        let mut world = World::new();
        world.insert_resource(Gate::new(in_game));
        world.insert_resource(UiFont(default()));
        world.insert_resource(SettingsState::default());
        world.insert_resource(view::Art::default());
        world
    }

    fn overlays(world: &mut World) -> usize {
        world.query::<&Overlay>().iter(world).count()
    }

    /// F8: the closed panel is not in the tree.
    #[test]
    fn the_panel_is_in_the_tree_only_while_it_is_open() {
        let mut world = world(true);
        world.run_system_once(sync).unwrap();
        assert_eq!(overlays(&mut world), 0);

        world.resource_mut::<Gate>().require();
        world.run_system_once(sync).unwrap();
        world.run_system_once(sync).unwrap();
        assert_eq!(overlays(&mut world), 1);

        world.resource_mut::<Gate>().release();
        world.run_system_once(sync).unwrap();
        assert_eq!(overlays(&mut world), 0);
        assert_eq!(
            world.query::<&Node>().iter(&world).count(),
            0,
            "no node of the closed panel stays behind"
        );
    }

    #[test]
    fn the_panel_is_rebuilt_when_its_reason_changes() {
        let mut world = world(false);
        world.resource_mut::<Gate>().offer();
        world.run_system_once(sync).unwrap();
        world.resource_mut::<Gate>().require();
        world.run_system_once(sync).unwrap();
        world.run_system_once(sync).unwrap();
        let reasons: Vec<_> = world
            .query::<&Overlay>()
            .iter(&world)
            .map(|o| o.0)
            .collect();
        assert_eq!(reasons, [Notice::Required]);
    }

    #[test]
    fn a_required_update_cannot_be_dismissed_and_an_offer_stays_dismissed() {
        let mut gate = Gate::new(true);
        gate.require();
        gate.dismiss();
        assert!(gate.is_required(), "the refusal cannot be turned away");

        let mut gate = Gate::new(false);
        gate.offer();
        assert!(gate.is_open());
        gate.dismiss();
        gate.offer();
        assert!(
            !gate.is_open(),
            "a dismissed offer does not come back this launch"
        );
    }

    #[test]
    fn only_the_launcher_offers_and_only_the_game_requires_a_check() {
        let mut game = Gate::new(true);
        game.offer();
        assert!(
            !game.is_open(),
            "settings finding a release does not block the game"
        );
        assert!(!game.wants_check());
        game.require();
        assert!(game.wants_check());

        assert!(
            Gate::new(false).wants_check(),
            "the launcher looks on its first frame"
        );
    }

    #[test]
    fn recovering_the_connection_closes_only_the_refusal() {
        let mut gate = Gate::new(false);
        gate.offer();
        gate.release();
        assert!(gate.is_open(), "an offer is not a refusal");
        let mut gate = Gate::new(true);
        gate.require();
        gate.release();
        assert!(!gate.is_open());
    }
}
