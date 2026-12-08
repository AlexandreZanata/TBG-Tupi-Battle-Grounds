//! Presentation of every visible lifetime (ADR-0024): smooth turns toward
//! the travel direction (sideways and backward included), banking into
//! turns, Evolution growth, and the follow camera. Presentation only:
//! positions come from the authoritative view and local prediction (C009,
//! C022-I03); nothing here changes what the server decided.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use tbg_world_protocol::EntityLife;

use super::{
    ConfirmedShot, PresentedTravel,
    contact_reaction::{Build, ContactReaction},
    cues::{Cue, CueKind, PresentationCues},
    effects::ImpactTiming,
    locomotion::Locomotion,
    scene::WorldCamera,
};

/// Natural frequency of the turn spring: a 180-degree turn settles in about 0.3 s.
const TURN_OMEGA: f32 = 13.0;
const MAX_TURN_RATE: f32 = 10.0;
/// Above this planar speed the body faces where it travels.
const TRAVEL_FACING_SPEED: f32 = 0.35;
/// A resting body adopts a server facing that differs by more than this.
const SERVER_FACING_TOLERANCE: f32 = 0.8;
const MAX_LEAN: f32 = 0.16;
/// Larger jumps are teleports (respawn, passage) and are not smoothed.
const TELEPORT_M: f32 = 3.0;
const CAMERA_OFFSET: Vec3 = Vec3::new(0.0, 7.65, 10.6);

/// What the authoritative frame says about one avatar this frame.
#[derive(Component, Clone, Copy)]
pub(super) struct AvatarTarget {
    /// The authoritative lifetime this avatar presents.
    pub key: (u64, u64),
    pub position: Vec3,
    pub travel: PresentedTravel,
    pub server_yaw: f32,
    pub scale: f32,
    pub aim_height: f32,
    pub life: EntityLife,
    pub hp: u16,
    pub local: bool,
    /// A point the body should face while it is not travelling.
    pub face: Option<Vec3>,
    /// The authoritative visible action (ADR-0025).
    pub action: u8,
    /// Active ground warning sampled from the same catalog contact geometry as the server.
    pub warning: Option<super::effects::Warning>,
    /// A ridden mount: it carries a saddle and its rider (ADR-0027).
    pub ridden: bool,
    /// A mount of any kind, ridden or parked: it carries a saddle.
    pub saddled: bool,
    /// ECO05: the public body armor variant of a ridden or parked dinosaur (0 none).
    pub armor: u8,
    /// ADR-0057: 2-bit commercial cargo tier (0..=3) carried by a ridden or parked mount.
    pub cargo_tier: u8,
    /// A human rider walking on foot: wears equipped ranged weapon directly (ADR-0027, ADR-0028).
    pub on_foot: bool,
    /// World-space torso point the hunter aims toward (ADR-0028).
    pub aim_at: Option<Vec3>,
    /// Equipped ranged weapon slot in gameplay catalog order (ADR-0030).
    pub weapon_id: u8,
    /// Monotonic server combat action counter for shot deduplication (MOTION07).
    pub action_seq: u16,
    pub confirmed_shot: Option<ConfirmedShot>,
    pub appearance: u8,
    /// ADR-0047: the recipe a custom-look explorer wears, once the authority has sent it.
    pub look: Option<tbg_world_core::CharacterAppearance>,
    /// ADR-0056: the pieces the explorer wears, as the authority's attire notice named them.
    pub attire: crate::appearance::Attire,
    pub rider: super::RiderFrame,
}

