//! Procedural idle gestures as eased pose offsets in the actor's own frame.
//!
//! Every gesture starts and ends at the rest pose, so an authored clip of the
//! same name can replace it without a pop. Angles are radians: `x` turns left,
//! `y` pitches the nose down (and so lifts a tail) and `z` rolls about the forward axis.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Gesture {
    LookLeft,
    LookRight,
    LookAround,
    HeadTilt,
    Alert,
    SniffGround,
    Graze,
    Peck,
    HeadShake,
    TailAdjust,
    JawFlex,
    Groom,
    Stretch,
    Snort,
    EarFlick,
    WeightShift,
    ShoulderAdjust,
    DeepBreath,
    Settle,
}

/// Offsets from the animated pose. Unused channels stay zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pose {
    pub chest: Vec3,
    pub neck: Vec3,
    pub head: Vec3,
    /// Yaw and pitch at the tail base; later segments follow with less.
    pub tail: Vec2,
    pub jaw: f32,
    pub shoulders: f32,
    pub ears: f32,
    /// Added to the breathing intensity while the gesture lasts.
    pub breath: f32,
}

impl Pose {
    pub(super) fn scaled(mut self, weight: f32) -> Self {
        self.chest *= weight;
        self.neck *= weight;
        self.head *= weight;
        self.tail *= weight;
        self.jaw *= weight;
        self.shoulders *= weight;
        self.ears *= weight;
        self.breath *= weight;
        self
    }

    pub(super) fn plus(mut self, other: Self) -> Self {
        self.chest += other.chest;
        self.neck += other.neck;
        self.head += other.head;
        self.tail += other.tail;
        self.jaw += other.jaw;
        self.shoulders += other.shoulders;
        self.ears += other.ears;
        self.breath += other.breath;
        self
    }
}

