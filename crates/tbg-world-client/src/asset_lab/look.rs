//! `--look`: dresses lab instances of the parametric family with a recipe (ADR-0044), one fixed
//! look for every instance or a distinct reproducible look each, for captures and crowd runs.

use bevy::prelude::*;
use tbg_world_core::CharacterAppearance;

use crate::appearance::{AppearanceLook, catalog::catalog};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabLook {
    /// Every instance wears this recipe.
    Recipe(CharacterAppearance),
    /// Every instance wears this catalog preset.
    Preset(usize),
    /// Each instance wears its own random look from this seed (instance `i` uses `seed + i`).
    Varied(u32),
}

impl LabLook {
    /// `HEX` (96 hex digits), `preset:N` or `varied:SEED`.
    pub fn parse(text: &str) -> Result<Self, String> {
        if let Some(index) = text.strip_prefix("preset:") {
            let index: usize = index.parse().map_err(|_| "preset:N expects a number")?;
            return (index < catalog().presets.len())
                .then_some(Self::Preset(index))
                .ok_or_else(|| format!("no preset {index}"));
        }
        if let Some(seed) = text.strip_prefix("varied:") {
            return seed
                .parse()
                .map(Self::Varied)
                .map_err(|_| "varied:SEED expects a number".to_owned());
        }
        CharacterAppearance::from_hex(text, &catalog().limits())
            .map(Self::Recipe)
            .map_err(|error| format!("--look: {error:?}"))
    }

    /// The recipe instance `index` wears.
    pub fn recipe(self, index: usize) -> CharacterAppearance {
        match self {
            Self::Recipe(recipe) => recipe,
            Self::Preset(preset) => catalog().preset(preset),
            Self::Varied(seed) => {
                let mut state = seed
                    .wrapping_add(u32::try_from(index).unwrap_or(u32::MAX))
                    .wrapping_mul(0x9E37_79B9)
                    | 1;
                catalog().random(|| xorshift(&mut state))
            }
        }
    }
}

fn xorshift(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

/// Puts the look on a freshly spawned instance, before its scene binds.
pub(super) fn wear(commands: &mut Commands, entity: Entity, look: Option<LabLook>, index: usize) {
    if let Some(look) = look {
        commands
            .entity(entity)
            .insert(AppearanceLook(look.recipe(index)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0044_lab_looks_parse_and_vary_reproducibly() {
        let neutral = CharacterAppearance::default().to_hex();
        assert_eq!(
            LabLook::parse(&neutral).unwrap().recipe(3),
            CharacterAppearance::default()
        );
        assert_eq!(LabLook::parse("preset:1").unwrap(), LabLook::Preset(1));
        assert!(LabLook::parse("preset:99").is_err() && LabLook::parse("zz").is_err());
        let varied = LabLook::parse("varied:7").unwrap();
        let limits = catalog().limits();
        assert_eq!(varied.recipe(2), varied.recipe(2));
        assert_ne!(varied.recipe(1), varied.recipe(2));
        assert!((0..50).all(|i| varied.recipe(i).validate(&limits).is_ok()));
    }
}
