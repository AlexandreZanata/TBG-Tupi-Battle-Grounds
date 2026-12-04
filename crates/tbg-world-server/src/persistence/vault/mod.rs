//! Transactional personal vault. Authentication supplies the owner and simulation supplies proximity.
mod coins;
mod items;
use super::{
    StorageError, armory, commit_failure,
    ground::{goods, rules::Hunting},
    statement_failure,
};
use items::{Occupant, Place};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tbg_world_protocol::{MAX_WEAPON_CARDS, VaultAction, VaultResult, VaultView};
use tokio_postgres::{Client, Transaction};

#[derive(Clone)]
pub(crate) struct Request {
    pub character: i64,
    pub epoch: u64,
    pub weapons: u16,
    pub revision: u64,
    pub action: VaultAction,
    /// ECO04: live wear of the carried weapons, recorded before anything moves.
    pub wear: Vec<armory::Wear>,
    pub hunting: Arc<Hunting>,
}

struct Inventory {
    bag: Vec<Occupant>,
    storage: Vec<Occupant>,
    wallet: i64,
    wallet_revision: i64,
}

impl Inventory {
    async fn load(tx: &Transaction<'_>, who: i64) -> Result<Self, StorageError> {
        let (wallet, wallet_revision) = coins::lock(tx, who).await?;
        let mut storage = items::read(tx, who, Place::Storage).await?;
        storage.extend(items::read(tx, who, Place::Overflow).await?);
        Ok(Self {
            wallet,
            wallet_revision,
            bag: items::read(tx, who, Place::Bag).await?,
            storage,
        })
    }
    fn physical_count(&self) -> u32 {
        self.bag
            .iter()
            .filter(|r| r.weapon && r.reserved == 0)
            .map(|r| u32::from(r.view.quantity))
            .sum()
    }
    fn physical_mask(&self) -> u16 {
        self.bag
            .iter()
            .filter(|r| r.reserved == 0)
            .filter_map(|r| r.ordinal)
            .fold(0, |mask, id| mask | (1u16 << id))
    }
    // Other game services can refill a slot between inspection and deposit.
    // Include private instance identity and reservations as well as the visible stack.
    fn fingerprint(&self) -> String {
        let mut h = Sha256::new();
        h.update(self.wallet_revision.to_be_bytes());
        for rows in [&self.bag, &self.storage] {
            h.update((rows.len() as u64).to_be_bytes());
            for row in rows {
                h.update(row.view.slot.to_be_bytes());
                h.update(row.view.quantity.to_be_bytes());
                h.update(row.reserved.to_be_bytes());
                h.update((row.view.item_id.len() as u64).to_be_bytes());
                h.update(row.view.item_id.as_bytes());
                if let Some(key) = &row.instance {
                    h.update(key.as_bytes());
                }
            }
        }
        format!("{:x}", h.finalize())
    }
}

fn receipt(action: VaultAction) -> Result<(i16, i64), StorageError> {
    let (kind, n) = match action {
        VaultAction::Inspect => (0, 0),
        VaultAction::DepositWeapon(id) => (1, u64::from(id)),
        VaultAction::WithdrawWeapon(id) => (2, u64::from(id)),
        VaultAction::DepositCoins(n) => (3, n),
        VaultAction::WithdrawCoins(n) => (4, n),
        VaultAction::DepositItem(id) => (5, u64::from(id)),
        VaultAction::WithdrawItem(id) => (6, u64::from(id)),
    };
    Ok((
        kind,
        i64::try_from(n).map_err(|_| StorageError::RejectedOperation)?,
    ))
}

fn move_weapon(carried: u16, all: u16, id: u8, deposit: bool) -> Option<u16> {
    let bit = 1u16.checked_shl(u32::from(id))?;
    if bit & all == 0 {
        return None;
    }
    if deposit {
        (carried & bit != 0).then_some(carried & !bit)
    } else {
        (carried & bit == 0 && carried.count_ones() < 2).then_some(carried | bit)
    }
}

struct Chest {
    revision: i64,
    carried: u16,
    coins: i64,
    bag_capacity: i16,
    storage_capacity: i16,
}
impl Chest {
    async fn apply(
        &mut self,
        tx: &Transaction<'_>,
        req: &Request,
        inventory: &Inventory,
    ) -> Result<bool, StorageError> {
        let who = req.character;
        match req.action {
            VaultAction::Inspect => Ok(false),
            VaultAction::DepositWeapon(id) | VaultAction::WithdrawWeapon(id) => {
                if matches!(req.action, VaultAction::WithdrawWeapon(_))
                    && self.carried.count_ones() + inventory.physical_count() >= 2
                {
                    return Ok(false);
                }
                if matches!(req.action, VaultAction::DepositWeapon(_))
                    && id < 16
                    && self.carried & (1u16 << id) == 0
                {
                    let Some(row) = inventory
                        .bag
                        .iter()
                        .find(|r| r.ordinal == Some(i16::from(id)) && r.reserved == 0)
                    else {
                        return Ok(false);
                    };
                    return items::move_slot(
                        tx,
                        who,
                        row.view.slot,
                        &inventory.bag,
                        &inventory.storage,
                        self.storage_capacity,
                        true,
                    )
                    .await;
                }
                let Some(mask) = move_weapon(
                    self.carried,
                    req.weapons,
                    id,
                    matches!(req.action, VaultAction::DepositWeapon(_)),
                ) else {
                    return Ok(false);
                };
                self.carried = mask;
                Ok(true)
            }
            VaultAction::DepositItem(slot) => {
                items::move_slot(
                    tx,
                    who,
                    slot,
                    &inventory.bag,
                    &inventory.storage,
                    self.storage_capacity,
                    true,
                )
                .await
            }
            VaultAction::WithdrawItem(slot) => {
                if inventory.storage.iter().any(|r| {
                    r.view.slot == slot
                        && r.weapon
                        && self.carried.count_ones()
                            + inventory.physical_count()
                            + u32::from(r.view.quantity)
                            > 2
                }) {
                    return Ok(false);
                }
                items::move_slot(
                    tx,
                    who,
                    slot,
                    &inventory.storage,
                    &inventory.bag,
                    self.bag_capacity,
                    false,
                )
                .await
            }
            VaultAction::DepositCoins(n) | VaultAction::WithdrawCoins(n) => {
                let amount = i64::try_from(n)
                    .ok()
                    .filter(|v| *v > 0)
                    .ok_or(StorageError::RejectedOperation)?;
                let delta = if matches!(req.action, VaultAction::DepositCoins(_)) {
                    amount
                } else {
                    -amount
                };
                if !coins::transfer(tx, who, req.revision, delta).await? {
                    return Ok(false);
                }
                self.coins += delta;
                Ok(true)
            }
        }
    }
    fn advance(&mut self) -> Result<(), StorageError> {
        self.revision = self.revision.checked_add(1).ok_or(StorageError::Conflict)?;
        Ok(())
    }
}

