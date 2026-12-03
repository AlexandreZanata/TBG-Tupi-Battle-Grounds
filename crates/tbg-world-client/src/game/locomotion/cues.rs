//! Footfall, body-fall and reload-latch moments read off the driven animation state.

use bevy::prelude::*;

use super::Locomotion;
use crate::game::{
    avatar::{AvatarState, AvatarTarget},
    cues::{Cue, CueKind, PresentationCues},
    world_dressing::Dressing,
};

/// A gait blended further out than this no longer shows a readable step.
const AUDIBLE_GAIT_WEIGHT: f32 = 0.3;
/// Largest stride advance treated as walking. More is a teleport or a stalled frame.
const MAX_PHASE_STEP: f32 = 0.45;
/// Reload stroke fraction at which the lock closes.
const RELOAD_LATCH_PHASE: f32 = 0.72;
// ponytail: the published clips carry no ground-contact marker. This fraction of the Death
// clip approximates the body reaching the soil. Replace it with an authored event time when
// the Asset Factory exports one per clip.
const BODY_FALL_FRACTION: f32 = 0.55;
/// Without a Death clip the body lies down at once.
const FALLBACK_FALL_S: f32 = 0.05;

/// Distinct landing markers inside `(before, after]` on the wrapping stride circle.
pub(super) fn landings(before: f32, after: f32, markers: [f32; 4]) -> u8 {
    let advance = (after - before).rem_euclid(1.0);
    if advance <= 0.0 || advance > MAX_PHASE_STEP {
        return 0;
    }
    let mut count = 0;
    for (i, marker) in markers.iter().enumerate() {
        if markers[..i].iter().any(|seen| (seen - marker).abs() < 0.02) {
            continue;
        }
        let gap = (marker - before).rem_euclid(1.0);
        count += u8::from(gap > 0.0 && gap <= advance);
    }
    count
}

/// Push one cue for each foot that touched down while the stride moved from `before`.
#[allow(clippy::too_many_arguments)]
pub(super) fn footfalls(
    cues: &mut PresentationCues,
    ground: &Dressing,
    target: &AvatarTarget,
    state: &AvatarState,
    locomotion: &Locomotion,
    before: f32,
    share: f32,
    now: f32,
) {
    if state.discontinuity || share < 0.5 || locomotion.moving_blend < AUDIBLE_GAIT_WEIGHT {
        return;
    }
    let touched = landings(before, locomotion.phase, locomotion.plant.markers);
    if touched == 0 {
        return;
    }
    let kind = CueKind::Footfall {
        run: locomotion.run_blend >= 0.5,
        surface: ground.surface_at(state.shown.xz()),
    };
    for _ in 0..touched {
        cues.push(Cue {
            source: target.key,
            at: state.shown,
            kind,
            due: now,
        });
    }
}

/// The frame at which the defeat animation crossed from `before` onto the ground.
pub(super) fn body_fall(
    cues: &mut PresentationCues,
    target: &AvatarTarget,
    state: &AvatarState,
    locomotion: &Locomotion,
    before: Option<f32>,
    death_clip_s: Option<f32>,
    now: f32,
) {
    let Some(elapsed) = locomotion.dead_time else {
        return;
    };
    let lands_at = death_clip_s.map_or(FALLBACK_FALL_S, |length| length * BODY_FALL_FRACTION);
    if before.unwrap_or(0.0) < lands_at && elapsed >= lands_at {
        cues.push(Cue {
            source: target.key,
            at: state.shown,
            kind: CueKind::BodyFall,
            due: now,
        });
    }
}

/// The frame at which the reload stroke crossed its latch.
pub(super) fn reload_latch(
    cues: &mut PresentationCues,
    target: &AvatarTarget,
    state: &AvatarState,
    before: Option<f32>,
    after: Option<f32>,
    now: f32,
) {
    let (Some(before), Some(after)) = (before, after) else {
        return;
    };
    if before < RELOAD_LATCH_PHASE && after >= RELOAD_LATCH_PHASE {
        cues.push(Cue {
            source: target.key,
            at: state.shown + Vec3::Y * 1.2,
            kind: CueKind::Mech {
                weapon_id: target.weapon_id,
                seq: target.action_seq,
            },
            due: now,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_touchdown_is_counted_once_across_wraps_stops_and_restarts() {
        let biped = [0.0, 0.5, 0.0, 0.5];
        // Two steps per stride at any frame rate, including the wrap through zero.
        for hz in [20, 60, 144] {
            let step = 1.3 / hz as f32;
            let (mut phase, mut steps) = (0.03_f32, 0);
            for _ in 0..hz * 4 {
                let next = (phase + step).rem_euclid(1.0);
                steps += u32::from(landings(phase, next, biped));
                phase = next;
            }
            assert!((10..=11).contains(&steps), "{hz} Hz gave {steps}");
        }
        // The final swing lands exactly on its marker and resting there stays silent.
        assert_eq!(landings(0.46, 0.5, biped), 1);
        assert_eq!(landings(0.5, 0.5, biped), 0);
        assert_eq!(landings(0.5, 0.53, biped), 0);
        assert_eq!(landings(0.97, 0.02, biped), 1);
        // A teleport or stalled frame is not a run of steps.
        assert_eq!(landings(0.1, 0.9, biped), 0);
        // The armored walk has four separate contacts.
        let armored = [0.0, 0.5, 0.265, 0.765];
        assert_eq!(landings(0.2, 0.3, armored), 1);
        assert_eq!(landings(0.74, 0.03, armored), 2);
    }
}
