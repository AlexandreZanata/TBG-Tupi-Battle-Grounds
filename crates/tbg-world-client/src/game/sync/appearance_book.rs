//! ADR-0044: the custom looks the authority sent for this connection's current region epoch.

use std::collections::BTreeMap;

use bevy::prelude::Resource;
use tbg_world_core::{CharacterAppearance, content::Catalog};
use tbg_world_protocol::AppearanceNotice;

/// ponytail: a book never holds more than this many looks; past it, looks of entities no
/// longer in view are dropped, and such an entity shows its fallback look if it returns before
/// the next region begin. Upgrade: a server-acknowledged eviction.
const MAX_LOOKS: usize = 4096;

/// Each custom-look entity's recipe and revision, keyed by its row's entity id and generation.
/// A row whose appearance ordinal is `APPEARANCE_CUSTOM` is dressed from this book.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct AppearanceBook {
    looks: BTreeMap<(u64, u64), (u32, CharacterAppearance)>,
}

impl AppearanceBook {
    /// The newest recipe for the entity of an `EntityRow`, if the authority sent one.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "ADR-0044: the avatar dresser reads the book next")
    )]
    pub(crate) fn get(
        &self,
        entity_id: u64,
        entity_generation: u64,
    ) -> Option<(u32, CharacterAppearance)> {
        self.looks.get(&(entity_id, entity_generation)).copied()
    }

    pub(super) fn clear(&mut self) {
        self.looks.clear();
    }

    /// Keep a notice whose recipe this build's catalog accepts; an older revision never
    /// replaces a newer one. A refused recipe only leaves the fallback look in place.
    pub(super) fn record(
        &mut self,
        catalog: &Catalog,
        notice: AppearanceNotice,
        tracked: impl Fn(&(u64, u64)) -> bool,
    ) {
        let Some(limits) = catalog.appearance().map(|definition| definition.limits()) else {
            return;
        };
        let Ok(recipe) = CharacterAppearance::parse(&notice.recipe, &limits) else {
            return;
        };
        let key = (notice.entity_id, notice.entity_generation);
        if self
            .looks
            .get(&key)
            .is_some_and(|(revision, _)| *revision > notice.revision)
        {
            return;
        }
        if !self.looks.contains_key(&key) && self.looks.len() >= MAX_LOOKS {
            self.looks.retain(|key, _| tracked(key));
        }
        self.looks.insert(key, (notice.revision, recipe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(id: u64, revision: u32, recipe: CharacterAppearance) -> AppearanceNotice {
        AppearanceNotice {
            entity_id: id,
            entity_generation: 1,
            revision,
            recipe: recipe.encode(),
        }
    }

    #[test]
    fn adr0044_book_keeps_valid_recipes_by_entity_and_never_goes_back_a_revision() {
        let catalog = Catalog::shipped().expect("the shipped catalog loads");
        let first = CharacterAppearance {
            skin_tone: 4,
            ..CharacterAppearance::default()
        };
        let second = CharacterAppearance {
            skin_tone: 7,
            ..CharacterAppearance::default()
        };
        let mut book = AppearanceBook::default();
        book.record(&catalog, notice(5, 2, second), |_| true);
        book.record(&catalog, notice(5, 1, first), |_| true);
        assert_eq!(
            book.get(5, 1),
            Some((2, second)),
            "an older revision is ignored"
        );
        assert_eq!(book.get(5, 2), None, "another generation is another entity");
        let unknown = CharacterAppearance {
            skin_tone: 200,
            ..CharacterAppearance::default()
        };
        book.record(&catalog, notice(6, 1, unknown), |_| true);
        assert_eq!(
            book.get(6, 1),
            None,
            "a recipe outside the catalog is refused"
        );
        book.clear();
        assert_eq!(book.get(5, 1), None);
    }
}
