//! Live content management: validate, stage, safe-boundary activation, revision pinning, and rollback (`BE021`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{TimestampMs, sha256_bytes};

/// Domain tag separating catalog-content digests from manifest (bundle) digests.
const CATALOG_CONTENT_DIGEST_DOMAIN: &[u8] = b"tbg-origins/catalog-content/v1\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContentRevisionStatus {
    Staged,
    Active,
    Superseded,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRevisionRecord {
    pub revision: u32,
    /// Digest computed by this manager, never taken from the caller: the loader's manifest digest
    /// for bundles staged from disk, or [`catalog_content_digest`] for in-memory candidates.
    pub bundle_sha256: [u8; 32],
    pub status: ContentRevisionStatus,
    pub actor_id: String,
    pub activated_at_ms: Option<TimestampMs>,
}

/// Manages hot-reloadable content revisions without restarting the world or breaking referenced IDs.
#[derive(Debug, Clone)]
pub struct LiveContentManager {
    active_revision: u32,
    /// Shared so an operation can hold the catalog it started with at no copy cost.
    revisions: BTreeMap<u32, Arc<BackendCatalog>>,
    records: BTreeMap<u32, ContentRevisionRecord>,
    /// Tracks active operations pinned to a specific content revision until they complete.
    pinned_ops: BTreeMap<u32, usize>,
}

impl LiveContentManager {
    /// Boots from the catalog the world loaded with [`BackendCatalog::load_from_dir`], whose
    /// manifest digest the loader computed.
    pub fn new(initial: BackendCatalog, now_ms: TimestampMs) -> Self {
        let rev = initial.revision;
        let digest = initial.bundle_sha256;
        let mut revisions = BTreeMap::new();
        revisions.insert(rev, Arc::new(initial));
        let mut records = BTreeMap::new();
        records.insert(
            rev,
            ContentRevisionRecord {
                revision: rev,
                bundle_sha256: digest,
                status: ContentRevisionStatus::Active,
                actor_id: "system_bootstrap".into(),
                activated_at_ms: Some(now_ms),
            },
        );
        Self {
            active_revision: rev,
            revisions,
            records,
            pinned_ops: BTreeMap::new(),
        }
    }

    pub fn active(&self) -> &BackendCatalog {
        &self.revisions[&self.active_revision]
    }

    /// A shared handle on the active catalog: cloning it never copies the content.
    pub fn active_arc(&self) -> Arc<BackendCatalog> {
        Arc::clone(&self.revisions[&self.active_revision])
    }

    pub fn active_revision(&self) -> u32 {
        self.active_revision
    }

    pub fn get_revision(&self, revision: u32) -> Option<&BackendCatalog> {
        self.revisions.get(&revision).map(|catalog| &**catalog)
    }

    /// Pins an in-flight operation (e.g., open NPC shop, active craft, open loot roll) to current revision.
    /// Activation and rollback are refused while the active revision has pins (`BE015-I02`).
    pub fn pin_active_revision(&mut self) -> u32 {
        let rev = self.active_revision;
        *self.pinned_ops.entry(rev).or_insert(0) += 1;
        rev
    }

