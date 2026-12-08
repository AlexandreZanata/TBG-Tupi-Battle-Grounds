//! The orbit: a drag is not a click, the view stays inside its limits, the keys follow the camera
//! and the default view stands behind the explorer.

use super::*;
use crate::game::{avatar, camera_mode::CameraPreferences};

const SENSITIVITY: f32 = 0.002;

fn press() -> Pointer {
    Pointer {
        pressed: true,
        held: true,
        ..default()
    }
}

fn hold(delta: Vec2) -> Pointer {
    Pointer {
        held: true,
        delta,
        ..default()
    }
}

fn release() -> Pointer {
    Pointer {
        released: true,
        ..default()
    }
}

#[test]
fn the_pointer_travel_of_the_press_frame_is_not_a_drag() {
    let mut orbit = Orbit::default();
    let before = (orbit.yaw, orbit.pitch);
    // A slow frame: the cursor arrived at the button and the press landed in the same frame.
    orbit.track(
        Pointer {
            pressed: true,
            held: true,
            delta: Vec2::new(900., 500.),
            ..default()
        },
        SENSITIVITY,
        0.,
    );
    assert_eq!((orbit.yaw, orbit.pitch), before);
    assert!(!orbit.dragging());
    orbit.track(release(), SENSITIVITY, 0.1);
    assert!(orbit.clicked(), "no drag happened, so it is a click");
    // Pressed and released inside one frame is a click too.
    let mut quick = Orbit::default();
    quick.track(
        Pointer {
            pressed: true,
            released: true,
            ..default()
        },
        SENSITIVITY,
        0.,
    );
    assert!(quick.clicked());
}

#[test]
fn a_right_click_that_stays_put_is_a_click_on_release_and_never_moves_the_view() {
    let mut orbit = Orbit::default();
    orbit.track(press(), SENSITIVITY, 0.);
    assert!(!orbit.clicked(), "nothing happens on the press itself");
    orbit.track(hold(Vec2::new(2., 1.)), SENSITIVITY, 0.1);
    orbit.track(release(), SENSITIVITY, 0.2);
    assert!(orbit.clicked());
    assert_eq!(
        orbit,
        Orbit {
            clicked: true,
            ..Orbit::default()
        }
    );
    orbit.track(Pointer::default(), SENSITIVITY, 0.3);
    assert!(!orbit.clicked(), "a click lasts one frame");
}

#[test]
fn a_drag_turns_the_view_and_its_release_is_not_a_click() {
    let mut orbit = Orbit::default();
    orbit.track(press(), SENSITIVITY, 0.);
    orbit.track(hold(Vec2::new(40., 0.)), SENSITIVITY, 0.1);
    assert!(orbit.dragging());
    assert!(
        orbit.yaw < 0.,
        "dragging right turns the camera to the right"
    );
    orbit.track(release(), SENSITIVITY, 0.2);
    assert!(!orbit.clicked(), "the command must not fire after a drag");
    assert!(!orbit.dragging());
}

#[test]
fn small_wobble_never_becomes_a_drag_but_many_small_steps_do() {
    let mut orbit = Orbit::default();
    orbit.track(press(), SENSITIVITY, 0.);
    orbit.track(hold(Vec2::new(3., 2.)), SENSITIVITY, 0.);
    assert!(!orbit.dragging());
    for _ in 0..4 {
        orbit.track(hold(Vec2::new(3., 0.)), SENSITIVITY, 0.);
    }
    assert!(orbit.dragging(), "the travel adds up past the threshold");
}

#[test]
fn dragging_down_raises_the_camera_and_the_pitch_stays_in_its_limits() {
    let mut orbit = Orbit::default();
    let start = orbit.pitch;
    orbit.track(press(), SENSITIVITY, 0.);
    orbit.track(hold(Vec2::new(0., 50.)), SENSITIVITY, 0.);
    assert!(orbit.pitch > start);
    for _ in 0..200 {
        orbit.track(hold(Vec2::new(0., 90.)), SENSITIVITY, 0.);
    }
    assert!((orbit.pitch.to_degrees() - PITCH_DEG.1).abs() < 1e-3);
    for _ in 0..400 {
        orbit.track(hold(Vec2::new(0., -90.)), SENSITIVITY, 0.);
    }
    assert!((orbit.pitch.to_degrees() - PITCH_DEG.0).abs() < 1e-3);
}

#[test]
fn a_full_turn_wraps_instead_of_growing() {
    let mut orbit = Orbit::default();
    orbit.track(press(), SENSITIVITY, 0.);
    for _ in 0..1000 {
        orbit.track(hold(Vec2::new(50., 0.)), SENSITIVITY, 0.);
    }
    assert!(orbit.yaw.abs() <= std::f32::consts::PI + 1e-4);
}

#[test]
fn the_wheel_zooms_within_limits_and_toward_the_user_pulls_back() {
    let mut orbit = Orbit::default();
    orbit.zoom(2., 0.);
    assert!(
        orbit.distance < DEFAULT_DISTANCE_M,
        "scrolling away from the user closes in"
    );
    orbit.zoom(-3., 0.);
    assert!(orbit.distance > DEFAULT_DISTANCE_M);
    for _ in 0..200 {
        orbit.zoom(5., 0.);
    }
    assert_eq!(orbit.distance, DISTANCE_M.0);
    for _ in 0..200 {
        orbit.zoom(-5., 0.);
    }
    assert_eq!(orbit.distance, DISTANCE_M.1);
}

