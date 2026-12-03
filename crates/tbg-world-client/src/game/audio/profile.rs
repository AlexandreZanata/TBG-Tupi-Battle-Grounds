//! Propagation, priority and variation rules of each sound role, shared by the native and web backends.

use bevy::math::Vec2;
use tbg_world_core::ENTER_RADIUS_CM;

use super::decode::AudioManifestEntry;

/// Simultaneous one-shot effects on either backend.
pub const MAX_ACTIVE_SFX: usize = 24;
/// Above this cutoff the distance filter is inaudible and is bypassed.
pub const OPEN_CUTOFF_HZ: f32 = 16_000.0;
/// Butterworth response. Web Audio expresses the same Q in decibels.
pub const LOWPASS_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// The interest radius at which the server starts replicating an entity (meters).
const AOI_LIMIT_M: f32 = ENTER_RADIUS_CM as f32 / 100.0;
/// Loudest sources stay centered until they are this far from the listener.
const NEAR_FIELD_M: f32 = 1.5;
const MAX_PAN: f32 = 0.85;

/// What a manifest entry is in the world, from its `class`, entity key and event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    WeaponShot,
    WeaponHandling,
    Impact,
    BossVocal,
    CreatureAttack,
    CreatureVocal,
    BodyFall,
    HumanStep,
    CreatureStep,
    Foley,
    Ui,
}

/// How far a role carries, how it competes for a voice and how much each play varies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Propagation {
    /// Zero means the sound is not positioned in the world.
    pub max_distance_m: f32,
    pub priority: u8,
    pub gain_jitter_db: f32,
    pub pitch_jitter: f32,
}

/// One playing effect as either backend needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SfxShape {
    pub gain: f32,
    pub pan: f32,
    pub priority: u8,
    /// Playback rate; 1.0 is the authored pitch.
    pub rate: f32,
    /// Distance low-pass cutoff. At or above [`OPEN_CUTOFF_HZ`] no filter runs.
    pub cutoff_hz: f32,
}

#[cfg(test)]
impl SfxShape {
    /// A centered-priority effect at its authored pitch with no distance filter.
    pub fn plain(gain: f32, pan: f32) -> Self {
        Self {
            gain,
            pan,
            priority: 50,
            rate: 1.0,
            cutoff_hz: f32::MAX,
        }
    }
}

/// What the listener receives from a source at one offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub gain: f32,
    pub pan: f32,
    pub cutoff_hz: f32,
}

impl Role {
    /// `entity_key` is the emitter, which may borrow a family entry and still be a mini-boss.
    pub fn of(entry: &AudioManifestEntry, entity_key: &str) -> Self {
        let event = entry.event.as_str();
        // Entries published before schema 2 carry no class. Their event names it.
        match (entry.class.as_str(), event) {
            ("ui", _) => Self::Ui,
            ("foley", _) => Self::Foley,
            ("impact", _) | (_, "impact") => Self::Impact,
            ("footstep", _) | (_, "step" | "run_step") => {
                if entity_key == "human" {
                    Self::HumanStep
                } else {
                    Self::CreatureStep
                }
            }
            (_, "shot") => Self::WeaponShot,
            ("weapon", _) | (_, "reload" | "mech" | "equip" | "ready" | "whiz") => {
                Self::WeaponHandling
            }
            (_, "bodyfall") => Self::BodyFall,
            (_, "call" | "windup" | "attack" | "death")
                if is_boss(entity_key)
                    || matches!(entity_key, "ancestral-brontosaurus" | "tyrannosaurus-rex") =>
            {
                Self::BossVocal
            }
            (_, "attack" | "windup" | "death") => Self::CreatureAttack,
            _ => Self::CreatureVocal,
        }
    }

    pub const fn propagation(self) -> Propagation {
        let (max_distance_m, priority, gain_jitter_db, pitch_jitter) = match self {
            Self::WeaponShot => (AOI_LIMIT_M, 90, 1.0, 0.02),
            Self::BossVocal => (AOI_LIMIT_M, 85, 1.0, 0.02),
            Self::CreatureAttack => (26.0, 75, 1.5, 0.03),
            Self::Impact => (20.0, 70, 1.5, 0.04),
            Self::Ui => (0.0, 60, 0.0, 0.0),
            Self::WeaponHandling => (14.0, 55, 1.5, 0.02),
            Self::BodyFall => (18.0, 55, 1.5, 0.04),
            Self::CreatureVocal => (22.0, 50, 1.5, 0.03),
            Self::CreatureStep => (15.0, 25, 1.5, 0.06),
            Self::HumanStep => (8.0, 20, 1.5, 0.06),
            Self::Foley => (5.0, 15, 1.5, 0.04),
        };
        Propagation {
            max_distance_m,
            priority,
            gain_jitter_db,
            pitch_jitter,
        }
    }
}

