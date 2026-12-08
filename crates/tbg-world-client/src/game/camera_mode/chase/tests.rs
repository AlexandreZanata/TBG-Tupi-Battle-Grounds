//! The camera stands behind the explorer, follows a heading that is going somewhere and never
//! spins the player who only strafes.

use super::*;
use crate::game::camera_mode::Orbit;

fn rotate(yaw: f32, v: Vec3) -> Vec3 {
    Quat::from_rotation_y(yaw) * v
}

#[test]
fn behind_puts_the_camera_on_the_opposite_side_of_where_the_explorer_faces() {
    for heading in [0., 0.7, -2.2, 3.0, PI] {
        let forward = rotate(heading, Vec3::Z);
        // `follow_transform_with` stands the camera at `rotate(yaw, +Z)` from the explorer.
        let camera = rotate(behind(heading), Vec3::Z);
        assert!(
            camera.dot(forward) < -0.999,
            "the camera is behind at heading {heading}"
        );
    }
}

#[test]
fn facing_north_the_camera_is_where_the_old_south_view_was_and_the_keys_pass_through() {
    // Facing north (-Z): the explorer's forward is rotate(PI, +Z).
    let yaw = behind(PI);
    assert!(yaw.abs() < 1e-5, "yaw {yaw}");
    assert_eq!(super::super::orbit::steer(yaw, (0, -1)), (0, -1));
}

#[test]
fn the_camera_holds_while_the_explorer_stands_still() {
    assert_eq!(weight(1.2, false, false), 0.);
    assert_eq!(weight(1.2, true, false), 0.);
}

#[test]
fn a_click_or_auto_farm_heading_is_followed_all_the_way_round() {
    for gap in [0., 1., 2.5, PI, -2.9] {
        assert_eq!(weight(gap, false, true), 1.);
    }
}

#[test]
fn with_the_keys_held_only_a_heading_in_front_of_the_camera_is_followed() {
    assert_eq!(weight(0., true, true), 1.);
    assert!(weight(0.8, true, true) > 0.6);
    assert!(weight(PI / 2. + 0.01, true, true) < 0.011, "pure strafing");
    assert_eq!(
        weight(2.4, true, true),
        0.,
        "walking back toward the camera"
    );
    assert_eq!(weight(PI, true, true), 0.);
}

#[test]
fn strafing_is_a_straight_line_and_never_a_circle() {
    // The camera looks along `rotate(yaw, -Z)`. Holding A the explorer walks to the camera's
    // left, a quarter turn from the view: the camera must not follow, so A stays left.
    let mut orbit = Orbit::default();
    orbit.follow(0., 1.);
    let left_of_camera = wrap(orbit.base_yaw() + PI / 2.);
    let heading_behind = behind(left_of_camera + PI);
    let gap = wrap(heading_behind - orbit.base_yaw());
    assert!(weight(gap, true, true) < 0.02);
    for _ in 0..600 {
        let w = weight(wrap(heading_behind - orbit.base_yaw()), true, true);
        orbit.follow(heading_behind, blend(w, FOLLOW_RATE, 1. / 60.));
    }
    assert!(
        wrap(orbit.base_yaw()).abs() < 0.03,
        "ten seconds of strafing left the camera at {}",
        orbit.base_yaw()
    );
}

#[test]
fn walking_forward_swings_the_camera_behind_in_about_a_second() {
    let mut orbit = Orbit::default();
    orbit.follow(0., 1.);
    let target = behind(PI + 1.2);
    for _ in 0..60 {
        let w = weight(wrap(target - orbit.base_yaw()), true, true);
        orbit.follow(target, blend(w, FOLLOW_RATE, 1. / 60.));
    }
    assert!(
        wrap(target - orbit.base_yaw()).abs() < 0.35,
        "one second brings it most of the way"
    );
    for _ in 0..240 {
        let w = weight(wrap(target - orbit.base_yaw()), true, true);
        orbit.follow(target, blend(w, FOLLOW_RATE, 1. / 60.));
    }
    assert!(wrap(target - orbit.base_yaw()).abs() < 0.01);
}

#[test]
fn the_follow_is_the_same_at_any_frame_rate() {
    let run = |hz: u32| {
        let mut orbit = Orbit::default();
        orbit.follow(0., 1.);
        for _ in 0..hz / 2 {
            orbit.follow(1.4, blend(1., FOLLOW_RATE, 1. / hz as f32));
        }
        orbit.base_yaw()
    };
    assert!((run(30) - run(144)).abs() < 0.01);
}

#[test]
fn a_cut_places_the_camera_behind_at_once_and_home_swings_back() {
    let mut orbit = Orbit::default();
    assert!(!orbit.is_aligned());
    orbit.follow(2.0, 1.);
    assert!(orbit.is_aligned());
    assert!((orbit.base_yaw() - 2.0).abs() < 1e-6);
    orbit.yaw = 0.9;
    orbit.reset(5.);
    assert_eq!(orbit.yaw, 0., "the player's own turn is cleared");
    assert!(orbit.is_recentring());
    assert!(
        orbit.is_aligned(),
        "the base stays where it was until it swings"
    );
    for _ in 0..120 {
        orbit.follow(-1.0, blend(1., RECENTRE_RATE, 1. / 60.));
    }
    assert!(!orbit.is_recentring());
    assert!((orbit.base_yaw() + 1.0).abs() < 0.03);
}

#[test]
fn the_view_is_the_base_plus_the_players_own_turn_and_wraps() {
    let mut orbit = Orbit::default();
    orbit.follow(3.0, 1.);
    orbit.yaw = 0.5;
    assert!((orbit.view_yaw() - wrap(3.5)).abs() < 1e-6);
    assert!(orbit.view_yaw().abs() <= PI);
}
