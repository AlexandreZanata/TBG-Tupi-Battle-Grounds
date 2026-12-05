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
    services: Res<'w, game::city::ServiceContext>,
    stable: Res<'w, game::stable::StableUiState>,
    roster: Res<'w, game::roster::RosterState>,
    map: Res<'w, game::map::TacticalMap>,
    trader: Res<'w, game::farmers::InteractionState>,
    help: Res<'w, game::hud::ControlsHelpOpen>,
    outfit: Res<'w, game::outfit::OutfitUi>,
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
        || panels.services.open
        || panels.bag.open
        || panels.stable.open
        || panels.roster.open
        || panels.map.open
        || panels.trader.open
        || panels.help.0
        || panels.outfit.open;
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
        KeyCode::KeyI,
        KeyCode::KeyO,
        KeyCode::KeyM,
        KeyCode::KeyJ,
        KeyCode::KeyH,
        KeyCode::KeyG,
        KeyCode::F6,
        KeyCode::Escape,
    ]);
    let pressed = mouse.just_pressed(MouseButton::Left);
    let commanded = mouse.just_pressed(MouseButton::Right);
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
    look.space = false;
    look.trigger = false;
    look.command = false;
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
            look.settle = SETTLE_FRAMES;
        }
        Pointer::Captured => {
            let tune = prefs.camera;
            let s = tune.sensitivity_deg.to_radians();
            // Recentring the cursor reaches some platforms as one large motion: never a look.
            let delta = if look.settle > 0 || motion.delta.length() > MAX_LOOK_STEP_PX {
                Vec2::ZERO
            } else {
                motion.delta
            };
            look.settle = look.settle.saturating_sub(1);
            look.desired_yaw -= delta.x * s;
            look.desired_pitch = (look.desired_pitch - delta.y * s).clamp(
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
            look.space = keys.just_pressed(KeyCode::Space);
            look.fire = pressed || look.space;
            look.trigger = mouse.pressed(MouseButton::Left);
            look.command = commanded;
        }
    }
}

/// Mouse motion ignored after capture, and the largest single-frame look step accepted.
const SETTLE_FRAMES: u8 = 3;
const MAX_LOOK_STEP_PX: f32 = 900.;
/// How long a click made during the reload waits for the weapon.
const QUEUED_SHOT: std::time::Duration = std::time::Duration::from_millis(650);

/// Right click under the reticle, as in third person: auto-hunt a creature, follow a player,
/// or walk to the ground the reticle covers.
fn command(
    aimed: Option<((u64, u64), bool)>,
    (camera, tf, mid): (&Camera, &GlobalTransform, Vec2),
    session: &mut Session,
    catalog: &GameCatalog,
    orders: &mut game::orders::Orders,
) {
    let now = session.clock.elapsed();
    match aimed {
        Some((key, true)) => {
            session
                .sync
                .select_pointer_target(&catalog.0, Some(key), now);
            if session.sync.target() == Some(key) {
                orders.give(game::orders::Order::Engage(key));
            }
        }
        Some((key, false)) => {
            session.sync.clear_target();
            orders.give(game::orders::Order::Follow(key));
        }
        None => {
            if let Some(point) = game::orders::ground_point(camera, tf, mid) {
                orders.give(game::orders::Order::MoveTo(point));
                orders.marker = Some((point, now));
            }
        }
    }
}

/// First-person aim and fire. The body under the reticle becomes the target (an auto-hunt keeps
/// its own) and stays selected when the reticle leaves it. A click or a held trigger fires at
/// it; a click during the reload fires once ready; Space fires at the selected target.
#[allow(clippy::too_many_arguments)]
pub(super) fn fire(
    mut look: ResMut<Look>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    cam: Single<(&Camera, &GlobalTransform), With<scene::WorldCamera>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<game::orders::Orders>,
    mut gate: ResMut<game::life::AttackGate>,
    mut link: NonSendMut<Link>,
) {
    if !look.captured || !look.first {
        look.aimed = None;
        look.queued = None;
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
    let aimed = camera
        .viewport_to_world(tf, mid)
        .ok()
        .and_then(|ray| scene::reticle_target(&frame, &catalog, ray));
    look.aimed = aimed;
    let hunting = matches!(orders.order, game::orders::Order::Engage(_));
    if let Some((key, true)) = aimed
        && !hunting
        && session.sync.target() != Some(key)
    {
        session
            .sync
            .select_pointer_target(&catalog.0, Some(key), now);
    }
    if look.command {
        command(
            aimed,
            (camera, tf, mid),
            &mut session,
            &catalog,
            &mut orders,
        );
    }
    let aimed_creature = aimed.filter(|(_, creature)| *creature).map(|(key, _)| key);
    let wanted = if look.fire || look.trigger {
        aimed_creature.or(look.space.then(|| session.sync.target()).flatten())
    } else {
        None
    };
    if look.fire
        && let Some(key) = wanted
    {
        look.queued = Some((key, now + QUEUED_SHOT));
    }
    let queued = look
        .queued
        .filter(|(key, until)| now <= *until && session.sync.target() == Some(*key))
        .map(|(key, _)| key);
    let Some(key) = wanted.or(queued) else {
        look.queued = look.queued.filter(|(_, until)| now <= *until);
        return;
    };
    if session.sync.target() != Some(key) {
        session
            .sync
            .select_pointer_target(&catalog.0, Some(key), now);
    }
    if session.sync.target() == Some(key)
        && session.sync.attack_ready()
        && let Some(shot) = session.sync.prepare_shoot(now)
        && let Some(conn) = link.0.as_mut()
    {
        // ECO06: a first unprovoked shot at a citizen only warns (ADR-0041 §7).
        if !gate.allow(session.sync.citizen_target(&catalog.0), now) {
            look.queued = None;
            orders.cancel();
            return;
        }
        game::send(&mut session.sync, &catalog.0, conn, &shot, now);
        look.queued = None;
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
/// The reticle reads the aim: cream at rest, red over a creature, amber while auto-hunting.
pub(super) fn show_reticle(
    look: Res<Look>,
    orders: Res<game::orders::Orders>,
    reticle: Single<(&mut Visibility, &mut BackgroundColor, &mut Node), With<Reticle>>,
) {
    let (mut v, mut color, mut node) = reticle.into_inner();
    v.set_if_neq(if look.first && look.captured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    let hunting = matches!(orders.order, game::orders::Order::Engage(_));
    let (fill, size) = match look.aimed {
        Some((_, true)) => (Color::srgb(0.93, 0.33, 0.25), 9.),
        _ if hunting => (Color::srgb(0.96, 0.71, 0.28), 7.),
        Some((_, false)) => (Color::srgb(0.55, 0.8, 0.95), 7.),
        None => (Color::srgb(0.97, 0.91, 0.76), 5.),
    };
    color.set_if_neq(BackgroundColor(fill));
    if node.width != px(size) {
        node.width = px(size);
        node.height = px(size);
        node.margin = UiRect {
            left: px(-size / 2.),
            top: px(-size / 2.),
            ..default()
        };
    }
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
