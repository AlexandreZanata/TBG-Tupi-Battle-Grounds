//! Settle bounded single-wallet transactions, preserving already-durable payout plans.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use tbg_world_core::{CharacterId, RegionId};
use tokio_postgres::{Client, Transaction};

use super::{Receipt, read_positive};
use crate::persistence::{
    StorageError, Wallet, commit_failure, reward::deterministic_uuid, statement_failure,
};

const PAYOUTS_PER_POLL: i64 = 4;

pub(crate) async fn iterate(
    client: &mut Client,
    encounter: Option<i64>,
) -> Result<(), StorageError> {
    let pending = client
        .query(
            "SELECT encounter_id,character_id FROM tbg_origins.world_boss_rewards
         WHERE settled_at IS NULL AND ($2::bigint IS NULL OR encounter_id=$2)
         ORDER BY encounter_id,character_id LIMIT $1",
            &[&PAYOUTS_PER_POLL, &encounter],
        )
        .await
        .map_err(statement_failure)?;
    for row in pending {
        settle_one(client, row.get(0), row.get(1)).await?;
    }
    client.execute(
        "UPDATE tbg_origins.world_boss_encounters e SET state='Completed',completed_at=clock_timestamp()
         WHERE state='Settling' AND ($1::bigint IS NULL OR encounter_id=$1) AND NOT EXISTS (
            SELECT 1 FROM tbg_origins.world_boss_rewards WHERE encounter_id=e.encounter_id AND settled_at IS NULL
         ) AND authorized_coins=(SELECT sum(amount) FROM tbg_origins.world_boss_rewards WHERE encounter_id=e.encounter_id)",
        &[&encounter],
    ).await.map_err(statement_failure)?;
    Ok(())
}

async fn settle_one(
    client: &mut Client,
    encounter: i64,
    character: i64,
) -> Result<(), StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let Some(row) = tx
        .query_opt(
            "SELECT r.amount,c.clan_id::text FROM tbg_origins.world_boss_rewards r
         JOIN tbg_origins.world_boss_contributions c USING (encounter_id,character_id)
         WHERE r.encounter_id=$1 AND r.character_id=$2 AND r.settled_at IS NULL
         FOR UPDATE OF r SKIP LOCKED",
            &[&encounter, &character],
        )
        .await
        .map_err(statement_failure)?
    else {
        return tx.commit().await.map_err(commit_failure);
    };
    let amount: i64 = row.get(0);
    let clan: Option<&str> = row.get(1);
    let (operation, ledger) = settlement_ids(encounter, character);
    let (balance, revision) = settle_wallet(&tx, character, amount, &operation, &ledger).await?;
    if let Some(clan) = clan {
        tx.execute(
            "UPDATE tbg_origins.guilds SET score=score+1,experience=experience+1 WHERE world_id=1 AND guild_id=$1::text::uuid",
            &[&clan],
        ).await.map_err(statement_failure)?;
    }
    tx.execute(
        "UPDATE tbg_origins.world_boss_rewards SET settled_at=clock_timestamp(),resulting_balance=$3,economy_revision=$4
         WHERE encounter_id=$1 AND character_id=$2",
        &[&encounter, &character, &balance, &revision],
    ).await.map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.outbox_events(operation_id,topic,payload_json)
         VALUES($1::text::uuid,'origins.world_boss.reward_settled',jsonb_build_object(
            'encounter_id',$2::bigint,'character_id',$3::bigint,'coins',$4::bigint,'economy_revision',$5::bigint))",
        &[&operation, &encounter, &character, &amount, &revision],
    ).await.map_err(statement_failure)?;
    tx.commit().await.map_err(commit_failure)
}

fn settlement_ids(encounter: i64, character: i64) -> (String, String) {
    let mut hash = Sha256::new();
    hash.update(encounter.to_be_bytes());
    hash.update(character.to_be_bytes());
    let id: [u8; 32] = hash.finalize().into();
    (
        deterministic_uuid(b"TBG-ORIGINS-WORLD-BOSS-OP-V1", &id),
        deterministic_uuid(b"TBG-ORIGINS-WORLD-BOSS-TX-V1", &id),
    )
}

