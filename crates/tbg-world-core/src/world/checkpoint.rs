//! Versioned local handoff image. Catalog rules and derived spatial indexes are rebuilt on restore.

use super::WorldState;
use crate::{
    CharacterId, EntityHandle, SessionGeneration, WorldError, WorldId, content::CatalogDigest,
    region::RegionImage,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

/// 002: characters carry each mount's own experience (ADR-0031).
const MAGIC: &[u8; 8] = b"TBGWH002";
const HEADER: usize = MAGIC.len() + 32;
const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldImage {
    world: WorldId,
    catalog: CatalogDigest,
    next_session: Option<SessionGeneration>,
    regions: Vec<RegionImage>,
}

impl WorldState {
    pub fn resident_handle(&self, character: CharacterId) -> Option<EntityHandle> {
        self.regions
            .values()
            .find_map(|r| r.character_handle(character))
    }

    /// Snapshot between owner steps; contains no sockets, credentials or wall-clock values.
    pub fn checkpoint_image(&self) -> Result<Vec<u8>, WorldError> {
        let state = WorldImage {
            world: self.id,
            catalog: self.catalog_digest,
            next_session: self.next_session,
            regions: self.regions.values().map(|r| r.image()).collect(),
        };
        let mut bytes = vec![0; HEADER];
        serde_json::to_writer(&mut bytes, &state).map_err(|_| WorldError::InvalidActivation)?;
        if bytes.len() > MAX_IMAGE_BYTES {
            return Err(WorldError::InvalidActivation);
        }
        let checksum = Sha256::digest(&bytes[HEADER..]);
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        bytes[MAGIC.len()..HEADER].copy_from_slice(&checksum);
        Ok(bytes)
    }

    /// Validate a local operator-supplied image before mutating the candidate world.
    pub fn restore_checkpoint_image(&mut self, bytes: &[u8]) -> Result<(), WorldError> {
        if bytes.len() > MAX_IMAGE_BYTES
            || bytes.len() <= HEADER
            || !bytes.starts_with(MAGIC)
            || Sha256::digest(&bytes[HEADER..])[..] != bytes[MAGIC.len()..HEADER]
        {
            return Err(WorldError::InvalidActivation);
        }
        let image: WorldImage =
            serde_json::from_slice(&bytes[HEADER..]).map_err(|_| WorldError::InvalidActivation)?;
        if image.world != self.id
            || image.catalog != self.catalog_digest
            || image.regions.len() != self.regions.len()
        {
            return Err(WorldError::InvalidContent);
        }
        let mut players = BTreeSet::new();
        let mut runs = BTreeSet::new();
        for (region, state) in self.regions.values().zip(&image.regions) {
            if !runs.insert(state.run)
                || !region.validate_image(state, &mut players, image.next_session)
            {
                return Err(WorldError::InvalidActivation);
            }
        }
        for (region, state) in self.regions.values_mut().zip(image.regions) {
            region.restore_image(state);
        }
        self.next_session = image.next_session;
        Ok(())
    }
}
