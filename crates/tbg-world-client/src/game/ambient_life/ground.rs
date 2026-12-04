//! Ground animals and dragonflies (ENV12, ENV13): a small home range each, short wander and
//! rest cycles, and a flight response when the player comes close.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{Step, species::Species};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Act {
    Rest,
    Walk,
    Flee,
}

pub(super) struct Critter {
    pub(super) species: usize,
    pub(super) entity: Entity,
    home: Vec2,
    pub(super) at: Vec2,
    target: Vec2,
    yaw: f32,
    act: Act,
    until: f32,
    clip: &'static str,
    next_call: f32,
    /// Set once a fleeing animal has run off; the census releases it.
    pub(super) gone: bool,
}

const RANGE_M: f32 = 3.5;
const FLEE_M: f32 = 7.0;
const HOP_M: f32 = 0.35;
const HOP_S: f32 = 0.45;

impl Critter {
    pub(super) fn new(species: usize, entity: Entity, at: Vec2, step: &mut Step<'_>) -> Self {
        Self {
            species,
            entity,
            home: at,
            at,
            target: at,
            yaw: step.dice.unit() * TAU,
            act: Act::Rest,
            until: step.now + step.dice.range(0.5, 2.5),
            clip: "",
            next_call: step.now + step.dice.range(4.0, 12.0),
            gone: false,
        }
    }

    pub(super) fn update(&mut self, kind: &Species, step: &mut Step<'_>) {
        let player = step.player.xz();
        if self.act != Act::Flee && self.at.distance(player) < kind.flee_m {
            let away = (self.at - player).normalize_or(Vec2::X);
            self.target = self.at + away * FLEE_M;
            self.act = Act::Flee;
            step.call(
                kind.sound,
                &["scurry", "rustle", kind.calls[0]],
                self.at,
                0.8,
            );
        }
        match self.act {
            Act::Rest if step.now > self.until => {
                let offset =
                    Vec2::from_angle(step.dice.unit() * TAU) * step.dice.range(1.0, RANGE_M);
                self.target = self.home + offset;
                self.act = Act::Walk;
            }
            Act::Walk | Act::Flee => self.travel(kind, step),
            Act::Rest => {}
        }
        let clip = match (self.act, kind.hops) {
            (Act::Rest, _) => self.rest_clip(step),
            (_, true) => "hop",
            (Act::Walk, false) => "walk",
            (Act::Flee, false) => "run",
        };
        if clip != self.clip {
            self.clip = clip;
            step.animate(self.entity, clip, true);
        }
        let ground = step.ground(self.at);
        step.place(
            self.entity,
            Transform::from_translation(self.at.extend(ground).xzy())
                .with_rotation(Quat::from_rotation_y(self.yaw)),
        );
        if step.now > self.next_call && self.at.distance(player) < 16.0 {
            self.next_call = step.now + step.dice.range(7.0, 18.0);
            step.call(kind.sound, kind.calls, self.at, 0.7);
        }
    }

    fn travel(&mut self, kind: &Species, step: &mut Step<'_>) {
        let speed = kind.speed * if self.act == Act::Flee { 2.8 } else { 1.0 };
        // Hoppers move in bursts: one hop per HOP_S, resting in between.
        let pace = if kind.hops {
            let k = (step.now / HOP_S).fract();
            if k < 0.6 { HOP_M / (HOP_S * 0.6) } else { 0.0 }
        } else {
            speed
        };
        let to = self.target - self.at;
        let reach = pace.max(speed * 0.2) * step.dt;
        if to.length() <= reach.max(0.05) {
            self.at = self.target;
            if self.act == Act::Flee {
                self.gone = true;
                self.home = self.at;
            }
            self.act = Act::Rest;
            self.until = step.now + step.dice.range(1.5, 4.5);
            return;
        }
        let direction = to.normalize();
        self.yaw = direction.x.atan2(direction.y);
        self.at += direction * pace * step.dt;
    }

    fn rest_clip(&self, step: &mut Step<'_>) -> &'static str {
        if self.clip == "idle" || self.clip == "look" || self.clip == "sniff" {
            // Keep the current rest clip; a new one only every few seconds.
            if step.dice.unit() > step.dt * 0.4 {
                return self.clip;
            }
        }
        match (step.dice.unit() * 3.0) as u8 {
            0 => "look",
            1 => "sniff",
            _ => "idle",
        }
    }
}

/// A dragonfly holding station over a pond or clearing and darting between hover points.
pub(super) struct Darter {
    pub(super) species: usize,
    pub(super) entity: Entity,
    home: Vec3,
    pub(super) at: Vec3,
    from: Vec3,
    target: Vec3,
    since: f32,
    until: f32,
    yaw: f32,
    started: bool,
    next_call: f32,
}

impl Darter {
    pub(super) fn new(species: usize, entity: Entity, home: Vec3, step: &mut Step<'_>) -> Self {
        Self {
            species,
            entity,
            home,
            at: home,
            from: home,
            target: home,
            since: step.now,
            until: step.now,
            yaw: 0.0,
            started: false,
            next_call: step.now + step.dice.range(2.0, 6.0),
        }
    }

    pub(super) fn update(&mut self, kind: &Species, step: &mut Step<'_>) {
        if !self.started {
            self.started = true;
            step.animate(self.entity, "fly", true);
        }
        let spooked = self.at.xz().distance(step.player.xz()) < kind.flee_m;
        if step.now >= self.until || spooked {
            let reach = if spooked { 4.0 } else { 2.5 };
            let offset = Vec2::from_angle(step.dice.unit() * TAU) * step.dice.range(0.6, reach);
            let ground = step.ground(self.home.xz() + offset);
            let height = step.dice.range(kind.altitude.0, kind.altitude.1);
            self.from = self.at;
            self.target = Vec3::new(
                self.home.x + offset.x,
                ground + height,
                self.home.z + offset.y,
            );
            self.since = step.now;
            self.until = step.now + step.dice.range(0.7, 2.3);
        }
        // Dart quickly to the new point, then hover with a faint tremble.
        let dart = (self.from.distance(self.target) / kind.speed).max(0.15);
        let k = ((step.now - self.since) / dart).min(1.0);
        let eased = 1.0 - (1.0 - k) * (1.0 - k);
        let tremble = Vec3::new(
            (step.now * 7.1).sin(),
            (step.now * 9.3).sin(),
            (step.now * 6.2).cos(),
        ) * 0.03;
        let next = self.from.lerp(self.target, eased) + tremble;
        let travel = next - self.at;
        if travel.xz().length_squared() > 1e-5 {
            self.yaw = travel.x.atan2(travel.z);
        }
        self.at = next;
        step.place(
            self.entity,
            Transform::from_translation(next).with_rotation(Quat::from_rotation_y(self.yaw)),
        );
        if step.now > self.next_call && next.xz().distance(step.player.xz()) < 6.0 {
            self.next_call = step.now + step.dice.range(3.0, 8.0);
            step.call(kind.sound, kind.calls, next.xz(), 0.6);
        }
    }
}
