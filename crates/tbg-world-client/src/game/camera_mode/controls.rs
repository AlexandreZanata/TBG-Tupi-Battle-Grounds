//! Relative pointer capture and reticle selection through the existing combat intention path.

use super::{CameraMode, Look, scene};
use crate::game::{
    self, ClientStatus, GameCatalog, GameFrame, Link, Session, settings::SettingsState,
};
use bevy::{
    ecs::system::SystemParam,
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

#[derive(SystemParam)]
pub(super) struct Panels<'w> {
    bag: Res<'w, game::hunter_bag::HunterBagState>,
    stable: Res<'w, game::stable::StableUiState>,
    roster: Res<'w, game::roster::RosterState>,
    map: Res<'w, game::map::TacticalMap>,
    expansion: Option<Res<'w, game::expansion::Panel>>,
    trader: Res<'w, game::farmers::InteractionState>,
    help: Res<'w, game::hud::ControlsHelpOpen>,
}
#[derive(PartialEq, Eq, Debug)]
enum Pointer {
    Free,
    Acquire,
    Captured,
}
fn pointer(captured: bool, blocked: bool, engage: bool) -> Pointer {
    if blocked {
        Pointer::Free
    } else if captured {
        Pointer::Captured
    } else if engage {
        Pointer::Acquire
    } else {
        Pointer::Free
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    frame: Res<GameFrame>,
    panels: Panels,
    mut prefs: ResMut<SettingsState>,
    mut window: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut look: ResMut<Look>,
    hover: Query<(&RelativeCursorPosition, &ComputedNode, &InheritedVisibility)>,
    mut orders: ResMut<game::orders::Orders>,
) {
    let (window, cursor) = &mut *window;
    let panel = prefs.open
        || panels.bag.open
        || panels.stable.open
        || panels.roster.open
        || panels.map.open
        || panels.trader.open
        || panels
            .expansion
            .as_ref()
            .is_some_and(|panel| panel.captures_input())
        || panels.help.0;
    let toggle = keys.just_pressed(KeyCode::KeyV)
        && !panel
        && window.focused
        && frame.status == ClientStatus::Active;
    if toggle {
        prefs.camera.toggle();
        game::settings::storage::save(&prefs);
    }
    let first =
        prefs.camera.mode == CameraMode::FirstPerson && frame.entities.iter().any(|e| e.local);
    if first && !look.first {
        let yaw = frame
            .entities
            .iter()
            .find(|e| e.local)
            .map_or(0., |e| e.facing_radians)
            + std::f32::consts::PI;
        look.yaw = yaw;
        look.desired_yaw = yaw;
        look.pitch = -0.055;
        look.desired_pitch = look.pitch;
        orders.cancel();
    }
    look.first = first;
    let opening = keys.any_just_pressed([
        KeyCode::KeyB,
        KeyCode::KeyO,
        KeyCode::KeyM,
        KeyCode::KeyJ,
        KeyCode::KeyH,
        KeyCode::KeyG,
        KeyCode::F6,
        KeyCode::Escape,
    ]);
    let pressed = mouse.just_pressed(MouseButton::Left);
    let over = pressed
        && !look.captured
        && hover
            .iter()
            .any(|(c, n, v)| !n.is_empty() && v.get() && c.cursor_over());
    let state = pointer(
        look.captured && cursor.grab_mode != CursorGrabMode::None,
        !first || panel || opening || !window.focused || frame.status != ClientStatus::Active,
        (pressed && !over) || toggle,
    );
    look.fire = false;
    match state {
        Pointer::Free => {
            look.captured = false;
            if cursor.grab_mode != CursorGrabMode::None {
                cursor.grab_mode = CursorGrabMode::None;
            }
            if !cursor.visible {
                cursor.visible = true;
            }
        }
        Pointer::Acquire => {
            let mid = Vec2::new(window.width(), window.height()) * 0.5;
            window.set_cursor_position(Some(mid));
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
            look.captured = true;
        }
        Pointer::Captured => {
            let tune = prefs.camera;
            let s = tune.sensitivity_deg.to_radians();
            look.desired_yaw -= motion.delta.x * s;
            look.desired_pitch = (look.desired_pitch - motion.delta.y * s).clamp(
                -tune.pitch_down_deg.to_radians(),
                tune.pitch_up_deg.to_radians(),
            );
            let gain = if tune.smoothing_ms <= 0.1 {
                1.
            } else {
                1. - (-1000. * time.delta_secs() / tune.smoothing_ms).exp()
            };
            look.yaw += (look.desired_yaw - look.yaw) * gain;
            look.pitch += (look.desired_pitch - look.pitch) * gain;
            look.fire = pressed || keys.just_pressed(KeyCode::Space);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fire(
    look: Res<Look>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    cam: Single<(&Camera, &GlobalTransform), With<scene::WorldCamera>>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    if !look.captured || !look.first {
        return;
    }
    let Some((camera, tf, mid)) = cam
        .0
        .logical_viewport_rect()
        .map(|rect| (cam.0, cam.1, rect.center()))
    else {
        return;
    };
    let now = session.clock.elapsed();
    let selected = scene::pointer_target(&frame, &catalog, camera, tf, mid).map(|(key, _)| key);
    if session.sync.target() != selected {
        session
            .sync
            .select_pointer_target(&catalog.0, selected, now);
    }
    if look.fire
        && selected.is_some()
        && session.sync.target() == selected
        && let Some(shot) = session.sync.prepare_shoot(now)
        && let Some(conn) = link.0.as_mut()
    {
        game::send(&mut session.sync, &catalog.0, conn, &shot, now);
    }
}
#[derive(Component)]
pub(super) struct Reticle;
pub(super) fn reticle(mut commands: Commands) {
    commands.spawn((
        Reticle,
        FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50),
            top: percent(50),
            width: px(5),
            height: px(5),
            margin: UiRect {
                left: px(-2.5),
                top: px(-2.5),
                ..default()
            },
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(3)),
            ..default()
        },
        BorderColor::all(Color::srgba(0.08, 0.1, 0.08, 0.9)),
        BackgroundColor(Color::srgb(0.97, 0.91, 0.76)),
        GlobalZIndex(2),
        Visibility::Hidden,
    ));
}
pub(super) fn show_reticle(look: Res<Look>, mut v: Single<&mut Visibility, With<Reticle>>) {
    v.set_if_neq(if look.first && look.captured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn acquiring_or_leaving_a_menu_never_fires() {
        assert_eq!(pointer(false, false, true), Pointer::Acquire);
        assert_eq!(pointer(true, true, true), Pointer::Free);
        assert_eq!(pointer(false, false, false), Pointer::Free);
        assert_eq!(pointer(true, false, true), Pointer::Captured);
    }
}
