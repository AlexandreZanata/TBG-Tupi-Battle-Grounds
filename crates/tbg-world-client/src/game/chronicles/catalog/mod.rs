//! The embedded Chronicles quest catalog (`ADR-0067` §6): one shared, parsed-once view of the quest
//! files and `meta.json` that the journal, dialogue, tracker, trail and hunter bag all read.

mod embed;
mod schema;
pub(in crate::game) mod text;

use std::{collections::HashMap, sync::LazyLock};

pub(in crate::game) use schema::{Localized, Meta, Objective, Quest, Step, WaypointAt};

use crate::game::i18n::Locale;

pub(in crate::game) struct ChronicleCatalog {
    pub meta: Meta,
    /// Listed quests sorted by chapter order, then by their own order and id.
    pub quests: Vec<Quest>,
    by_id: HashMap<String, usize>,
}

impl ChronicleCatalog {
    fn parse(meta: &str, files: &[(&str, &str)]) -> Self {
        let meta: Meta = serde_json::from_str(meta).expect("bundled chronicles meta");
        let mut quests: Vec<Quest> = files
            .iter()
            .flat_map(|(name, text)| {
                serde_json::from_str::<schema::QuestFile>(text)
                    .unwrap_or_else(|e| panic!("bundled quest file {name}: {e}"))
                    .quests
            })
            .filter(Quest::listed)
            .collect();
        let chapter_order = |q: &Quest| {
            q.chapter
                .as_deref()
                .and_then(|c| meta.chapters.iter().find(|ch| ch.id == c))
                .map_or(u16::MAX, |c| c.order)
        };
        quests.sort_by(|a, b| {
            (chapter_order(a), a.order, &a.id).cmp(&(chapter_order(b), b.order, &b.id))
        });
        let by_id = quests
            .iter()
            .enumerate()
            .map(|(i, q)| (q.id.clone(), i))
            .collect();
        Self {
            meta,
            quests,
            by_id,
        }
    }

    pub(in crate::game) fn quest(&self, id: &str) -> Option<&Quest> {
        self.quests.get(*self.by_id.get(id)?)
    }

    /// The quests of one chapter, in their order.
    #[cfg(test)]
    pub(in crate::game) fn chapter(&self, id: &str) -> impl Iterator<Item = &Quest> {
        self.quests
            .iter()
            .filter(move |q| q.chapter.as_deref() == Some(id))
    }

    /// Every quest this NPC offers or receives.
    pub(in crate::game) fn for_npc<'a>(&'a self, npc: &'a str) -> impl Iterator<Item = &'a Quest> {
        self.quests.iter().filter(move |q| {
            q.giver.as_deref() == Some(npc)
                || q.turn_in.as_deref() == Some(npc)
                || q.objectives().any(|(_, objective)| {
                    objective.kind == "deliver_item"
                        && objective.waypoint.as_ref().is_some_and(
                            |point| matches!(&point.at, WaypointAt::Npc(target) if target == npc),
                        )
                })
        })
    }
}

static CATALOG: LazyLock<ChronicleCatalog> =
    LazyLock::new(|| ChronicleCatalog::parse(embed::META, embed::QUEST_FILES));

/// The shipped catalog; parsed once on first use.
pub(in crate::game) fn catalog() -> &'static ChronicleCatalog {
    &CATALOG
}

/// A catalog text in the active language.
pub(in crate::game) fn tr(locale: Locale, text: &Localized) -> &str {
    if locale == Locale::PtBr {
        &text.pt_br
    } else {
        &text.en_us
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::MAX_CHRONICLE_COUNTS;

    /// ADR-0067 §6: the embedded catalog parses, ids are unique and every quest fits the wire.
    #[test]
    fn adr0067_embedded_catalog_parses_and_fits_the_wire() {
        let catalog = catalog();
        assert!(!catalog.quests.is_empty());
        assert_eq!(
            catalog.by_id.len(),
            catalog.quests.len(),
            "duplicate quest id"
        );
        for quest in &catalog.quests {
            assert!(
                quest.objectives().count() <= MAX_CHRONICLE_COUNTS,
                "{}",
                quest.id
            );
            assert!(!quest.title.pt_br.is_empty() && !quest.title.en_us.is_empty());
        }
        assert!(catalog.quest("ch01_q01_welcome").is_some());
    }

    #[test]
    fn adr0067_chapters_sort_campaign_quests_in_order() {
        let ids: Vec<&str> = catalog()
            .chapter("ch01_first_steps")
            .map(|q| q.id.as_str())
            .collect();
        assert!(ids.first() == Some(&"ch01_q01_welcome"));
        let orders: Vec<u16> = catalog()
            .chapter("ch01_first_steps")
            .map(|q| q.order)
            .collect();
        assert!(orders.windows(2).all(|w| w[0] <= w[1]));
    }
}
