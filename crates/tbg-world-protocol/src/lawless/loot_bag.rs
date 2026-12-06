//! Wire 1.29 physical PvP death loot bags: regional AOI markers, detail inspect, and atomic looting.

use serde::{Deserialize, Serialize};

use super::{MAX_KEY_BYTES, MAX_LABEL_BYTES, valid_key, valid_optional_text};
use crate::{
    LootGood, WireError,
    codec::{Reader, Writer, require_nonzero},
};

pub const MAX_LOOT_BAGS: usize = 32;
pub const MAX_LOOT_BAG_GOODS: usize = 24;
pub const MAX_LOOT_BAG_INSTANCES: usize = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LootBagAction {
    Inspect { loot_id: u64 },
    TakeAll { loot_id: u64 },
    TakeItem { loot_id: u64, item_id: String },
    TakeInstance { loot_id: u64, instance_id: u64 },
}

impl LootBagAction {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        match self {
            Self::Inspect { loot_id } | Self::TakeAll { loot_id } => require_nonzero(&[*loot_id]),
            Self::TakeItem { loot_id, item_id } => {
                require_nonzero(&[*loot_id])?;
                if !valid_key(item_id) {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::TakeInstance {
                loot_id,
                instance_id,
            } => require_nonzero(&[*loot_id, *instance_id]),
        }
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        match self {
            Self::Inspect { loot_id } => writer.append(&(1u8, *loot_id)),
            Self::TakeAll { loot_id } => writer.append(&(2u8, *loot_id)),
            Self::TakeItem { loot_id, item_id } => {
                writer.append(&(3u8, *loot_id))?;
                writer.text(item_id)
            }
            Self::TakeInstance {
                loot_id,
                instance_id,
            } => writer.append(&(4u8, *loot_id, *instance_id)),
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match reader.take::<u8>()? {
            1 => Ok(Self::Inspect {
                loot_id: reader.take()?,
            }),
            2 => Ok(Self::TakeAll {
                loot_id: reader.take()?,
            }),
            3 => Ok(Self::TakeItem {
                loot_id: reader.take()?,
                item_id: reader.text(MAX_KEY_BYTES)?,
            }),
            4 => {
                let (loot_id, instance_id) = reader.take()?;
                Ok(Self::TakeInstance {
                    loot_id,
                    instance_id,
                })
            }
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LootBagResult {
    Ready,
    Taken,
    Empty,
    ProtectedPriority,
    OutOfRange,
    InventoryFull,
    Expired,
    NotFound,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LootBagMarker {
    pub loot_id: u64,
    pub x_cm: i32,
    pub z_cm: i32,
    /// 0 = Green (unused), 1 = Yellow, 2 = Red.
    pub risk_tier: u8,
    pub priority_for_self: bool,
    pub open_to_all: bool,
    pub expires_in_s: u16,
    pub item_count: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootBagsView {
    pub epoch: u64,
    pub bags: Vec<LootBagMarker>,
}

impl LootBagsView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.bags.len() > MAX_LOOT_BAGS {
            return Err(WireError::InvalidCount);
        }
        for bag in &self.bags {
            require_nonzero(&[bag.loot_id])?;
            if bag.risk_tier > 2 {
                return Err(WireError::InvalidOrdinal);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(self.epoch, self.bags.len() as u8))?;
        for bag in &self.bags {
            writer.append(bag)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, count): (u64, u8) = reader.take()?;
        if usize::from(count) > MAX_LOOT_BAGS {
            return Err(WireError::InvalidCount);
        }
        let mut bags = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            bags.push(reader.take()?);
        }
        Ok(Self { epoch, bags })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootBagInstance {
    pub instance_id: u64,
    pub item_id: String,
    pub name: String,
    pub upgrade_level: u8,
    pub durability: u16,
    pub max_durability: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootBagDetail {
    pub epoch: u64,
    pub loot_id: u64,
    pub result: LootBagResult,
    pub risk_tier: u8,
    pub victim_name: String,
    pub priority_s: u16,
    pub expires_in_s: u16,
    pub open_to_all: bool,
    pub can_take: bool,
    pub goods: Vec<LootGood>,
    pub instances: Vec<LootBagInstance>,
}

impl LootBagDetail {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.risk_tier > 2
            || self.goods.len() > MAX_LOOT_BAG_GOODS
            || self.instances.len() > MAX_LOOT_BAG_INSTANCES
        {
            return Err(WireError::InvalidCount);
        }
        if !valid_optional_text(&self.victim_name, MAX_LABEL_BYTES) {
            return Err(WireError::Malformed);
        }
        for good in &self.goods {
            if !valid_key(&good.item_id) || good.qty == 0 {
                return Err(WireError::Malformed);
            }
        }
        for inst in &self.instances {
            require_nonzero(&[inst.instance_id])?;
            if !valid_key(&inst.item_id) || !valid_optional_text(&inst.name, MAX_LABEL_BYTES) {
                return Err(WireError::Malformed);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.epoch,
            self.loot_id,
            self.result,
            self.risk_tier,
            self.priority_s,
            self.expires_in_s,
            self.open_to_all,
            self.can_take,
            self.goods.len() as u8,
            self.instances.len() as u8,
        ))?;
        writer.text(&self.victim_name)?;
        for good in &self.goods {
            writer.text(&good.item_id)?;
            writer.append(&good.qty)?;
        }
        for inst in &self.instances {
            writer.append(&(
                inst.instance_id,
                inst.upgrade_level,
                inst.durability,
                inst.max_durability,
            ))?;
            writer.text(&inst.item_id)?;
            writer.text(&inst.name)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (
            epoch,
            loot_id,
            result,
            risk_tier,
            priority_s,
            expires_in_s,
            open_to_all,
            can_take,
            goods_len,
            instances_len,
        ): (u64, u64, LootBagResult, u8, u16, u16, bool, bool, u8, u8) = reader.take()?;
        if usize::from(goods_len) > MAX_LOOT_BAG_GOODS
            || usize::from(instances_len) > MAX_LOOT_BAG_INSTANCES
        {
            return Err(WireError::InvalidCount);
        }
        let victim_name = reader.text(MAX_LABEL_BYTES)?;
        let mut goods = Vec::with_capacity(usize::from(goods_len));
        for _ in 0..goods_len {
            let item_id = reader.text(MAX_KEY_BYTES)?;
            let qty = reader.take()?;
            goods.push(LootGood { item_id, qty });
        }
        let mut instances = Vec::with_capacity(usize::from(instances_len));
        for _ in 0..instances_len {
            let (instance_id, upgrade_level, durability, max_durability) = reader.take()?;
            let item_id = reader.text(MAX_KEY_BYTES)?;
            let name = reader.text(MAX_LABEL_BYTES)?;
            instances.push(LootBagInstance {
                instance_id,
                item_id,
                name,
                upgrade_level,
                durability,
                max_durability,
            });
        }
        Ok(Self {
            epoch,
            loot_id,
            result,
            risk_tier,
            victim_name,
            priority_s,
            expires_in_s,
            open_to_all,
            can_take,
            goods,
            instances,
        })
    }
}
