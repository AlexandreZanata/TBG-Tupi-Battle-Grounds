//! Bird flocks on shared routes (ENV13): every member follows its flock's loop at a fixed
//! slot, so a flock costs one route evaluation per member and never compares birds with each
//! other (no boids). A flock flies its loop, glides down to a perch (a crown top or open
//! ground), rests there with idle, look-around and hop clips, and takes off again on a timer
//! or as soon as the player comes too close. Soaring giants (Argentavis) glide the whole loop
//! banked into the turn, land only now and then, and take their time doing it.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::{Dice, Step, species::Species};

const LAND_S: f32 = 2.6;
const RISE_S: f32 = 1.5;
/// A soaring bird's landing glide and climb take this many times longer.
const SOAR_SLOW: f32 = 3.0;
/// Chance that a soaring bird lands when its circling time is up; otherwise it keeps soaring.
const SOAR_LANDS: f32 = 0.35;
/// Bank angle of a soaring bird into its turn, radians.
const SOAR_BANK: f32 = 0.28;
/// Spacing of members along the loop, metres.
const GAP_M: f32 = 1.7;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mode {
    Flying,
    Landing,
    Perched,
    TakingOff,
}

pub(super) struct Member {
    pub(super) entity: Entity,
    /// Side and height offset from the route.
    slot: Vec2,
    pub(super) at: Vec3,
    from: Vec3,
    rest: Vec3,
    yaw: f32,
    clip: &'static str,
    next_clip: f32,
}

pub(super) struct Flock {
    pub(super) species: usize,
    pub(super) members: Vec<Member>,
    pub(super) center: Vec2,
    radius: f32,
    altitude: f32,
    ground: f32,
    phase: f32,
    turn: f32,
    pub(super) mode: Mode,
    since: f32,
    until: f32,
    next_call: f32,
    land_s: f32,
    rise_s: f32,
}

impl Flock {
    /// A flock entering its loop at `phase`; members are spawned by the caller.
    pub(super) fn new(
        species: usize,
        kind: &Species,
        center: Vec2,
        radius: f32,
        ground: f32,
        phase: f32,
        dice: &mut Dice,
        now: f32,
    ) -> Self {
        Self {
            species,
            members: Vec::new(),
            center,
            radius,
            altitude: dice.range(kind.altitude.0, kind.altitude.1),
            ground,
            phase,
            turn: if dice.unit() < 0.5 { 1.0 } else { -1.0 },
            mode: Mode::Flying,
            since: now,
            until: now + dice.range(14.0, 30.0),
            next_call: now + dice.range(2.0, 7.0),
            land_s: if kind.soars {
                LAND_S * SOAR_SLOW
            } else {
                LAND_S
            },
            rise_s: if kind.soars {
                RISE_S * SOAR_SLOW
            } else {
                RISE_S
            },
        }
    }

    pub(super) fn join(&mut self, entity: Entity, dice: &mut Dice) {
        let index = self.members.len() as f32;
        let side = if self.members.len() % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        let slot = Vec2::new(side * (0.5 + 0.35 * index), dice.range(-0.6, 0.6));
        let at = self.flight(self.members.len(), slot, 0.0);
        self.members.push(Member {
            entity,
            slot,
            at,
            from: at,
            rest: at,
            yaw: 0.0,
            clip: "",
            next_clip: 0.0,
        });
    }

    /// Where the route puts the loop at `phase`.
    fn route(&self, phase: f32) -> Vec3 {
        let (s, c) = phase.sin_cos();
        Vec3::new(
            self.center.x + c * self.radius,
            self.ground + self.altitude + (phase * 2.0).sin() * 1.2,
            self.center.y + s * self.radius * 0.72,
        )
    }

    /// The flight position of member `index` with its slot, bobbing with time `t`.
    fn flight(&self, index: usize, slot: Vec2, t: f32) -> Vec3 {
        let phase = self.phase - self.turn * index as f32 * GAP_M / self.radius;
        let here = self.route(phase);
        let ahead = self.route(phase + self.turn * 0.05) - here;
        let side = ahead.cross(Vec3::Y).normalize_or_zero();
        here + side * slot.x + Vec3::Y * (slot.y + (t * 1.9 + index as f32 * 1.3).sin() * 0.25)
    }

    /// Roughly where the next member to join will appear.
    pub(super) fn entry(&self) -> Vec3 {
        self.flight(self.members.len(), Vec2::ZERO, 0.0)
    }

    /// The point the flock is circling, for the census.
    pub(super) fn anchor(&self) -> Vec3 {
        self.center.extend(self.ground).xzy()
    }

    /// Advance one frame. `perch` is where the flock would settle now, if anywhere.
    pub(super) fn update(
        &mut self,
        kind: &Species,
        step: &mut Step<'_>,
        perch: impl FnOnce() -> Option<Vec3>,
    ) {
        let (now, dt) = (step.now, step.dt);
        self.phase += self.turn * kind.speed / self.radius * dt;
        let near = self
            .members
            .iter()
            .any(|m| m.at.xz().distance(step.player.xz()) < kind.flee_m);
        match self.mode {
            Mode::Flying if now > self.until && kind.soars && step.dice.unit() > SOAR_LANDS => {
                self.until = now + step.dice.range(20.0, 40.0);
            }
            Mode::Flying if now > self.until => match perch() {
                Some(spot) => self.begin_landing(spot, step.dice, now),
                None => self.until = now + step.dice.range(10.0, 20.0),
            },
            Mode::Landing if near => self.take_off(kind, step, true),
            Mode::Landing if now - self.since >= self.land_s => {
                self.mode = Mode::Perched;
                self.since = now;
                self.until = now + step.dice.range(12.0, 28.0);
            }
            Mode::Perched if near || now > self.until => self.take_off(kind, step, near),
            Mode::TakingOff if now - self.since >= self.rise_s => {
                self.mode = Mode::Flying;
                self.since = now;
                self.until = now + step.dice.range(18.0, 40.0);
            }
            _ => {}
        }
        self.move_members(kind, step);
        self.call(kind, step);
    }

