//! Bounded mount-customization commands, private stable inventory and AOI style deltas.

use serde::{Deserialize, Serialize};

use crate::{
    WireError,
    codec::{Reader, Writer, require_bigint, require_nonzero},
};

pub const MAX_MOUNT_OPTIONS: usize = 16;
pub const MAX_MOUNT_SKINS: usize = 64;
pub const MAX_STYLE_ROWS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum MountAction {
    Browse,
    Equip { instance: [u8; 16], definition: u16 },
    Unequip(u8),
    ApplySkin(u16),
    UnlockSkin(u16),
    ApplySaddleSkin(u16),
    RestoreDefaults,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountIntent {
    pub mount_ref: u16,
    pub action: MountAction,
    pub revision: u64,
    pub operation: [u8; 16],
}

impl MountIntent {
    pub(crate) fn validate(self) -> Result<(), WireError> {
        if self.mount_ref == 0
            || matches!(self.action, MountAction::Unequip(slot) if slot > 5)
            || matches!(self.action, MountAction::UnlockSkin(0))
            || matches!(self.action, MountAction::Equip { instance, definition } if instance == [0; 16] || definition == 0)
        {
            return Err(WireError::InvalidOrdinal);
        }
        if matches!(self.action, MountAction::Browse) {
            return ((self.revision, self.operation) == (0, [0; 16]))
                .then_some(())
                .ok_or(WireError::NonCanonical);
        }
        require_nonzero(&[self.revision])?;
        require_bigint(&[self.revision])?;
        if self.operation[6] >> 4 != 7 || self.operation[8] >> 6 != 2 {
            return Err(WireError::InvalidIdentity);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountStyle {
    pub skin: u16,
    pub saddle: u16,
    pub saddle_skin: u16,
    pub gear: [u16; 5],
    pub revision: u64,
}

impl MountStyle {
    pub fn customized(self) -> bool {
        self.skin != 0 || self.saddle != 0 || self.saddle_skin != 0 || self.gear != [0; 5]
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
    InventoryFull,
    SkinLocked,
    AlreadyUnlocked,
    Incompatible,
    Restricted,
    Level,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountItemOption {
    pub definition: u16,
    pub instance: [u8; 16],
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
    pub mount_ref: u16,
    pub status: MountResult,
    pub style: MountStyle,
    pub items: Vec<MountItemOption>,
    pub skins: Vec<MountSkinOption>,
}

impl MountCustomizationView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.client_seq, self.mount_ref.into()])?;
        self.style.validate()?;
        if self.items.len() > MAX_MOUNT_OPTIONS || self.skins.len() > MAX_MOUNT_SKINS {
            return Err(WireError::InvalidCount);
        }
        if self
            .items
            .iter()
            .any(|item| item.definition == 0 || item.instance == [0; 16])
            || self
                .items
                .windows(2)
                .any(|pair| pair[0].definition >= pair[1].definition)
            || self.skins.iter().any(|skin| skin.definition == 0)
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
        writer.append(&(self.client_seq, self.mount_ref, self.status, self.style))?;
        writer.append(&(self.items.len() as u8, self.skins.len() as u8))?;
        for item in &self.items {
            writer.append(item)?;
        }
        for skin in &self.skins {
            writer.append(skin)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (client_seq, mount_ref, status, style) = reader.take()?;
        let (items, skins): (u8, u8) = reader.take()?;
        Ok(Self {
            client_seq,
            mount_ref,
            status,
            style,
            items: rows(reader, items, MAX_MOUNT_OPTIONS)?,
            skins: rows(reader, skins, MAX_MOUNT_SKINS)?,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct MountStyleRow {
    pub entity_id: u64,
    pub entity_generation: u64,
    pub style: MountStyle,
}

#[derive(Clone, Debug, Eq, PartialEq)]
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
        let mut previous = (0, 0);
        for row in &self.rows {
            let key = (row.entity_id, row.entity_generation);
            require_nonzero(&[key.0, key.1])?;
            if key <= previous {
                return Err(WireError::UnorderedEntities);
            }
            row.style.validate()?;
            previous = key;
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
        let (region_epoch, count) = reader.take()?;
        Ok(Self {
            region_epoch,
            rows: rows(reader, count, MAX_STYLE_ROWS)?,
        })
    }
}

fn rows<T: serde::de::DeserializeOwned + Serialize>(
    reader: &mut Reader<'_>,
    count: u8,
    limit: usize,
) -> Result<Vec<T>, WireError> {
    let count = usize::from(count);
    if count > limit {
        return Err(WireError::InvalidCount);
    }
    if reader.len() < count {
        return Err(WireError::Truncated);
    }
    (0..count).map(|_| reader.take()).collect()
}