/// Alpha and ancestral forms are the territory's mini-bosses.
pub fn is_boss(entity_key: &str) -> bool {
    entity_key.ends_with("-alpha") || entity_key.ends_with("-ancestral")
}

/// The role defaults of an entry played by `entity_key`, with its manifest overrides applied.
pub fn propagation(entry: &AudioManifestEntry, entity_key: &str) -> Propagation {
    let mut rule = Role::of(entry, entity_key).propagation();
    if let Some(limit) = entry.max_distance_m.filter(|m| m.is_finite() && *m > 0.0)
        && rule.max_distance_m > 0.0
    {
        // The client never hears an entity the server has not replicated.
        rule.max_distance_m = limit.min(AOI_LIMIT_M);
    }
    if let Some(priority) = entry.priority {
        rule.priority = priority;
    }
    rule
}

/// The right-ear direction on the ground plane of a listener facing `yaw` radians
/// (0 = +Z forward in the right-handed, Y-up world).
pub fn right_of_yaw(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.cos(), yaw.sin())
}

/// Loudness, stereo position and distance filter for a source `offset_m` from the listener.
/// `listener_right` is the unit vector toward the listener's right ear on the ground plane.
pub fn hear(offset_m: Vec2, listener_right: Vec2, max_distance_m: f32) -> Heard {
    let silent = Heard {
        gain: 0.0,
        pan: 0.0,
        cutoff_hz: f32::MAX,
    };
    let distance = offset_m.length();
    if !distance.is_finite() || max_distance_m <= 0.0 || distance >= max_distance_m {
        return silent;
    }
    let reach = distance / max_distance_m;
    // Inverse-square body with a smooth window: the tail reaches zero without a step.
    let half = max_distance_m * 0.35;
    let body = 1.0 / (1.0 + (distance / half) * (distance / half));
    let gain = body * (1.0 - smoothstep(0.7, 1.0, reach));
    let pan = if distance < 0.05 {
        0.0
    } else {
        let side = offset_m.dot(listener_right) / distance;
        (side * (distance / NEAR_FIELD_M).min(1.0)).clamp(-MAX_PAN, MAX_PAN)
    };
    Heard {
        gain,
        pan,
        // Air and foliage take the top end first; a far shot arrives as a dull thump.
        cutoff_hz: 20_000.0 * (-distance / 22.0).exp(),
    }
}

/// Linear gain and playback rate for one play, from two uniform samples in `[0, 1)`.
pub fn vary(rule: Propagation, gain_sample: f32, pitch_sample: f32) -> (f32, f32) {
    let db = (gain_sample * 2.0 - 1.0) * rule.gain_jitter_db;
    let rate = 1.0 + (pitch_sample * 2.0 - 1.0) * rule.pitch_jitter;
    (10.0_f32.powf(db / 20.0), rate)
}

/// The playing effect a newcomer of `incoming` priority may replace when every voice is busy.
/// Each item is `(priority, loudness, seconds played)`. The least important goes first, then
/// the quietest, then the one that has played longest. A more important set is never robbed.
pub fn steal(active: impl Iterator<Item = (u8, f32, f32)>, incoming: u8) -> Option<usize> {
    active
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(b.2.total_cmp(&a.2))
        })
        .filter(|(_, weakest)| weakest.0 <= incoming)
        .map(|(index, _)| index)
}

