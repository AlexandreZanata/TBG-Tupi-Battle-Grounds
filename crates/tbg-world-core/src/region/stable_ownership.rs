//! Resolve one permanent coat per granted dinosaur species, including pre-consolidation experience.

use super::RegionState;
use crate::{EntityHandle, WorldError, entity::Character};

// Compatibility groups for former color-specific mount IDs. Ownership comes from the character.
const SPECIES: &[&[&str]] = &[
    &["starter-mount"],
    &[
        "carnotaurus-forest",
        "carnotaurus-crimson",
        "carnotaurus-obsidian",
    ],
    &[
        "ankylosaurus-moss",
        "ankylosaurus-iron",
        "ankylosaurus-ember",
    ],
    &[
        "tyrannosaurus-mount",
        "tyrannosaurus-forest",
        "tyrannosaurus-russet",
        "tyrannosaurus-obsidian",
    ],
    &[
        "brontosaurus-mount",
        "brontosaurus-fern",
        "brontosaurus-clay",
        "brontosaurus-stoneback",
    ],
    &["parasaurolophus"],
    &["triceratops"],
];

impl Character {
    fn coat_and_experience(&self, coats: &'static [&'static str]) -> Option<(&'static str, u32)> {
        let mut coat = None;
        let mut best = 0;
        let mut total = 0u32;
        for &key in coats {
            let xp = if key == self.mount_key {
                self.experience
            } else if let Some(xp) = self.stabled_experience.get(key) {
                *xp
            } else if key == "starter-mount" {
                0
            } else {
                continue;
            };
            total = total.saturating_add(xp);
            if coat.is_none() || xp > best {
                coat = Some(key);
                best = xp;
            }
        }
        coat.map(|key| (key, total))
    }

    pub(super) fn owns_stable_mount(&self, key: &str) -> bool {
        if self.roster {
            return self.individual_of_coat(key).is_some();
        }
        SPECIES
            .iter()
            .filter_map(|coats| self.coat_and_experience(coats))
            .any(|(owned, _)| owned == key)
    }
}

impl RegionState {
    /// Carries zero-XP grants as well as earned XP. Historical coat balances are never rewritten.
    pub fn owned_stable(
        &self,
        handle: EntityHandle,
    ) -> Result<Vec<(&'static str, u32)>, WorldError> {
        let character = self.entity(handle)?.character()?;
        if character.roster {
            // ADR-0035: the server's roster is the ownership. One row per owned coat, with the
            // experience of the individual a coat choice would take (ADR-0052).
            return Ok(SPECIES
                .iter()
                .flat_map(|coats| coats.iter())
                .filter_map(|key| {
                    let id = character.individual_of_coat(key)?;
                    Some((*key, character.experience_of(id)))
                })
                .collect());
        }
        Ok(SPECIES
            .iter()
            .filter_map(|coats| character.coat_and_experience(coats))
            .filter(|(key, _)| self.is_stable_mount(key))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CharacterId, CharacterRevision};

    #[test]
    fn ownership_is_private_and_legacy_coats_keep_all_earned_experience() {
        let mut explorer = Character::new(CharacterId::FIRST, CharacterRevision::FIRST);
        assert!(explorer.owns_stable_mount("starter-mount"));
        assert!(!explorer.owns_stable_mount("carnotaurus-forest"));
        explorer
            .stabled_experience
            .insert("carnotaurus-crimson".into(), 55);
        explorer
            .stabled_experience
            .insert("carnotaurus-forest".into(), 12);
        explorer
            .stabled_experience
            .insert("ankylosaurus-iron".into(), 0);
        assert_eq!(
            explorer.coat_and_experience(SPECIES[1]),
            Some(("carnotaurus-crimson", 67))
        );
        assert!(!explorer.owns_stable_mount("carnotaurus-forest"));
        assert!(explorer.owns_stable_mount("ankylosaurus-iron"));
        explorer.swap_mount("ankylosaurus-iron");
        explorer.swap_mount("starter-mount");
        assert!(explorer.owns_stable_mount("ankylosaurus-iron"));
    }
}
