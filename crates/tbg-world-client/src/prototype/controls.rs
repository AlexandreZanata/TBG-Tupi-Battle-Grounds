//! Offline practice movement and hit validation, with separate animation feedback.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use bevy::{math::Isometry3d, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{
    Direction, Facing, MovePose, MoveProfile, Position, TICKS_PER_SECOND, content::AttackTuning,
    step_movement_with,
};

use crate::{
    assets::{
        AnimationBinding, AnimationRequest, AssetCatalog, AssetId, AssetInstance, spawn_asset,
    },
    game::input,
};

use super::{
    animation::{ATTACK_IMPACT_SECONDS, Playback},
    camera::{FollowCamera, Viewport},
    forest::Forest,
    ground,
};

const STEP_CM: i32 = 7;
const HALF_EXTENT_CM: i32 = 40;
const PILOT_ASSET: &str = "raptor_forest";
/// SR02 proposals A, B (the current pilot) and C share one rig and clip set.
const PILOT_VARIANTS: [&str; 3] = ["raptor_forest_a", "raptor_forest", "raptor_forest_c"];

#[derive(Component, Clone)]
pub(super) struct Pilot {
    pose: MovePose,
    previous: Position,
    profile: MoveProfile,
    pub speed: f32,
}

impl Pilot {
    pub fn spawn(commands: &mut Commands, forest: &Forest) {
        let start = forest.start();
        let pose = MovePose {
            position: Position::new(
                (start.x * 100.0).round() as i32,
                (start.y * 100.0).round() as i32,
            ),
            facing: Facing::South,
        };
        let profile = MoveProfile::new(STEP_CM, HALF_EXTENT_CM)
            .expect("the authored prototype movement profile is valid");
        let transform = Transform::from_translation(ground(forest, start))
            .with_rotation(Quat::from_rotation_y(FRAC_PI_4 * pose.facing as u8 as f32));
        let id = AssetId::parse(PILOT_ASSET).expect("the pilot asset ID is valid");
        let entity = spawn_asset(commands, id, transform);
        commands.entity(entity).insert((
            Self {
                pose,
                previous: pose.position,
                profile,
                speed: 0.0,
            },
            Playback::default(),
            AnimationRequest::looping("idle"),
        ));
    }
}

/// F5 swaps the pilot model for the next art proposal, keeping its pose.
pub(super) fn cycle_variant(
    mut commands: Commands,
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    pilot: Single<(Entity, &Pilot, &AssetInstance, &Transform)>,
) {
    if !window.focused || !keys.just_pressed(KeyCode::F5) {
        return;
    }
    let (entity, pilot, asset, transform) = *pilot;
    let next = PILOT_VARIANTS
        .iter()
        .position(|id| *id == asset.id.as_str())
        .map_or(0, |index| (index + 1) % PILOT_VARIANTS.len());
    let Some(id) = AssetId::parse(PILOT_VARIANTS[next]) else {
        return;
    };
    commands.entity(entity).despawn();
    let replacement = spawn_asset(&mut commands, id, *transform);
    commands.entity(replacement).insert((
        pilot.clone(),
        Playback::default(),
        AnimationRequest::looping("idle"),
    ));
}

#[derive(Clone, Copy)]
enum Feedback {
    Select,
    Ready,
    Approach,
    Obstructed,
    Cooling,
    Loading,
    Accepted,
}

impl Feedback {
    fn label(self) -> &'static str {
        match self {
            Self::Select => "Select the training totem",
            Self::Ready => "Totem selected",
            Self::Approach => "Move closer to strike",
            Self::Obstructed => "The approach is blocked",
            Self::Cooling => "Bite on cooldown",
            Self::Loading => "Waiting for the pilot animation",
            Self::Accepted => "Practice bite accepted",
        }
    }
}

#[derive(Resource)]
pub(super) struct Training {
    tuning: AttackTuning,
    tick: u64,
    ready_tick: u64,
    pub selected: bool,
    pub hits: u32,
    feedback: Feedback,
}

impl Training {
    pub fn new(tuning: AttackTuning) -> Self {
        Self {
            tuning,
            tick: 0,
            ready_tick: 0,
            selected: false,
            hits: 0,
            feedback: Feedback::Select,
        }
    }

    pub fn range(&self) -> f32 {
        self.tuning.range_cm as f32 / 100.0
    }

