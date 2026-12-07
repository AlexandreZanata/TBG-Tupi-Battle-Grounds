//! Wire 1.29 mount caravans, individual mount commercial cargo, and regional transport contracts.

use serde::{Deserialize, Serialize};

use super::{MAX_KEY_BYTES, valid_key, valid_optional_text};
use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

pub const MAX_CARGO_STACKS: usize = 16;
pub const MAX_CONTRACT_OFFERS: usize = 8;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CaravanAction {
    Inspect,
    LoadCargo { item_id: String, qty: u16 },
    UnloadCargo { item_id: String, qty: u16 },
    AcceptContract { offer_index: u8 },
    DeliverContract { contract_id: u64 },
    CancelContract { contract_id: u64 },
}

impl CaravanAction {
    pub(crate) fn validate(&self, revision: u64) -> Result<(), WireError> {
        if revision > i64::MAX as u64 {
            return Err(WireError::InvalidEconomy);
        }
        match self {
            Self::Inspect => Ok(()),
            Self::LoadCargo { item_id, qty } | Self::UnloadCargo { item_id, qty } => {
                if !valid_key(item_id) || *qty == 0 || *qty > 500 {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::AcceptContract { offer_index } => {
                if usize::from(*offer_index) >= MAX_CONTRACT_OFFERS {
                    return Err(WireError::InvalidOrdinal);
                }
                Ok(())
            }
            Self::DeliverContract { contract_id } | Self::CancelContract { contract_id } => {
                require_nonzero(&[*contract_id])
            }
        }
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        match self {
            Self::Inspect => writer.append(&1u8),
            Self::LoadCargo { item_id, qty } => {
                writer.append(&(2u8, *qty))?;
                writer.text(item_id)
            }
            Self::UnloadCargo { item_id, qty } => {
                writer.append(&(3u8, *qty))?;
                writer.text(item_id)
            }
            Self::AcceptContract { offer_index } => writer.append(&(4u8, *offer_index)),
            Self::DeliverContract { contract_id } => writer.append(&(5u8, *contract_id)),
            Self::CancelContract { contract_id } => writer.append(&(6u8, *contract_id)),
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match reader.take::<u8>()? {
            1 => Ok(Self::Inspect),
            2 => {
                let qty = reader.take()?;
                let item_id = reader.text(MAX_KEY_BYTES)?;
                Ok(Self::LoadCargo { item_id, qty })
            }
            3 => {
                let qty = reader.take()?;
                let item_id = reader.text(MAX_KEY_BYTES)?;
                Ok(Self::UnloadCargo { item_id, qty })
            }
            4 => Ok(Self::AcceptContract {
                offer_index: reader.take()?,
            }),
            5 => Ok(Self::DeliverContract {
                contract_id: reader.take()?,
            }),
            6 => Ok(Self::CancelContract {
                contract_id: reader.take()?,
            }),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum CaravanResult {
    Ready,
    Applied,
    Stale,
    InCombat,
    NoActiveMount,
    OverCapacity,
    InsufficientItems,
    AlreadyHasContract,
    OutOfRange,
    NotEnoughTreasury,
    Expired,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CargoStack {
    pub item_id: String,
    pub qty: u16,
    pub contract_locked: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransportOffer {
    pub offer_index: u8,
    pub origin_merchant: String,
    pub destination_merchant: String,
    pub origin_region: u16,
    pub destination_region: u16,
    pub risk_tier: u8,
    pub item_id: String,
    pub qty: u16,
    pub reward_coins: u32,
    pub duration_s: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveContract {
    pub contract_id: u64,
    pub origin_merchant: String,
    pub destination_merchant: String,
    pub destination_region: u16,
    pub item_id: String,
    pub qty: u16,
    pub reward_coins: u32,
    pub expires_in_s: u16,
    /// 1 = Active, 2 = Delivered, 3 = FailedStolen, 4 = Expired.
    pub status: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CaravanView {
    pub epoch: u64,
    pub revision: u64,
    pub result: CaravanResult,
    pub mount_instance: u64,
    pub mount_family: String,
    pub cargo_used: u16,
    pub cargo_capacity: u16,
    pub cargo_tier: u8,
    pub in_combat: bool,
    pub cargo: Vec<CargoStack>,
    pub active_contract: Option<ActiveContract>,
    pub offers: Vec<TransportOffer>,
}

impl CaravanView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.cargo_tier > 3
            || self.cargo.len() > MAX_CARGO_STACKS
            || self.offers.len() > MAX_CONTRACT_OFFERS
        {
            return Err(WireError::InvalidCount);
        }
        if !valid_optional_text(&self.mount_family, MAX_KEY_BYTES) {
            return Err(WireError::Malformed);
        }
        for stack in &self.cargo {
            if !valid_key(&stack.item_id) || stack.qty == 0 {
                return Err(WireError::Malformed);
            }
        }
        if let Some(c) = &self.active_contract {
            require_nonzero(&[c.contract_id])?;
            if !valid_key(&c.origin_merchant)
                || !valid_key(&c.destination_merchant)
                || !valid_key(&c.item_id)
                || !(1..=4).contains(&c.status)
            {
                return Err(WireError::Malformed);
            }
        }
        for offer in &self.offers {
            if !valid_key(&offer.origin_merchant)
                || !valid_key(&offer.destination_merchant)
                || !valid_key(&offer.item_id)
                || offer.risk_tier > 2
            {
                return Err(WireError::Malformed);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.epoch,
            self.revision,
            self.result,
            self.mount_instance,
            self.cargo_used,
            self.cargo_capacity,
            self.cargo_tier,
            self.in_combat,
            self.cargo.len() as u8,
            self.active_contract.is_some(),
            self.offers.len() as u8,
        ))?;
        writer.text(&self.mount_family)?;
        for stack in &self.cargo {
            writer.text(&stack.item_id)?;
            writer.append(&(stack.qty, stack.contract_locked))?;
        }
        if let Some(c) = &self.active_contract {
            writer.append(&(
                c.contract_id,
                c.destination_region,
                c.qty,
                c.reward_coins,
                c.expires_in_s,
                c.status,
            ))?;
            writer.text(&c.origin_merchant)?;
            writer.text(&c.destination_merchant)?;
            writer.text(&c.item_id)?;
        }
        for o in &self.offers {
            writer.append(&(
                o.offer_index,
                o.origin_region,
                o.destination_region,
                o.risk_tier,
                o.qty,
                o.reward_coins,
                o.duration_s,
            ))?;
            writer.text(&o.origin_merchant)?;
            writer.text(&o.destination_merchant)?;
            writer.text(&o.item_id)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (
            epoch,
            revision,
            result,
            mount_instance,
            cargo_used,
            cargo_capacity,
            cargo_tier,
            in_combat,
            cargo_len,
            has_contract,
            offers_len,
        ): (
            u64,
            u64,
            CaravanResult,
            u64,
            u16,
            u16,
            u8,
            bool,
            u8,
            bool,
            u8,
        ) = reader.take()?;
        if usize::from(cargo_len) > MAX_CARGO_STACKS
            || usize::from(offers_len) > MAX_CONTRACT_OFFERS
        {
            return Err(WireError::InvalidCount);
        }
        let mount_family = reader.text(MAX_KEY_BYTES)?;
        let mut cargo = Vec::with_capacity(usize::from(cargo_len));
        for _ in 0..cargo_len {
            let item_id = reader.text(MAX_KEY_BYTES)?;
            let (qty, contract_locked) = reader.take()?;
            cargo.push(CargoStack {
                item_id,
                qty,
                contract_locked,
            });
        }
        let active_contract = if has_contract {
            let (contract_id, destination_region, qty, reward_coins, expires_in_s, status) =
                reader.take()?;
            let origin_merchant = reader.text(MAX_KEY_BYTES)?;
            let destination_merchant = reader.text(MAX_KEY_BYTES)?;
            let item_id = reader.text(MAX_KEY_BYTES)?;
            Some(ActiveContract {
                contract_id,
                origin_merchant,
                destination_merchant,
                destination_region,
                item_id,
                qty,
                reward_coins,
                expires_in_s,
                status,
            })
        } else {
            None
        };
        let mut offers = Vec::with_capacity(usize::from(offers_len));
        for _ in 0..offers_len {
            let (
                offer_index,
                origin_region,
                destination_region,
                risk_tier,
                qty,
                reward_coins,
                duration_s,
            ) = reader.take()?;
            let origin_merchant = reader.text(MAX_KEY_BYTES)?;
            let destination_merchant = reader.text(MAX_KEY_BYTES)?;
            let item_id = reader.text(MAX_KEY_BYTES)?;
            offers.push(TransportOffer {
                offer_index,
                origin_merchant,
                destination_merchant,
                origin_region,
                destination_region,
                risk_tier,
                item_id,
                qty,
                reward_coins,
                duration_s,
            });
        }
        Ok(Self {
            epoch,
            revision,
            result,
            mount_instance,
            mount_family,
            cargo_used,
            cargo_capacity,
            cargo_tier,
            in_combat,
            cargo,
            active_contract,
            offers,
        })
    }
}
