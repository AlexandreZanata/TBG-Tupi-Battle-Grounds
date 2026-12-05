//! Anatomical limits of the arm in combat (ART-015 V2): elbow range, reach, wrist swing and the
//! forearm's twist, each measured in its own bone's rest frame, never as world Euler angles.
//!
//! `humanoid_v2` hand bones point along +Y to the fingers with +X on the thumb side; the palm
//! faces +Z on the right hand and -Z on the left. A wrist's neutral is its bind (A-pose) relation
//! to the forearm, where the palm faces the thigh.

use bevy::prelude::*;

/// The elbow never closes tighter than this interior angle (soft tissue meets) …
pub(super) const ELBOW_MIN_INTERIOR: f32 = 0.61; // 35°
/// … nor opens into a locked, hyperextended arm: a target asks at most this share of its length.
pub(super) const REACH: f32 = 0.97;

/// Wrist range from neutral (radians): palmar flexion, extension, radial and ulnar deviation,
/// and the forearm's pronation or supination either way.
#[derive(Clone, Copy, Debug)]
pub(super) struct WristRange {
    pub flexion: f32,
    pub extension: f32,
    pub radial: f32,
    pub ulnar: f32,
    pub twist: f32,
}

/// A comfortable working range, inside the joint's passive limits (≈ 80°/70°/20°/35°/85°), so a
/// held grip never reads as strained.
pub(super) const WRIST: WristRange = WristRange {
    flexion: 1.13,   // 65°
    extension: 1.05, // 60°
    radial: 0.31,    // 18°
    ulnar: 0.56,     // 32°
    twist: 1.48,     // 85°
};

/// The joint's passive range (≈ 80°/70°/20°/38°/90°): where a wrist is finally held. The
/// comfortable range above only steers the arm's choice of elbow and grip; a pose between the two
/// is strained but real, past this one impossible.
pub(super) const WRIST_PASSIVE: WristRange = WristRange {
    flexion: 1.40,   // 80°
    extension: 1.22, // 70°
    radial: 0.35,    // 20°
    ulnar: 0.66,     // 38°
    twist: 1.57,     // 90°
};

/// Share of the wrist's twist the forearm takes: pronation turns the radius about the ulna along
/// the whole forearm, so the skin twists along it instead of wringing at the wrist.
pub(super) const FOREARM_TWIST_SHARE: f32 = 0.5;

/// A wrist's deviation from neutral: flexion (+ palmar), radial deviation (+ toward the thumb)
/// and twist about the hand's long axis (radians).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Wrist {
    pub flexion: f32,
    pub radial: f32,
    pub twist: f32,
}

impl Wrist {
    /// Read the wrist from the hand's rotation relative to its forearm (`local`) and the bind
    /// relation (`neutral`). `palmar` is +1 for the right hand, -1 for the left.
    ///
    /// Pronation happens along the forearm, before the wrist: the twist is taken first and the
    /// swing is read in the twisted (distal radius) frame, so a forearm that takes part of the
    /// twist leaves the wrist's flexion and deviation unchanged.
    pub(super) fn read(neutral: Quat, local: Quat, palmar: f32) -> Self {
        let delta = (neutral.inverse() * local).normalize();
        let length = delta.y.hypot(delta.w);
        // A swing of exactly a half turn has no defined twist: take none.
        let twist = if length > 1e-6 {
            Quat::from_xyzw(0.0, delta.y / length, 0.0, delta.w / length)
        } else {
            Quat::IDENTITY
        };
        let swing = (twist.inverse() * delta).normalize();
        // The shorter way round: q and -q are the same rotation.
        let swing = if swing.w < 0.0 { -swing } else { swing }.to_scaled_axis();
        Self {
            flexion: swing.x * palmar,
            radial: -swing.z,
            twist: wrap(2.0 * twist.y.atan2(twist.w)),
        }
    }

