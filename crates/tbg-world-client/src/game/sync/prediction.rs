//! Local movement prediction on the server's tick timeline, and its reconciliation.
//!
//! The authority integrates the held steering direction once per tick (C011-I02), so the
//! local character is predicted the same way: from the newest baseline, one step per tick
//! up to the tick the newest sample is expected to reach, changing direction where each
//! unconfirmed sample is scheduled to apply. How intents bunch on the wire then changes
//! nothing on screen. Presentation blends the last two fixed steps by the elapsed fraction
//! of the current one, and a reconciliation moves the prediction without moving the picture:
//! the difference fades out instead.

use std::collections::VecDeque;
use std::time::Duration;

use crate::game::PresentedTravel;
use bevy::prelude::Vec2;
use tbg_world_core::{
    Direction, MovePose, MoveProfile, Pace, Position, RunRules, Runner, Stamina, TICK_DURATION_MS,
    content::{Catalog, DefinitionKind, RegionDefinition},
    step_movement,
};
use tbg_world_protocol::{EntityLife, EntityRow, Snapshot, WireError};

use super::ClientSync;
use super::contact::ContactField;
use super::types::{
    ACTION_DISMOUNTING, ACTION_MOUNTING, MOVEMENT_HISTORY_LIMIT, PendingMove, decode_facing,
};
use crate::game::ClientStatus;

/// A reconciliation error beyond this is a cut, not a blend (a teleport or a recall).
const SNAP_CM: f32 = 300.0;
/// How long the picture takes to absorb a reconciliation error.
const ERROR_BLEND: Duration = Duration::from_millis(250);

#[derive(Clone, Copy)]
pub(super) struct LocalMotion {
    pub baseline: MovePose,
    pub predicted: MovePose,
    /// The picture at the start of the current fixed step; drawing blends from it to
    /// `predicted` by the step's elapsed fraction.
    from: Vec2,
    /// What reconciliation left between the picture and the prediction at `error_at`.
    error: Vec2,
    error_at: Duration,
    pub travel: PresentedTravel,
    travel_from: f64,
}

fn planar(pose: MovePose) -> Vec2 {
    Vec2::new(pose.position.x_cm as f32, pose.position.z_cm as f32)
}

impl LocalMotion {
    pub(super) fn resting(baseline: MovePose) -> Self {
        Self {
            baseline,
            predicted: baseline,
            from: planar(baseline),
            error: Vec2::ZERO,
            error_at: Duration::ZERO,
            travel: PresentedTravel::default(),
            travel_from: 0.0,
        }
    }

    /// Keep the current picture and stride when authority changes local coordinate frames.
    pub(super) fn rebase(&mut self, shift: Position) {
        for pose in [&mut self.baseline, &mut self.predicted] {
            pose.position = Position::new(
                pose.position.x_cm + shift.x_cm,
                pose.position.z_cm + shift.z_cm,
            );
        }
        self.from += Vec2::new(shift.x_cm as f32, shift.z_cm as f32);
    }

    /// The drawn position `alpha` of the way through the current fixed step.
    pub(super) fn shown(&self, alpha: f32, now: Duration) -> (f32, f32) {
        let at = self
            .from
            .lerp(planar(self.predicted), alpha.clamp(0.0, 1.0))
            + self.residual(now);
        (at.x, at.y)
    }

    /// The part of the last reconciliation error still on screen: an ease with no jump in
    /// speed at either end.
    fn residual(&self, now: Duration) -> Vec2 {
        let t =
            (now.saturating_sub(self.error_at).as_secs_f32() / ERROR_BLEND.as_secs_f32()).min(1.0);
        self.error * (1.0 - t * t * (3.0 - 2.0 * t))
    }

    pub(super) fn travel_at(&self, alpha: f32) -> PresentedTravel {
        PresentedTravel {
            distance_m: self.travel_from
                + (self.travel.distance_m - self.travel_from) * f64::from(alpha.clamp(0.0, 1.0)),
            ..self.travel
        }
    }

    /// Open the next fixed step: the last prediction is where its drawing starts.
    pub(super) fn begin_step(&mut self) {
        self.from = planar(self.predicted);
        self.travel_from = self.travel.distance_m;
        self.travel.velocity_mps = Vec2::ZERO;
    }

    /// Set the current step's prediction; its own sample may set it once more.
    pub(super) fn advance(&mut self, pose: MovePose) {
        let delta = (planar(pose) - self.from) * 0.01;
        self.travel.distance_m = self.travel_from + f64::from(delta.length());
        self.travel.velocity_mps = delta / (TICK_DURATION_MS as f32 * 0.001);
        self.predicted = pose;
    }

