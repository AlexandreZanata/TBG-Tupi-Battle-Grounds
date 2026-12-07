//! Chronicles cross-check against the world catalog (`ADR-0067` C-N01, C-R02, C-R03): residents, places, spawns, risk and chapter chain.
//!
//! The quest loader validates a catalog on its own; this façade adds the checks that need the
//! world region documents, and runs from [`BackendCatalog::validate_against_world_and_assets`].

mod catalog;
mod map;
mod spatial;

use std::fmt::Display;

use crate::error::{BackendError, BackendResult};

use super::BackendCatalog;
use map::{RegionMap, WorldMap};

/// Collected problems, each prefixed by the quest (or `meta` / `catalog`) it belongs to.
#[derive(Default)]
struct Problems(Vec<String>);

impl Problems {
    fn add(&mut self, owner: &str, message: impl Display) {
        self.0.push(format!("{owner}: {message}"));
    }
}

impl BackendCatalog {
    /// Lists every Chronicles problem against the given world region documents
    /// (`(region id, file bytes)`), or fails when a document cannot be parsed.
    pub(super) fn chronicle_world_problems(
        &self,
        region_docs: &[(String, Vec<u8>)],
    ) -> BackendResult<Vec<String>> {
        let mut regions = Vec::with_capacity(region_docs.len());
        for (id, bytes) in region_docs {
            let doc: RegionMap = serde_json::from_slice(bytes).map_err(|e| {
                BackendError::ContentValidation(format!("parse world region '{id}' map: {e}"))
            })?;
            regions.push(doc);
        }
        let world = WorldMap::new(regions);
        let mut out = Problems::default();
        for def in self.quests.values() {
            spatial::check_quest(self, &world, def, &mut out);
        }
        catalog::check_residents(self, &world, &mut out);
        catalog::check_chapter_chain(self, &mut out);
        catalog::check_offers(self, &mut out);
        Ok(out.0)
    }
}
