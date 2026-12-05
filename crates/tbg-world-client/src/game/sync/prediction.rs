//! Local movement prediction, input replay reconciliation, and baseline snapshots.

use std::collections::VecDeque;
use std::time::Duration;

use crate::game::PresentedTravel;
use bevy::prelude::Vec2;
use tbg_world_core::{
    MovePose, MoveProfile, Position, TICK_DURATION_MS,
    content::{Catalog, DefinitionKind, RegionDefinition},
    step_movement,
};
use tbg_world_protocol::{EntityRow, Snapshot, WireError};

use super::ClientSync;
use super::contact::ContactField;
use super::types::{PendingMove, decode_facing};
use crate::game::ClientStatus;

/// Corrections up to this size (a contact push, a slide) glide instead of snapping.
const SOFT_CORRECTION_CM: f32 = 60.0;
const CORRECTION_GLIDE_TICKS: f32 = 2.0;

#[derive(Clone, Copy)]
pub(super) struct LocalMotion {
    pub baseline: MovePose,
    pub predicted: MovePose,
    /// Where the last fixed step started on screen; drawing glides from it
    /// to `predicted` over one tick instead of jumping at 20 Hz.
    pub shown_from: (f32, f32),
    pub stepped_at: Duration,
    /// Ticks the glide toward `predicted` lasts: one for a step, more for a small
    /// authoritative correction such as a contact push, so it never reads as a jump.
    glide_ticks: f32,
    pub travel: PresentedTravel,
    travel_from: f64,
    travel_started: Duration,
}

impl LocalMotion {
    pub(super) fn shown(&self, now: Duration) -> (f32, f32) {
        let tick = Duration::from_millis(u64::from(TICK_DURATION_MS)).as_secs_f32()
            * self.glide_ticks.max(1.0);
        let alpha = (now.saturating_sub(self.stepped_at).as_secs_f32() / tick).clamp(0.0, 1.0);
        let to = (
            self.predicted.position.x_cm as f32,
            self.predicted.position.z_cm as f32,
        );
        (
            self.shown_from.0 + (to.0 - self.shown_from.0) * alpha,
            self.shown_from.1 + (to.1 - self.shown_from.1) * alpha,
        )
    }

    pub(super) fn travel_at(&self, now: Duration) -> PresentedTravel {
        let tick = f64::from(TICK_DURATION_MS) * 0.001;
        let t = (now.saturating_sub(self.travel_started).as_secs_f64() / tick).min(1.0);
        PresentedTravel {
            distance_m: self.travel_from + (self.travel.distance_m - self.travel_from) * t,
            velocity_mps: if t < 1.0 {
                self.travel.velocity_mps
            } else {
                Vec2::ZERO
            },
            cut: self.travel.cut,
        }
    }

    pub(super) fn predicted_step(&mut self, pose: MovePose, now: Duration) {
        let delta = Vec2::new(
            (i64::from(pose.position.x_cm) - i64::from(self.predicted.position.x_cm)) as f32,
            (i64::from(pose.position.z_cm) - i64::from(self.predicted.position.z_cm)) as f32,
        ) * 0.01;
        self.travel_from = self.travel_at(now).distance_m;
        self.travel.distance_m += f64::from(delta.length());
        self.travel.velocity_mps = delta / (TICK_DURATION_MS as f32 * 0.001);
        self.travel_started = now;
        self.shown_from = self.shown(now);
        self.stepped_at = now;
        self.glide_ticks = 1.0;
        self.predicted = pose;
    }

    pub(super) fn reconcile(&mut self, previous: &Self, now: Duration) {
        self.travel = previous.travel;
        self.travel_from = previous.travel_from;
        self.travel_started = previous.travel_started;
        if self.predicted.position == previous.predicted.position {
            self.shown_from = previous.shown_from;
            self.stepped_at = previous.stepped_at;
            self.glide_ticks = previous.glide_ticks;
            return;
        }
        let shown = previous.shown(now);
        let at = (
            self.predicted.position.x_cm as f32,
            self.predicted.position.z_cm as f32,
        );
        if (at.0 - shown.0).hypot(at.1 - shown.1) > 300.0 {
            self.shown_from = at;
            self.travel.cut += 1;
            self.travel.velocity_mps = Vec2::ZERO;
            self.travel_from = self.travel.distance_m;
        } else {
            self.shown_from = shown;
            let error = (at.0 - shown.0).hypot(at.1 - shown.1);
            self.glide_ticks = if error <= SOFT_CORRECTION_CM {
                CORRECTION_GLIDE_TICKS
            } else {
                1.0
            };
        }
        self.stepped_at = now;
    }

