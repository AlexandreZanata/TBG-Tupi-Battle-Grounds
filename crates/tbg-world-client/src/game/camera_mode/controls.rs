//! Relative pointer capture, its automatic return after interfaces close, and reticle selection
//! through the existing combat intention path.

use super::{CameraMode, Look, scene};
use crate::game::{
    self, ClientStatus, GameCatalog, GameFrame, Link, Session, interfaces::InterfaceFocus,
    settings::SettingsState,
};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

/// Keys that open an interface: the pointer yields on the press, before the interface appears.
const MENU_KEYS: [KeyCode; 12] = [
    KeyCode::KeyB,
    KeyCode::KeyI,
    KeyCode::KeyO,
    KeyCode::KeyM,
    KeyCode::KeyJ,
    KeyCode::KeyH,
    KeyCode::KeyG,
    KeyCode::KeyN,
    KeyCode::KeyL,
    KeyCode::KeyU,
    KeyCode::KeyP,
    KeyCode::F6,
];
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

/// What the pointer gate sees this frame.
#[derive(Clone, Copy, Default)]
struct Moment {
    /// The pointer is in first-person play right now.
    captured: bool,
    /// A blocking interface was open when this frame's input arrived.
    panel: bool,
    /// An interface key was pressed.
    opening: bool,
    /// Esc with nothing open: the player frees the pointer on purpose.
    release: bool,
    focused: bool,
    /// First person in an active session.
    playing: bool,
}

