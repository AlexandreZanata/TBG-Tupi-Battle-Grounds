//! Remote entity clock anchoring, buffered sample tracks, and interpolation.

use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_4;
use std::time::Duration;

use bevy::prelude::Vec2;
use tbg_world_core::TICK_DURATION_MS;
use tbg_world_protocol::{EntityRow, Snapshot};

use super::playback::PlaybackClock;
use super::types::{EntityKey, REMOTE_SAMPLES, VIEW_STALE};
use super::{ACTION_DUAL_ATTACK, ACTION_SHOOT, ClientSync};
use crate::game::{ConfirmedShot, PresentedTravel, RenderEntity};

#[derive(Clone, Copy)]
pub(super) struct RemoteSample {
    pub server_ms: u128,
    pub row: EntityRow,
    pub travel: PresentedTravel,
    pub rider: crate::game::RiderFrame,
}

impl RemoteSample {
    fn position_cm(self) -> Vec2 {
        Vec2::new(self.row.x_cm as f32, self.row.z_cm as f32)
    }

    pub(super) fn shot(self) -> Option<ConfirmedShot> {
        matches!(self.row.action, ACTION_SHOOT | ACTION_DUAL_ATTACK).then_some(ConfirmedShot {
            seq: self.row.action_seq,
            weapon_id: self.row.weapon_id,
            target: self.rider.aim,
        })
    }

    pub(super) fn rider_at(self, target_ms: f64) -> crate::game::RiderFrame {
        let elapsed = (target_ms - self.server_ms as f64).max(0.0) as f32 / TICK_DURATION_MS as f32;
        crate::game::RiderFrame {
            ticks_left: (self.rider.ticks_left - elapsed).max(0.0),
            ..self.rider
        }
    }
}

#[derive(Default)]
pub(super) struct RemoteTrack {
    pub samples: VecDeque<RemoteSample>,
}