    pub fn release_pin(&mut self, revision: u32) {
        if let Some(count) = self.pinned_ops.get_mut(&revision) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.pinned_ops.remove(&revision);
            }
        }
    }

    /// Stages an in-memory candidate catalog. It has no manifest to verify, so its claimed
    /// `bundle_sha256` is discarded and replaced by the recomputed [`catalog_content_digest`].
    pub fn stage_candidate(
        &mut self,
        mut candidate: BackendCatalog,
        referenced_item_ids: &BTreeSet<String>,
        actor_id: &str,
    ) -> BackendResult<u32> {
        candidate.bundle_sha256 = catalog_content_digest(&candidate)?;
        self.stage_verified(candidate, referenced_item_ids, actor_id)
    }

    /// Stages a content bundle from disk through [`BackendCatalog::load_from_dir`], which verifies
    /// every file against the manifest and recomputes the bundle digest from the manifest bytes.
    pub fn stage_bundle_dir(
        &mut self,
        bundle_root: &Path,
        referenced_item_ids: &BTreeSet<String>,
        actor_id: &str,
    ) -> BackendResult<u32> {
        let candidate = BackendCatalog::load_from_dir(bundle_root)?;
        self.stage_verified(candidate, referenced_item_ids, actor_id)
    }

    /// Stages a catalog whose digest this manager computed, after verifying it removes zero
    /// referenced live IDs and uses a revision number never staged before.
    fn stage_verified(
        &mut self,
        candidate: BackendCatalog,
        referenced_item_ids: &BTreeSet<String>,
        actor_id: &str,
    ) -> BackendResult<u32> {
        candidate.validate_internal()?;
        let highest = self.highest_recorded_revision();
        if candidate.revision <= highest {
            return Err(BackendError::ContentValidation(format!(
                "candidate revision {} must exceed every revision ever staged (highest {highest})",
                candidate.revision
            )));
        }
        for item_id in referenced_item_ids {
            if !candidate.items.contains_key(item_id) {
                return Err(BackendError::ContentValidation(format!(
                    "candidate revision {} illegally removes actively referenced item_id {item_id}",
                    candidate.revision
                )));
            }
        }
        let rev = candidate.revision;
        let digest = candidate.bundle_sha256;
        self.revisions.insert(rev, Arc::new(candidate));
        self.records.insert(
            rev,
            ContentRevisionRecord {
                revision: rev,
                bundle_sha256: digest,
                status: ContentRevisionStatus::Staged,
                actor_id: actor_id.to_string(),
                activated_at_ms: None,
            },
        );
        Ok(rev)
    }

    /// Activates a staged revision newer than the active one at a safe tick boundary, refused while
    /// in-flight operations are pinned to the revision it replaces.
    pub fn activate_staged(
        &mut self,
        revision: u32,
        actor_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<&BackendCatalog> {
        let rec = self
            .records
            .get(&revision)
            .ok_or_else(|| BackendError::NotFound(format!("staged revision {revision}")))?;
        if rec.status != ContentRevisionStatus::Staged {
            return Err(BackendError::InvalidState(format!(
                "revision {revision} is {:?}, expected Staged",
                rec.status
            )));
        }
        let prev = self.active_revision;
        if revision <= prev {
            return Err(BackendError::InvalidState(format!(
                "staged revision {revision} is not newer than active revision {prev}"
            )));
        }
        self.ensure_unpinned(prev)?;
        self.switch_active(
            revision,
            ContentRevisionStatus::Superseded,
            actor_id,
            now_ms,
        );
        Ok(&self.revisions[&revision])
    }

    /// Rolls back to an older revision that was previously Active, rejecting if referenced IDs
    /// would vanish or in-flight operations are pinned to the active revision.
    pub fn rollback_to_revision(
        &mut self,
        target_revision: u32,
        referenced_item_ids: &BTreeSet<String>,
        actor_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<&BackendCatalog> {
        let rec = self
            .records
            .get(&target_revision)
            .ok_or_else(|| BackendError::NotFound(format!("content revision {target_revision}")))?;
        let prev = self.active_revision;
        if target_revision >= prev {
            return Err(BackendError::InvalidState(format!(
                "rollback target {target_revision} must be older than active revision {prev}"
            )));
        }
        // Superseded and RolledBack are only ever assigned to a revision that was Active.
        if !matches!(
            rec.status,
            ContentRevisionStatus::Superseded | ContentRevisionStatus::RolledBack
        ) {
            return Err(BackendError::InvalidState(format!(
                "revision {target_revision} is {:?} and was never active",
                rec.status
            )));
        }
        self.ensure_unpinned(prev)?;
        let target = self
            .revisions
            .get(&target_revision)
            .ok_or_else(|| BackendError::NotFound(format!("content revision {target_revision}")))?;
        for item_id in referenced_item_ids {
            if !target.items.contains_key(item_id) {
                return Err(BackendError::ContentValidation(format!(
                    "cannot roll back to revision {target_revision}: referenced item {item_id} missing"
                )));
            }
        }
        self.switch_active(
            target_revision,
            ContentRevisionStatus::RolledBack,
            actor_id,
            now_ms,
        );
        Ok(&self.revisions[&target_revision])
    }

    /// Makes `revision` active and gives the replaced revision `replaced_status`.
    fn switch_active(
        &mut self,
        revision: u32,
        replaced_status: ContentRevisionStatus,
        actor_id: &str,
        now_ms: TimestampMs,
    ) {
        if let Some(prev_rec) = self.records.get_mut(&self.active_revision) {
            prev_rec.status = replaced_status;
        }
        if let Some(next_rec) = self.records.get_mut(&revision) {
            next_rec.status = ContentRevisionStatus::Active;
            next_rec.actor_id = actor_id.to_string();
            next_rec.activated_at_ms = Some(now_ms);
        }
        self.active_revision = revision;
    }

    fn ensure_unpinned(&self, revision: u32) -> BackendResult<()> {
        match self.pinned_ops.get(&revision) {
            Some(&count) if count > 0 => Err(BackendError::InvalidState(format!(
                "revision {revision} has {count} in-flight pinned operations; retry at the next safe boundary"
            ))),
            _ => Ok(()),
        }
    }

    /// Records are never removed, so the last key is the highest revision ever staged.
    fn highest_recorded_revision(&self) -> u32 {
        self.records.keys().next_back().copied().unwrap_or(0)
    }

    pub fn history(&self) -> Vec<ContentRevisionRecord> {
        self.records.values().cloned().collect()
    }
}

/// SHA-256 over a canonical encoding of a catalog's parsed content and revision. In-memory
/// catalogs have no manifest bytes, so this is the digest the manager can actually recompute;
/// callers fingerprinting a candidate should use it rather than the candidate's own claim.
pub fn catalog_content_digest(catalog: &BackendCatalog) -> BackendResult<[u8; 32]> {
    // Every table is a BTreeMap keyed by String, so the JSON encoding is canonical.
    let content = (
        catalog.revision,
        &catalog.items,
        &catalog.abilities,
        &catalog.creatures,
        &catalog.loot_tables,
        &catalog.shops,
        &catalog.stations,
        &catalog.recipes,
        &catalog.quests,
        &catalog.chronicles,
        &catalog.events,
        &catalog.territories,
        &catalog.progression,
    );
    let mut bytes = CATALOG_CONTENT_DIGEST_DOMAIN.to_vec();
    serde_json::to_writer(&mut bytes, &content)
        .map_err(|e| BackendError::ContentValidation(format!("encode catalog content: {e}")))?;
    Ok(sha256_bytes(&bytes))
}
