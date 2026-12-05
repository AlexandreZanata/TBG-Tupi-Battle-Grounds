//! The public stock board (every listed individual with genes, stats and the three payment
//! costs, computed from the current policy) and the buyer's private view.
use super::super::{StorageError, ground::goods, schema::CatalogBinding, statement_failure};
use tbg_world_backend::content::{FamilyStatus, Payment, RanchDef};
use tbg_world_core::genetics::CreatureGenetics;
use tbg_world_protocol::{
    BarterGood, MAX_RANCH_OFFERS, RanchBoard, RanchFamily, RanchOffer, RanchReceipt, RanchResult,
    RanchView,
};
use tokio_postgres::{Row, Transaction};

fn clamp16(value: impl TryInto<u16>) -> u16 {
    value.try_into().unwrap_or(u16::MAX)
}

fn clamp32(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}

fn offer(
    row: &Row,
    binding: &CatalogBinding,
    def: &RanchDef,
) -> Result<Option<RanchOffer>, StorageError> {
    let family_key: String = row.get(1);
    let Some(index) = def.families.iter().position(|f| f.family == family_key) else {
        return Ok(None);
    };
    let family = &def.families[index];
    let gene = |i: usize| u8::try_from(row.get::<_, i16>(i)).unwrap_or(0);
    let genes = [gene(5), gene(6), gene(7), gene(8)];
    let Some(genetics) = CreatureGenetics::new(genes[0], genes[1], genes[2], genes[3]) else {
        return Ok(None);
    };
    let coat: String = row.get(4);
    let experience = u32::try_from(row.get::<_, i64>(9)).unwrap_or(u32::MAX);
    let growth = binding.growth().ok_or(StorageError::Incompatible)?;
    let Some(preview) = growth.preview(&coat, genetics, experience) else {
        return Ok(None);
    };
    let price = def.price(family, preview.rarity.ordinal(), preview.level);
    let materials = def.cost(price, Payment::Materials);
    let mixed = def.cost(price, Payment::Mixed);
    Ok(Some(RanchOffer {
        instance: u64::try_from(row.get::<_, i64>(0)).unwrap_or(0),
        family: u8::try_from(index).unwrap_or(u8::MAX),
        coat,
        slot: row.get::<_, Option<String>>(2).unwrap_or_default(),
        level: preview.level,
        genes,
        quality_bps: preview.quality_bps,
        rarity: preview.rarity.ordinal(),
        max_hp: preview.stats.max_hp,
        damage: preview.stats.damage,
        defense: preview.stats.defense,
        step_cm: clamp16(preview.stats.step_cm.max(0)),
        price: clamp32(price),
        units: clamp16(materials.units),
        mixed_units: clamp16(mixed.units),
        mixed_coins: clamp32(mixed.coins),
        listed_unix: u64::try_from(row.get::<_, i64>(3)).unwrap_or(0),
    }))
}

pub(super) async fn public(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    def: &RanchDef,
) -> Result<RanchBoard, StorageError> {
    let limit = i64::try_from(MAX_RANCH_OFFERS).unwrap_or(24);
    let rows = tx
        .query(
            "SELECT s.instance_id, s.family, s.slot_id, extract(epoch FROM s.listed_at)::bigint,
                    m.mount_content_id, m.vitality, m.strength, m.resistance, m.agility,
                    COALESCE(x.experience, 0)
             FROM tbg_origins.ranch_stock s
             JOIN tbg_origins.mount_instances m USING (instance_id)
             LEFT JOIN tbg_origins.mount_instance_experience x USING (instance_id)
             WHERE s.world_id = 1 AND s.ranch_id = $1 AND s.state = 'listed'
             ORDER BY s.instance_id LIMIT $2",
            &[&def.id, &limit],
        )
        .await
        .map_err(statement_failure)?;
    let mut offers = Vec::with_capacity(rows.len());
    for row in &rows {
        offers.extend(offer(row, binding, def)?);
    }
    let clocks = tx
        .query(
            "SELECT family, revision,
                    GREATEST(0, ceil(extract(epoch FROM next_restock_at - clock_timestamp())))::bigint
             FROM tbg_origins.ranch_families WHERE world_id = 1 AND ranch_id = $1",
            &[&def.id],
        )
        .await
        .map_err(statement_failure)?;
    let revision: i64 = clocks.iter().map(|row| row.get::<_, i64>(1)).sum();
    let families = def
        .families
        .iter()
        .enumerate()
        .map(|(index, family)| {
            let open = family.status == FamilyStatus::Open;
            let listed = offers
                .iter()
                .filter(|o| usize::from(o.family) == index)
                .count();
            let waiting = clocks
                .iter()
                .find(|row| row.get::<_, &str>(0) == family.family)
                .map_or(0, |row| row.get::<_, i64>(2));
            let full = listed >= usize::from(family.capacity);
            RanchFamily {
                key: family.family.clone(),
                base_price: clamp32(family.base_price),
                open,
                capacity: u8::try_from(family.capacity).unwrap_or(u8::MAX),
                restock_in_s: if open && !full { clamp32(waiting) } else { 0 },
                saddle_included: family.saddle_included,
            }
        })
        .collect();
    Ok(RanchBoard {
        revision: u64::try_from(revision.max(1)).unwrap_or(1),
        ranch: def.id.clone(),
        bundle: def
            .bundle
            .iter()
            .map(|item| BarterGood {
                item_id: item.item_id.clone(),
                quantity: u8::try_from(item.quantity).unwrap_or(u8::MAX),
            })
            .collect(),
        unit_value: clamp32(def.unit_value()),
        families,
        offers,
    })
}

pub(super) async fn private(
    tx: &Transaction<'_>,
    def: &RanchDef,
    who: i64,
    (epoch, next): (u64, i64),
    result: RanchResult,
    receipt: Option<RanchReceipt>,
) -> Result<RanchView, StorageError> {
    let items: Vec<&str> = def
        .bundle
        .iter()
        .map(|item| item.item_id.as_str())
        .collect();
    let owned = goods::owned(tx, who, &items).await?;
    let row = tx
        .query_one(
            "SELECT (SELECT available FROM tbg_origins.wallet_accounts
                     WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'),
                    (SELECT economy_revision FROM tbg_origins.wallet_accounts
                     WHERE world_id = 1 AND character_id = $1 AND currency_key = 'reward_token'),
                    (SELECT count(*) FROM tbg_origins.mount_instances
                     WHERE world_id = 1 AND owner_character_id = $1
                       AND ownership IN ('owned', 'stabled'))",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let wallet: Option<i64> = row.get(0);
    let wallet_revision: Option<i64> = row.get(1);
    let roster: i64 = row.get(2);
    Ok(RanchView {
        epoch: epoch.max(1),
        revision: u64::try_from(next).unwrap_or(1),
        result,
        wallet: u64::try_from(wallet.unwrap_or(0).max(0)).unwrap_or(0),
        wallet_revision: u64::try_from(wallet_revision.unwrap_or(0).max(0)).unwrap_or(0),
        owned: owned.into_iter().map(clamp16).collect(),
        roster: u8::try_from(roster).unwrap_or(u8::MAX),
        roster_capacity: u8::try_from(def.roster_capacity).unwrap_or(u8::MAX),
        receipt,
    })
}