async fn settle_wallet(
    tx: &Transaction<'_>,
    character: i64,
    amount: i64,
    operation: &str,
    ledger: &str,
) -> Result<(i64, i64), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.wallet_accounts (world_id,character_id,currency_key)
         VALUES(1,$1,'reward_token') ON CONFLICT DO NOTHING",
        &[&character],
    )
    .await
    .map_err(statement_failure)?;
    let row = if amount == 0 {
        tx.query_one(
            "SELECT available,economy_revision FROM tbg_origins.wallet_accounts
             WHERE world_id=1 AND character_id=$1 AND currency_key='reward_token' FOR UPDATE",
            &[&character],
        )
        .await
        .map_err(statement_failure)?
    } else {
        let char_ref = format!("char:{character}");
        tx.execute(
            "INSERT INTO tbg_origins.wallet_transactions(tx_id,operation_id,kind)
             VALUES($1::text::uuid,$2::text::uuid,'world_boss_reward')",
            &[&ledger, &operation],
        )
        .await
        .map_err(statement_failure)?;
        tx.execute(
            "INSERT INTO tbg_origins.wallet_entries(tx_id,account_kind,account_ref,delta_amount)
             VALUES($1::text::uuid,'SystemMint','world_boss_reward',-$2::bigint),
                   ($1::text::uuid,'Character',$3,$2)",
            &[&ledger, &amount, &char_ref],
        )
        .await
        .map_err(statement_failure)?;
        tx.query_one(
            "UPDATE tbg_origins.wallet_accounts SET available=available+$2,economy_revision=economy_revision+1,updated_at=clock_timestamp()
             WHERE world_id=1 AND character_id=$1 AND currency_key='reward_token' RETURNING available,economy_revision",
            &[&character, &amount],
        ).await.map_err(statement_failure)?
    };
    Ok((row.get(0), row.get(1)))
}

pub(super) async fn personal_receipts(
    client: &Client,
    players: &[i64],
) -> Result<BTreeMap<CharacterId, Receipt>, StorageError> {
    if players.is_empty() {
        return Ok(BTreeMap::new());
    }
    client.query(
        "SELECT p.id,r.encounter_id,e.region_id,e.catalog_json::text,c.effective_damage,e.eligible_damage,
                r.amount,r.damage_rank,r.resulting_balance,r.economy_revision
         FROM unnest($1::bigint[]) AS p(id)
         CROSS JOIN LATERAL (
           SELECT encounter_id,amount,damage_rank,resulting_balance,economy_revision
           FROM tbg_origins.world_boss_rewards
           WHERE character_id=p.id AND settled_at IS NOT NULL ORDER BY encounter_id DESC LIMIT 1
         ) r
         JOIN tbg_origins.world_boss_encounters e USING(encounter_id)
         JOIN tbg_origins.world_boss_contributions c ON c.encounter_id=r.encounter_id AND c.character_id=p.id",
        &[&players],
    ).await.map_err(statement_failure)?.iter().map(|row| {
        let character = CharacterId::new(read_positive(row, 0)?).ok_or(StorageError::Incompatible)?;
        let region = RegionId::new(read_positive(row, 2)?).ok_or(StorageError::Incompatible)?;
        let definition = serde_json::from_str(row.get(3)).map_err(|_| StorageError::Incompatible)?;
        let damage = read_positive(row, 4)?.try_into().map_err(|_| StorageError::Incompatible)?;
        let eligible_damage = read_positive(row, 5)?.try_into().map_err(|_| StorageError::Incompatible)?;
        let coins = read_positive(row, 6)?;
        let rank = row.get::<_, i16>(7).try_into().map_err(|_| StorageError::Incompatible)?;
        let wallet = Wallet { balance: read_positive(row, 8)?, revision: read_positive(row, 9)? };
        Ok((character, Receipt { encounter: read_positive(row, 1)?, region, definition, damage, eligible_damage, coins, rank, wallet }))
    }).collect()
}
