//! Select registry clips from actual speed and accepted offline practice actions.

use bevy::prelude::Component;

use crate::assets::AnimationRequest;

// The pilot's reusable bite, authored at 30 fps. These are presentation times.
pub(super) const ATTACK_DURATION_SECONDS: f32 = 24.0 / 30.0;
pub(super) const ATTACK_IMPACT_SECONDS: f32 = 7.0 / 30.0;

#[derive(Clone, Copy, Debug, Default)]
enum Phase {
    #[default]
    Idle,
    Walk,
    StartingAttack,
    Attack(f32),
}

#[derive(Component, Debug, Default)]
pub(super) struct Playback(Phase);

impl Playback {
    /// Start the animation of an action the practice rules have already accepted.
    pub(super) fn trigger_attack(&mut self) -> bool {
        if self.attack_elapsed().is_some() {
            return false;
        }
        self.0 = Phase::StartingAttack;
        true
    }

    pub(super) fn update(
        &mut self,
        delta_secs: f32,
        actual_speed: f32,
        authored_walk_speed: f32,
        request: &mut AnimationRequest,
    ) {
        let movement = if actual_speed.is_finite() && actual_speed > 0.0 {
            Phase::Walk
        } else {
            Phase::Idle
        };
        let restart = matches!(self.0, Phase::StartingAttack) && request.state.as_str() == "attack";
        self.0 = match self.0 {
            // The clip begins on this animation update, so its first sample is at zero.
            Phase::StartingAttack => Phase::Attack(0.0),
            Phase::Attack(elapsed) => {
                let elapsed = elapsed + delta_secs.max(0.0);
                if elapsed < ATTACK_DURATION_SECONDS {
                    Phase::Attack(elapsed)
                } else {
                    movement
                }
            }
            Phase::Idle | Phase::Walk => movement,
        };

        let state = self.state();
        if request.state != state {
            request.state.clear();
            request.state.push_str(state);
        }
        request.looped = self.attack_elapsed().is_none();
        let ratio = actual_speed / authored_walk_speed;
        request.speed = if matches!(self.0, Phase::Walk) && ratio.is_finite() && ratio > 0.0 {
            ratio
        } else {
            1.0
        };
        request.restart |= restart;
    }

    pub(super) fn state(&self) -> &'static str {
        match self.0 {
            Phase::Idle => "idle",
            Phase::Walk => "walk",
            Phase::StartingAttack | Phase::Attack(_) => "attack",
        }
    }

    pub(super) fn attack_elapsed(&self) -> Option<f32> {
        match self.0 {
            Phase::StartingAttack => Some(0.0),
            Phase::Attack(elapsed) => Some(elapsed),
            Phase::Idle | Phase::Walk => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art006_i07_walk_speed_follows_displacement_and_stopping_returns_idle() {
        let mut playback = Playback::default();
        let mut request = AnimationRequest::looping("idle");

        playback.update(0.01, 2.8, 1.4, &mut request);
        assert_eq!(request.state, "walk");
        assert_eq!(request.speed, 2.0);
        assert!(request.looped);

        playback.update(0.01, 0.0, 1.4, &mut request);
        assert_eq!(request.state, "idle");
        assert_eq!(request.speed, 1.0);
    }

    #[test]
    fn art006_i08_bite_plays_once_and_resumes_the_current_locomotion() {
        let mut playback = Playback::default();
        let mut request = AnimationRequest::looping("idle");

        assert!(playback.trigger_attack());
        playback.update(0.01, 0.0, 1.4, &mut request);
        assert_eq!(playback.attack_elapsed(), Some(0.0));
        assert_eq!(request.state, "attack");
        assert!(!request.looped);
        assert!(!request.restart);

        playback.update(ATTACK_IMPACT_SECONDS, 1.4, 1.4, &mut request);
        assert_eq!(playback.attack_elapsed(), Some(ATTACK_IMPACT_SECONDS));
        assert!(!playback.trigger_attack());
        assert!(!request.restart);

        playback.update(ATTACK_DURATION_SECONDS, 1.4, 1.4, &mut request);
        assert_eq!(request.state, "walk");
        assert_eq!(playback.attack_elapsed(), None);
        assert!(request.looped);
    }
}
