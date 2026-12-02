//! Remote entity clock anchoring, buffered sample tracks, and interpolation.

use std::collections::VecDeque;
use std::f32::consts::FRAC_PI_4;
use std::time::Duration;

use tbg_world_core::TICK_DURATION_MS;
use tbg_world_protocol::{EntityRow, Snapshot};

use super::types::{CLOCK_GAIN_DIVISOR, CLOCK_SNAP_MS, EntityKey, REMOTE_SAMPLES};
use super::{ACTION_DUAL_ATTACK, ACTION_SHOOT, ClientSync};
use crate::game::{ConfirmedShot, RenderEntity};

#[derive(Clone, Copy)]
pub(super) struct ClockAnchor {
    pub server_ms: u128,
    pub local_at: Duration,
}

impl ClockAnchor {
    pub(super) fn at(self, now: Duration) -> u128 {
        self.server_ms
            .saturating_add(now.saturating_sub(self.local_at).as_millis())
    }
}

#[derive(Clone, Copy)]
pub(super) struct RemoteSample {
    pub server_ms: u128,
    pub row: EntityRow,
    pub rider: crate::game::RiderFrame,
}

impl RemoteSample {
    pub(super) fn shot(self) -> Option<ConfirmedShot> {
        matches!(self.row.action, ACTION_SHOOT | ACTION_DUAL_ATTACK).then_some(ConfirmedShot {
            seq: self.row.action_seq,
            weapon_id: self.row.weapon_id,
            target: self.rider.aim,
        })
    }

    pub(super) fn rider_at(self, target_ms: u128) -> crate::game::RiderFrame {
        let elapsed = target_ms.saturating_sub(self.server_ms) as f32 / TICK_DURATION_MS as f32;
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
    pub(super) fn observe(&mut self, sample: RemoteSample) {
        if self
            .samples
            .back()
            .is_some_and(|old| old.server_ms == sample.server_ms)
        {
            self.samples.pop_back();
        }
        if self.samples.len() == REMOTE_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub(super) fn render_at(&self, target_ms: u128) -> Option<RenderEntity> {
        let mut before = *self.samples.front()?;
        for &after in self.samples.iter().skip(1) {
            if target_ms <= after.server_ms {
                let progress = target_ms.saturating_sub(before.server_ms) as f32
                    / (after.server_ms - before.server_ms) as f32;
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

fn interpolate(
    from: RemoteSample,
    to: RemoteSample,
    newest: RemoteSample,
    progress: f32,
    target_ms: u128,
) -> RenderEntity {
    let sample = if progress >= 1.0 { to } else { from };
    let latest = sample.row;
    let (before, after) = (from.row, to.row);
    let from_facing = f32::from(before.facing);
    let facing_delta = (f32::from(after.facing) - from_facing + 4.0).rem_euclid(8.0) - 4.0;
    let x_cm = before.x_cm as f32 + (after.x_cm as f32 - before.x_cm as f32) * progress;
    let z_cm = before.z_cm as f32 + (after.z_cm as f32 - before.z_cm as f32) * progress;
    RenderEntity {
        id: before.entity_id,
        generation: before.entity_generation,
        content_ref: latest.content_ref,
        x_cm,
        z_cm,
        draw_x_cm: x_cm,
        draw_z_cm: z_cm,
        facing_radians: (from_facing + facing_delta * progress).rem_euclid(8.0) * FRAC_PI_4,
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

    pub(super) fn replace_tracks(&mut self, snapshot: Snapshot, now: Duration) {
        let server_ms = u128::from(snapshot.server_tick) * u128::from(TICK_DURATION_MS);
        let estimated = self.anchor.map_or(server_ms, |anchor| {
            let current = anchor.at(now) as i128;
            let error = server_ms as i128 - current;
            if error.abs() > CLOCK_SNAP_MS {
                server_ms
            } else {
                (current + error / CLOCK_GAIN_DIVISOR).max(0) as u128
            }
        });
        self.anchor = Some(ClockAnchor {
            server_ms: estimated,
            local_at: now,
        });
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
                track.observe(RemoteSample {
                    server_ms,
                    row,
                    rider,
                });
                (key, track)
            })
            .collect();
    }
}