    fn begin_landing(&mut self, spot: Vec3, dice: &mut Dice, now: f32) {
        self.mode = Mode::Landing;
        self.since = now;
        let spread = (self.members.len() as f32).sqrt() * 0.5;
        for member in &mut self.members {
            member.from = member.at;
            let offset = Vec2::from_angle(dice.unit() * 2.0 * PI) * dice.unit().sqrt() * spread;
            member.rest = spot + Vec3::new(offset.x, 0.0, offset.y);
        }
    }

    fn take_off(&mut self, kind: &Species, step: &mut Step<'_>, alarmed: bool) {
        self.mode = Mode::TakingOff;
        self.since = step.now;
        for member in &mut self.members {
            member.from = member.at;
        }
        if let Some(first) = self.members.first() {
            let at = first.at.xz();
            if alarmed {
                step.call(kind.sound, &["alarm", "takeoff"], at, 0.9);
            }
            step.call(kind.sound, &["takeoff", "flap"], at, 0.8);
        }
    }

    fn move_members(&mut self, kind: &Species, step: &mut Step<'_>) {
        let (now, mode, since) = (step.now, self.mode, self.since);
        let bank = if kind.soars && mode == Mode::Flying {
            self.turn * SOAR_BANK
        } else {
            0.0
        };
        let positions: Vec<Vec3> = (0..self.members.len())
            .map(|i| self.flight(i, self.members[i].slot, now))
            .collect();
        for (index, member) in self.members.iter_mut().enumerate() {
            let before = member.at;
            let t = (now - since).max(0.0);
            let (at, clip, looped) = match mode {
                Mode::Flying => {
                    let glide = kind.soars || (self.phase * 1.3 + index as f32).sin() > 0.55;
                    let clip = if glide { "fly_glide" } else { "fly_flap" };
                    (positions[index], clip, true)
                }
                Mode::Landing => {
                    let k = (t / self.land_s).min(1.0);
                    let eased = k * k * (3.0 - 2.0 * k);
                    let arc = Vec3::Y * (k * PI).sin() * 1.2;
                    let at = member.from.lerp(member.rest, eased) + arc;
                    if k > 0.78 {
                        (at, "land", false)
                    } else {
                        (at, "fly_glide", true)
                    }
                }
                Mode::TakingOff => {
                    let k = (t / self.rise_s).min(1.0);
                    let at = member.from.lerp(positions[index], k * k);
                    if k < 0.55 {
                        (at, "takeoff", false)
                    } else {
                        (at, "fly_flap", true)
                    }
                }
                Mode::Perched => perched(member, kind, step),
            };
            member.at = at;
            let travel = at - before;
            if travel.xz().length_squared() > 1e-6 {
                member.yaw = travel.x.atan2(travel.z);
            }
            if clip != member.clip {
                member.clip = clip;
                step.animate(member.entity, clip, looped);
            }
            let pitch = if mode == Mode::Perched {
                0.0
            } else {
                (-travel.y).atan2(travel.xz().length().max(1e-4)) * 0.6
            };
            step.place(
                member.entity,
                Transform::from_translation(at).with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    member.yaw,
                    pitch,
                    bank,
                )),
            );
        }
    }

    fn call(&mut self, kind: &Species, step: &mut Step<'_>) {
        if step.now < self.next_call || self.members.is_empty() {
            return;
        }
        self.next_call = step.now + step.dice.range(5.0, 14.0);
        let member = &self.members
            [(step.dice.unit() * self.members.len() as f32) as usize % self.members.len()];
        let at = member.at.xz();
        if self.members.len() >= 3 && step.dice.unit() < 0.3 {
            step.call(kind.sound, &["flock", kind.calls[0]], at, 0.8);
        } else {
            let pick = (step.dice.unit() * kind.calls.len() as f32) as usize % kind.calls.len();
            step.call(kind.sound, &[kind.calls[pick], kind.calls[0]], at, 0.75);
        }
    }
}

/// A resting bird: idles, looks around and, for hopping species, hops a little.
fn perched(member: &mut Member, kind: &Species, step: &mut Step<'_>) -> (Vec3, &'static str, bool) {
    if step.now >= member.next_clip {
        member.next_clip = step.now + step.dice.range(1.8, 4.5);
        let roll = step.dice.unit();
        let clip = if kind.hops && roll < 0.3 {
            let hop = Vec2::from_angle(step.dice.unit() * 2.0 * PI) * 0.25;
            member.rest += Vec3::new(hop.x, 0.0, hop.y);
            if kind.perch == super::species::Perch::Ground {
                member.rest.y = step.ground(member.rest.xz());
            }
            "hop"
        } else if roll < 0.55 {
            "look_around"
        } else if roll < 0.8 {
            "perch"
        } else {
            "idle"
        };
        return (member.rest, clip, clip != "hop");
    }
    let clip = if member.clip == "land" {
        "idle"
    } else {
        member.clip
    };
    (member.at.lerp(member.rest, 0.25), clip, clip != "hop")
}
