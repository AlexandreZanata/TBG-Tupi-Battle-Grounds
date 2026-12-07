//! Living World presentation: breathing, posture and occasional idle behaviour over locomotion.
//!
//! Client-only. Nothing here moves an entity, changes combat or any
//! authoritative state, and no bone transform crosses the wire. Each body
//! keeps a breathing phase and an idle schedule seeded from its authoritative
//! lifetime, so separate clients draw the same sequence. Offsets are written
//! after the animation graph and before aim and IK, relative to that frame's
//! animated pose, and never accumulate from one frame to the next.

mod breath;
mod gesture;
mod idle;
mod pose;
mod profile;

use bevy::prelude::*;
use tbg_world_protocol::EntityLife;

use self::{
    breath::{Breath, Effort},
    idle::Schedule,
    pose::{Rig, SLOTS},
    profile::BOOK,
};
use super::{
    audio::triggers::AudioTriggers,
    avatar::{AvatarState, AvatarTarget},
    camera_mode::Look,
    riders::Equipped,
    scene::{Pooled, WorldCamera},
    secondary_motion::AnimLodTier,
    sync::{ACTION_DUAL_ATTACK, ACTION_SHOOT},
};
use crate::assets::{AimBones, AnimalChain, AnimationBinding, AssetCatalog, AssetInstance};

pub(super) use pose::{apply, restore};

/// Seconds a struck or startled body stays out of idle behaviour and breathes hard.
const STARTLE_SECONDS: f32 = 4.0;
/// Seconds the jaw stays open for a vocal call.
const CALL_SECONDS: f32 = 0.9;
/// A resident's greeting bow, down and back up (ADR-0067 §3).
const GREET_SECONDS: f32 = 1.6;

/// What the body is doing this frame, gathered once from the presented avatar.
#[derive(Clone, Copy, Debug, Default)]
struct Activity {
    alive: bool,
    resting: bool,
    mounted: bool,
    effort: Effort,
    yaw: f32,
    tier: AnimLodTier,
}

#[derive(Component)]
pub(in crate::game) struct Living {
    rig: Rig,
    /// The profile of the asset or its rig family.
    family: usize,
    profile: usize,
    /// The authoritative lifetime that seeds this body's rhythm.
    key: (u64, u64),
    breath: Breath,
    schedule: Schedule,
    activity: Activity,
    marks: [pose::Mark; SLOTS],
    startle: f32,
    last_hits: u32,
    call: f32,
    /// Seconds left of a greeting bow.
    greet: f32,
    /// 1 while alive; fades out after defeat so breathing stops with the body.
    life: f32,
    clock: f32,
}

impl Living {
    fn new(rig: Rig, family: usize) -> Self {
        let profile = BOOK.profile(family);
        Self {
            rig,
            family,
            profile: family,
            key: (0, 0),
            breath: Breath::new(&profile.breathing, 0.5, 0.0),
            schedule: Schedule::new(profile, 0),
            activity: Activity::default(),
            marks: [pose::Mark::default(); SLOTS],
            startle: 0.0,
            last_hits: 0,
            call: 0.0,
            greet: 0.0,
            life: 0.0,
            clock: 0.0,
        }
    }

    /// Give a new lifetime, or a body that sat down or stood up, its own rhythm.
    fn adopt(&mut self, key: (u64, u64), seated: bool) {
        let wanted = BOOK.seated_or(self.family, seated);
        if self.key == key && self.profile == wanted {
            return;
        }
        let profile = BOOK.profile(wanted);
        let seed = key.0.wrapping_mul(0x0100_0000_01B3) ^ key.1.rotate_left(29) ^ wanted as u64;
        self.schedule = Schedule::new(profile, seed);
        let (length, phase) = (self.schedule.unit(), self.schedule.unit());
        self.breath = Breath::new(&profile.breathing, length, phase);
        self.clock = 40.0 * self.schedule.unit();
        (self.key, self.profile) = (key, wanted);
        (self.startle, self.call, self.life) = (0.0, 0.0, 0.0);
    }

    fn step(&mut self, activity: Activity, hits: u32, has_clip: &dyn Fn(&str) -> bool, dt: f32) {
        let profile = BOOK.profile(self.profile);
        if hits != self.last_hits {
            self.last_hits = hits;
            self.startle = STARTLE_SECONDS;
        }
        self.startle = (self.startle - dt).max(0.0);
        self.call = (self.call - dt).max(0.0);
        self.greet = (self.greet - dt).max(0.0);
        self.clock = (self.clock + dt) % 3600.0;
        let effort = if self.startle > 0.0 {
            Effort::Combat
        } else {
            activity.effort
        };
        let resting = activity.resting && self.startle < STARTLE_SECONDS - 1.2;
        self.activity = Activity {
            effort,
            resting,
            ..activity
        };
        let fade = if activity.alive { dt / 0.4 } else { -dt / 1.2 };
        self.life = (self.life + fade).clamp(0.0, 1.0);
        self.breath.step(&profile.breathing, effort, dt);
        self.schedule
            .step(profile, resting, activity.mounted, has_clip, dt);
    }

