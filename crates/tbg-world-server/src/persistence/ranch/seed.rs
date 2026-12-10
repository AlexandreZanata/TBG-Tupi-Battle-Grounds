//! Bind catalog ranches to the world at `migrate` (ADR-0052): the merchant whose treasury
//! receives the coins, one restock row per open family, and that family's first stock, once.
//! A restart or a repeated migrate never adds stock.
use super::super::{
    StorageError, ground::rules::Hunting, schema::CatalogBinding, statement_failure,
};
use super::restock;
use tbg_world_backend::content::{FamilyStatus, RanchDef};
use tbg_world_core::content::{Catalog, ExhibitFamily, PenPurpose, PenStatus, ServiceAvailability};
use tbg_world_protocol::{MAX_RANCH_FAMILIES, MAX_RANCH_OFFERS};
use tokio_postgres::Transaction;

/// Every available `mount_trade` counter has a ranch, every ranch stands at a counter of its
/// region, and every open family wears owned coats and has an open exhibit pen there.
pub(crate) fn check_bindings(catalog: &Catalog, hunting: &Hunting) -> Result<(), StorageError> {
    let growth = tbg_world_core::MountGrowth::from_catalog(catalog);
    for ranch in hunting.catalog.ranches.values() {
        let max_listings: usize = ranch
            .families
            .iter()
            .filter(|family| family.status == FamilyStatus::Open)
            .map(|family| usize::from(family.capacity))
            .sum();
        if ranch.families.len() > MAX_RANCH_FAMILIES || max_listings > MAX_RANCH_OFFERS {
            tracing::error!(ranch = %ranch.id, "ranch stock exceeds the public board capacity");
            return Err(StorageError::Incompatible);
        }
        let Some(region) = catalog
            .regions()
            .iter()
            .find(|r| r.key() == ranch.region_id)
        else {
            tracing::error!(ranch = %ranch.id, "a ranch names an unknown region");
            return Err(StorageError::Incompatible);
        };
        let counter = region
            .settlement_services()
            .iter()
            .any(|s| s.id == ranch.id);
        let pens = region.ranch().filter(|r| r.service_key() == ranch.id);
        for family in ranch
            .families
            .iter()
            .filter(|f| f.status == FamilyStatus::Open)
        {
            // ADR-0051 RANCH-A1 and ADR-0052: the actual coat must be rideable and belong
            // to the named pen family; a valid coat from another species cannot fill it.
            let coats = ExhibitFamily::from_key(&family.family).is_some_and(|exhibit| {
                family.coats.iter().all(|coat| {
                    exhibit.matches_mount_key(coat)
                        && growth.as_ref().is_some_and(|g| g.owns_coat(coat))
                })
            });
            let pen = pens.is_some_and(|source| {
                source.pens().iter().any(|pen| {
                    pen.family().is_some_and(|f| f.key() == family.family)
                        && pen.purpose() == PenPurpose::Exhibit
                        && pen.status() == PenStatus::Open
                })
            });
            if !(counter && coats && pen) {
                tracing::error!(ranch = %ranch.id, family = %family.family, "an open ranch family has no counter, coat or open pen");
                return Err(StorageError::Incompatible);
            }
        }
    }
    for region in catalog.regions() {
        for service in region.settlement_services() {
            let open = service
                .capabilities
                .iter()
                .any(|c| c.id == "mount_trade" && c.availability == ServiceAvailability::Available);
            if open && !hunting.catalog.ranches.contains_key(&service.id) {
                tracing::error!(service = %service.id, "a mount trade counter has no ranch");
                return Err(StorageError::Incompatible);
            }
        }
    }
    Ok(())
}

async fn bind(tx: &Transaction<'_>, ranch: &RanchDef) -> Result<(), StorageError> {
    let price_revision =
        i32::try_from(ranch.price_revision).map_err(|_| StorageError::Incompatible)?;
    tx.execute(
        "INSERT INTO tbg_origins.merchants (world_id, merchant_id, service_id, owner_type,
             owner_id, currency_key, pricing_mode, stock_mode, price_revision, region_id)
         VALUES (1, $1, $1, 'system', NULL, 'reward_token', 'catalog', 'shared', $2, $3)
         ON CONFLICT (world_id, merchant_id) DO UPDATE
         SET price_revision = excluded.price_revision, region_id = excluded.region_id",
        &[&ranch.id, &price_revision, &ranch.region_id],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

pub(crate) async fn seed(
    tx: &Transaction<'_>,
    catalog: &Catalog,
    hunting: &Hunting,
) -> Result<(), StorageError> {
    let binding = CatalogBinding::new(catalog)?;
    for ranch in hunting.catalog.ranches.values() {
        bind(tx, ranch).await?;
        for family in ranch
            .families
            .iter()
            .filter(|f| f.status == FamilyStatus::Open)
        {
            let interval = f64::from(family.restock_seconds);
            let created = tx
                .execute(
                    "INSERT INTO tbg_origins.ranch_families (world_id, ranch_id, family,
                         next_restock_at)
                     VALUES (1, $1, $2, clock_timestamp() + make_interval(secs => $3))
                     ON CONFLICT DO NOTHING",
                    &[&ranch.id, &family.family, &interval],
                )
                .await
                .map_err(statement_failure)?;
            if created == 0 {
                continue;
            }
            for _ in 0..family.initial {
                restock::list_new(tx, &binding, ranch, family).await?;
            }
            tx.execute(
                "UPDATE tbg_origins.ranch_families SET generated = $3
                 WHERE world_id = 1 AND ranch_id = $1 AND family = $2",
                &[&ranch.id, &family.family, &i64::from(family.initial)],
            )
            .await
            .map_err(statement_failure)?;
        }
    }
    Ok(())
}