    /// Move the prediction to a reconciled pose and leave the picture where it is: the
    /// difference becomes an offset that fades out (C009-I05).
    pub(super) fn correct(&mut self, pose: MovePose, now: Duration) {
        let shift = planar(pose) - planar(self.predicted);
        self.predicted = pose;
        if shift == Vec2::ZERO {
            return;
        }
        let error = self.residual(now) - shift;
        self.error_at = now;
        if error.length() > SNAP_CM {
            self.from = planar(pose);
            self.error = Vec2::ZERO;
            self.travel.cut += 1;
            self.stop_stride();
        } else {
            self.from += shift;
            self.error = error;
        }
    }

    pub(super) fn stop_stride(&mut self) {
        self.travel.velocity_mps = Vec2::ZERO;
        self.travel_from = self.travel.distance_m;
    }
}

/// Running in the replay: the shared rule and the carrying body (ADR-0062).
#[derive(Clone, Copy)]
pub(super) struct Running {
    pub rules: RunRules,
    pub runner: Runner,
    /// The carrying body's running step.
    pub profile: MoveProfile,
    /// Its stamina at the baseline, then as each replayed tick leaves it.
    pub stamina: Stamina,
}

/// What the authority is expected to do after the baseline tick.
pub(super) struct Timeline<'a> {
    pub moves: &'a VecDeque<PendingMove>,
    /// The direction and pace the authority held at the baseline.
    pub held: (Direction, Pace),
    /// `None` when the catalog has no running or the view carried no stamina.
    pub running: Option<Running>,
    /// The baseline's server tick and the tick the newest local step reaches, when the
    /// offset between the two clocks has been measured.
    pub ticks: Option<(u64, i64)>,
    /// Local step to server tick, valid with `ticks`.
    pub offset: i64,
}