    /// Residents use the same seeded breathing, stance changes, and incidental gestures as other humanoids.
    pub(in crate::game) fn at_counter(
        &mut self,
        index: u64,
        yaw: f32,
        distance: f32,
        dt: f32,
        binding: Option<&AnimationBinding>,
    ) {
        self.adopt((u64::MAX, index), false);
        let tier = AnimLodTier::classify(false, distance);
        let idle = Activity {
            alive: true,
            resting: tier != AnimLodTier::Far,
            yaw,
            tier,
            ..default()
        };
        self.step(
            idle,
            0,
            &|name| binding.is_some_and(|b| b.node(name).is_some()),
            dt.min(0.1),
        );
    }

    /// A ranch animal on display or a ranch worker (ADR-0051): the residents' seeded breathing
    /// and incidental gestures while it stands, a walking breath while it moves.
    pub(in crate::game) fn on_display(
        &mut self,
        key: u64,
        (yaw, moving): (f32, bool),
        distance: f32,
        dt: f32,
        binding: Option<&AnimationBinding>,
    ) {
        self.adopt((u64::MAX - 1, key), false);
        let tier = AnimLodTier::classify(false, distance);
        let activity = Activity {
            alive: true,
            resting: !moving && tier != AnimLodTier::Far,
            effort: if moving { Effort::Walk } else { Effort::Rest },
            yaw,
            tier,
            ..default()
        };
        self.step(
            activity,
            0,
            &|name| binding.is_some_and(|b| b.node(name).is_some()),
            dt.min(0.1),
        );
    }

    /// Bow to a visitor: chest and head dip and rise over `GREET_SECONDS`.
    pub(in crate::game) fn greet(&mut self) {
        self.greet = GREET_SECONDS;
    }

    /// Open the jaw for the vocal call the presentation just queued.
    pub(in crate::game) fn voice(&mut self) {
        self.call = CALL_SECONDS;
    }

    /// An authored state the idle schedule wants blended over idle: name, weight and time.
    pub(in crate::game) fn clip(&self) -> Option<(&'static str, f32, f32)> {
        self.schedule.clip(BOOK.profile(self.profile))
    }

    /// How far this breath has filled the chest, times its depth for the current effort (about
    /// 0..1): what rides on the chest's rise follows it, as a resting weapon's hands do.
    pub(in crate::game) fn breath(&self) -> f32 {
        let breathing = &BOOK.profile(self.profile).breathing;
        let depth = self
            .breath
            .intensity(breathing, self.activity.effort)
            .min(2.0);
        self.breath.fill() * depth * self.life
    }
}

/// Attach a living layer to every rigged body whose family has a profile.
pub(super) fn bind(
    mut commands: Commands,
    catalog: Res<AssetCatalog>,
    mut rigs: Query<
        (Entity, &AssetInstance, Has<AimBones>, Option<&mut Living>),
        Or<(Changed<AimBones>, Changed<AnimalChain>)>,
    >,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (root, instance, humanoid, live) in &mut rigs {
        let rig_name = catalog
            .entry(&instance.id)
            .and_then(|entry| entry.rig.as_deref());
        let Some(family) = BOOK.select(instance.id.as_str(), rig_name) else {
            continue;
        };
        let rig = Rig::resolve(humanoid, |wanted| {
            children
                .iter_descendants(root)
                .find(|bone| names.get(*bone).is_ok_and(|name| name.as_str() == wanted))
        });
        if let Some(mut live) = live
            && live.family == family
        {
            live.rig = rig;
            live.marks = [pose::Mark::default(); SLOTS];
        } else {
            commands.entity(root).insert(Living::new(rig, family));
        }
    }
}

fn effort_of(state: &AvatarState, target: &AvatarTarget) -> Effort {
    if matches!(
        target.action,
        1..=3
            | ACTION_SHOOT
            | ACTION_DUAL_ATTACK
            | tbg_world_protocol::ACTION_STOMP
            | tbg_world_protocol::ACTION_BITE
            | tbg_world_protocol::ACTION_TAIL_SWEEP
    ) {
        Effort::Combat
    } else if state.speed > 2.2 * state.scale.max(0.4) {
        Effort::Run
    } else if state.speed > 0.3 {
        Effort::Walk
    } else {
        Effort::Rest
    }
}