impl RemoteTrack {
    pub(super) fn observe(&mut self, mut sample: RemoteSample, cursor_ms: f64) {
        if self
            .samples
            .back()
            .is_some_and(|old| old.server_ms == sample.server_ms)
        {
            self.samples.pop_back();
        }
        if let Some(&last) = self.samples.back() {
            let delta = (sample.position_cm() - last.position_cm()) * 0.01;
            let interval = sample.server_ms.saturating_sub(last.server_ms);
            let seconds = interval as f32 * 0.001;
            let distance = delta.length();
            let cut = interval == 0
                || interval > VIEW_STALE.as_millis()
                || distance > (14.0 * seconds + 0.08).min(3.0)
                || last.row.content_ref != sample.row.content_ref
                || (last.row.life == tbg_world_protocol::EntityLife::Defeated)
                    != (sample.row.life == tbg_world_protocol::EntityLife::Defeated);
            sample.travel.distance_m = last.travel.distance_m;
            sample.travel.cut = last.travel.cut + u64::from(cut);
            if !cut {
                let outgoing = delta / seconds;
                sample.travel.distance_m += f64::from(distance);
                sample.travel.velocity_mps = outgoing;
                let len = self.samples.len();
                if len == 1 {
                    // There is no prior measured tangent at the initial sample.
                    self.samples[0].travel.velocity_mps = outgoing;
                } else {
                    let previous = self.samples[len - 2];
                    // Never revise a tangent for a segment already being shown.
                    if previous.travel.cut == last.travel.cut
                        && cursor_ms <= previous.server_ms as f64
                    {
                        let incoming = (last.position_cm() - previous.position_cm())
                            * (10.0 / (last.server_ms - previous.server_ms) as f32);
                        self.samples[len - 1].travel.velocity_mps =
                            support_tangent(incoming, outgoing);
                    }
                }
            }
        }
        if self.samples.len() == REMOTE_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub(super) fn render_at(&self, target_ms: f64) -> Option<RenderEntity> {
        let mut before = *self.samples.front()?;
        let last = *self.samples.back()?;
        if target_ms >= last.server_ms as f64 {
            return Some(interpolate(last, last, last, 0.0, target_ms));
        }
        if target_ms < before.server_ms as f64 {
            return Some(interpolate(
                before,
                before,
                *self.samples.back()?,
                0.0,
                target_ms,
            ));
        }
        for &after in self.samples.iter().skip(1) {
            if target_ms <= after.server_ms as f64 {
                let progress = ((target_ms - before.server_ms as f64)
                    / (after.server_ms - before.server_ms) as f64)
                    .clamp(0.0, 1.0) as f32;
                return Some(interpolate(
                    before,
                    after,
                    *self.samples.back()?,
                    progress,
                    target_ms,
                ));
            }
            before = after;
        }
        Some(interpolate(
            before,
            before,
            *self.samples.back()?,
            0.0,
            target_ms,
        ))
    }
}

/// Shape acceleration and braking along the confirmed chord. The spline cannot
/// take a spatial shortcut through the inside of a corner.
fn support_tangent(incoming: Vec2, outgoing: Vec2) -> Vec2 {
    let (a, b) = (incoming.length(), outgoing.length());
    if a < 0.001 || b < 0.001 || incoming.dot(outgoing) < 0.0 {
        return Vec2::ZERO;
    }
    (incoming / a + outgoing / b) * (a * b / (a + b))
}

fn trajectory(from: RemoteSample, to: RemoteSample, t: f32) -> (Vec2, PresentedTravel) {
    let (a, b) = (from.position_cm(), to.position_cm());
    let chord = b - a;
    let length = chord.length();
    if from.travel.cut != to.travel.cut || length < 0.0001 {
        let sample = if t < 1.0 { from } else { to };
        return (
            sample.position_cm(),
            PresentedTravel {
                velocity_mps: Vec2::ZERO,
                ..sample.travel
            },
        );
    }
    let seconds = (to.server_ms - from.server_ms) as f32 * 0.001;
    let direction = chord / length;
    let speed = length * 0.01 / seconds;
    // Nonnegative endpoint slopes with a sum <= 3 keep the cubic monotone.
    let tangent = |s: RemoteSample| (s.travel.velocity_mps.dot(direction) / speed).clamp(0.0, 1.5);
    let (m0, m1) = (tangent(from), tangent(to));
    let u = 1.0 - t;
    let progress = t * (t * (3.0 - 2.0 * t) + u * (u * m0 - t * m1));
    let slope = m0 * u * (1.0 - 3.0 * t) + 6.0 * u * t + m1 * t * (3.0 * t - 2.0);
    (
        a + chord * progress,
        PresentedTravel {
            velocity_mps: direction * (speed * slope.max(0.0)),
            distance_m: from.travel.distance_m
                + (to.travel.distance_m - from.travel.distance_m) * f64::from(progress),
            cut: from.travel.cut,
        },
    )
}

fn interpolate(
    from: RemoteSample,
    to: RemoteSample,
    newest: RemoteSample,
    progress: f32,
    target_ms: f64,
) -> RenderEntity {
    let sample = if progress >= 1.0 { to } else { from };
    let latest = sample.row;
    let (before, after) = (from.row, to.row);
    let from_facing = f32::from(before.facing);
    let facing_delta = (f32::from(after.facing) - from_facing + 4.0).rem_euclid(8.0) - 4.0;
    let (draw, travel) = trajectory(from, to, progress);
    RenderEntity {
        id: before.entity_id,
        generation: before.entity_generation,
        content_ref: latest.content_ref,
        x_cm: newest.row.x_cm as f32,
        z_cm: newest.row.z_cm as f32,
        draw_x_cm: draw.x,
        draw_z_cm: draw.y,
        travel,
        facing_radians: if from.travel.cut == to.travel.cut {
            (from_facing + facing_delta * progress).rem_euclid(8.0) * FRAC_PI_4
        } else {
            f32::from(latest.facing) * FRAC_PI_4
        },
        local: false,
        hp: newest.row.hp,
        max_hp: newest.row.max_hp,
        life: newest.row.life,
        action: latest.action,
        weapon_id: latest.weapon_id,
        action_seq: latest.action_seq,
        confirmed_shot: newest.shot(),
        pvp_flags: latest.pvp_flags,
        appearance: latest.appearance,
        level: latest.level,
        standing: latest.standing,
        rider: sample.rider_at(target_ms),
    }
}

impl ClientSync {
    /// The latest authoritative velocity of an entity in cm per second.
    pub(in crate::game) fn velocity(&self, key: EntityKey) -> Option<(f32, f32)> {
        let samples = &self.tracks.get(&key)?.samples;
        let last = samples.back()?;
        let previous = samples.iter().rev().nth(1)?;
        let elapsed = last.server_ms.checked_sub(previous.server_ms)? as f32 / 1000.0;
        (elapsed > 0.0).then(|| {
            (
                (last.row.x_cm - previous.row.x_cm) as f32 / elapsed,
                (last.row.z_cm - previous.row.z_cm) as f32 / elapsed,
            )
        })
    }

    pub(super) fn replace_tracks(&mut self, snapshot: &Snapshot, now: Duration) {
        let server_ms = u128::from(snapshot.server_tick) * u128::from(TICK_DURATION_MS);
        let clock = PlaybackClock::observe(self.anchor, server_ms, now);
        let cursor_ms = clock.playback_ms(now);
        self.anchor = Some(clock);
        self.server_tick = Some(snapshot.server_tick);
        let mut old = std::mem::take(&mut self.tracks);
        let key_of = |row: u8| {
            let entity = snapshot.rows.get(usize::from(row).checked_sub(1)?)?;
            Some((entity.entity_id, entity.entity_generation))
        };
        self.tracks = snapshot
            .rows
            .iter()
            .copied()
            .map(|row| {
                let key = (row.entity_id, row.entity_generation);
                let mut track = old.remove(&key).unwrap_or_default();
                let hint = row.rider.unwrap_or_default();
                let rider = crate::game::RiderFrame {
                    aim: key_of(hint.aim_row),
                    parked: key_of(hint.parked_row),
                    ticks_left: f32::from(hint.ticks_left),
                    landing: hint.landing_delta_cm.map(|(x, z)| {
                        bevy::prelude::Vec3::new(
                            (i64::from(row.x_cm) + i64::from(x)) as f32 * 0.01,
                            0.0,
                            (i64::from(row.z_cm) + i64::from(z)) as f32 * 0.01,
                        )
                    }),
                };
                track.observe(
                    RemoteSample {
                        server_ms,
                        travel: PresentedTravel::default(),
                        row,
                        rider,
                    },
                    cursor_ms,
                );
                (key, track)
            })
            .collect();
    }
}
