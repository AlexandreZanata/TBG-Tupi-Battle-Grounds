//! Wire 1.29 disputable world events: Ancestral Treasure and Ancestral Vein interactions.

use serde::{Deserialize, Serialize};

use super::valid_optional_text;
use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

pub const MAX_WORLD_EVENTS: usize = 8;
const MAX_SUMMARY_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum WorldEventAction {
    Inspect,
    Interact { occurrence_id: u64 },
    Cancel,
}

impl WorldEventAction {
    pub(crate) fn validate(self) -> Result<(), WireError> {
        if let Self::Interact { occurrence_id } = self {
            require_nonzero(&[occurrence_id])?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum WorldEventResult {
    Ready,
    ChannelStarted,
    Collected,
    Claimed,
    Interrupted,
    OutOfRange,
    AlreadyClaimed,
    Depleted,
    Expired,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[repr(u8)]
pub enum WorldEventKind {
    AncestralTreasure = 1,
    AncestralVein = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorldEventRow {
    pub occurrence_id: u64,
    pub kind: WorldEventKind,
    pub region_id: u16,
    /// 1 = Yellow, 2 = Red.
    pub risk_tier: u8,
    pub x_cm: i32,
    pub z_cm: i32,
    /// 1 = Announced, 2 = Active, 3 = Ended.
    pub state: u8,
    pub remaining_stock: u16,
    pub max_stock: u16,
    pub ends_in_s: u16,
    pub channel_s: u8,
    pub reward_coins: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorldEventsView {
    pub epoch: u64,
    pub result: WorldEventResult,
    /// Non-zero while the local player is actively channeling a chest/vein.
    pub channeling_occurrence: u64,
    pub channel_remaining_ms: u16,
    pub reward_summary: String,
    pub events: Vec<WorldEventRow>,
}

impl WorldEventsView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.events.len() > MAX_WORLD_EVENTS {
            return Err(WireError::InvalidCount);
        }
        if !valid_optional_text(&self.reward_summary, MAX_SUMMARY_BYTES) {
            return Err(WireError::Malformed);
        }
        for row in &self.events {
            require_nonzero(&[row.occurrence_id, u64::from(row.region_id)])?;
            if row.risk_tier > 2 || !(1..=3).contains(&row.state) {
                return Err(WireError::InvalidOrdinal);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.epoch,
            self.result,
            self.channeling_occurrence,
            self.channel_remaining_ms,
            self.events.len() as u8,
        ))?;
        writer.text(&self.reward_summary)?;
        for row in &self.events {
            writer.append(row)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, result, channeling_occurrence, channel_remaining_ms, count): (
            u64,
            WorldEventResult,
            u64,
            u16,
            u8,
        ) = reader.take()?;
        if usize::from(count) > MAX_WORLD_EVENTS {
            return Err(WireError::InvalidCount);
        }
        let reward_summary = reader.text(MAX_SUMMARY_BYTES)?;
        let mut events = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            events.push(reader.take()?);
        }
        Ok(Self {
            epoch,
            result,
            channeling_occurrence,
            channel_remaining_ms,
            reward_summary,
            events,
        })
    }
}
