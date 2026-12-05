//! Deterministic wander for an animal on display: rest, walk to a fresh spot of its pen, or turn
//! to watch a visitor at the fence. Pure and client-only (ADR-0051).

use bevy::math::{Rect, Vec2};

/// What the animal is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    Rest,
    Walk,
    Watch,
}

/// How a family walks and turns, in metres and radians per second.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gait {
    pub(super) speed: f32,
    pub(super) turn: f32,
}

/// Pen mates keep at least this far apart when they pick a new spot.
const MATE_GAP_M: f32 = 3.2;
/// A walk passes no closer than this to a mate's spot (or a fixed post), so bodies never cross.
const PASS_M: f32 = 1.6;
const ARRIVE_M: f32 = 0.25;
/// The body only walks once it roughly faces where it goes.
const FACING_RAD: f32 = 0.6;

/// xorshift64*: decorative randomness, seeded per slot and kept apart from every
/// authoritative stream.
#[derive(Clone, Debug)]
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

#[derive(Clone, Debug)]
pub(super) struct Wander {
    pub(super) at: Vec2,
    pub(super) yaw: f32,
    pub(super) act: Act,
    pub(super) target: Vec2,
    until: f32,
    dice: Dice,
}

/// The yaw that faces `to` from `from`; the asset front is +z at yaw 0.
pub(super) fn facing(from: Vec2, to: Vec2) -> f32 {
    let d = to - from;
    d.x.atan2(d.y)
}

/// Distance from `p` to the segment `a`–`b`.
fn segment_distance(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn wrap(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

impl Wander {
    pub(super) fn new(at: Vec2, yaw: f32, seed: u64) -> Self {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let until = dice.range(1.0, 6.0);
        Self {
            at,
            yaw,
            act: Act::Rest,
            target: at,
            until,
            dice,
        }
    }

    /// Advance one frame. `area` is where the body's centre may stand, `mates` the spots the
    /// pen's other animals hold (and any fixed post), and `visitor` the player while standing
    /// close to the fence.
    pub(super) fn step(
        &mut self,
        area: Rect,
        mates: &[Vec2],
        visitor: Option<Vec2>,
        gait: Gait,
        (now, dt): (f32, f32),
    ) {
        match self.act {
            Act::Walk => self.walk(gait, now, dt),
            Act::Watch => {
                if let Some(visitor) = visitor {
                    self.turn_to(facing(self.at, visitor), gait.turn * 0.6, dt);
                }
                if now >= self.until || visitor.is_none() {
                    self.rest(now);
                }
            }
            Act::Rest if now >= self.until => self.choose(area, mates, visitor, now),
            Act::Rest => {}
        }
        self.at = self.at.clamp(area.min, area.max);
    }

    fn rest(&mut self, now: f32) {
        self.act = Act::Rest;
        self.until = now + self.dice.range(4.0, 11.0);
    }

    fn choose(&mut self, area: Rect, mates: &[Vec2], visitor: Option<Vec2>, now: f32) {
        if visitor.is_some() && self.dice.unit() < 0.35 {
            self.act = Act::Watch;
            self.until = now + self.dice.range(3.0, 6.5);
            return;
        }
        if self.dice.unit() < 0.3 {
            self.rest(now);
            return;
        }
        for _ in 0..6 {
            let spot = Vec2::new(
                self.dice.range(area.min.x, area.max.x),
                self.dice.range(area.min.y, area.max.y),
            );
            let clear = mates.iter().all(|&m| {
                m.distance(spot) >= MATE_GAP_M && segment_distance(self.at, spot, m) >= PASS_M
            });
            if clear && spot.distance(self.at) > 1.5 {
                self.target = spot;
                self.act = Act::Walk;
                return;
            }
        }
        self.rest(now);
    }

    fn walk(&mut self, gait: Gait, now: f32, dt: f32) {
        let to = self.target - self.at;
        if to.length() < ARRIVE_M {
            self.rest(now);
            return;
        }
        let error = self.turn_to(facing(self.at, self.target), gait.turn, dt);
        if error.abs() < FACING_RAD {
            let step = (gait.speed * error.cos() * dt).min(to.length());
            self.at += Vec2::new(self.yaw.sin(), self.yaw.cos()) * step;
        }
    }

    /// Turn toward `wanted` at `rate`; returns the error left.
    fn turn_to(&mut self, wanted: f32, rate: f32, dt: f32) -> f32 {
        let error = wrap(wanted - self.yaw);
        let turn = error.clamp(-rate * dt, rate * dt);
        self.yaw = wrap(self.yaw + turn);
        wrap(wanted - self.yaw)
    }

    pub(super) fn moving(&self) -> bool {
        self.act == Act::Walk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAIT: Gait = Gait {
        speed: 1.1,
        turn: 1.6,
    };

    #[test]
    fn ranch_a3_an_animal_never_leaves_its_pen_area() {
        let area = Rect::new(11.2, -61.5, 17.0, -57.0);
        let mut wander = Wander::new(Vec2::new(13.0, -59.5), 0.0, 7);
        let mut walked = 0.0;
        let mut last = wander.at;
        for frame in 0..60 * 600 {
            let now = frame as f32 / 60.0;
            let visitor = (frame / 900 % 2 == 0).then_some(Vec2::new(8.4, -59.5));
            wander.step(
                area,
                &[Vec2::new(16.0, -63.0)],
                visitor,
                GAIT,
                (now, 1.0 / 60.0),
            );
            assert!(area.contains(wander.at), "left the pen at {:?}", wander.at);
            walked += wander.at.distance(last);
            last = wander.at;
        }
        assert!(walked > 20.0, "it should stroll, walked {walked} m");
    }

    #[test]
    fn a_walk_never_crosses_the_training_post() {
        // The training ring's wander area and its tethering post, in metres.
        let area = Rect::new(24.15, -88.35, 29.85, -80.65);
        let post = Vec2::new(27.0, -84.5);
        let mut wander = Wander::new(Vec2::new(27.0, -81.0), 0.0, 11);
        let mut walked = 0.0;
        let mut last = wander.at;
        for frame in 0..60 * 900 {
            let now = frame as f32 / 60.0;
            wander.step(area, &[post], None, GAIT, (now, 1.0 / 60.0));
            assert!(
                wander.at.distance(post) > 1.2,
                "walked into the post at {:?}",
                wander.at
            );
            walked += wander.at.distance(last);
            last = wander.at;
        }
        assert!(
            walked > 20.0,
            "it should still circle the ring, walked {walked} m"
        );
    }

    #[test]
    fn the_same_slot_draws_the_same_routine() {
        let area = Rect::new(0.0, 0.0, 6.0, 6.0);
        let run = |seed| {
            let mut w = Wander::new(Vec2::splat(3.0), 0.0, seed);
            for frame in 0..3600 {
                w.step(area, &[], None, GAIT, (frame as f32 / 60.0, 1.0 / 60.0));
            }
            (w.at, w.yaw)
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }
}
