//! Read a snapshot row's ADR-0063 / ECO06 `standing` byte (compact 5-bit status, notoriety,
//! initiator tag) and convert the server-defined `NameplatePalette` into the tint and badge
//! plate shared by floating nameplates, HUD vitals and the wanted board.

use bevy::prelude::Color;
use tbg_world_core::Reputation;
use tbg_world_protocol::{NameplatePalette, STANDING_INITIATOR, decode_standing_status};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) struct RowStanding {
    pub reputation: Reputation,
    /// 0 none (including Fugitive), 1 Procurado … 4 Fora da lei; only Bandits carry one.
    pub notoriety: u8,
    /// In combat as the one who struck first.
    pub initiator: bool,
}

/// The wire code (0 Citizen, 1 Vigilante, 2 Outsider, 3 Fugitive, 4 Bandit) as the core's reputation.
pub(in crate::game) fn reputation(code: u8) -> Reputation {
    Reputation::from_wire_code(code).unwrap_or(Reputation::Bandit)
}

pub(in crate::game) fn decode(standing: u8) -> RowStanding {
    let (rep_code, notoriety) = decode_standing_status(standing).unwrap_or((0, 0));
    RowStanding {
        reputation: reputation(rep_code),
        notoriety,
        initiator: standing & STANDING_INITIATOR != 0,
    }
}

/// Convert the server-defined sRGB color for `reputation` from `palette` into a Bevy `Color`.
pub(in crate::game) fn tint_with(palette: &NameplatePalette, rep: Reputation) -> Color {
    let [r, g, b] = palette[rep.wire_code() as usize];
    Color::srgb(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    )
}

/// A darker translucent plate behind badge text derived from the server-defined sRGB color.
pub(in crate::game) fn plate_with(palette: &NameplatePalette, rep: Reputation) -> Color {
    let [r, g, b] = palette[rep.wire_code() as usize];
    Color::srgba(
        f32::from(r) / 255.0 * 0.28,
        f32::from(g) / 255.0 * 0.28,
        f32::from(b) / 255.0 * 0.28,
        0.92,
    )
}

/// Fallback tint before the first `Welcome` arrives, matching the authority's default palette.
pub(in crate::game) fn tint(rep: Reputation) -> Color {
    tint_with(&Reputation::DEFAULT_NAMEPLATE_RGB, rep)
}

/// Fallback plate before the first `Welcome` arrives.
pub(in crate::game) fn plate(rep: Reputation) -> Color {
    plate_with(&Reputation::DEFAULT_NAMEPLATE_RGB, rep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::{
        STANDING_CITIZEN, STANDING_FUGITIVE, STANDING_OUTSIDER, STANDING_VIGILANTE,
        encode_standing_status,
    };

    #[test]
    fn adr0063_row_standing_reads_all_five_statuses_notoriety_and_initiator_tag() {
        assert_eq!(
            decode(STANDING_CITIZEN),
            RowStanding {
                reputation: Reputation::Citizen,
                notoriety: 0,
                initiator: false,
            }
        );
        let vigilante = decode(STANDING_VIGILANTE);
        assert_eq!(
            (
                vigilante.reputation,
                vigilante.notoriety,
                vigilante.initiator
            ),
            (Reputation::Vigilante, 0, false)
        );
        // Outsider who struck first.
        let outsider = decode(STANDING_OUTSIDER | STANDING_INITIATOR);
        assert_eq!(outsider.reputation, Reputation::Outsider);
        assert!(outsider.initiator);
        // Fugitive with cargo tier 2 in bits 6..=7.
        let fugitive = decode(STANDING_FUGITIVE | (2 << 6));
        assert_eq!(
            (fugitive.reputation, fugitive.notoriety, fugitive.initiator),
            (Reputation::Fugitive, 0, false)
        );
        // Bandit, notoriety 4 (Fora da lei).
        let outlaw_code = encode_standing_status(Reputation::Bandit.wire_code(), 4).unwrap();
        let outlaw = decode(outlaw_code);
        assert_eq!(
            (outlaw.reputation, outlaw.notoriety, outlaw.initiator),
            (Reputation::Bandit, 4, false)
        );
    }

    #[test]
    fn adr0063_server_palette_drives_tint_and_plate() {
        let custom: NameplatePalette = [
            [10, 20, 30],
            [40, 50, 60],
            [70, 80, 90],
            [100, 110, 120],
            [255, 0, 128],
        ];
        assert_eq!(
            tint_with(&custom, Reputation::Bandit),
            Color::srgb(1.0, 0.0, 128.0 / 255.0)
        );
        assert_eq!(
            tint_with(&custom, Reputation::Vigilante),
            Color::srgb(40.0 / 255.0, 50.0 / 255.0, 60.0 / 255.0)
        );
    }
}