    pub fn cooldown(&self) -> f32 {
        self.ready_tick.saturating_sub(self.tick) as f32 / TICKS_PER_SECOND as f32
    }

    pub fn status(&self) -> &'static str {
        self.feedback.label()
    }

    fn validate(&self, distance: f32, clear: bool, has_clip: bool) -> Result<(), Feedback> {
        if !self.selected {
            return Err(Feedback::Select);
        }
        if self.tick < self.ready_tick {
            return Err(Feedback::Cooling);
        }
        if distance > self.range() {
            return Err(Feedback::Approach);
        }
        if !clear {
            return Err(Feedback::Obstructed);
        }
        if !has_clip {
            return Err(Feedback::Loading);
        }
        Ok(())
    }

    fn accept(&mut self) {
        self.ready_tick = self
            .tick
            .saturating_add(u64::from(self.tuning.cooldown_ticks));
        self.hits = self.hits.saturating_add(1);
        self.feedback = Feedback::Accepted;
    }

    fn select(&mut self, selected: bool) {
        self.selected = selected;
        self.feedback = if selected {
            Feedback::Ready
        } else {
            Feedback::Select
        };
    }
}

fn plane(position: Position) -> Vec2 {
    Vec2::new(position.x_cm as f32, position.z_cm as f32) / 100.0
}

/// Rotate screen-relative keys by the camera heading, snapped to 45 degrees,
/// so W always walks away from the camera with the same eight facings.
fn camera_relative((x, z): (i8, i8), yaw: f32) -> (i8, i8) {
    let (sin, cos) = yaw.sin_cos();
    let (x, z) = (f32::from(x), f32::from(z));
    let sector = |value: f32| {
        if value > 0.38 {
            1
        } else if value < -0.38 {
            -1
        } else {
            0
        }
    };
    (sector(x * cos + z * sin), sector(z * cos - x * sin))
}

pub(super) fn move_pilot(
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    forest: Res<Forest>,
    camera: Res<FollowCamera>,
    mut training: ResMut<Training>,
    pilot: Single<(&mut Pilot, &Playback)>,
) {
    training.tick = training.tick.saturating_add(1);
    let (mut pilot, playback) = pilot.into_inner();
    let keys = input::direction(&keys, window.focused && playback.attack_elapsed().is_none());
    let (x, z) = camera_relative(keys, camera.movement_yaw());
    let direction = Direction::new(x, z).unwrap_or(Direction::NEUTRAL);
    let previous = pilot.pose.position;

    pilot.pose = step_movement_with(pilot.pose, pilot.profile, direction, |from, to, extent| {
        forest.walkable(plane(from), plane(to), extent as f32 / 100.0)
    });
    pilot.previous = previous;
    pilot.speed = plane(previous).distance(plane(pilot.pose.position)) * TICKS_PER_SECOND as f32;
}

pub(super) fn interact(
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Viewport>>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<ButtonInput<MouseButton>>,
    panels: Query<(&RelativeCursorPosition, &Visibility)>,
    forest: Res<Forest>,
    mut training: ResMut<Training>,
    pilot: Single<(&Pilot, &mut Playback, Option<&AnimationBinding>)>,
) {
    if !window.focused {
        return;
    }
    if keys.just_pressed(KeyCode::Tab) {
        training.select(true);
    } else if pointer.just_pressed(MouseButton::Left)
        && !panels
            .iter()
            .any(|(cursor, visibility)| *visibility != Visibility::Hidden && cursor.cursor_over())
    {
        let target = ground(&forest, forest.target());
        training.select(
            window
                .cursor_position()
                .is_some_and(|cursor| cursor_hits_totem(camera.0, camera.1, cursor, target)),
        );
    }
    if !keys.just_pressed(KeyCode::Space) {
        return;
    }

    let (pilot, mut playback, binding) = pilot.into_inner();
    let position = plane(pilot.pose.position);
    let target = forest.target();
    let has_clip = binding.is_some_and(|binding| binding.states().any(|key| key == "attack"));
    match training.validate(
        position.distance(target),
        forest.clear_line(position, target),
        has_clip,
    ) {
        Ok(()) if playback.trigger_attack() => training.accept(),
        Ok(()) => training.feedback = Feedback::Cooling,
        Err(reason) => training.feedback = reason,
    }
}

