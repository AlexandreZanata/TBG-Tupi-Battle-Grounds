//! The sounds of an Ancestral Materialization, queued for the audio driver (ADR-0061).
//!
//! The machine and the bystander ghosts only say *that* a stage began and where; the audio
//! driver decides which authored cue to play and how loud it is heard. Nothing here touches the
//! wire: every sound is derived from state the client already has.

use bevy::prelude::*;

/// More than this many unheard cues in one frame are dropped, never stacked.
const MAX_QUEUED: usize = 8;

/// One stage of the effect. The audio manifest names each as an event of `ancestral-portal`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum Stage {
    /// The gateway charges before the traveller starts to glow.
    Charge,
    /// The traveller breaks into light.
    Dissolve,
    /// The last of the light is drawn into the veil.
    Absorb,
    /// The traveller condenses out of the destination's light.
    Materialize,
    /// A refused or aborted crossing runs backwards.
    Abort,
}

impl Stage {
    /// The manifest event this stage plays.
    pub(in crate::game) const fn event(self) -> &'static str {
        match self {
            Self::Charge => "charge",
            Self::Dissolve => "dissolve",
            Self::Absorb => "absorb",
            Self::Materialize => "materialize",
            Self::Abort => "abort",
        }
    }
}

/// A stage that began and where, in world metres (x, z). `None` is the local traveller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Heard {
    pub stage: Stage,
    pub at: Option<Vec2>,
}

#[derive(Resource, Default)]
pub(in crate::game) struct Sounds(Vec<Heard>);

impl Sounds {
    pub(in crate::game) fn push(&mut self, stage: Stage, at: Option<Vec2>) {
        if self.0.len() < MAX_QUEUED {
            self.0.push(Heard { stage, at });
        }
    }

    pub(in crate::game) fn drain(&mut self) -> std::vec::Drain<'_, Heard> {
        self.0.drain(..)
    }
}

/// The stages the local machine entered between two frames.
pub(super) fn entered(
    before: super::machine::Phase,
    after: super::machine::Phase,
) -> Option<Stage> {
    use super::machine::Phase::{
        Aborted, AwaitingDestination, Dissolving, Materializing, Preparing,
    };
    if before == after {
        return None;
    }
    match (before, after) {
        (_, Preparing) => Some(Stage::Charge),
        (_, Dissolving) => Some(Stage::Dissolve),
        // A traveller leaving is drawn in; an admission waiting for its avatar is not.
        (Dissolving, AwaitingDestination) => Some(Stage::Absorb),
        (_, Materializing) => Some(Stage::Materialize),
        (_, Aborted) => Some(Stage::Abort),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{super::machine::Phase, *};

    #[test]
    fn a_crossing_sounds_each_stage_once_in_order() {
        let walk = [
            (Phase::Idle, Phase::Preparing, Some(Stage::Charge)),
            (Phase::Preparing, Phase::Dissolving, Some(Stage::Dissolve)),
            (
                Phase::Dissolving,
                Phase::AwaitingDestination,
                Some(Stage::Absorb),
            ),
            (
                Phase::AwaitingDestination,
                Phase::Materializing,
                Some(Stage::Materialize),
            ),
            (Phase::Materializing, Phase::Complete, None),
            (Phase::Complete, Phase::Idle, None),
        ];
        for (before, after, stage) in walk {
            assert_eq!(entered(before, after), stage, "{before:?} -> {after:?}");
        }
    }

    #[test]
    fn a_held_stage_is_silent_and_an_abort_has_its_own_cue() {
        for phase in [Phase::Idle, Phase::Dissolving, Phase::Materializing] {
            assert_eq!(entered(phase, phase), None);
        }
        assert_eq!(
            entered(Phase::Dissolving, Phase::Aborted),
            Some(Stage::Abort)
        );
        assert_eq!(
            entered(Phase::AwaitingDestination, Phase::Aborted),
            Some(Stage::Abort)
        );
    }

    #[test]
    fn an_admission_waiting_for_its_avatar_does_not_sound_an_absorb() {
        assert_eq!(entered(Phase::Idle, Phase::AwaitingDestination), None);
        assert_eq!(
            entered(Phase::AwaitingDestination, Phase::Materializing),
            Some(Stage::Materialize)
        );
    }

    #[test]
    fn the_queue_is_bounded() {
        let mut sounds = Sounds::default();
        for _ in 0..40 {
            sounds.push(Stage::Charge, None);
        }
        assert_eq!(sounds.drain().count(), MAX_QUEUED);
        assert_eq!(sounds.drain().count(), 0);
    }
}
