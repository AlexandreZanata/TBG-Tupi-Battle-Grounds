//! Bounded recipient-only operations and projections for the personal outpost vault.
use crate::{
    WireError,
    codec::{Reader, Writer},
};
use serde::{Deserialize, Serialize};

/// The largest bag: 60 slots of capacity plus what worn pieces add (ADR-0056, 1.21).
pub const MAX_BAG_SLOTS: u16 = 72;
pub const MAX_VAULT_SLOTS: u16 = 180;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum VaultAction {
    Inspect,
    DepositWeapon(u8),
    WithdrawWeapon(u8),
    DepositCoins(u64),
    WithdrawCoins(u64),
    DepositItem(u16),
    WithdrawItem(u16),
}

impl VaultAction {
    pub(crate) fn validate(self, revision: u64) -> Result<(), WireError> {
        let valid = match self {
            Self::Inspect => true,
            Self::DepositWeapon(id) | Self::WithdrawWeapon(id) => id <= crate::MAX_WEAPON_ID,
            Self::DepositCoins(n) | Self::WithdrawCoins(n) => (1..=i64::MAX as u64).contains(&n),
            Self::DepositItem(slot) => slot < MAX_BAG_SLOTS,
            Self::WithdrawItem(slot) => slot < MAX_VAULT_SLOTS,
        };
        (valid && revision <= i64::MAX as u64 && (self == Self::Inspect || revision > 0))
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum VaultResult {
    Ready,
    Applied,
    Stale,
    Rejected,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultSlot {
    pub slot: u16,
    pub item_id: String,
    pub quantity: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VaultView {
    pub epoch: u64,
    pub revision: u64,
    pub carried_count: u8,
    pub carried_weapons: u16,
    pub stored_weapons: u16,
    pub wallet: u64,
    pub wallet_revision: u64,
    pub stored_coins: u64,
    pub bag: Vec<VaultSlot>,
    pub storage: Vec<VaultSlot>,
    pub result: VaultResult,
    /// ECO04 (1.17): every owned weapon instance in the bag or the vault, by its slot.
    pub weapons: Vec<crate::WeaponCard>,
}

impl VaultView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let valid = self.epoch > 0
            && self.revision > 0
            && self.wallet_revision > 0
            && [
                self.revision,
                self.wallet,
                self.wallet_revision,
                self.stored_coins,
            ]
            .iter()
            .all(|v| *v <= i64::MAX as u64)
            && self.carried_weapons.count_ones() <= u32::from(self.carried_count)
            && self.carried_count <= 2
            && self.carried_weapons & self.stored_weapons == 0;
        if !valid {
            return Err(WireError::InvalidEconomy);
        }
        for (rows, limit) in [(&self.bag, MAX_BAG_SLOTS), (&self.storage, MAX_VAULT_SLOTS)] {
            if rows.len() > usize::from(limit) {
                return Err(WireError::InvalidCount);
            }
            if !rows.windows(2).all(|p| p[0].slot < p[1].slot)
                || !rows.iter().all(|r| {
                    r.slot < limit
                        && r.quantity > 0
                        && !r.item_id.is_empty()
                        && r.item_id.len() <= 63
                        && r.item_id.bytes().all(|b| {
                            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                        })
                })
            {
                return Err(WireError::InvalidEconomy);
            }
        }
        if !crate::armory::cards_ok(&self.weapons) {
            return Err(WireError::InvalidEconomy);
        }
        Ok(())
    }
    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.revision,
            self.carried_count,
            self.carried_weapons,
            self.stored_weapons,
            self.wallet,
            self.wallet_revision,
            self.stored_coins,
            self.result,
        ))?;
        for rows in [&self.bag, &self.storage] {
            w.append(&(rows.len() as u8))?;
            for r in rows {
                w.append(&(r.slot, r.quantity))?;
                w.append(&r.item_id)?;
            }
        }
        crate::armory::cards(w, &self.weapons)
    }
    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (
            epoch,
            revision,
            carried_count,
            carried_weapons,
            stored_weapons,
            wallet,
            wallet_revision,
            stored_coins,
            result,
        ) = r.take()?;
        let mut rows = |limit| -> Result<Vec<VaultSlot>, WireError> {
            let count = u16::from(r.take::<u8>()?);
            if count > limit {
                return Err(WireError::InvalidCount);
            }
            (0..count)
                .map(|_| {
                    let (slot, quantity) = r.take()?;
                    Ok(VaultSlot {
                        slot,
                        quantity,
                        item_id: r.take()?,
                    })
                })
                .collect()
        };
        let bag = rows(MAX_BAG_SLOTS)?;
        let storage = rows(MAX_VAULT_SLOTS)?;
        Ok(Self {
            epoch,
            revision,
            carried_count,
            carried_weapons,
            stored_weapons,
            wallet,
            wallet_revision,
            stored_coins,
            result,
            bag,
            storage,
            weapons: crate::armory::read_cards(r, crate::armory::MAX_WEAPON_CARDS)?,
        })
    }
}
