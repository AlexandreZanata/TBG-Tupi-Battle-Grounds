//! Epoch-scoped ground items and the recipient's inventory, with bounds before allocation.
use crate::{
    WireError,
    codec::{Reader, Writer},
};
pub const MAX_VISIBLE_DROPS: usize = 32;
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InventoryView {
    pub capacity: u16,
    pub used_slots: u16,
    pub stacks: Vec<InventoryStack>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventoryStack {
    pub item_id: String,
    pub quantity: u16,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroundDrop {
    pub id: u64,
    pub item_id: String,
    pub quantity: u16,
    pub x_cm: i32,
    pub z_cm: i32,
    pub rarity: u8,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForageView {
    pub epoch: u64,
    pub inventory: InventoryView,
    pub drops: Vec<GroundDrop>,
}
impl ForageView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let inv = &self.inventory;
        let item = |id: &str, qty: u16| {
            qty > 0
                && !id.is_empty()
                && id.len() <= 63
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        };
        if self.epoch == 0
            || inv.capacity > 60
            || inv.capacity == 0
            || inv.used_slots > inv.capacity
            || usize::from(inv.used_slots) != inv.stacks.len()
            || self.drops.len() > MAX_VISIBLE_DROPS
            || !inv.stacks.iter().all(|s| item(&s.item_id, s.quantity))
            || !self
                .drops
                .iter()
                .all(|d| d.id > 0 && d.rarity <= 3 && item(&d.item_id, d.quantity))
        {
            return Err(WireError::InvalidEconomy);
        }
        Ok(())
    }
    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.inventory.capacity,
            self.inventory.used_slots,
            self.drops.len() as u8,
        ))?;
        for s in &self.inventory.stacks {
            w.append(&s.item_id)?;
            w.append(&s.quantity)?;
        }
        for d in &self.drops {
            w.append(&(d.id, d.x_cm, d.z_cm, d.rarity, d.quantity))?;
            w.append(&d.item_id)?;
        }
        Ok(())
    }
    pub(crate) fn decode(r: &mut Reader) -> Result<Self, WireError> {
        let (epoch, capacity, used_slots, count): (u64, u16, u16, u8) = r.take()?;
        if used_slots > capacity || capacity > 60 || usize::from(count) > MAX_VISIBLE_DROPS {
            return Err(WireError::InvalidCount);
        }
        let mut stacks = Vec::with_capacity(used_slots.into());
        for _ in 0..used_slots {
            stacks.push(InventoryStack {
                item_id: r.take()?,
                quantity: r.take()?,
            });
        }
        let mut drops = Vec::with_capacity(count.into());
        for _ in 0..count {
            let (id, x_cm, z_cm, rarity, quantity) = r.take()?;
            drops.push(GroundDrop {
                id,
                x_cm,
                z_cm,
                rarity,
                quantity,
                item_id: r.take()?,
            });
        }
        Ok(Self {
            epoch,
            inventory: InventoryView {
                capacity,
                used_slots,
                stacks,
            },
            drops,
        })
    }
}