/// The presented motion of one avatar.
#[derive(Component)]
pub(super) struct AvatarState {
    pub shown: Vec3,
    pub velocity: Vec3,
    pub speed: f32,
    /// Actual planar travel this frame, excluding teleports, for foot placement.
    pub step_distance: f32,
    last_travel: Vec2,
    sampled: PresentedTravel,
    pub reversed: bool,
    pub discontinuity: bool,
    load_spring: f32,
    pub acceleration: f32,
    pub yaw: f32,
    pub yaw_rate: f32,
    lean: f32,
    /// Planar displacement per second this frame, pushes included (ADR-0044).
    frame_velocity: Vec2,
    contact: ContactReaction,
    pub scale: f32,
    /// Seconds spent below travelling speed; long rests switch to Graze.
    pub still_for: f32,
    last_hp: u16,
    /// Counts authoritative hp drops, for impact effects.
    pub hits: u32,
    /// Set when the authoritative hp dropped; consumed by the animation driver.
    pub hit_pending: bool,
    /// The strike clip to start, chosen per target (attack_style).
    pub attack_pending: Option<&'static str>,
    /// The last authoritative action seen, to start strikes on its edge.
    pub last_action: u8,
    /// Last seen monotonic combat action sequence (MOTION07).
    pub last_action_seq: u16,
    pub last_shot_seq: u16,
    /// The visible defeat starts when the projectile reaches this lifetime.
    pub visual_life: EntityLife,
}

impl AvatarState {
    pub fn new(target: &AvatarTarget) -> Self {
        Self {
            shown: target.position,
            velocity: Vec3::ZERO,
            speed: 0.0,
            step_distance: 0.0,
            last_travel: Vec2::ZERO,
            sampled: target.travel,
            reversed: false,
            discontinuity: false,
            load_spring: 0.0,
            acceleration: 0.0,
            yaw: target.server_yaw,
            yaw_rate: 0.0,
            lean: 0.0,
            frame_velocity: Vec2::ZERO,
            contact: ContactReaction::default(),
            scale: target.scale,
            still_for: 0.0,
            last_hp: target.hp,
            hits: 0,
            hit_pending: false,
            attack_pending: None,
            last_action: target.action,
            last_action_seq: target.action_seq,
            last_shot_seq: target
                .confirmed_shot
                .map_or(target.action_seq, |shot| shot.seq),
            visual_life: target.life,
        }
    }

    fn follow(&mut self, target: &AvatarTarget, dt: f32, awaiting_impact: bool) {
        let prev_speed = self.speed;
        self.discontinuity = self.sampled.cut != target.travel.cut
            || self.shown.distance(target.position) > TELEPORT_M;
        let moved = target.position - self.shown;
        self.frame_velocity = if self.discontinuity {
            Vec2::ZERO
        } else {
            Vec2::new(moved.x, moved.z) / dt
        };
        self.shown = target.position;
        self.reversed = false;
        if self.discontinuity {
            self.velocity = Vec3::ZERO;
            self.last_travel = Vec2::ZERO;
            self.speed = 0.0;
            self.step_distance = 0.0;
            self.acceleration = 0.0;
            self.yaw = target.server_yaw;
            self.yaw_rate = 0.0;
            self.lean = 0.0;
            self.contact.reset();
        } else {
            self.step_distance =
                (target.travel.distance_m - self.sampled.distance_m).max(0.0) as f32;
            let planar = target.travel.velocity_mps;
            let measured_speed = planar.length();
            if measured_speed > TRAVEL_FACING_SPEED {
                let direction = planar / measured_speed;
                self.reversed = self.last_travel.dot(direction) < -0.35;
                self.last_travel = direction;
            }
            let response = 1.0 - (-dt / 0.065).exp();
            self.velocity = self
                .velocity
                .lerp(Vec3::new(planar.x, 0.0, planar.y), response);
            self.speed += (measured_speed - self.speed) * response;
            let raw_acc = ((self.speed - prev_speed) / dt).clamp(-12.0, 12.0);
            self.acceleration += (raw_acc - self.acceleration) * (1.0 - (-dt * 8.0).exp());
        }
        self.sampled = target.travel;
        self.still_for = if self.speed > TRAVEL_FACING_SPEED {
            0.0
        } else {
            self.still_for + dt
        };
        if !awaiting_impact || self.visual_life == EntityLife::Defeated {
            self.visual_life = target.life;
            if target.hp < self.last_hp {
                self.hit_pending = self.visual_life != EntityLife::Defeated;
                self.hits = self.hits.wrapping_add(1);
            }
            self.last_hp = target.hp;
        } else if target.life != EntityLife::Defeated {
            self.visual_life = target.life;
        }
    }

