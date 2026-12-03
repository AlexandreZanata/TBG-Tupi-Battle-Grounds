//! Read a snapshot row's ECO06 `standing` byte (reputation, notoriety, initiator tag).

use tbg_world_core::Reputation;
use tbg_world_protocol::{STANDING_INITIATOR, STANDING_NOTORIETY_SHIFT, STANDING_REPUTATION_MASK};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) struct RowStanding {
    pub reputation: Reputation,
    /// 0 none, 1 Procurado … 4 Fora da lei; only bandits carry one.
    pub notoriety: u8,
    /// In combat as the one who struck first.
    pub initiator: bool,
}

/// The wire code (0 citizen, 1 outsider, 2 bandit) as the core's reputation.
pub(in crate::game) fn reputation(code: u8) -> Reputation {
    match code {
        0 => Reputation::Citizen,
        1 => Reputation::Outsider,
        _ => Reputation::Bandit,
    }
}

pub(in crate::game) fn decode(standing: u8) -> RowStanding {
    RowStanding {
        reputation: reputation(standing & STANDING_REPUTATION_MASK),
        notoriety: (standing >> STANDING_NOTORIETY_SHIFT) & 0b111,
        initiator: standing & STANDING_INITIATOR != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0041_row_standing_reads_reputation_notoriety_and_the_initiator_tag() {
        assert_eq!(
            decode(0),
            RowStanding {
                reputation: Reputation::Citizen,
                notoriety: 0,
                initiator: false
            }
        );
        // Outsider who struck first.
        let outsider = decode(1 | STANDING_INITIATOR);
        assert_eq!(outsider.reputation, Reputation::Outsider);
        assert!(outsider.initiator);
        // Bandit, notoriety 4 (Fora da lei).
        let outlaw = decode(2 | (4 << STANDING_NOTORIETY_SHIFT));
        assert_eq!(
            (outlaw.reputation, outlaw.notoriety),
            (Reputation::Bandit, 4)
        );
        assert!(!outlaw.initiator);
    }
}