impl Timeline<'_> {
    /// Run the baseline forward, resolving simple contacts against the snapshot's bodies as
    /// the server will (ADR-0044). Each tick first decides whether the body runs, exactly as
    /// the authority does before it integrates (C011-I09), and the stamina the last tick
    /// leaves comes back with the pose.
    pub(super) fn replay(
        &self,
        baseline: MovePose,
        geometry: &RegionDefinition,
        profile: MoveProfile,
        contacts: &mut ContactField,
    ) -> (MovePose, Option<Stamina>) {
        let mut running = self.running;
        let mut step = |pose: MovePose, (direction, pace): (Direction, Pace)| {
            let profile = if let Some(run) = &mut running {
                if run
                    .rules
                    .carry(run.runner, &mut run.stamina, !direction.is_neutral(), pace)
                {
                    run.profile
                } else {
                    profile
                }
            } else {
                profile
            };
            let proposed = step_movement(geometry, pose, profile, direction);
            contacts.step(geometry, pose, proposed)
        };
        let pose = match self.ticks {
            // No view has retired a move yet: one step per sample, in sequence order.
            None => self.moves.iter().fold(baseline, |pose, movement| {
                step(pose, (movement.direction, movement.pace))
            }),
            Some((base, horizon)) => {
                let first = i64::try_from(base).unwrap_or(i64::MAX).saturating_add(1);
                let last = horizon.min(first.saturating_add(MOVEMENT_HISTORY_LIMIT as i64 - 1));
                let (mut pose, mut held) = (baseline, self.held);
                let mut waiting = self.moves.iter().peekable();
                for tick in first..=last {
                    // A sample the baseline does not cover applies no earlier than the next
                    // tick.
                    while let Some(movement) = waiting.next_if(|movement| {
                        i64::try_from(movement.step)
                            .unwrap_or(i64::MAX)
                            .saturating_add(self.offset)
                            <= tick
                    }) {
                        held = (movement.direction, movement.pace);
                    }
                    pose = step(pose, held);
                }
                pose
            }
        };
        (pose, running.map(|run| run.stamina))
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
        let Some((baseline, still)) = self.next_baseline(catalog, &snapshot) else {
            self.request_recovery(now);
            return;
        };
        self.resolved_by_view = snapshot.last_resolved_client_seq;
        self.outstanding.retain(|seq| *seq > self.resolved_by_view);
        let covered = snapshot.last_applied_move_seq.max(self.resolved_by_view);
        // The newest retired sample is the direction the authority now holds, and when it
        // left tells how far its ticks run from the local steps.
        if let Some(retired) = self
            .pending_moves
            .iter()
            .rev()
            .find(|movement| movement.seq <= covered)
        {
            self.held = (retired.direction, retired.pace);
            if retired.seq <= snapshot.last_applied_move_seq {
                self.lead.observe(
                    i64::try_from(snapshot.server_tick).unwrap_or(i64::MAX)
                        - i64::try_from(retired.step).unwrap_or(i64::MAX),
                );
            }
        }
        self.pending_moves.retain(|movement| movement.seq > covered);
        self.baseline_tick = snapshot.server_tick;
        self.baseline_stamina = snapshot.self_stamina;
        self.still = still;
        self.view = progress;
        self.attack_ready_tick = snapshot.self_attack_ready_tick;
        self.experience = snapshot.self_experience;
        self.replace_tracks(&snapshot, now);
        if let Some((_, profile)) = self.movement_context(catalog) {
            let local = self.view.region().map_or(0, |begin| begin.self_entity_id);
            self.contacts
                .rebuild(catalog, &snapshot.rows, local, profile.half_extent_cm());
        }
        let pose = self.replayed(catalog, baseline);
        let motion = match self.motion {
            Some(mut motion) => {
                let before = motion.predicted.position;
                motion.baseline = baseline;
                motion.correct(pose, now);
                if pose.position != before {
                    self.stats.corrections += 1;
                    self.stats.correction_cm = ((pose.position.x_cm - before.x_cm) as f32)
                        .hypot((pose.position.z_cm - before.z_cm) as f32);
                }
                motion
            }
            None => {
                let mut motion = LocalMotion::resting(baseline);
                motion.predicted = pose;
                motion.begin_step();
                motion
            }
        };
        self.stats.snapshots += 1;
        if let Some(last) = self.last_snapshot_at {
            self.stats.snapshot_gap_ms = now.saturating_sub(last).as_secs_f32() * 1000.0;
        }
        self.motion = Some(motion);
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

    /// The local row of a view as a walkable baseline, and whether the authority keeps the
    /// character in place: it does not integrate a climbing or a fallen body.
    fn next_baseline(&self, catalog: &Catalog, snapshot: &Snapshot) -> Option<(MovePose, bool)> {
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
        let still = local.hp == 0
            || local.life != EntityLife::Live
            || matches!(local.action, ACTION_MOUNTING | ACTION_DISMOUNTING);
        geometry
            .is_walkable(baseline.position, profile.half_extent_cm())
            .then_some((baseline, still))
    }

    /// Where the authority is expected to have the local character once the newest local
    /// step has reached it (C009-I04).
    pub(super) fn replayed(&mut self, catalog: &Catalog, baseline: MovePose) -> MovePose {
        // A body the authority holds in place shows the reading its view carried.
        self.stamina = catalog.mount().running().map(|rules| {
            (
                Stamina::from_wire(self.baseline_stamina, rules.stamina_max),
                rules.stamina_max,
            )
        });
        if self.still {
            return baseline;
        }
        let Some((geometry, profile)) = self.movement_context(catalog) else {
            return baseline;
        };
        let running = self.running(catalog, profile);
        let offset = self.lead.offset();
        let timeline = Timeline {
            moves: &self.pending_moves,
            held: self.held,
            running,
            ticks: offset.map(|offset| {
                (
                    self.baseline_tick,
                    i64::try_from(self.step)
                        .unwrap_or(i64::MAX)
                        .saturating_add(offset),
                )
            }),
            offset: offset.unwrap_or(0),
        };
        let (pose, stamina) = timeline.replay(baseline, geometry, profile, &mut self.contacts);
        if let (Some(stamina), Some(run)) = (stamina, running) {
            self.stamina = Some((stamina, run.rules.stamina_max));
        }
        pose
    }

    /// The running rule for the body that carries the local character, from the stamina the
    /// newest view reported (ADR-0062).
    fn running(&self, catalog: &Catalog, walking: MoveProfile) -> Option<Running> {
        let rules = *catalog.mount().running()?;
        let mounted = self.local_row().is_some_and(|row| {
            catalog
                .definition_id(row.content_ref)
                .is_some_and(|id| id.kind == DefinitionKind::Mount)
        });
        let runner = if mounted {
            Runner::Mount
        } else {
            Runner::Explorer
        };
        Some(Running {
            rules,
            runner,
            profile: MoveProfile::new(
                rules.run_step_cm(runner, walking.step_cm()),
                walking.half_extent_cm(),
            )?,
            stamina: Stamina::from_wire(self.baseline_stamina, rules.stamina_max),
        })
    }

    /// Open the next local fixed prediction step: the held direction runs one tick further
    /// whether or not this step samples a new one (C009-I04).
    pub(in crate::game) fn begin_step(&mut self, catalog: &Catalog) {
        self.step += 1;
        if self.status == ClientStatus::AwaitingBaseline {
            return;
        }
        let Some(baseline) = self.motion.as_ref().map(|motion| motion.baseline) else {
            return;
        };
        let pose = self.replayed(catalog, baseline);
        if let Some(motion) = &mut self.motion {
            motion.begin_step();
            motion.advance(pose);
        }
    }

    /// Replay after the journal lost a sample and keep the picture continuous (C009-I05).
    pub(super) fn reconcile(&mut self, catalog: &Catalog, now: Duration) {
        let Some(baseline) = self.motion.as_ref().map(|motion| motion.baseline) else {
            return;
        };
        let pose = self.replayed(catalog, baseline);
        if let Some(motion) = &mut self.motion {
            motion.correct(pose, now);
        }
    }

    pub(in crate::game) fn local_row(&self) -> Option<EntityRow> {
        let region = self.view.region()?;
        self.combat_row((region.self_entity_id, region.self_entity_generation))
    }
}
