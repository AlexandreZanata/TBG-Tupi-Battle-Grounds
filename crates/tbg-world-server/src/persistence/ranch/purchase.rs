//! One authoritative ranch purchase inside the caller's transaction and a savepoint. Lock order,
//! shared by every ranch writer: the buyer's progression row (caller), the family row, the
//! stock and instance rows, the bag, the wallet, the ranch treasury, then the receipt. The very
//! individual on display changes hands with its genes, experience and health untouched.
use super::super::{StorageError, ground::goods, schema::CatalogBinding, statement_failure};
use crate::persistence::uuid_text;
use sha2::{Digest, Sha256};
use tbg_world_backend::{
    content::{Cost, Payment, RanchDef},
    ids::Uuid128,
    pg_store::monetary::{self, Settlement, Shortfall},
};
use tbg_world_core::{MountIndividual, RosterEntry, genetics::CreatureGenetics};
use tbg_world_protocol::{RanchPayment, RanchResult};
use tokio_postgres::{Row, Transaction};

pub(super) struct Terms {
    pub who: i64,
    pub revision: i64,
    pub instance: u64,
    pub price: u32,
    pub payment: RanchPayment,
}

/// The ledger identity of a purchase: the buyer's ranch revision, stable across retries.
fn operation_id(who: i64, revision: i64) -> Result<Uuid128, StorageError> {
    let digest = Sha256::digest(format!("TBG-RANCH-PURCHASE:{who}:{revision}").as_bytes());
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    Uuid128::parse_hyphenated(&uuid_text(u128::from_be_bytes(raw)))
        .map_err(|_| StorageError::Incompatible)
}

fn payment(mode: RanchPayment) -> Payment {
    match mode {
        RanchPayment::Coins => Payment::Coins,
        RanchPayment::Materials => Payment::Materials,
        RanchPayment::Mixed => Payment::Mixed,
    }
}

/// Settle inside a savepoint: anything but a completed purchase leaves nothing behind.
pub(super) async fn attempt(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    def: &RanchDef,
    terms: &Terms,
) -> Result<(RanchResult, Option<RosterEntry>), StorageError> {
    tx.batch_execute("SAVEPOINT ranch_purchase")
        .await
        .map_err(statement_failure)?;
    let outcome = settle(tx, binding, def, terms).await;
    let keep = matches!(outcome, Ok(Ok(_)));
    tx.batch_execute(if keep {
        "RELEASE SAVEPOINT ranch_purchase"
    } else {
        "ROLLBACK TO SAVEPOINT ranch_purchase"
    })
    .await
    .map_err(statement_failure)?;
    Ok(match outcome? {
        Ok(entry) => (RanchResult::Applied, Some(entry)),
        Err(result) => (result, None),
    })
}

/// The listed individual under its family row lock, or `None` once sold or never listed.
struct Listed {
    family: String,
    slot: Option<String>,
    coat: String,
    individual: MountIndividual,
    experience: u32,
}

fn gene(row: &Row, index: usize) -> Result<u8, StorageError> {
    row.try_get::<_, i16>(index)
        .ok()
        .and_then(|value| u8::try_from(value).ok())
        .ok_or(StorageError::Incompatible)
}