fn ease(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Rises until `rise`, holds, and returns to rest between `fall` and the end.
fn hold(t: f32, rise: f32, fall: f32) -> f32 {
    ease(t / rise) * (1.0 - ease((t - fall) / (1.0 - fall)))
}

/// One smooth bump between `from` and `to`.
fn bump(t: f32, from: f32, to: f32) -> f32 {
    hold(((t - from) / (to - from)).clamp(0.0, 1.0), 0.5, 0.5)
}

impl Gesture {
    pub(super) fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "look_left" => Self::LookLeft,
            "look_right" => Self::LookRight,
            "look_around" => Self::LookAround,
            "head_tilt" => Self::HeadTilt,
            "alert" => Self::Alert,
            "sniff_ground" => Self::SniffGround,
            "graze" => Self::Graze,
            "peck" => Self::Peck,
            "head_shake" => Self::HeadShake,
            "tail_adjust" => Self::TailAdjust,
            "jaw_flex" => Self::JawFlex,
            "groom" => Self::Groom,
            "stretch" => Self::Stretch,
            "snort" => Self::Snort,
            "ear_flick" => Self::EarFlick,
            "weight_shift" => Self::WeightShift,
            "shoulder_adjust" => Self::ShoulderAdjust,
            "deep_breath" => Self::DeepBreath,
            "settle" => Self::Settle,
            _ => return None,
        })
    }

    /// Whether the gesture leaves the torso leaning to `side` once it ends.
    pub(super) const fn shifts_stance(self) -> bool {
        matches!(self, Self::WeightShift | Self::Settle)
    }

    /// The pose at `t` in 0..1 of a gesture lasting `seconds`. `side` is +1 or -1.
    pub(super) fn sample(self, t: f32, seconds: f32, amount: f32, side: f32) -> Pose {
        let mut pose = Pose::default();
        // A cyclic detail inside a held pose: `rate` beats per second.
        let beat = |rate: f32| (t * seconds * rate * TAU).sin();
        match self {
            Self::LookLeft | Self::LookRight => {
                let turn = if self == Self::LookLeft { 1.0 } else { -1.0 };
                // The eyes lead: the head overshoots slightly, then settles on the target.
                let reach = hold(t, 0.20, 0.76) + 0.07 * bump(t, 0.12, 0.34);
                pose.head.x = 0.56 * turn * reach;
                pose.neck.x = 0.24 * turn * hold(t, 0.26, 0.72);
                pose.head.y = -0.04 * reach;
                pose.chest.x = 0.05 * turn * hold(t, 0.32, 0.68);
            }
            Self::LookAround => {
                let first = hold((t / 0.48).min(1.0), 0.30, 0.70);
                let second = hold(((t - 0.44) / 0.56).clamp(0.0, 1.0), 0.28, 0.72);
                let sweep = side * (0.50 * first - 0.56 * second);
                pose.head.x = sweep;
                pose.neck.x = 0.42 * sweep;
                pose.chest.x = 0.10 * sweep;
                pose.head.y = -0.05 * (first + second);
            }
            Self::HeadTilt => {
                let lean = hold(t, 0.14, 0.80);
                pose.head.z = 0.34 * side * lean;
                pose.head.x = 0.12 * side * lean;
                pose.neck.z = 0.08 * side * lean;
            }
            Self::Alert => {
                let rise = hold(t, 0.12, 0.82);
                pose.neck.y = -0.20 * rise;
                pose.head.y = 0.09 * rise;
                pose.chest.y = -0.04 * rise;
                pose.ears = 0.6 * rise;
                pose.tail.y = 0.06 * rise;
            }
            Self::SniffGround | Self::Graze => {
                // A small lift anticipates the reach; the tail rises to balance the lowered head.
                let reach = hold(t, 0.24, 0.80) - 0.10 * bump(t, 0.0, 0.14);
                let low = hold(t, 0.30, 0.74);
                pose.chest.y = 0.20 * reach;
                pose.neck.y = 0.62 * reach;
                pose.head.y = 0.30 * reach;
                pose.tail.y = 0.12 * reach;
                if self == Self::SniffGround {
                    pose.head.y += 0.035 * beat(2.6) * low;
                    pose.head.x = 0.10 * side * bump(t, 0.36, 0.70);
                    pose.breath = 0.35 * low;
                } else {
                    pose.jaw = 0.10 * beat(1.7).abs() * low;
                    pose.head.x = 0.06 * side * beat(0.23) * low;
                }
            }
            Self::Peck => {
                let strike = bump(t, 0.18, 0.36) + bump(t, 0.50, 0.68);
                pose.neck.y = 0.70 * strike;
                pose.head.y = 0.34 * strike;
                pose.chest.y = 0.14 * strike;
                pose.jaw = 0.12 * (bump(t, 0.24, 0.34) + bump(t, 0.56, 0.66));
                pose.tail.y = 0.10 * strike;
            }
            Self::HeadShake => {
                let fade = hold(t, 0.12, 0.45);
                pose.head.z = 0.20 * beat(5.5) * fade;
                pose.neck.z = 0.07 * beat(5.5) * fade;
                pose.ears = 0.5 * beat(11.0) * fade;
            }
            Self::TailAdjust => {
                let sweep = hold(t, 0.28, 0.70);
                pose.tail = Vec2::new(0.34 * side * sweep, 0.08 * sweep);
            }
            Self::JawFlex => {
                let open = hold(t, 0.26, 0.62);
                pose.jaw = 0.40 * open;
                pose.head.y = -0.12 * open;
                pose.neck.y = -0.06 * open;
                pose.breath = 0.3 * open;
            }
            Self::Groom => {
                let turn = hold(t, 0.24, 0.80);
                let nibble = hold(t, 0.34, 0.72);
                pose.neck.x = 0.80 * side * turn;
                pose.head.x = 0.62 * side * turn;
                pose.head.y = 0.22 * turn + 0.05 * beat(3.2) * nibble;
                pose.chest.x = 0.10 * side * turn;
                pose.jaw = 0.07 * beat(3.2).abs() * nibble;
            }
            Self::Stretch => {
                let reach = hold(t, 0.34, 0.70);
                pose.chest.y = -0.13 * reach;
                pose.neck.y = -0.20 * reach;
                pose.head.y = -0.10 * reach;
                pose.tail.y = 0.22 * reach;
                pose.shoulders = -0.8 * reach;
                pose.jaw = 0.16 * bump(t, 0.40, 0.68);
                pose.breath = 0.6 * reach;
            }
            Self::Snort => {
                pose.head.y = 0.20 * bump(t, 0.14, 0.42) - 0.12 * bump(t, 0.38, 0.74);
                pose.neck.y = 0.08 * bump(t, 0.14, 0.42);
                pose.ears = 0.5 * bump(t, 0.30, 0.80);
                pose.breath = 0.9 * bump(t, 0.10, 0.60);
            }
            Self::EarFlick => {
                pose.ears = beat(7.0) * hold(t, 0.15, 0.55);
            }
            Self::WeightShift | Self::Settle => {
                // The lasting lean lives in the stance; this is the transient effort of moving.
                let effort = bump(t, 0.10, 0.80);
                pose.chest.y = 0.03 * effort;
                pose.shoulders = 0.2 * effort;
            }
            Self::ShoulderAdjust => {
                let roll = bump(t, 0.12, 0.66);
                pose.shoulders = roll;
                pose.chest.y = -0.04 * roll;
                pose.head.z = 0.05 * side * bump(t, 0.30, 0.90);
            }
            Self::DeepBreath => {
                let fill = hold(t, 0.38, 0.62);
                pose.breath = 1.1 * fill;
                pose.chest.y = -0.06 * fill;
                pose.head.y = -0.05 * fill;
                pose.shoulders = 0.45 * fill;
            }
        }
        pose.scaled(amount)
    }
}