pub(crate) async fn perform(client: &mut Client, req: Request) -> Result<VaultView, StorageError> {
    let who = req.character;
    let tx = client.transaction().await.map_err(statement_failure)?;
    let bag_capacity = goods::lock(&tx, who).await?;
    armory::record_wear(&tx, who, &req.wear).await?;
    tx.execute("INSERT INTO tbg_origins.outpost_vaults(world_id,character_id,carried) VALUES(1,$1,$2) ON CONFLICT DO NOTHING",
               &[&who,&i32::from(req.weapons & 3)]).await.map_err(statement_failure)?;
    let row=tx.query_one("SELECT v.carried,v.stored_coins,v.revision,v.last_inventory,p.storage_capacity
                         FROM tbg_origins.outpost_vaults v JOIN tbg_origins.character_progression p USING(world_id,character_id)
                         WHERE v.world_id=1 AND v.character_id=$1 FOR UPDATE OF v",&[&who]).await.map_err(statement_failure)?;
    let original: i32 = row.get(0);
    let mut chest = Chest {
        carried: u16::try_from(original).map_err(|_| StorageError::Incompatible)? & req.weapons,
        coins: row.get(1),
        revision: row.get(2),
        bag_capacity,
        storage_capacity: row.get(4),
    };
    let previous: Option<String> = row.get(3);
    let mut items = Inventory::load(&tx, who).await?;
    let mut fingerprint = items.fingerprint();
    if previous.as_ref().is_some_and(|known| known != &fingerprint) {
        chest.advance()?;
    }
    let expected = i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)?;
    let (action, argument) = receipt(req.action)?;
    let result = if req.action == VaultAction::Inspect {
        VaultResult::Ready
    } else if expected != chest.revision {
        let known=tx.query_opt("SELECT action,argument FROM tbg_origins.outpost_vault_receipts WHERE world_id=1 AND character_id=$1 AND expected_revision=$2",
                                  &[&who,&expected]).await.map_err(statement_failure)?;
        if known.is_some_and(|r| r.get::<_, i16>(0) == action && r.get::<_, i64>(1) == argument) {
            VaultResult::Applied
        } else {
            VaultResult::Stale
        }
    } else if chest.apply(&tx, &req, &items).await? {
        tx.execute("INSERT INTO tbg_origins.outpost_vault_receipts(world_id,character_id,expected_revision,action,argument)
                        VALUES(1,$1,$2,$3,$4)",&[&who,&expected,&action,&argument]).await.map_err(statement_failure)?;
        chest.advance()?;
        items = Inventory::load(&tx, who).await?;
        fingerprint = items.fingerprint();
        VaultResult::Applied
    } else {
        VaultResult::Rejected
    };
    tx.execute("UPDATE tbg_origins.outpost_vaults SET carried=$2,revision=$3,last_inventory=$4 WHERE world_id=1 AND character_id=$1",
               &[&who,&i32::from(chest.carried),&chest.revision,&fingerprint]).await.map_err(statement_failure)?;
    // The belt first, so the authority always finds every carried weapon among the cards.
    let mut weapons = armory::belt(&tx, who).await?;
    weapons.extend(armory::stored(&tx, who).await?);
    weapons.truncate(MAX_WEAPON_CARDS);
    tx.commit().await.map_err(commit_failure)?;
    let carried_weapons = chest.carried | items.physical_mask();
    // Masks summarize models; two instances of one model may sit in the bag and the vault.
    let stored_models = weapons
        .iter()
        .filter(|c| c.place == tbg_world_protocol::WEAPON_IN_VAULT)
        .filter_map(|c| 1u16.checked_shl(u32::from(c.weapon_id)))
        .fold(req.weapons & !chest.carried, |mask, bit| mask | bit);
    Ok(VaultView {
        epoch: req.epoch,
        revision: chest.revision as u64,
        carried_count: (chest.carried.count_ones() + items.physical_count()) as u8,
        carried_weapons,
        stored_weapons: stored_models & !carried_weapons,
        wallet: items.wallet as u64,
        wallet_revision: items.wallet_revision as u64,
        stored_coins: chest.coins as u64,
        bag: items.bag.into_iter().map(|i| i.view).collect(),
        storage: items.storage.into_iter().map(|i| i.view).collect(),
        result,
        weapons: armory::with_stats(weapons, &req.hunting),
    })
}

#[cfg(test)]
mod pg_test;
