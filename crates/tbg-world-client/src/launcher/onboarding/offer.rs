//! The enabled starter dinosaurs and weapons offered by the embedded catalog, read once.

use std::sync::LazyLock;
use tbg_world_core::content::Catalog;

pub(in crate::launcher) struct MountOffer {
    pub(in crate::launcher) key: String,
    pub(in crate::launcher) max_hp: Option<u16>,
}
pub(in crate::launcher) struct WeaponOffer {
    pub(in crate::launcher) key: String,
    pub(in crate::launcher) damage_hp: Option<u16>,
    pub(in crate::launcher) range_cm: Option<i32>,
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
    Offer {
        mounts: onboarding
            .starter_mounts()
            .map(|starter| {
                let key = starter.mount();
                let max_hp = if key == line.key() {
                    Some(line.max_hp())
                } else {
                    line.stable_mount(key).map(|stable| stable.max_hp())
                };
                MountOffer {
                    key: key.to_owned(),
                    max_hp,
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
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_onboarding_offers_the_raptor_and_the_explorer_bow() {
        let offer = offer();
        assert!(
            offer
                .mounts
                .iter()
                .any(|m| m.key == "starter-mount" && m.max_hp.is_some())
        );
        assert!(
            offer
                .weapons
                .iter()
                .any(|w| w.key == "arco-explorador" && w.damage_hp.is_some())
        );
    }
}