async fn listed(
    tx: &Transaction<'_>,
    ranch: &str,
    id: i64,
) -> Result<Option<Listed>, StorageError> {
    let Some(family) = tx
        .query_opt(
            "SELECT family FROM tbg_origins.ranch_stock
             WHERE world_id = 1 AND ranch_id = $1 AND instance_id = $2",
            &[&ranch, &id],
        )
        .await
        .map_err(statement_failure)?
        .map(|row| row.get::<_, String>(0))
    else {
        return Ok(None);
    };
    tx.execute(
        "SELECT 1 FROM tbg_origins.ranch_families
         WHERE world_id = 1 AND ranch_id = $1 AND family = $2 FOR UPDATE",
        &[&ranch, &family],
    )
    .await
    .map_err(statement_failure)?;
    let Some(row) = tx
        .query_opt(
            "SELECT s.slot_id, m.mount_content_id, m.generation_version, m.vitality, m.strength,
                    m.resistance, m.agility, COALESCE(x.experience, 0)
             FROM tbg_origins.ranch_stock s
             JOIN tbg_origins.mount_instances m USING (instance_id)
             LEFT JOIN tbg_origins.mount_instance_experience x USING (instance_id)
             WHERE s.instance_id = $1 AND s.state = 'listed'
               AND m.ownership = 'stocked' AND m.owner_character_id IS NULL
             FOR UPDATE OF s, m",
            &[&id],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(None);
    };
    let genetics = CreatureGenetics::new(
        gene(&row, 3)?,
        gene(&row, 4)?,
        gene(&row, 5)?,
        gene(&row, 6)?,
    )
    .ok_or(StorageError::Incompatible)?;
    Ok(Some(Listed {
        family,
        slot: row.get(0),
        coat: row.get(1),
        individual: MountIndividual {
            instance: u64::try_from(id).map_err(|_| StorageError::Incompatible)?,
            genetics,
            generation_version: u16::try_from(row.get::<_, i16>(2)).unwrap_or(1),
            saddled: false,
        },
        experience: u32::try_from(row.get::<_, i64>(7)).unwrap_or(u32::MAX),
    }))
}

async fn roster_full(tx: &Transaction<'_>, who: i64, capacity: u16) -> Result<bool, StorageError> {
    let owned: i64 = tx
        .query_one(
            "SELECT count(*) FROM tbg_origins.mount_instances
             WHERE world_id = 1 AND owner_character_id = $1 AND ownership IN ('owned', 'stabled')",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .get(0);
    Ok(owned >= i64::from(capacity))
}

/// Take the bundle units from the bag; `false` (nothing written) when anything is short.
async fn take_materials(
    tx: &Transaction<'_>,
    who: i64,
    materials: &[(&str, u32)],
) -> Result<bool, StorageError> {
    if materials.is_empty() {
        return Ok(true);
    }
    let items: Vec<&str> = materials.iter().map(|(id, _)| *id).collect();
    let owned = goods::owned(tx, who, &items).await?;
    if materials
        .iter()
        .zip(&owned)
        .any(|((_, need), have)| i64::from(*need) > *have)
    {
        return Ok(false);
    }
    let mut changes = Vec::with_capacity(materials.len());
    for (item, need) in materials {
        changes.push((
            *item,
            -i32::try_from(*need).map_err(|_| StorageError::Incompatible)?,
        ));
    }
    goods::apply(tx, who, &changes).await
}

/// Pay the ranch treasury on the shared ledger; the ledger transaction id for the receipt.
async fn pay_coins(
    tx: &Transaction<'_>,
    def: &RanchDef,
    terms: &Terms,
    coins: i64,
) -> Result<Result<Option<String>, RanchResult>, StorageError> {
    if coins == 0 {
        return Ok(Ok(None));
    }
    let operation = monetary::Operation {
        id: operation_id(terms.who, terms.revision)?,
        kind: "ranch_purchase",
        world: 1,
    };
    let settled = monetary::settle_with_merchant(tx, operation, terms.who, &def.id, coins)
        .await
        .map_err(|_| StorageError::Conflict)?;
    Ok(match settled {
        Settlement::Applied { .. } => Ok(monetary::transaction_id(tx, &operation)
            .await
            .map_err(|_| StorageError::Conflict)?),
        Settlement::Short(Shortfall::Customer) => Err(RanchResult::InsufficientFunds),
        Settlement::Short(Shortfall::Merchant) => Err(RanchResult::Unavailable),
        // The revision is fresh under the character lock; a ledger replay means corruption.
        Settlement::Replayed => return Err(StorageError::Conflict),
    })
}

async fn settle(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    def: &RanchDef,
    terms: &Terms,
) -> Result<Result<RosterEntry, RanchResult>, StorageError> {
    let id = i64::try_from(terms.instance).map_err(|_| StorageError::RejectedOperation)?;
    let Some(animal) = listed(tx, &def.id, id).await? else {
        return Ok(Err(RanchResult::Sold));
    };
    let (Some(family), Some(growth)) = (def.family(&animal.family), binding.growth()) else {
        return Ok(Err(RanchResult::Unavailable));
    };
    let preview = growth
        .preview(&animal.coat, animal.individual.genetics, animal.experience)
        .ok_or(StorageError::Incompatible)?;
    let price = def.price(family, preview.rarity.ordinal(), preview.level);
    if price != i64::from(terms.price) {
        return Ok(Err(RanchResult::OfferChanged));
    }
    if roster_full(tx, terms.who, def.roster_capacity).await? {
        return Ok(Err(RanchResult::RosterFull));
    }
    let Cost { coins, units } = def.cost(price, payment(terms.payment));
    let materials = def.materials(units);
    if !take_materials(tx, terms.who, &materials).await? {
        return Ok(Err(RanchResult::MissingItems));
    }
    let tx_id = match pay_coins(tx, def, terms, coins).await? {
        Ok(tx_id) => tx_id,
        Err(result) => return Ok(Err(result)),
    };
    hand_over(tx, def, terms, &animal).await?;
    let items: Vec<&str> = materials.iter().map(|(item, _)| *item).collect();
    let counts: Vec<i32> = materials
        .iter()
        .map(|(_, n)| i32::try_from(*n).unwrap_or(i32::MAX))
        .collect();
    tx.execute(
        "INSERT INTO tbg_origins.ranch_receipts (world_id, character_id, revision, ranch_id,
             instance_id, payment, price, coins, units, items, item_counts, tx_id)
         VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::text::uuid)",
        &[
            &terms.who,
            &terms.revision,
            &def.id,
            &id,
            &payment(terms.payment).key(),
            &price,
            &coins,
            &i32::try_from(units).unwrap_or(i32::MAX),
            &items,
            &counts,
            &tx_id,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Ok(RosterEntry {
        coat: animal.coat,
        individual: animal.individual,
        experience: animal.experience,
        // A bought animal never takes over its coat's legacy row (ADR-0052).
        primary: false,
    }))
}

