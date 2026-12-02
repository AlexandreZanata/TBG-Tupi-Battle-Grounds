//! Local movement prediction, input replay reconciliation, and baseline snapshots.

use std::collections::VecDeque;
use std::time::Duration;

use tbg_world_core::{
    MovePose, MoveProfile, Position, TICK_DURATION_MS,
    content::{Catalog, DefinitionKind, RegionDefinition},
    step_movement,
};
use tbg_world_protocol::{EntityLife, EntityRow, Snapshot, WireError};

use super::ClientSync;
use super::types::{PendingMove, decode_facing};
use crate::game::ClientStatus;

pub(super) struct LocalMotion {
    pub baseline: MovePose,
    pub predicted: MovePose,
    /// Where the last fixed step started on screen; drawing glides from it
    /// to `predicted` over one tick instead of jumping at 20 Hz.
    pub shown_from: (f32, f32),
    pub stepped_at: Duration,
}

impl LocalMotion {
    pub(super) fn shown(&self, now: Duration) -> (f32, f32) {
        let tick = Duration::from_millis(u64::from(TICK_DURATION_MS)).as_secs_f32();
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

    pub(super) fn replay(
        &mut self,
        moves: &VecDeque<PendingMove>,
        geometry: &RegionDefinition,
        profile: MoveProfile,
    ) {
        self.predicted = moves.iter().fold(self.baseline, |pose, movement| {
            step_movement(geometry, pose, profile, movement.direction)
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
        if let Some(previous) = &self.motion {
            motion.shown_from = previous.shown(now);
            motion.stepped_at = previous.stepped_at;
        }
        self.resolved_by_view = snapshot.last_resolved_client_seq;
        self.outstanding.retain(|seq| *seq > self.resolved_by_view);
        let covered = snapshot.last_applied_move_seq.max(self.resolved_by_view);
        self.pending_moves.retain(|movement| movement.seq > covered);
        if let Some((geometry, profile)) = self.movement_context(catalog) {
            motion.replay(&self.pending_moves, geometry, profile);
        }
        self.view = progress;
        self.motion = Some(motion);
        self.attack_ready_tick = snapshot.self_attack_ready_tick;
        self.experience = snapshot.self_experience;
        self.replace_tracks(snapshot, now);
        if self.target.is_some_and(|target| {
            self.combat_row(target)
                .is_none_or(|row| row.life != EntityLife::Live)
        }) {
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
            })
    }

    pub(in crate::game) fn local_row(&self) -> Option<EntityRow> {
        let region = self.view.region()?;
        self.combat_row((region.self_entity_id, region.self_entity_generation))
    }
}