/// RBJ low-pass coefficients `[b0, b1, b2, a1, a2]`, normalized, at [`LOWPASS_Q`].
/// Web Audio's `lowpass` biquad evaluates the same transfer function.
pub fn lowpass(cutoff_hz: f32, sample_rate: f32) -> [f32; 5] {
    let w0 = std::f32::consts::TAU * (cutoff_hz / sample_rate).clamp(0.0005, 0.49);
    let (sin, cos) = w0.sin_cos();
    let alpha = sin / (2.0 * LOWPASS_Q);
    let a0 = 1.0 + alpha;
    let b1 = (1.0 - cos) / a0;
    [b1 * 0.5, b1, b1 * 0.5, -2.0 * cos / a0, (1.0 - alpha) / a0]
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(class: &str, entity_key: &str, event: &str) -> Role {
        Role::of(&entry(class, entity_key, event), entity_key)
    }

    fn entry(class: &str, entity_key: &str, event: &str) -> AudioManifestEntry {
        let json = format!(
            r#"{{"id":"x","path":"x.ogg","category":"sfx","class":"{class}","entity_key":"{entity_key}","event":"{event}"}}"#
        );
        serde_json::from_str(&json).expect("entry")
    }

    #[test]
    fn roles_follow_class_then_event_and_bosses_carry_to_the_interest_limit() {
        assert_eq!(role("", "raptor", "call"), Role::CreatureVocal);
        assert_eq!(role("", "raptor", "attack"), Role::CreatureAttack);
        assert_eq!(role("", "megatherium-alpha", "call"), Role::BossVocal);
        assert_eq!(role("", "irritator", "step"), Role::CreatureStep);
        assert_eq!(role("footstep", "human", "run_step"), Role::HumanStep);
        assert_eq!(role("", "besta-tupi", "shot"), Role::WeaponShot);
        assert_eq!(role("weapon", "besta-tupi", "equip"), Role::WeaponHandling);
        assert_eq!(role("impact", "besta-tupi", "impact"), Role::Impact);
        assert_eq!(role("foley", "rider", "saddle"), Role::Foley);
        assert_eq!(role("ui", "ui", "bag_open"), Role::Ui);

        let shot = propagation(
            &entry("weapon", "mosquete-cacador-alfa", "shot"),
            "mosquete-cacador-alfa",
        );
        assert_eq!(shot.max_distance_m, 48.0);
        let step = propagation(&entry("footstep", "human", "step"), "human");
        // An alpha borrowing its family's roar still carries like a mini-boss.
        assert_eq!(
            Role::of(
                &entry("creature", "megatherium", "call"),
                "megatherium-alpha"
            ),
            Role::BossVocal
        );
        assert!(shot.priority > step.priority && step.max_distance_m == 8.0);

        // A manifest override widens a role only up to the replicated radius.
        let mut roar = entry("creature", "carnotaurus", "call");
        roar.max_distance_m = Some(400.0);
        roar.priority = Some(88);
        let rule = propagation(&roar, "carnotaurus");
        assert_eq!((rule.max_distance_m, rule.priority), (48.0, 88));
    }

    #[test]
    fn rolloff_is_monotone_reaches_zero_smoothly_and_pans_toward_the_source_side() {
        let right = Vec2::X;
        let mut previous = hear(Vec2::ZERO, right, 22.0).gain;
        assert!((previous - 1.0).abs() < 1e-6);
        let mut largest_drop: f32 = 0.0;
        for step in 1..=220 {
            let heard = hear(Vec2::new(0.0, step as f32 * 0.1), right, 22.0);
            assert!(heard.gain <= previous + 1e-6);
            largest_drop = largest_drop.max(previous - heard.gain);
            previous = heard.gain;
        }
        assert!(previous < 1e-4);
        // No 10 cm of travel removes more than a sliver of level, including at the limit.
        assert!(largest_drop < 0.02);
        assert!(hear(Vec2::new(0.0, 21.9), right, 22.0).gain < 0.001);

        let (left, right_side) = (
            hear(Vec2::new(-6.0, 2.0), right, 22.0),
            hear(Vec2::new(6.0, 2.0), right, 22.0),
        );
        assert!(left.pan < -0.5 && right_side.pan > 0.5);
        assert!(right_side.pan <= MAX_PAN);
        // A source on top of the listener does not jump between ears.
        assert!(hear(Vec2::new(0.2, 0.0), right, 22.0).pan.abs() < 0.2);
        assert!(hear(Vec2::new(0.0, 1.0), right, 48.0).cutoff_hz > OPEN_CUTOFF_HZ);
        assert!(hear(Vec2::new(0.0, 40.0), right, 48.0).cutoff_hz < 4_000.0);
        assert_eq!(hear(Vec2::new(1.0, 0.0), right, 0.0).gain, 0.0);
    }

    #[test]
    fn a_full_pool_gives_up_its_least_important_then_quietest_voice() {
        let pool = [
            (25, 0.9, 0.1),
            (25, 0.2, 0.1),
            (90, 0.1, 0.4),
            (50, 0.5, 0.2),
        ];
        assert_eq!(steal(pool.into_iter(), 90), Some(1));
        assert_eq!(steal(pool.into_iter(), 25), Some(1));
        // Footsteps never displace shots, roars or impacts.
        assert_eq!(
            steal([(90, 0.1, 0.4), (75, 0.9, 0.1)].into_iter(), 25),
            None
        );
        // Equal priority and loudness: the oldest goes.
        assert_eq!(
            steal([(50, 0.5, 0.1), (50, 0.5, 0.6)].into_iter(), 50),
            Some(1)
        );
    }

    #[test]
    fn variation_stays_subtle_and_the_filter_is_a_unity_gain_low_pass() {
        let rule = Role::CreatureVocal.propagation();
        let (quiet, low) = vary(rule, 0.0, 0.0);
        let (loud, high) = vary(rule, 0.999, 0.999);
        assert!(quiet > 0.84 && loud < 1.19);
        assert!((low - 0.97).abs() < 1e-3 && (high - 1.03).abs() < 1e-3);
        assert_eq!(vary(Role::Ui.propagation(), 0.9, 0.1), (1.0, 1.0));

        let [b0, b1, b2, a1, a2] = lowpass(3_000.0, 48_000.0);
        // Unity at DC, a null at Nyquist.
        assert!(((b0 + b1 + b2) / (1.0 + a1 + a2) - 1.0).abs() < 1e-4);
        assert!((b0 - b1 + b2).abs() < 1e-6);
    }
}