    fn desired_yaw(&self, target: &AvatarTarget) -> f32 {
        if let Some(face) = target
            .face
            .or(target.aim_at)
            .filter(|_| !target.ridden && self.speed < 0.6)
        {
            let toward = face - self.shown;
            if toward.x.abs() + toward.z.abs() > 0.05 {
                return toward.x.atan2(toward.z);
            }
        }
        if self.velocity.x.hypot(self.velocity.z) > TRAVEL_FACING_SPEED {
            return self.velocity.x.atan2(self.velocity.z);
        }
        if target.ridden && self.still_for > 0.08 {
            return target.server_yaw;
        }
        if self.still_for > 0.25
            && wrap(target.server_yaw - self.yaw).abs() > SERVER_FACING_TOLERANCE
        {
            return target.server_yaw;
        }
        self.yaw
    }

    /// A critically damped spring on the heading: no snapping, no overshoot.
    fn turn(&mut self, desired: f32, dt: f32) {
        let mut error = wrap(desired - self.yaw);
        if error.abs() > PI - 0.10 && self.yaw_rate.abs() > 0.3 {
            error = error.abs().copysign(self.yaw_rate);
        }
        let decay = (-TURN_OMEGA * dt).exp();
        let c = self.yaw_rate - TURN_OMEGA * error;
        let delta = error + (c * dt - error) * decay;
        // A running animal banks through a larger radius than one turning
        // on the spot. Limit angular acceleration as well as angular speed.
        let limit = MAX_TURN_RATE / (1.0 + 0.20 * self.speed.min(8.0));
        let wanted_rate = (self.yaw_rate - TURN_OMEGA * c * dt) * decay;
        let next = self.yaw_rate
            + (wanted_rate.clamp(-limit, limit) - self.yaw_rate).clamp(-48.0 * dt, 48.0 * dt);
        let integrated = if (next - wanted_rate).abs() < 0.0001 {
            delta
        } else {
            0.5 * (next + self.yaw_rate) * dt
        };
        self.yaw = wrap(self.yaw + integrated);
        self.yaw_rate = next;
        let lean = (-self.yaw_rate * self.speed * 0.035).clamp(-MAX_LEAN, MAX_LEAN);
        self.lean += (lean - self.lean) * (1.0 - (-dt * 8.0).exp());
    }
}

/// Optional camera override used exclusively by the automated visual-review tour.
#[derive(Resource, Default)]
pub(super) struct CameraOverride(pub(super) Option<Transform>);

