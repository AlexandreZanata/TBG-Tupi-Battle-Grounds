//! Bounded per-individual cosmetic mount customization intents, private views and AOI style sync (`ADR-0055`).
//!
//! Functional saddles and armor remain owned by ECO05 (`gear.rs`). This module carries only
//! per-individual cosmetic body skins, saddle finishes and per-character skin unlocks.

use serde::{Deserialize, Serialize};

use crate::{
    WireError,
    codec::{Reader, Writer, require_bigint, require_nonzero},
};

pub const MAX_MOUNT_SKINS: usize = 64;
pub const MAX_STYLE_ROWS: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum MountAction {
    Browse,
    ApplySkin(u16),
    UnlockSkin(u16),
    ApplySaddleSkin(u16),
    RestoreDefaults,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountIntent {
    /// Owned individual (`MountInstanceId`) being viewed or styled (`ADR-0052`, `ADR-0055`).
    pub mount_instance_id: u64,
    pub action: MountAction,
    pub revision: u64,
    pub operation: [u8; 16],
}

impl MountIntent {
    pub(crate) fn validate(self) -> Result<(), WireError> {
        require_nonzero(&[self.mount_instance_id])?;
        require_bigint(&[self.mount_instance_id])?;
        if matches!(self.action, MountAction::UnlockSkin(0)) {
            return Err(WireError::InvalidOrdinal);
        }
        if matches!(self.action, MountAction::Browse) {
            return ((self.revision, self.operation) == (0, [0; 16]))
                .then_some(())
                .ok_or(WireError::NonCanonical);
        }
        require_nonzero(&[self.revision])?;
        require_bigint(&[self.revision])?;
        // Mutations require a canonical UUIDv7 operation identifier for idempotency receipts.
        if self.operation[6] >> 4 != 7 || self.operation[8] >> 6 != 2 {
            return Err(WireError::InvalidIdentity);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountStyle {
    pub skin: u16,
    pub saddle_skin: u16,
    pub revision: u64,
}

impl MountStyle {
    pub fn customized(self) -> bool {
        self.skin != 0 || self.saddle_skin != 0
    }

    fn validate(self) -> Result<(), WireError> {
        require_bigint(&[self.revision])?;
        if self.customized() {
            require_nonzero(&[self.revision])?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum MountResult {
    Ready,
    Applied,
    Stale,
    Conflict,
    Invalid,
    Unavailable,
    ItemUnavailable,
    SkinLocked,
    AlreadyUnlocked,
    Incompatible,
    Restricted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountSkinOption {
    pub definition: u16,
    pub unlocked: bool,
    pub has_token: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MountCustomizationView {
    pub client_seq: u64,
    pub mount_instance_id: u64,
    pub status: MountResult,
    pub style: MountStyle,
    pub skins: Vec<MountSkinOption>,
}

impl MountCustomizationView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.client_seq, self.mount_instance_id])?;
        require_bigint(&[self.mount_instance_id])?;
        self.style.validate()?;
        if self.skins.len() > MAX_MOUNT_SKINS {
            return Err(WireError::InvalidCount);
        }
        if self.skins.iter().any(|skin| skin.definition == 0)
            || self
                .skins
                .windows(2)
                .any(|pair| pair[0].definition >= pair[1].definition)
        {
            return Err(WireError::InvalidOrdinal);
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.client_seq,
            self.mount_instance_id,
            self.status,
            self.style,
            self.skins.len() as u8,
        ))?;
        for skin in &self.skins {
            writer.append(skin)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (client_seq, mount_instance_id, status, style, count): (
            u64,
            u64,
            MountResult,
            MountStyle,
            u8,
        ) = reader.take()?;
        let count = usize::from(count);
        if count > MAX_MOUNT_SKINS {
            return Err(WireError::InvalidCount);
        }
        let mut skins = Vec::with_capacity(count);
        for _ in 0..count {
            skins.push(reader.take()?);
        }
        Ok(Self {
            client_seq,
            mount_instance_id,
            status,
            style,
            skins,
        })
    }
}

/// Public AOI cosmetic mount finish for one visible mount entity (`ADR-0055`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountStyleRow {
    pub entity_id: u64,
    pub entity_generation: u64,
    pub skin: u16,
    pub saddle_skin: u16,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MountStyles {
    pub region_epoch: u64,
    pub rows: Vec<MountStyleRow>,
}

impl MountStyles {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.region_epoch])?;
        if self.rows.is_empty() || self.rows.len() > MAX_STYLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut previous = 0;
        for row in &self.rows {
            require_nonzero(&[row.entity_id, row.entity_generation])?;
            if row.entity_id <= previous {
                return Err(WireError::UnorderedEntities);
            }
            previous = row.entity_id;
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(self.region_epoch, self.rows.len() as u8))?;
        for row in &self.rows {
            writer.append(row)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (region_epoch, count): (u64, u8) = reader.take()?;
        let count = usize::from(count);
        if count == 0 || count > MAX_STYLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            rows.push(reader.take()?);
        }
        Ok(Self { region_epoch, rows })
    }
}