/// Read each presented avatar once and advance its breathing and idle schedule.
#[allow(clippy::type_complexity)]
pub(super) fn drive(
    time: Res<Time>,
    look: Res<Look>,
    voices: Option<Res<AudioTriggers>>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    avatars: Query<
        (
            Entity,
            &AvatarTarget,
            &AvatarState,
            Option<&Equipped>,
            Option<&AnimationBinding>,
        ),
        Without<Pooled>,
    >,
    mut bodies: Query<&mut Living>,
    mut heard: Local<f32>,
) {
    let dt = time.delta_secs();
    let eye = camera.single().ok().map(GlobalTransform::translation);
    let call = voices
        .and_then(|voices| voices.voiced())
        .filter(|(_, at)| *at != *heard);
    if let Some((_, at)) = call {
        *heard = at;
    }
    for (entity, target, state, equipped, binding) in &avatars {
        let alive = state.visual_life != EntityLife::Defeated;
        let still = state.speed < 0.25 && state.still_for > 0.6 && !state.discontinuity;
        let distance = eye.map_or(f32::INFINITY, |eye| eye.distance(state.shown));
        let tier = AnimLodTier::classify(target.local, distance);
        // The first-person body is mostly hidden and carries the camera: it only breathes.
        let hidden = target.local && look.first;
        let activity = Activity {
            alive,
            resting: alive
                && still
                && target.action == 0
                && target.aim_at.is_none()
                && !hidden
                && tier != AnimLodTier::Far,
            mounted: target.ridden,
            effort: effort_of(state, target),
            yaw: state.yaw,
            tier,
        };
        if let Ok(mut body) = bodies.get_mut(entity) {
            body.adopt(target.key, false);
            let has_clip = |name: &str| binding.is_some_and(|b| b.node(name).is_some());
            body.step(activity, state.hits, &has_clip, dt);
            if call.is_some_and(|(key, _)| key == target.key) && activity.resting {
                body.call = CALL_SECONDS;
            }
        }
        // The seated rider is its own model: it rests while the mount stands and the weapon is idle.
        let rider = equipped
            .and_then(|e| e.rider_human)
            .filter(|_| target.ridden);
        if let Some(mut body) = rider.and_then(|rider| bodies.get_mut(rider).ok()) {
            body.adopt((target.key.0, !target.key.1), true);
            let seated = Activity {
                mounted: true,
                effort: match activity.effort {
                    Effort::Run => Effort::Walk,
                    Effort::Walk => Effort::Rest,
                    other => other,
                },
                ..activity
            };
            body.step(seated, state.hits, &|_| false, dt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> Living {
        let family = BOOK
            .select("raptor_forest", Some("theropod_light_v1"))
            .unwrap();
        let mut body = Living::new(Rig::default(), family);
        body.adopt((7, 1), false);
        body
    }

    fn at_rest() -> Activity {
        Activity {
            alive: true,
            resting: true,
            ..Activity::default()
        }
    }

    #[test]
    fn a_hit_interrupts_idle_and_raises_breathing_until_it_recovers() {
        let mut body = body();
        for _ in 0..600 {
            body.step(at_rest(), 0, &|_| false, 1.0 / 60.0);
        }
        let calm = body
            .breath
            .intensity(&BOOK.profile(body.profile).breathing, Effort::Rest);
        body.step(at_rest(), 1, &|_| false, 1.0 / 60.0);
        assert!(
            !body.activity.resting,
            "a struck body leaves its idle action"
        );
        assert_eq!(body.activity.effort, Effort::Combat);
        for _ in 0..120 {
            body.step(at_rest(), 1, &|_| false, 1.0 / 60.0);
        }
        let roused = body
            .breath
            .intensity(&BOOK.profile(body.profile).breathing, body.activity.effort);
        assert!(roused > calm + 0.2);
        assert!(
            body.activity.resting,
            "idle may resume while breathing recovers"
        );
    }

    #[test]
    fn a_new_lifetime_or_a_seat_gets_its_own_rhythm_once() {
        let mut body = body();
        let first = body.schedule.clone();
        body.step(at_rest(), 0, &|_| false, 0.5);
        let running = body.clock;
        body.adopt((7, 1), false);
        assert_eq!(
            body.clock, running,
            "a repeated snapshot must not restart it"
        );
        body.adopt((8, 1), false);
        assert_ne!(format!("{:?}", body.schedule), format!("{first:?}"));
        let human = BOOK.select("human_base", Some("humanoid_v1")).unwrap();
        let mut rider = Living::new(Rig::default(), human);
        rider.adopt((7, !1), true);
        assert_ne!(rider.profile, human);
    }

    #[test]
    fn defeat_fades_the_layer_out() {
        let mut body = body();
        for _ in 0..60 {
            body.step(at_rest(), 0, &|_| false, 1.0 / 60.0);
        }
        assert!(body.life > 0.99);
        let dead = Activity::default();
        for _ in 0..90 {
            body.step(dead, 0, &|_| false, 1.0 / 60.0);
        }
        assert_eq!(body.life, 0.0);
    }
}