/// How far the torso leans while a weight shift moves it from one side to the other.
pub(super) fn lean(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * ease(progress)
}

/// The lasting torso lean after a weight shift, eased from the previous side.
pub(super) fn stance(from: f32, to: f32, progress: f32) -> Pose {
    let lean = lean(from, to, progress);
    Pose {
        chest: Vec3::new(0.05 * lean, 0.0, 0.07 * lean),
        neck: Vec3::new(-0.02 * lean, 0.0, -0.035 * lean),
        head: Vec3::new(-0.02 * lean, 0.0, -0.03 * lean),
        ..Pose::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&str; 19] = [
        "look_left",
        "look_right",
        "look_around",
        "head_tilt",
        "alert",
        "sniff_ground",
        "graze",
        "peck",
        "head_shake",
        "tail_adjust",
        "jaw_flex",
        "groom",
        "stretch",
        "snort",
        "ear_flick",
        "weight_shift",
        "shoulder_adjust",
        "deep_breath",
        "settle",
    ];

    #[test]
    fn every_gesture_starts_and_ends_at_rest_within_joint_limits() {
        for name in ALL {
            let gesture = Gesture::parse(name).unwrap();
            for side in [-1.0, 1.0] {
                for edge in [0.0, 1.0] {
                    let pose = gesture.sample(edge, 4.0, 1.0, side);
                    assert_eq!(pose, Pose::default(), "{name} at {edge}");
                }
                for step in 0..=200 {
                    let pose = gesture.sample(step as f32 / 200.0, 4.0, 1.0, side);
                    let turn = pose.neck + pose.head;
                    assert!(turn.x.abs() < 1.5 && turn.y.abs() < 1.1 && turn.z.abs() < 0.5);
                    assert!(pose.chest.abs().max_element() < 0.25, "{name}");
                    assert!((-0.01..0.45).contains(&pose.jaw), "{name}");
                    assert!(pose.tail.abs().max_element() < 0.4, "{name}");
                }
            }
        }
        assert!(Gesture::parse("moonwalk").is_none());
    }

    #[test]
    fn stance_keeps_the_lean_after_the_shift() {
        assert_eq!(stance(-1.0, 1.0, 0.0), stance(-1.0, -1.0, 1.0));
        assert_eq!(stance(-1.0, 1.0, 1.0), stance(1.0, 1.0, 0.3));
        assert!(stance(0.0, 1.0, 1.0).chest.z > 0.06);
    }
}