pub(super) fn present(
    time: Res<Time>,
    frame: Res<super::GameFrame>,
    catalog: Res<super::GameCatalog>,
    impacts: Res<ImpactTiming>,
    look: Res<super::camera_mode::Look>,
    mut cues: ResMut<PresentationCues>,
    cameras: Query<&Transform, With<WorldCamera>>,
    mut avatars: Query<
        (
            &AvatarTarget,
            &mut AvatarState,
            &mut Transform,
            Option<&Locomotion>,
        ),
        (Without<WorldCamera>, Without<super::scene::Pooled>),
    >,
) {
    // Measure travel over the same render interval as the gait sampler.
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    let eye = cameras.iter().next().map(|camera| camera.translation);
    for (target, mut state, mut transform, locomotion) in &mut avatars {
        let was_defeated = state.visual_life == EntityLife::Defeated;
        state.follow(target, dt, impacts.waiting(target.key, now));
        if !was_defeated && state.visual_life == EntityLife::Defeated {
            debug!(victim = ?target.key, frame_time = now, "Visible defeat began");
            cues.push(Cue {
                source: target.key,
                at: state.shown,
                kind: CueKind::Defeat,
                due: now,
            });
        }
        if state.visual_life != EntityLife::Defeated {
            let desired = if look.first
                && target.local
                && target.on_foot
                && target.action != super::sync::ACTION_MOUNTING
            {
                let direction = look.rotation() * Vec3::NEG_Z;
                direction.x.atan2(direction.z)
            } else {
                state.desired_yaw(target)
            };
            state.turn(desired, dt);
        }
        state.scale += (target.scale - state.scale) * (1.0 - (-dt * 2.5).exp());
        react_to_contact(&mut state, target, eye, look.first, dt);
        let mut rotation = Quat::from_rotation_y(state.yaw)
            * Quat::from_rotation_z(state.lean)
            * state.contact.rotation();
        // Without an authored Death clip the body still lies down.
        if state.visual_life == EntityLife::Defeated && locomotion.is_some_and(|l| l.fallback_death)
        {
            rotation *= Quat::from_rotation_z(PI / 2.0);
        }
        *transform = Transform::from_translation(state.shown)
            .with_rotation(rotation)
            .with_scale(Vec3::splat(state.scale));
        if target.saddled {
            let rider = catalog.0.mount().rider();
            let exertion = if target.action == super::sync::ACTION_DISMOUNTING {
                let p = 1.0 - target.rider.ticks_left / f32::from(rider.dismount_ticks());
                ((p - 0.20) * 5.0).clamp(0.0, PI).sin()
            } else if target.life == EntityLife::Parked {
                frame
                    .entities
                    .iter()
                    .find(|e| {
                        e.action == super::sync::ACTION_MOUNTING
                            && e.rider.parked == Some(target.key)
                    })
                    .map_or(0.0, |e| {
                        let p = 1.0 - e.rider.ticks_left / f32::from(rider.mount_ticks());
                        ((p - 0.30) * 5.0).clamp(0.0, PI).sin()
                    })
            } else {
                0.0
            };
            state.load_spring += (exertion - state.load_spring) * (1.0 - (-dt * 16.0).exp());
            // Axial compression keeps paws on the floor while the live saddle receives weight.
            transform.scale.y *= 1.0 - 0.025 * state.load_spring;
        }
    }
}

/// ADR-0044 contact reaction: off in first person (the view and aim stay level), for
/// the defeated and beyond the procedural Animation LOD tiers.
fn react_to_contact(
    state: &mut AvatarState,
    target: &AvatarTarget,
    eye: Option<Vec3>,
    first_person: bool,
    dt: f32,
) {
    let distance = eye.map_or(0.0, |eye| eye.distance(state.shown));
    let tier = super::secondary_motion::AnimLodTier::classify(target.local, distance);
    if (first_person && target.local)
        || state.visual_life == EntityLife::Defeated
        || tier == super::secondary_motion::AnimLodTier::Far
    {
        state.contact.reset();
        return;
    }
    let build = if target.on_foot {
        Build::OnFoot
    } else if target.saddled {
        Build::Mount
    } else {
        Build::Animal
    };
    let (velocity, yaw, scale) = (state.frame_velocity, state.yaw, state.scale);
    state
        .contact
        .update(velocity, target.server_yaw, yaw, build, scale, dt);
}

pub(super) fn follow_transform(local: Vec3) -> Transform {
    let focus = local + Vec3::Y * 0.65;
    Transform::from_translation(focus + CAMERA_OFFSET).looking_at(focus, Vec3::Y)
}