#[test]
fn home_restores_the_default_without_cancelling_a_held_press() {
    let mut orbit = Orbit::default();
    orbit.track(press(), SENSITIVITY, 0.);
    orbit.track(hold(Vec2::new(60., 30.)), SENSITIVITY, 0.);
    orbit.zoom(3., 0.);
    orbit.reset(1.);
    assert_eq!(
        (orbit.yaw, orbit.pitch, orbit.distance),
        (0., Orbit::default().pitch, DEFAULT_DISTANCE_M)
    );
    assert!(orbit.dragging(), "the hand is still on the button");
    assert!(orbit.unsaved());
}

#[test]
fn a_change_is_written_once_after_it_rests_and_never_while_the_hand_is_on_it() {
    let mut orbit = Orbit::default();
    assert!(!orbit.unsaved());
    orbit.zoom(1., 10.);
    assert!(orbit.unsaved());
    assert!(!orbit.settled(10.5));
    assert!(orbit.settled(11.1));
    orbit.track(press(), SENSITIVITY, 11.2);
    assert!(!orbit.settled(20.), "no write while the button is held");
    orbit.track(release(), SENSITIVITY, 20.);
    assert!(orbit.settled(20.));
    orbit.saved();
    assert!(!orbit.unsaved());
}

#[test]
fn the_keys_follow_the_camera_and_pass_through_when_it_looks_north() {
    for keys in [(0, 0), (1, 0), (0, -1), (1, -1), (-1, 1)] {
        assert_eq!(
            steer(0., keys),
            keys,
            "a north-looking camera leaves the keys alone"
        );
    }
    // The camera stands east of the explorer, looking west: W walks west, D walks north.
    let east = std::f32::consts::FRAC_PI_2;
    assert_eq!(steer(east, (0, -1)), (-127, 0));
    assert_eq!(steer(east, (1, 0)), (0, -127));
    // Opposite view: the keys are mirrored.
    assert_eq!(steer(std::f32::consts::PI, (0, -1)), (0, 127));
    assert_eq!(steer(east, (0, 0)), (0, 0));
}

#[test]
fn the_default_view_stands_behind_the_explorer_and_looks_ahead_of_it() {
    use std::f32::consts::PI;
    let focus = Vec3::new(31., 2., -7.);
    let orbit = Orbit::default();
    // An explorer facing north (-Z): the camera stands south of it, as the old view did.
    let yaw = super::super::chase::behind(PI);
    let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z * (orbit.distance * LEAD);
    let camera = avatar::follow_transform_with(focus + ahead, yaw, orbit.pitch, orbit.distance);
    assert!(
        camera.translation.z > focus.z,
        "behind a north-facing explorer"
    );
    assert!(ahead.z < 0., "the framing reaches ahead of the explorer");
    // The explorer sits below the middle of the view, the ground ahead above it.
    let rider = focus + Vec3::Y * 0.65;
    let to_rider = (rider - camera.translation).normalize();
    let forward = camera.rotation * Vec3::NEG_Z;
    let below = forward.dot(to_rider).clamp(-1., 1.).acos().to_degrees();
    assert!(
        (4.0..18.0).contains(&below),
        "the explorer is {below} degrees below the middle of a 45 degree view"
    );
    assert!(to_rider.y < forward.y, "and it is below, not above");
    let height = camera.translation.y - focus.y;
    assert!((3.0..7.0).contains(&height), "camera height {height}");
}

#[test]
fn turning_the_camera_keeps_the_distance_and_the_focus_in_view() {
    let focus = Vec3::new(5., 0., 5.);
    for yaw in [0.7, 2.0, -2.9] {
        let orbit = Orbit {
            yaw,
            ..Orbit::default()
        };
        let camera = avatar::follow_transform_with(focus, yaw, orbit.pitch, orbit.distance);
        let target = focus + Vec3::Y * 0.65;
        assert!((camera.translation.distance(target) - orbit.distance).abs() < 1e-3);
        let ahead = camera.rotation * Vec3::NEG_Z;
        assert!((ahead.dot((target - camera.translation).normalize()) - 1.).abs() < 1e-4);
    }
}

#[test]
fn saved_views_load_clamped_and_old_settings_files_get_the_default() {
    let mut prefs = CameraPreferences::default();
    assert_eq!(Orbit::from_preferences(&prefs), Orbit::default());

    // A file written by 0.9.4.1 has no orbit fields.
    let old = r#"{ "mode": "ThirdPerson", "horizontal_fov_deg": 85.0 }"#;
    let loaded: CameraPreferences = serde_json::from_str(old).unwrap();
    assert_eq!(loaded.third_distance_m, DEFAULT_DISTANCE_M);
    assert_eq!(loaded.third_pitch_deg, DEFAULT_PITCH_DEG);

    // A hand-edited file cannot put the camera underground or inside the explorer.
    prefs.third_pitch_deg = -40.;
    prefs.third_distance_m = 0.1;
    prefs.third_yaw_deg = f32::NAN;
    prefs.clamp();
    assert_eq!(prefs.third_pitch_deg, PITCH_DEG.0);
    assert_eq!(prefs.third_distance_m, DISTANCE_M.0);
    assert_eq!(prefs.third_yaw_deg, 0.);

    let mut orbit = Orbit::default();
    orbit.yaw = 1.0;
    orbit.distance = 9.;
    let mut saved = CameraPreferences::default();
    orbit.store(&mut saved);
    let back = Orbit::from_preferences(&saved);
    assert!((back.yaw - 1.0).abs() < 1e-5 && (back.distance - 9.).abs() < 1e-5);
}