    pub(super) fn stop_stride(&mut self, now: Duration) {
        self.travel = self.travel_at(now);
        self.travel.velocity_mps = Vec2::ZERO;
        self.travel_from = self.travel.distance_m;
        self.travel_started = now;
    }

    /// Replay the unacknowledged moves from the authoritative baseline, resolving
    /// simple contacts against the snapshot's bodies as the server will (ADR-0044).
    pub(super) fn replay(
        &mut self,
        moves: &VecDeque<PendingMove>,
        geometry: &RegionDefinition,
        profile: MoveProfile,
        contacts: &mut ContactField,
    ) {
        self.predicted = moves.iter().fold(self.baseline, |pose, movement| {
            let proposed = step_movement(geometry, pose, profile, movement.direction);
            contacts.step(geometry, pose, proposed)
        });
    }
}

impl ClientSync {
    pub(super) fn snapshot(&mut self, catalog: &Catalog, snapshot: Snapshot, now: Duration) {
        if !matches!(
            self.status,
            ClientStatus::AwaitingBaseline | ClientStatus::Active
        ) {
            return;
        }
        let mut progress = self.view.clone();
        match progress.accept(&snapshot, catalog.public_definition_count()) {
            Ok(()) => {}
            Err(WireError::UnestablishedEpoch | WireError::StaleView) => return,
            Err(_) => {
                self.request_recovery(now);
                return;
            }
        }
        if snapshot.last_resolved_client_seq >= self.sequence.next_expected() {
            self.request_recovery(now);
            return;
        }
        let Some(mut motion) = self.next_local_motion(catalog, &snapshot) else {
            self.request_recovery(now);
            return;
        };
        self.resolved_by_view = snapshot.last_resolved_client_seq;
        self.outstanding.retain(|seq| *seq > self.resolved_by_view);
        let covered = snapshot.last_applied_move_seq.max(self.resolved_by_view);
        self.pending_moves.retain(|movement| movement.seq > covered);
        if let Some((geometry, profile)) = self.movement_context(catalog) {
            let local = progress.region().map_or(0, |begin| begin.self_entity_id);
            self.contacts
                .rebuild(catalog, &snapshot.rows, local, profile.half_extent_cm());
            motion.replay(&self.pending_moves, geometry, profile, &mut self.contacts);
        }
        if let Some(previous) = &self.motion {
            motion.reconcile(previous, now);
        }
        self.view = progress;
        self.motion = Some(motion);
        self.attack_ready_tick = snapshot.self_attack_ready_tick;
        self.experience = snapshot.self_experience;
        self.replace_tracks(snapshot, now);
        if self
            .target
            .is_some_and(|target| !self.can_target(catalog, target))
        {
            self.target = None;
        }
        self.status = ClientStatus::Active;
        self.not_ready_since = None;
        self.last_snapshot_at = Some(now);
    }

    pub(super) fn next_local_motion(
        &self,
        catalog: &Catalog,
        snapshot: &Snapshot,
    ) -> Option<LocalMotion> {
        let begin = self.view.region()?;
        let local = snapshot
            .rows
            .iter()
            .find(|row| row.entity_id == begin.self_entity_id)?;
        // The local character rides a mount or walks as the rider (ADR-0027).
        let kind = catalog.definition_id(local.content_ref)?.kind;
        if kind != DefinitionKind::Mount && kind != DefinitionKind::Rider {
            return None;
        }
        let (geometry, profile) = self.context_for(catalog, Some(*local))?;
        let baseline = MovePose {
            position: Position::new(local.x_cm, local.z_cm),
            facing: decode_facing(local.facing)?,
        };
        geometry
            .is_walkable(baseline.position, profile.half_extent_cm())
            .then_some(LocalMotion {
                baseline,
                predicted: baseline,
                shown_from: (baseline.position.x_cm as f32, baseline.position.z_cm as f32),
                stepped_at: Duration::ZERO,
                glide_ticks: 1.0,
                travel: PresentedTravel::default(),
                travel_from: 0.0,
                travel_started: Duration::ZERO,
            })
    }

    pub(in crate::game) fn local_row(&self) -> Option<EntityRow> {
        let region = self.view.region()?;
        self.combat_row((region.self_entity_id, region.self_entity_generation))
    }
}
