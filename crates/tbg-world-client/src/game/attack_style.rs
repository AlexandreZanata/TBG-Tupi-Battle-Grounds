//! Which strike clip an attacker uses on a target (ADR-0025).
//!
//! Each attacker model names its strikes in the asset registry ("attack"
//! for a strike at its own head height, "attack_low" for prey near the
//! ground). The pair table below picks a clip for known attacker and target
//! models; any other pair falls back to the target's height against the
//! attacker's mouth. Adding a species only needs a registry clip and,
//! when the height rule is not enough, one table row.

use super::bodies::Shape;

/// (attacker asset prefix, target asset prefix, registry state).
const PAIRS: &[(&str, &str, &str)] = &[
    ("raptor_forest", "capybara", "attack_low"),
    ("raptor_forest", "toxodon", "attack"),
    ("toxodon", "raptor_forest", "attack"),
    ("capybara", "raptor_forest", "attack"),
];

/// Targets whose top is below this share of the mouth height are bitten low.
const LOW_TARGET_SHARE: f32 = 0.7;

pub(super) fn strike_state(
    attacker_asset: &str,
    attacker: Option<Shape>,
    target_asset: Option<&str>,
    target: Option<Shape>,
    has_state: impl Fn(&str) -> bool,
) -> &'static str {
    // The authority's ordinary mounted strike uses the forward contact arc.
    // Brontosaurus's AttackLow is a rear tail sweep, so use its forefoot stomp.
    if attacker_asset.starts_with("brontosaurus_") {
        return "attack";
    }
    let paired = target_asset.and_then(|target_asset| {
        PAIRS
            .iter()
            .find(|(from, to, _)| attacker_asset.starts_with(from) && target_asset.starts_with(to))
            .map(|(_, _, state)| *state)
    });
    let by_height = match (attacker, target) {
        (Some(attacker), Some(target)) if target.top < attacker.mouth_height * LOW_TARGET_SHARE => {
            "attack_low"
        }
        _ => "attack",
    };
    let wanted = paired.unwrap_or(by_height);
    if has_state(wanted) { wanted } else { "attack" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c012_i01_bronto_coats_use_the_forefoot_strike() {
        let shape = |top| Shape {
            top,
            mouth_height: top,
            mouth_forward: 0.0,
            front: 0.0,
            back: 0.0,
            half_width: 0.0,
        };
        for asset in [
            "brontosaurus_mount",
            "brontosaurus_fern",
            "brontosaurus_clay",
            "brontosaurus_stoneback",
        ] {
            assert_eq!(
                strike_state(asset, Some(shape(3.4)), None, Some(shape(0.5)), |_| true),
                "attack"
            );
        }
    }
}
