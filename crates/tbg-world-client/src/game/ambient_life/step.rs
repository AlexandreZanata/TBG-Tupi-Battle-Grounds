//! Frame context of the ambient simulation: decorative dice, the per-frame step every animal
//! reads and writes through, and the player's view the census hides spawns from.

use bevy::prelude::*;

use super::{AmbientCall, AmbientCalls, MAX_QUEUED_CALLS};
use crate::game::world_dressing::Dressing;

/// Cosine of the half-angle treated as "in view" (wider than the real frustum).
const VIEW_COS: f32 = 0.66;
const VIEW_FAR_M: f32 = 70.0;
/// Soaring giants stay visible much farther; their spawns and releases check this range.
pub(super) const VIEW_FAR_SOARING_M: f32 = 170.0;

/// xorshift64*: decorative randomness kept apart from every authoritative stream.
pub(super) struct Dice(u64);

impl Default for Dice {
    fn default() -> Self {
        Self(0x9e37_79b9_7f4a_7c15)
    }
}

impl Dice {
    pub(super) fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1_u64 << 24) as f32
    }

    pub(super) fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// What one simulation frame may read and emit.
pub(super) struct Step<'a> {
    pub(super) now: f32,
    pub(super) dt: f32,
    pub(super) player: Vec3,
    pub(super) dice: &'a mut Dice,
    pub(super) dressing: &'a Dressing,
    pub(super) calls: &'a mut AmbientCalls,
    pub(super) placed: &'a mut Vec<(Entity, Transform)>,
    pub(super) clips: &'a mut Vec<(Entity, &'static str, bool)>,
}

impl Step<'_> {
    pub(super) fn ground(&self, at: Vec2) -> f32 {
        self.dressing.height_at(at).unwrap_or(0.0)
    }

    pub(super) fn call(&mut self, key: &'static str, events: &[&'static str], at: Vec2, gain: f32) {
        if self.calls.0.len() >= MAX_QUEUED_CALLS || events.is_empty() {
            return;
        }
        let mut list = [""; 3];
        let count = events.len().min(3);
        list[..count].copy_from_slice(&events[..count]);
        self.calls.0.push(AmbientCall {
            key,
            events: list,
            count,
            at,
            gain,
        });
    }

    pub(super) fn animate(&mut self, entity: Entity, clip: &'static str, looped: bool) {
        self.clips.push((entity, clip, looped));
    }

    pub(super) fn place(&mut self, entity: Entity, transform: Transform) {
        self.placed.push((entity, transform));
    }
}

/// The player's camera, for "never spawn in view".
pub(super) struct View {
    pub(super) eye: Vec3,
    pub(super) forward: Vec3,
}

impl View {
    pub(super) fn sees(&self, at: Vec3) -> bool {
        self.sees_within(at, VIEW_FAR_M)
    }

    /// In the view cone and closer than `far`.
    pub(super) fn sees_within(&self, at: Vec3, far: f32) -> bool {
        let to = at - self.eye;
        let distance = to.length();
        distance < far && to.dot(self.forward) > VIEW_COS * distance
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_soaring_giant_counts_as_seen_beyond_the_small_animal_range() {
        let view = View {
            eye: Vec3::ZERO,
            forward: Vec3::Z,
        };
        let high = Vec3::new(0.0, 40.0, 80.0);
        assert!(!view.sees(high), "past the small-animal range");
        assert!(view.sees_within(high, VIEW_FAR_SOARING_M));
        assert!(
            !view.sees_within(-high, VIEW_FAR_SOARING_M),
            "behind the camera"
        );
    }

    #[test]
    fn the_dice_stay_in_the_unit_interval() {
        let mut dice = Dice::default();
        for _ in 0..1000 {
            let unit = dice.unit();
            assert!((0.0..1.0).contains(&unit));
        }
    }
}