/// Stocked → owned, the stock row sold, the freed slot given to the oldest paddock animal of
/// the family, one history entry, and a new stock revision.
async fn hand_over(
    tx: &Transaction<'_>,
    def: &RanchDef,
    terms: &Terms,
    animal: &Listed,
) -> Result<(), StorageError> {
    let id = i64::try_from(animal.individual.instance).map_err(|_| StorageError::Incompatible)?;
    let moved = tx
        .execute(
            "UPDATE tbg_origins.mount_instances SET owner_character_id = $2, ownership = 'owned'
             WHERE instance_id = $1 AND world_id = 1 AND ownership = 'stocked'
               AND owner_character_id IS NULL",
            &[&id, &terms.who],
        )
        .await
        .map_err(statement_failure)?;
    if moved != 1 {
        return Err(StorageError::Conflict);
    }
    tx.execute(
        "UPDATE tbg_origins.ranch_stock
         SET state = 'sold', sold_at = clock_timestamp(), buyer_character_id = $2, slot_id = NULL
         WHERE instance_id = $1",
        &[&id, &terms.who],
    )
    .await
    .map_err(statement_failure)?;
    if let Some(slot) = &animal.slot {
        tx.execute(
            "UPDATE tbg_origins.ranch_stock SET slot_id = $3
             WHERE instance_id = (
                 SELECT instance_id FROM tbg_origins.ranch_stock
                 WHERE world_id = 1 AND ranch_id = $1 AND family = $2 AND state = 'listed'
                   AND slot_id IS NULL
                 ORDER BY instance_id LIMIT 1)",
            &[&def.id, &animal.family, slot],
        )
        .await
        .map_err(statement_failure)?;
    }
    let operation = operation_id(terms.who, terms.revision)?.to_hyphenated();
    tx.execute(
        "INSERT INTO tbg_origins.mount_ownership_history (instance_id, sequence, world_id,
             from_character_id, to_character_id, custody, cause, operation_id)
         SELECT $1, COALESCE(max(sequence), 0) + 1, 1, NULL, $2, 'owned', 'ranch_purchase',
                $3::text::uuid
         FROM tbg_origins.mount_ownership_history WHERE instance_id = $1",
        &[&id, &terms.who, &operation],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute(
        "UPDATE tbg_origins.ranch_families SET revision = revision + 1
         WHERE world_id = 1 AND ranch_id = $1 AND family = $2",
        &[&def.id, &animal.family],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
