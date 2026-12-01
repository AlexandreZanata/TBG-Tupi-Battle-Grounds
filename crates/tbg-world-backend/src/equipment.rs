//! Ten-slot equipment loadout, server-authoritative derived stats, durability wear, repair, and upgrades (`BE006`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{BackendCatalog, BindPolicy, EquipSlot};
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, ItemInstanceId};
use crate::inventory::CharacterInventory;
use crate::items::{ItemLocation, ItemStore};
use crate::progression::CharacterProfile;

/// Server-computed combat stats derived from base level curve + intact equipped items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedStats {
    pub max_hp: i32,
    pub attack: i32,
    pub defense: i32,
    pub move_speed_bonus_bps: i32,
}

/// Ten-slot equipment container for one character.
#[derive(Debug, Clone)]
pub struct EquipmentLoadout {
    pub character_id: CharacterId,
    pub slots: BTreeMap<EquipSlot, ItemInstanceId>,
}

impl EquipmentLoadout {
    pub fn new(character_id: CharacterId) -> Self {
        Self {
            character_id,
            slots: BTreeMap::new(),
        }
    }

    /// Atomically equips an instance from inventory into its compatible slot, swapping any prior item back.
    pub fn equip(
        &mut self,
        catalog: &BackendCatalog,
        profile: &CharacterProfile,
        items: &mut ItemStore,
        inventory: &mut CharacterInventory,
        instance_id: ItemInstanceId,
        target_slot: EquipSlot,
    ) -> BackendResult<Option<ItemInstanceId>> {
        let item_id = items
            .get(instance_id)
            .ok_or_else(|| BackendError::NotFound("instance not found".into()))?
            .item_id
            .clone();
        let def = catalog
            .items
            .get(&item_id)
            .ok_or_else(|| BackendError::NotFound(format!("item {item_id}")))?;
        let allowed_slot = def.equip_slot.ok_or_else(|| {
            BackendError::InvalidEquipmentSlot(format!("{item_id} is not equippable"))
        })?;
        let compatible = allowed_slot == target_slot
            || (matches!(allowed_slot, EquipSlot::Accessory1 | EquipSlot::Accessory2)
                && matches!(target_slot, EquipSlot::Accessory1 | EquipSlot::Accessory2));
        if !compatible {
            return Err(BackendError::InvalidEquipmentSlot(format!(
                "{item_id} requires {allowed_slot:?}, got {target_slot:?}"
            )));
        }
        if profile.level < def.required_level {
            return Err(BackendError::LevelTooLow {
                required: def.required_level,
                actual: profile.level,
            });
        }

        // Remove incoming item from inventory (frees 1 slot for swap!).
        inventory.remove_instance(instance_id)?;
        let previous = self.slots.insert(target_slot, instance_id);
        items.move_instance(
            instance_id,
            Some(self.character_id),
            ItemLocation::Equipment {
                character_id: self.character_id,
                slot: target_slot,
            },
        )?;
        if def.bind_policy == BindPolicy::BindOnEquip
            && let Some(inst) = items.get_mut(instance_id)
        {
            inst.bound = true;
        }
        if let Some(prev_id) = previous {
            inventory.add_instance(items, prev_id)?;
        }
        Ok(previous)
    }

    /// Atomically unequips an item back into character inventory.
    pub fn unequip(
        &mut self,
        items: &mut ItemStore,
        inventory: &mut CharacterInventory,
        slot: EquipSlot,
    ) -> BackendResult<ItemInstanceId> {
        if inventory.free_slot_index().is_none() {
            return Err(BackendError::InventoryFull);
        }
        let instance_id = self
            .slots
            .remove(&slot)
            .ok_or_else(|| BackendError::NotFound(format!("equip slot {slot:?} empty")))?;
        inventory.add_instance(items, instance_id)?;
        Ok(instance_id)
    }

    /// Computes canonical server-authoritative derived stats (broken durability=0 items yield 0 stats).
    pub fn compute_derived_stats(
        &self,
        catalog: &BackendCatalog,
        profile: &CharacterProfile,
        items: &ItemStore,
    ) -> DerivedStats {
        let base = catalog.level_for_xp(profile.xp);
        let mut stats = DerivedStats {
            max_hp: base.base_hp,
            attack: base.base_attack,
            defense: base.base_defense,
            move_speed_bonus_bps: 0,
        };
        for &inst_id in self.slots.values() {
            let Some(inst) = items.get(inst_id) else {
                continue;
            };
            if inst.durability == 0 {
                continue;
            }
            let Some(def) = catalog.items.get(&inst.item_id) else {
                continue;
            };
            // Each upgrade level grants +10% rounded up on positive attack/defense/hp bonuses.
            let mult = |base_bonus: i32| -> i32 {
                if base_bonus <= 0 || inst.upgrade_level == 0 {
                    base_bonus
                } else {
                    base_bonus + ((base_bonus * i32::from(inst.upgrade_level) + 9) / 10)
                }
            };
            stats.max_hp += mult(def.hp_bonus);
            stats.attack += mult(def.attack_bonus);
            stats.defense += mult(def.defense_bonus);
            stats.move_speed_bonus_bps += def.speed_bonus_bps;
        }
        stats
    }

    /// Applies durability wear to equipped weapon/armor after combat actions.
    pub fn apply_wear(&self, items: &mut ItemStore, slot: EquipSlot, wear: u32) {
        if let Some(&inst_id) = self.slots.get(&slot)
            && let Some(inst) = items.get_mut(inst_id)
        {
            inst.durability = inst.durability.saturating_sub(wear);
        }
    }
}

/// Computes `reward_token` repair fee based on missing durability (minimum 1 when damaged).
pub fn repair_cost_tokens(durability: u32, max_durability: u32) -> i64 {
    let missing = max_durability.saturating_sub(durability);
    if missing == 0 {
        0
    } else {
        i64::from(missing.div_ceil(10).max(1))
    }
}
