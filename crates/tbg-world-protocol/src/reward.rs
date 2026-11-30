//! Encode and validate recipient-only defeat settlement notices.

use serde::{Deserialize, Serialize};

use crate::{
    WireError,
    codec::{Reader, Writer, require_bigint},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RewardNotice {
    pub region_run: [u8; 16],
    pub spawn_ordinal: u64,
    pub phase: RewardPhase,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RewardPhase {
    Pending,
    Committed(RewardCommit),
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RewardCommit {
    pub delta: u64,
    pub balance_before: u64,
    pub balance_after: u64,
    pub revision_before: u64,
    pub revision_after: u64,
}

impl RewardNotice {
    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        let phase = match self.phase {
            RewardPhase::Pending => 1u8,
            RewardPhase::Committed(_) => 2,
            RewardPhase::Unavailable => 3,
        };
        writer.append(&(self.region_run, self.spawn_ordinal, phase))?;
        // The combined body may exceed the scratch size of one fixed group.
        if let RewardPhase::Committed(receipt) = self.phase {
            writer.append(&receipt)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (region_run, spawn_ordinal, phase): ([u8; 16], u64, u8) = reader.take()?;
        let phase = match phase {
            1 => RewardPhase::Pending,
            2 => RewardPhase::Committed(reader.take()?),
            3 => RewardPhase::Unavailable,
            _ => return Err(WireError::UnknownOpcode),
        };
        Ok(Self {
            region_run,
            spawn_ordinal,
            phase,
        })
    }

    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.region_run == [0; 16] || self.spawn_ordinal == 0 {
            return Err(WireError::InvalidIdentity);
        }
        require_bigint(&[self.spawn_ordinal])?;
        if let RewardPhase::Committed(receipt) = self.phase {
            receipt.validate()?;
        }
        Ok(())
    }
}

impl RewardCommit {
    fn validate(&self) -> Result<(), WireError> {
        require_bigint(&[
            self.delta,
            self.balance_before,
            self.balance_after,
            self.revision_before,
            self.revision_after,
        ])?;
        if self.delta == 0
            || self.revision_before == 0
            || self.balance_before.checked_add(self.delta) != Some(self.balance_after)
            || self.revision_before.checked_add(1) != Some(self.revision_after)
        {
            return Err(WireError::InvalidEconomy);
        }
        Ok(())
    }
}