fn cursor_hits_totem(camera: &Camera, pose: &GlobalTransform, cursor: Vec2, ground: Vec3) -> bool {
    let center = ground + Vec3::Y * 0.85;
    let Ok(center_px) = camera.world_to_viewport(pose, center) else {
        return false;
    };
    let reference = center + Vec3::Y * 0.85;
    camera
        .world_to_viewport(pose, reference)
        .is_ok_and(|top| center_px.distance(cursor) <= center_px.distance(top).max(16.0))
}

pub(super) fn pose_and_animation(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    forest: Res<Forest>,
    catalog: Res<AssetCatalog>,
    pilot: Single<(
        &Pilot,
        &AssetInstance,
        &mut Playback,
        &mut AnimationRequest,
        &mut Transform,
    )>,
) {
    let (pilot, asset, mut playback, mut request, mut transform) = pilot.into_inner();
    let previous = plane(pilot.previous);
    let current = plane(pilot.pose.position);
    let position = previous.lerp(current, fixed.overstep_fraction());
    transform.translation = ground(&forest, position);

    let authored_speed = catalog
        .entry(&asset.id)
        .and_then(|entry| entry.locomotion_mm_per_s.get("walk"))
        .map_or(1.4, |&speed| speed as f32 / 1000.0);
    let elapsed = time.delta_secs();
    playback.update(elapsed, pilot.speed, authored_speed, &mut request);
    let yaw = if playback.attack_elapsed().is_some() {
        let to_target = forest.target() - current;
        to_target.x.atan2(to_target.y)
    } else {
        FRAC_PI_4 * pilot.pose.facing as u8 as f32
    };
    transform.rotation = transform
        .rotation
        .slerp(Quat::from_rotation_y(yaw), 1.0 - (-16.0 * elapsed).exp());
}

pub(super) fn is_impact(playback: &Playback) -> bool {
    playback.attack_elapsed().is_some_and(|elapsed| {
        (ATTACK_IMPACT_SECONDS..ATTACK_IMPACT_SECONDS + 0.18).contains(&elapsed)
    })
}

pub(super) fn markers(
    mut gizmos: Gizmos,
    forest: Res<Forest>,
    training: Res<Training>,
    playback: Single<&Playback, With<Pilot>>,
) {
    let target = ground(&forest, forest.target());
    let ring = Isometry3d::new(target + Vec3::Y * 0.045, Quat::from_rotation_x(-FRAC_PI_2));
    if training.selected {
        gizmos.circle(ring, 0.85, Color::srgb(1.0, 0.76, 0.32));
        gizmos.circle(ring, 0.73, Color::srgb(0.75, 0.46, 0.16));
    } else {
        gizmos.circle(ring, 0.67, Color::srgb(0.63, 0.74, 0.62));
    }
    if is_impact(&playback) {
        gizmos.circle(ring, 1.10, Color::srgb(1.0, 0.44, 0.17));
        let center = target + Vec3::Y * 1.08;
        for axis in [Vec3::X, Vec3::Z, Vec3::Y] {
            let offset = axis * 0.52;
            gizmos.line(
                center - offset,
                center + offset,
                Color::srgb(1.0, 0.84, 0.48),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_key_walks_away_from_the_camera() {
        assert_eq!(camera_relative((0, -1), 0.0), (0, -1));
        assert_eq!(camera_relative((0, -1), FRAC_PI_2), (-1, 0));
        assert_eq!(camera_relative((0, -1), FRAC_PI_4), (-1, -1));
        assert_eq!(camera_relative((1, 0), FRAC_PI_2), (0, -1));
    }

    #[test]
    fn c012_i01_i03_local_totem_preserves_range_and_tick_cooldown() {
        let catalog = crate::game::catalog::load().expect("the checked catalog loads");
        let mut training = Training::new(catalog.attack().tuning());
        let range = training.range();
        assert!(training.validate(range, true, true).is_err());
        training.select(true);
        assert!(training.validate(range + 0.01, true, true).is_err());
        assert!(training.validate(range, false, true).is_err());
        assert!(training.validate(range, true, false).is_err());
        assert!(training.validate(range, true, true).is_ok());
        training.accept();
        assert!(training.validate(range, true, true).is_err());
        assert_eq!(training.hits, 1);
        training.tick = training.ready_tick;
        assert!(training.validate(range, true, true).is_ok());
    }
}