    /// The hand's rotation relative to its forearm for this wrist.
    pub(super) fn rotation(self, neutral: Quat, palmar: f32) -> Quat {
        let swing = Quat::from_scaled_axis(Vec3::new(self.flexion * palmar, 0.0, -self.radial));
        (neutral * Quat::from_rotation_y(self.twist) * swing).normalize()
    }

    /// This wrist inside `range`, and how far outside it was (radians, summed in quadrature).
    pub(super) fn limited(self, range: &WristRange) -> (Self, f32) {
        let flexion = self.flexion.clamp(-range.extension, range.flexion);
        let radial = self.radial.clamp(-range.ulnar, range.radial);
        let twist = self.twist.clamp(-range.twist, range.twist);
        let excess = Vec3::new(
            self.flexion - flexion,
            self.radial - radial,
            self.twist - twist,
        )
        .length();
        (
            Self {
                flexion,
                radial,
                twist,
            },
            excess,
        )
    }
}

fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// The longest shoulder-to-wrist distance a comfortable arm reaches.
pub(super) fn reach(upper: f32, lower: f32) -> f32 {
    (upper + lower) * REACH
}

/// The shortest shoulder-to-wrist distance before the elbow closes past its range.
pub(super) fn fold(upper: f32, lower: f32) -> f32 {
    (upper * upper + lower * lower - 2.0 * upper * lower * ELBOW_MIN_INTERIOR.cos())
        .max(0.0)
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrist_angles_are_read_in_the_hands_own_frame_and_rebuild_exactly() {
        // A neutral that is not the identity: the reading must not depend on world axes.
        let neutral = Quat::from_euler(EulerRot::YXZ, 0.4, -0.3, 1.1);
        for palmar in [1.0, -1.0] {
            let wrist = Wrist {
                flexion: 0.5,
                radial: -0.2,
                twist: 0.7,
            };
            let local = wrist.rotation(neutral, palmar);
            let read = Wrist::read(neutral, local, palmar);
            assert!((read.flexion - 0.5).abs() < 1e-4, "{read:?}");
            assert!((read.radial + 0.2).abs() < 1e-4, "{read:?}");
            assert!((read.twist - 0.7).abs() < 1e-4, "{read:?}");
        }
        // Palmar flexion turns the fingers toward the palm side of each hand (+Z right, -Z left).
        let flexed = Wrist {
            flexion: 0.6,
            ..default()
        };
        assert!((flexed.rotation(Quat::IDENTITY, 1.0) * Vec3::Y).z > 0.5);
        assert!((flexed.rotation(Quat::IDENTITY, -1.0) * Vec3::Y).z < -0.5);
        // Radial deviation turns the fingers toward the thumb side (+X).
        let radial = Wrist {
            radial: 0.3,
            ..default()
        };
        assert!((radial.rotation(Quat::IDENTITY, 1.0) * Vec3::Y).x > 0.25);
    }

    #[test]
    fn a_wrist_past_its_range_is_brought_back_and_the_excess_reported() {
        let strained = Wrist {
            flexion: -1.6,
            radial: 0.1,
            twist: 2.2,
        };
        let (kept, excess) = strained.limited(&WRIST);
        assert_eq!(kept.flexion, -WRIST.extension);
        assert_eq!(kept.radial, 0.1);
        assert_eq!(kept.twist, WRIST.twist);
        assert!(excess > 0.8);
        let (same, none) = kept.limited(&WRIST);
        assert_eq!(same, kept);
        assert_eq!(none, 0.0);
    }

    #[test]
    fn the_elbow_neither_locks_nor_folds_past_its_range() {
        let (upper, lower) = (0.29, 0.26);
        assert!(reach(upper, lower) < upper + lower);
        let closed = fold(upper, lower);
        // Law of cosines back to the interior angle.
        let interior =
            ((upper * upper + lower * lower - closed * closed) / (2.0 * upper * lower)).acos();
        assert!((interior - ELBOW_MIN_INTERIOR).abs() < 1e-4);
    }
}
