//! The recipient's own mounts and what each one has earned (ADR-0031), bounded before allocation.
use crate::{
    WireError,
    codec::{Reader, Writer},
};

/// The starter line plus the sixteen Casa da Montaria entries a catalog may define.
pub const MAX_STABLE_ROWS: usize = 17;

/// One mount of the recipient: its public definition ordinal and its own experience.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MountExperience {
    pub mount_ref: u16,
    pub experience: u32,
}

/// Private to the recipient. A mount that has earned nothing is left out, so
/// one ledger has exactly one encoding.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StableView {
    pub mounts: Vec<MountExperience>,
}

impl StableView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.mounts.len() > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut previous = 0;
        for row in &self.mounts {
            if row.mount_ref <= previous {
                return Err(WireError::InvalidOrdinal);
            }
            if row.experience == 0 {
                return Err(WireError::NonCanonical);
            }
            previous = row.mount_ref;
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        let count = u8::try_from(self.mounts.len()).map_err(|_| WireError::InvalidCount)?;
        writer.append(&count)?;
        for row in &self.mounts {
            writer.append(&(row.mount_ref, row.experience))?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader) -> Result<Self, WireError> {
        let count: u8 = reader.take()?;
        if usize::from(count) > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut mounts = Vec::with_capacity(count.into());
        for _ in 0..count {
            let (mount_ref, experience) = reader.take()?;
            mounts.push(MountExperience {
                mount_ref,
                experience,
            });
        }
        Ok(Self { mounts })
    }
}