/// The chase camera at the player's own angle: `yaw` around the explorer (0 is the default view
/// from the south), `pitch` above the horizon, `distance` from the focus, in radians and metres.
pub(super) fn follow_transform_with(local: Vec3, yaw: f32, pitch: f32, distance: f32) -> Transform {
    let focus = local + Vec3::Y * 0.65;
    let offset =
        Quat::from_rotation_y(yaw) * Vec3::new(0., distance * pitch.sin(), distance * pitch.cos());
    Transform::from_translation(focus + offset).looking_at(focus, Vec3::Y)
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    fn living_target() -> AvatarTarget {
        AvatarTarget {
            key: (1, 1),
            position: Vec3::ZERO,
            travel: PresentedTravel::default(),
            server_yaw: 0.0,
            scale: 1.0,
            aim_height: 0.55,
            life: EntityLife::Live,
            hp: 12,
            local: false,
            face: None,
            action: 0,
            warning: None,
            ridden: false,
            saddled: false,
            armor: 0,
            cargo_tier: 0,
            on_foot: false,
            aim_at: None,
            weapon_id: 0,
            action_seq: 0,
            confirmed_shot: None,
            appearance: 0,
            look: None,
            attire: Default::default(),
            rider: Default::default(),
        }
    }

    #[test]
    fn physical_speed_tracks_travel_through_reversals_and_stays_still_after_landing() {
        for hz in [20, 60, 144] {
            let dt = 1.0 / hz as f32;
            let mut target = living_target();
            let mut state = AvatarState::new(&target);
            for _ in 0..hz {
                target.position.x += 3.0 * dt;
                target.travel.velocity_mps = Vec2::X * 3.0;
                target.travel.distance_m += f64::from(3.0 * dt);
                state.follow(&target, dt, false);
            }
            assert!((state.speed - 3.0).abs() < 0.01);
            let mut reversals = 0;
            let mut travelled = 0.0;
            for _ in 0..hz {
                target.position.x -= 3.0 * dt;
                target.travel.velocity_mps = Vec2::NEG_X * 3.0;
                target.travel.distance_m += f64::from(3.0 * dt);
                state.follow(&target, dt, false);
                reversals += u32::from(state.reversed);
                travelled += state.step_distance;
            }
            assert_eq!(reversals, 1);
            assert!(travelled > 2.6);
            assert!((state.speed - 3.0).abs() < 0.01);
            target.travel.velocity_mps = Vec2::ZERO;
            for _ in 0..hz {
                state.follow(&target, dt, false);
            }
            assert!(state.speed < 0.001);
            assert!(state.step_distance < 0.00001);
            assert!(state.shown.distance(target.position) < 0.0001);
            // C009-I06: a discontinuity supplies a new pose and must not
            // produce a braking impulse or any gait travel on that frame.
            target.position.x += TELEPORT_M + 1.0;
            state.follow(&target, dt, false);
            assert!(state.discontinuity);
            assert_eq!(state.step_distance, 0.0);
            assert_eq!(state.acceleration, 0.0);
        }
    }

    #[test]
    fn the_visible_hit_and_death_wait_but_an_existing_death_never_rewinds() {
        let mut target = living_target();
        let mut state = AvatarState::new(&target);
        target.hp = 4;
        state.follow(&target, 0.01, true);
        assert!(!state.hit_pending);
        state.follow(&target, 0.01, false);
        assert!(state.hit_pending);
        assert_eq!(state.hits, 1);

        target.hp = 0;
        target.life = EntityLife::Defeated;
        state.follow(&target, 0.01, true);
        assert_eq!(state.visual_life, EntityLife::Live);
        state.follow(&target, 0.01, false);
        assert_eq!(state.visual_life, EntityLife::Defeated);
        assert!(!state.hit_pending);
        state.follow(&target, 0.01, true);
        assert_eq!(state.visual_life, EntityLife::Defeated);

        target.hp = 12;
        target.life = EntityLife::Live;
        state.follow(&target, 0.01, false);
        assert_eq!(state.visual_life, EntityLife::Live);
    }
}
