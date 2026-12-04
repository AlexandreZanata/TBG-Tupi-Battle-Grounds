//! The illegal-attack confirmation (ADR-0041 §7). A citizen's first unprovoked attack on a
//! citizen in the frontier is held back with a warning; a second, deliberate attempt on the
//! same explorer within the window goes out. The authority still judges every hit; this only
//! keeps a stray click from turning a citizen into an Outsider.

use std::time::Duration;

use bevy::prelude::Resource;

type EntityKey = (u64, u64);

/// How long a warning waits for its confirmation.
pub(in crate::game) const CONFIRM_WINDOW: Duration = Duration::from_secs(3);
/// A confirmation must be a separate attempt: two inputs in the same instant (Space and E,
/// or a key and the auto-strike of one frame) never confirm each other.
const DELIBERATE: Duration = Duration::from_millis(250);
/// A confirmed fight stays confirmed while attacks keep coming this often.
const ENGAGED: Duration = Duration::from_secs(30);

#[derive(Resource, Default)]
pub(in crate::game) struct AttackGate {
    warned: Option<(EntityKey, Duration)>,
    confirmed: Option<(EntityKey, Duration)>,
    /// Grows with each new warning, so the notice shows once per warning.
    pub warnings: u64,
}

impl AttackGate {
    /// Whether an attack may go out now. `citizen` is the target when striking it would be
    /// an unprovoked attack on a citizen, else `None` (always allowed).
    pub(in crate::game) fn allow(&mut self, citizen: Option<EntityKey>, now: Duration) -> bool {
        let Some(key) = citizen else {
            return true;
        };
        if self
            .confirmed
            .is_some_and(|(k, at)| k == key && now.saturating_sub(at) <= ENGAGED)
        {
            self.confirmed = Some((key, now));
            return true;
        }
        let since = self
            .warned
            .filter(|(k, _)| *k == key)
            .map(|(_, at)| now.saturating_sub(at));
        if since.is_some_and(|gap| (DELIBERATE..=CONFIRM_WINDOW).contains(&gap)) {
            self.warned = None;
            self.confirmed = Some((key, now));
            return true;
        }
        // A repeat inside the same instant keeps the first warning's clock.
        if since.is_none_or(|gap| gap > CONFIRM_WINDOW) {
            self.warned = Some((key, now));
            self.warnings = self.warnings.wrapping_add(1);
        }
        self.confirmed = None;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: EntityKey = (7, 1);
    const B: EntityKey = (8, 1);

    fn s(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn adr0041_lawful_targets_are_never_held() {
        let mut gate = AttackGate::default();
        assert!(gate.allow(None, s(0)));
        assert_eq!(gate.warnings, 0);
    }

    #[test]
    fn adr0041_the_first_attack_on_a_citizen_warns_and_a_second_within_three_seconds_goes_out() {
        let mut gate = AttackGate::default();
        assert!(!gate.allow(Some(A), s(1_000)), "first attempt is held");
        assert_eq!(gate.warnings, 1);
        assert!(
            !gate.allow(Some(A), s(1_050)),
            "the same instant is no confirmation"
        );
        assert_eq!(gate.warnings, 1, "one warning per attempt pair");
        assert!(
            gate.allow(Some(A), s(2_500)),
            "a deliberate second attempt is sent"
        );
        assert!(
            gate.allow(Some(A), s(3_000)),
            "the confirmed fight continues"
        );
    }

    #[test]
    fn adr0041_a_late_or_different_target_starts_a_new_warning() {
        let mut gate = AttackGate::default();
        assert!(!gate.allow(Some(A), s(0)));
        assert!(
            !gate.allow(Some(A), s(3_500)),
            "outside the window: warn again"
        );
        assert_eq!(gate.warnings, 2);
        assert!(
            !gate.allow(Some(B), s(4_000)),
            "another explorer needs its own warning"
        );
        assert!(
            !gate.allow(Some(A), s(4_500)),
            "switching back forgets the old warning"
        );
        assert_eq!(gate.warnings, 4);
    }
}
