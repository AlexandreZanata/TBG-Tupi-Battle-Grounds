//! Bind the existing economy inventory and seed its catalog before a preview authority starts.
use super::{StorageError, rules::Hunting};
use crate::persistence::{
    Database, DatabaseConfig, DatabasePurpose, commit_failure, statement_failure,
};
use std::path::Path;
use tbg_world_backend::{
    cutover::migrate_preview_wallets,
    persistence::apply_backend_migrations,
    pg_store::monetary,
    pg_store::wallet::{reconcile_sql, sync_catalog_definitions_migrator},
};
impl Database {
    pub async fn prepare_hunting(config: &DatabaseConfig, root: &Path) -> Result<(), StorageError> {
        let hunting = Hunting::load(root).ok_or(StorageError::Incompatible)?;
        let mut client = config.connect(DatabasePurpose::Migrate, None).await?;
        apply_backend_migrations(&mut client)
            .await
            .map_err(|_| StorageError::Incompatible)?;
        let tx = client.transaction().await.map_err(statement_failure)?;
        sync_catalog_definitions_migrator(&tx, &hunting.catalog, "origins-hunting")
            .await
            .map_err(|_| StorageError::Incompatible)?;
        let weapons =
            crate::load_catalog_for_migration(root).map_err(|_| StorageError::Incompatible)?;
        for (index, w) in weapons.mount().weapons().into_iter().enumerate() {
            let key = w.key().replace('-', "_");
            tx.execute("INSERT INTO tbg_origins.outpost_weapon_ordinals(item_id,ordinal) VALUES($1,$2) ON CONFLICT(item_id) DO UPDATE SET ordinal=EXCLUDED.ordinal", &[&key,&(index as i16)]).await.map_err(statement_failure)?;
        }
        tx.batch_execute(include_str!("../vault/legacy.sql"))
            .await
            .map_err(statement_failure)?;
        // ECO04: historical weapon entitlements become individual instances, once.
        tx.batch_execute(include_str!("../armory/legacy.sql"))
            .await
            .map_err(statement_failure)?;
        // ECO05: virtual saddles become installed saddle instances, once.
        tx.batch_execute(include_str!("../mount_gear/legacy.sql"))
            .await
            .map_err(statement_failure)?;
        let world = tbg_world_core::WorldId::FIRST.get();
        // ADR-0036: historical balances move into the ledger only while the legacy
        // authority stands; afterwards `character_balances` is frozen and never read again.
        let authority = monetary::authority(&tx)
            .await
            .map_err(|_| StorageError::Incompatible)?;
        if authority == monetary::Authority::Legacy {
            migrate_preview_wallets(&tx, world)
                .await
                .map_err(|_| StorageError::Incompatible)?;
        }
        reconcile_sql(&tx, world)
            .await
            .map_err(|_| StorageError::Incompatible)?;
        let report = monetary::finalize_cutover(&tx, i64::try_from(world).unwrap_or(1))
            .await
            .map_err(|error| {
                tracing::error!(%error, "Tupi Coins reconciliation refused the release");
                StorageError::Incompatible
            })?;
        // ECO02: every open commerce counter has a merchant; stock and treasury seed once.
        crate::persistence::market::seed::check_bindings(&weapons, &hunting)?;
        // ECO03: every open crafting counter has a station.
        crate::persistence::workshop::seed::check_bindings(&weapons, &hunting)?;
        crate::persistence::market::seed::seed(&tx, &hunting, i64::from(weapons.revision()))
            .await?;
        // ADR-0052: every ranch counter has its treasury, restock clocks and first stock, once.
        crate::persistence::ranch::seed::check_bindings(&weapons, &hunting)?;
        crate::persistence::ranch::seed::seed(&tx, &weapons, &hunting).await?;
        tracing::info!(
            minted = report.minted,
            migrated = report.migrated,
            circulating = report.circulating(),
            burned = report.burned,
            fees = report.fees,
            "Tupi Coins reconciled on the ledger authority"
        );
        let rows = tx
            .query(
                "SELECT character_id,bag
             FROM tbg_origins.farmer_bags
             WHERE NOT slots_imported
             ORDER BY character_id
             FOR UPDATE",
                &[],
            )
            .await
            .map_err(statement_failure)?;
        for row in rows {
            let id: i64 = row.get(0);
            let goods: [i32; 3] = row
                .get::<_, Vec<i32>>(1)
                .try_into()
                .map_err(|_| StorageError::Incompatible)?;
            if !super::goods::adjust(&tx, id, goods).await? {
                return Err(StorageError::Conflict);
            }
            tx.execute(
                "UPDATE tbg_origins.farmer_bags SET slots_imported=true WHERE character_id=$1",
                &[&id],
            )
            .await
            .map_err(statement_failure)?;
        }
        tx.commit().await.map_err(commit_failure)
    }
}
