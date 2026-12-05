//! The enabled starter dinosaurs and weapons offered by the embedded catalog, read once.

use std::sync::LazyLock;
use tbg_world_core::content::Catalog;

pub(in crate::launcher) struct MountOffer {
    pub(in crate::launcher) key: String,
    pub(in crate::launcher) max_hp: Option<u16>,
    /// ADR-0049: natural damage, defense and step (cm per 20 Hz tick) of the young form.
    pub(in crate::launcher) damage_hp: u16,
    pub(in crate::launcher) defense: u16,
    pub(in crate::launcher) step_cm: i32,
}
pub(in crate::launcher) struct WeaponOffer {
    pub(in crate::launcher) key: String,
    pub(in crate::launcher) damage_hp: Option<u16>,
    pub(in crate::launcher) range_cm: Option<i32>,
    pub(in crate::launcher) cooldown_ticks: Option<u16>,
}
#[derive(Default)]
pub(in crate::launcher) struct Offer {
    pub(in crate::launcher) mounts: Vec<MountOffer>,
    pub(in crate::launcher) weapons: Vec<WeaponOffer>,
}

// The server validates every choice against the same catalog; an unreadable embedded
// catalog only leaves the lists empty, so confirming is impossible rather than wrong.
static OFFER: LazyLock<Offer> = LazyLock::new(|| {
    Catalog::shipped()
        .map(|catalog| from_catalog(&catalog))
        .unwrap_or_default()
});

pub(in crate::launcher) fn offer() -> &'static Offer {
    &OFFER
}

fn from_catalog(catalog: &Catalog) -> Offer {
    let Some(onboarding) = catalog.onboarding() else {
        return Offer::default();
    };
    let line = catalog.mount();
    let weapons = line.weapons();
    // The shared natural attack and defense every species without its own values uses.
    let shared = (
        catalog.attack().tuning().damage_hp,
        catalog
            .genetics()
            .map_or(0, |genetics| genetics.mounts().defense()),
    );
    Offer {
        mounts: onboarding
            .starter_mounts()
            .map(|starter| {
                let key = starter.mount();
                let stable = line.stable_mount(key).filter(|_| key != line.key());
                MountOffer {
                    key: key.to_owned(),
                    max_hp: Some(stable.map_or(line.max_hp(), |s| s.max_hp())),
                    damage_hp: stable
                        .and_then(|s| s.natural_damage_hp())
                        .unwrap_or(shared.0),
                    defense: stable.and_then(|s| s.defense()).unwrap_or(shared.1),
                    step_cm: stable.map_or(line.step_cm(), |s| s.step_cm()),
                }
            })
            .collect(),
        weapons: onboarding
            .starter_weapons()
            .map(|starter| {
                let definition = weapons.iter().find(|w| w.key() == starter.weapon());
                WeaponOffer {
                    key: starter.weapon().to_owned(),
                    damage_hp: definition.map(|w| w.damage_hp()),
                    range_cm: definition.map(|w| w.range_cm()),
                    cooldown_ticks: definition.map(|w| w.cooldown_ticks()),
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_onboarding_offers_three_paths_with_their_authored_stats() {
        let offer = offer();
        let mounts: Vec<_> = offer
            .mounts
            .iter()
            .map(|m| (m.key.as_str(), m.max_hp, m.damage_hp, m.defense, m.step_cm))
            .collect();
        // GAME-DESIGN §Onboarding, Three Paths of the Frontier (ADR-0049, Proposed).
        assert_eq!(
            mounts,
            [
                ("starter-mount", Some(100), 10, 4, 15),
                ("parasaurolophus", Some(108), 10, 5, 14),
                ("triceratops", Some(115), 9, 6, 13),
            ]
        );
        let weapons: Vec<_> = offer
            .weapons
            .iter()
            .map(|w| (w.key.as_str(), w.damage_hp, w.range_cm, w.cooldown_ticks))
            .collect();
        assert_eq!(
            weapons,
            [
                ("arco-explorador", Some(8), Some(1150), Some(24)),
                ("besta-aprendiz", Some(10), Some(1100), Some(30)),
                ("bacamarte-aprendiz", Some(12), Some(750), Some(36)),
            ]
        );
    }
}
