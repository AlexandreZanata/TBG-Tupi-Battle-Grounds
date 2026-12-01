//! Live content management: validate, stage, safe-boundary activation, revision pinning, and rollback (`BE021`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::TimestampMs;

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
    pub bundle_sha256: [u8; 32],
    pub status: ContentRevisionStatus,
    pub actor_id: String,
    pub activated_at_ms: Option<TimestampMs>,
}

/// Manages hot-reloadable content revisions without restarting the world or breaking referenced IDs.
#[derive(Debug, Clone)]
pub struct LiveContentManager {
    active_revision: u32,
    revisions: BTreeMap<u32, BackendCatalog>,
    records: BTreeMap<u32, ContentRevisionRecord>,
    /// Tracks active operations pinned to a specific content revision until they complete.
    pinned_ops: BTreeMap<u32, usize>,
}

impl LiveContentManager {
    pub fn new(initial: BackendCatalog, now_ms: TimestampMs) -> Self {
        let rev = initial.revision;
        let digest = initial.bundle_sha256;
        let mut revisions = BTreeMap::new();
        revisions.insert(rev, initial);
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

    pub fn active_revision(&self) -> u32 {
        self.active_revision
    }

    pub fn get_revision(&self, revision: u32) -> Option<&BackendCatalog> {
        self.revisions.get(&revision)
    }

    /// Pins an in-flight operation (e.g., open NPC shop, active craft, open loot roll) to current revision.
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

    /// Stages a validated candidate catalog after verifying it removes zero referenced live IDs.
    pub fn stage_candidate(
        &mut self,
        candidate: BackendCatalog,
        referenced_item_ids: &BTreeSet<String>,
        actor_id: &str,
    ) -> BackendResult<u32> {
        candidate.validate_internal()?;
        if candidate.revision <= self.active_revision {
            return Err(BackendError::ContentValidation(format!(
                "candidate revision {} must exceed active revision {}",
                candidate.revision, self.active_revision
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
        self.revisions.insert(rev, candidate);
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

    /// Activates a staged revision at a safe tick boundary while keeping old revisions available for pinned ops.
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
        if let Some(prev_rec) = self.records.get_mut(&prev) {
            prev_rec.status = ContentRevisionStatus::Superseded;
        }
        if let Some(next_rec) = self.records.get_mut(&revision) {
            next_rec.status = ContentRevisionStatus::Active;
            next_rec.actor_id = actor_id.to_string();
            next_rec.activated_at_ms = Some(now_ms);
        }
        self.active_revision = revision;
        Ok(&self.revisions[&revision])
    }

    /// Rolls back to a previous compatible revision cleanly (rejecting if active referenced IDs would vanish).
    pub fn rollback_to_revision(
        &mut self,
        target_revision: u32,
        referenced_item_ids: &BTreeSet<String>,
        actor_id: &str,
        now_ms: TimestampMs,
    ) -> BackendResult<&BackendCatalog> {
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
        let prev = self.active_revision;
        if let Some(prev_rec) = self.records.get_mut(&prev) {
            prev_rec.status = ContentRevisionStatus::RolledBack;
        }
        if let Some(trec) = self.records.get_mut(&target_revision) {
            trec.status = ContentRevisionStatus::Active;
            trec.actor_id = actor_id.to_string();
            trec.activated_at_ms = Some(now_ms);
        }
        self.active_revision = target_revision;
        Ok(&self.revisions[&target_revision])
    }

    pub fn history(&self) -> Vec<ContentRevisionRecord> {
        self.records.values().cloned().collect()
    }
}