/// Whether the pointer returns to first-person play once nothing holds it. It does after the
/// interfaces it yielded to close, but not after an explicit release, after leaving first
/// person, or after losing focus with no interface open (Alt+Tab wants a click back).
fn resume(owed: bool, now: Moment) -> bool {
    if !now.playing || now.release {
        false
    } else if !now.focused {
        owed && now.panel
    } else {
        owed || (now.captured && (now.panel || now.opening))
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    frame: Res<GameFrame>,
    interface: Res<InterfaceFocus>,
    mut prefs: ResMut<SettingsState>,
    mut window: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut look: ResMut<Look>,
    hover: Query<(&RelativeCursorPosition, &ComputedNode, &InheritedVisibility)>,
    mut orders: ResMut<game::orders::Orders>,
) {
    let (window, cursor) = &mut *window;
    let panel = interface.open;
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
    let now = Moment {
        captured: look.captured && cursor.grab_mode != CursorGrabMode::None,
        panel,
        opening: keys.any_just_pressed(MENU_KEYS),
        release: keys.just_pressed(KeyCode::Escape) && !panel,
        focused: window.focused,
        playing: first && frame.status == ClientStatus::Active,
    };
    look.resume = resume(look.resume, now);
    let pressed = mouse.just_pressed(MouseButton::Left);
    let commanded = mouse.just_pressed(MouseButton::Right);
    let over = pressed
        && !look.captured
        && hover
            .iter()
            .any(|(c, n, v)| !n.is_empty() && v.get() && c.cursor_over());
    let state = pointer(
        now.captured,
        !now.playing || panel || now.opening || now.release || !now.focused,
        (pressed && !over) || toggle || look.resume,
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
            // The view keeps the yaw and pitch it had; only the cursor is recentred and hidden.
            let mid = Vec2::new(window.width(), window.height()) * 0.5;
            window.set_cursor_position(Some(mid));
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
            look.captured = true;
            look.resume = false;
            look.settle = SETTLE_FRAMES;
            // A button still held from the click that closed a menu or took the pointer never fires.
            look.latched = true;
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
            if !mouse.pressed(MouseButton::Left) {
                look.latched = false;
            }
            look.space = keys.just_pressed(KeyCode::Space);
            look.fire = pressed || look.space;
            look.trigger = mouse.pressed(MouseButton::Left) && !look.latched;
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
    picker: scene::Picker,
    catalog: Res<GameCatalog>,
    cam: Single<(&Camera, &GlobalTransform), With<scene::WorldCamera>>,
    mut session: ResMut<Session>,
    mut orders: ResMut<game::orders::Orders>,
    mut gate: ResMut<game::life::AttackGate>,
    mut link: NonSendMut<Link>,
) {
    if !look.captured || !look.first {
        look.aimed = None;
        look.aim_valid = false;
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
    let aimed = picker.under_reticle(camera, tf, mid);
    look.aimed = aimed;
    look.aim_valid =
        aimed.is_some_and(|(key, creature)| creature && session.sync.can_target(&catalog.0, key));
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
/// The reticle reads the aim: cream at rest, a red ring over a creature that can be hunted,
/// muted over one that cannot, amber while auto-hunting, blue over a player.
pub(super) fn show_reticle(
    look: Res<Look>,
    orders: Res<game::orders::Orders>,
    reticle: Single<
        (
            &mut Visibility,
            &mut BackgroundColor,
            &mut BorderColor,
            &mut Node,
        ),
        With<Reticle>,
    >,
) {
    let (mut v, mut color, mut ring, mut node) = reticle.into_inner();
    v.set_if_neq(if look.first && look.captured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    let hunting = matches!(orders.order, game::orders::Order::Engage(_));
    let dark = Color::srgba(0.08, 0.1, 0.08, 0.9);
    let (fill, edge, size, border) = match look.aimed {
        Some((_, true)) if look.aim_valid => (
            Color::srgb(0.93, 0.27, 0.2),
            Color::srgba(0.99, 0.95, 0.84, 0.95),
            11.,
            2.,
        ),
        Some((_, true)) => (Color::srgb(0.62, 0.52, 0.48), dark, 7., 1.),
        _ if hunting => (Color::srgb(0.96, 0.71, 0.28), dark, 7., 1.),
        Some((_, false)) => (Color::srgb(0.55, 0.8, 0.95), dark, 7., 1.),
        None => (Color::srgb(0.97, 0.91, 0.76), dark, 5., 1.),
    };
    color.set_if_neq(BackgroundColor(fill));
    ring.set_if_neq(BorderColor::all(edge));
    if node.width != px(size) || node.border.left != px(border) {
        node.width = px(size);
        node.height = px(size);
        node.border = UiRect::all(px(border));
        node.border_radius = BorderRadius::all(px(size / 2.));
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

    #[test]
    fn closing_the_last_interface_gives_the_pointer_back_but_alt_tab_and_esc_do_not() {
        let play = Moment {
            captured: true,
            focused: true,
            playing: true,
            ..default()
        };
        // G near a counter: the pointer yields on the press and is owed back.
        let owed = resume(
            false,
            Moment {
                opening: true,
                ..play
            },
        );
        assert!(owed);
        // While the counter is open the pointer is free but still owed, even across Alt+Tab.
        let open = Moment {
            captured: false,
            panel: true,
            ..play
        };
        assert!(resume(owed, open));
        assert!(resume(
            owed,
            Moment {
                focused: false,
                ..open
            }
        ));
        // Once nothing is open, it comes back.
        let closed = Moment {
            captured: false,
            ..play
        };
        assert!(resume(owed, closed));
        assert_eq!(
            pointer(false, false, resume(owed, closed)),
            Pointer::Acquire
        );
        // Never while another interface is still open.
        assert_eq!(pointer(false, true, resume(owed, open)), Pointer::Free);
        // Esc with nothing open frees it on purpose; Alt+Tab during play wants a click back.
        assert!(!resume(
            false,
            Moment {
                release: true,
                ..play
            }
        ));
        assert!(!resume(
            true,
            Moment {
                focused: false,
                ..closed
            }
        ));
        // A menu opened with the pointer already free leaves it free.
        assert!(!resume(false, open));
        // Leaving first person drops the claim.
        assert!(!resume(
            true,
            Moment {
                playing: false,
                ..closed
            }
        ));
    }
}
