//! Commit one wallet change and immutable defeat receipt under C016.

use sha2::{Digest, Sha256};
use tbg_world_core::{
    CharacterId, RegionId, RegionRunId, SpawnOrdinal, WorldId, content::CatalogDigest,
};
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};

use super::{StorageError, commit_failure, schema::CatalogBinding, statement_failure, uuid_text};

const FORMAT_VERSION: i16 = 1;
const CANONICAL_DOMAIN: &[u8] = b"TBG-ORIGINS-REWARD\0\x01";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewardRequest {
    pub world: WorldId,
    pub origin: RegionId,
    pub region_run: RegionRunId,
    pub spawn_ordinal: SpawnOrdinal,
    pub beneficiary: CharacterId,
    pub catalog_digest: CatalogDigest,
    pub reward_key: String,
    pub currency_key: String,
    pub delta: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wallet {
    pub balance: u64,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewardReceipt {
    pub region_run: RegionRunId,
    pub spawn_ordinal: SpawnOrdinal,
    pub beneficiary: CharacterId,
    pub delta: u64,
    pub previous: Wallet,
    /// Immutable wallet result of this defeat, even after a later credit.
    pub settled: Wallet,
    /// Current wallet observed while reading the receipt under the wallet lock.
    pub current: Wallet,
}

pub(super) struct PreparedReward {
    request: RewardRequest,
    world: i64,
    origin: i64,
    ordinal: i64,
    character: i64,
    delta: i64,
    run_uuid: String,
    digest: [u8; 32],
}

impl PreparedReward {
    pub(super) fn new(
        request: RewardRequest,
        binding: &CatalogBinding,
    ) -> Result<Self, StorageError> {
        if request.world != WorldId::FIRST
            || !binding.has_region(request.origin)
            || request.delta == 0
            || !valid_key(&request.reward_key)
            || !valid_key(&request.currency_key)
        {
            return Err(StorageError::RejectedOperation);
        }
        let world = signed(request.world.get())?;
        let origin = signed(request.origin.get())?;
        let ordinal = signed(request.spawn_ordinal.get())?;
        let character = signed(request.beneficiary.get())?;
        let delta = signed(request.delta)?;
        let digest = Sha256::digest(canonical_bytes(&request)).into();
        let run_uuid = uuid_text(request.region_run.get());
        Ok(Self {
            request,
            world,
            origin,
            ordinal,
            character,
            delta,
            run_uuid,
            digest,
        })
    }

    fn receipt(&self, previous: Wallet, settled: Wallet, current: Wallet) -> RewardReceipt {
        RewardReceipt {
            region_run: self.request.region_run,
            spawn_ordinal: self.request.spawn_ordinal,
            beneficiary: self.request.beneficiary,
            delta: self.request.delta,
            previous,
            settled,
            current,
        }
    }
}

pub(super) async fn settle(
    client: &mut Client,
    binding: &CatalogBinding,
    prepared: PreparedReward,
) -> Result<RewardReceipt, StorageError> {
    if let Some(receipt) = award(client, binding, &prepared).await? {
        return Ok(receipt);
    }
    // A contender on another wallet settled the world-scoped identity.
    // Re-read after rollback in a fresh snapshot and check the whole request.
    let tx = begin(client).await?;
    let use_backend_wallet = has_backend_wallet(&tx).await?;
    let current = lock_wallet(&tx, binding, &prepared, use_backend_wallet).await?;
    let known = find_receipt(&tx, &prepared, current)
        .await?
        .ok_or(StorageError::Incompatible)?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(known)
}

async fn award(
    client: &mut Client,
    binding: &CatalogBinding,
    prepared: &PreparedReward,
) -> Result<Option<RewardReceipt>, StorageError> {
    let tx = begin(client).await?;
    let use_backend_wallet = has_backend_wallet(&tx).await?;
    let current = lock_wallet(&tx, binding, prepared, use_backend_wallet).await?;
    // In Read Committed this separate statement sees the prior wallet
    // lock holder's receipt, rather than the earlier lock statement snapshot.
    if let Some(known) = find_receipt(&tx, prepared, current).await? {
        tx.commit().await.map_err(commit_failure)?;
        return Ok(Some(known));
    }
    let request = &prepared.request;
    if !binding.matches_reward(
        request.catalog_digest,
        request.origin,
        &request.reward_key,
        &request.currency_key,
        prepared.delta,
    ) {
        return Err(StorageError::RejectedOperation);
    }
    let updated = credit(current, request.delta)?;
    if !insert_receipt(&tx, prepared, current, updated).await? {
        tx.rollback().await.map_err(statement_failure)?;
        return Ok(None);
    }
    if use_backend_wallet {
        credit_backend_wallet(&tx, prepared, current, updated).await?;
    } else {
        update_wallet(&tx, prepared, current, updated).await?;
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(Some(prepared.receipt(current, updated, updated)))
}

async fn has_backend_wallet(tx: &Transaction<'_>) -> Result<bool, StorageError> {
    tx.query_one(
        "SELECT to_regclass('tbg_origins.wallet_accounts') IS NOT NULL",
        &[],
    )
    .await
    .map_err(statement_failure)?
    .try_get(0)
    .map_err(|_| StorageError::Incompatible)
}

async fn begin(client: &mut Client) -> Result<Transaction<'_>, StorageError> {
    client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .map_err(statement_failure)
}

async fn lock_wallet(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    prepared: &PreparedReward,
    use_backend_wallet: bool,
) -> Result<Wallet, StorageError> {
    if use_backend_wallet {
        tx.execute(
            "INSERT INTO tbg_origins.wallet_accounts
                 (world_id, character_id, currency_key, available, reserved, economy_revision)
             VALUES ($1, $2, $3, 0, 0, 1)
             ON CONFLICT (world_id, character_id, currency_key) DO NOTHING",
            &[
                &prepared.world,
                &prepared.character,
                &binding.currency_key(),
            ],
        )
        .await
        .map_err(statement_failure)?;
        let row = tx
            .query_opt(
                "SELECT available AS balance, economy_revision FROM tbg_origins.wallet_accounts
                 WHERE world_id = $1 AND character_id = $2 AND currency_key = $3
                 FOR UPDATE",
                &[
                    &prepared.world,
                    &prepared.character,
                    &binding.currency_key(),
                ],
            )
            .await
            .map_err(statement_failure)?
            .ok_or(StorageError::Conflict)?;
        return read_wallet(&row);
    }
    let row = tx
        .query_opt(
            "SELECT balance, economy_revision FROM tbg_origins.character_balances
             WHERE world_id = $1 AND character_id = $2 AND currency_key = $3
             FOR UPDATE",
            &[
                &prepared.world,
                &prepared.character,
                &binding.currency_key(),
            ],
        )
        .await
        .map_err(statement_failure)?
        .ok_or(StorageError::Conflict)?;
    read_wallet(&row)
}

pub(super) fn read_wallet(row: &Row) -> Result<Wallet, StorageError> {
    wallet(row, "balance", "economy_revision")
}

async fn find_receipt(
    tx: &Transaction<'_>,
    prepared: &PreparedReward,
    current: Wallet,
) -> Result<Option<RewardReceipt>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT format_version, origin_region_id, catalog_digest, character_id,
                    reward_content_id, currency_key, delta, request_digest,
                    previous_balance, previous_revision, result_balance, result_revision
             FROM tbg_origins.reward_receipts
             WHERE world_id = $1 AND region_run_id = $2::text::uuid AND spawn_ordinal = $3",
            &[&prepared.world, &prepared.run_uuid, &prepared.ordinal],
        )
        .await
        .map_err(statement_failure)?;
    row.map(|row| decode_receipt(&row, prepared, current))
        .transpose()
}

fn decode_receipt(
    row: &Row,
    prepared: &PreparedReward,
    current: Wallet,
) -> Result<RewardReceipt, StorageError> {
    check_request(row, prepared)?;
    let previous = wallet(row, "previous_balance", "previous_revision")?;
    let settled = wallet(row, "result_balance", "result_revision")?;
    if credit(previous, prepared.request.delta).ok() != Some(settled)
        || current.revision < settled.revision
        || (current.revision == settled.revision && current != settled)
    {
        return Err(StorageError::Incompatible);
    }
    Ok(prepared.receipt(previous, settled, current))
}

fn check_request(row: &Row, prepared: &PreparedReward) -> Result<(), StorageError> {
    let request = &prepared.request;
    if row.try_get::<_, i16>("format_version").ok() != Some(FORMAT_VERSION)
        || row.try_get::<_, i64>("origin_region_id").ok() != Some(prepared.origin)
        || row.try_get::<_, &[u8]>("catalog_digest").ok() != Some(&request.catalog_digest[..])
        || row.try_get::<_, i64>("character_id").ok() != Some(prepared.character)
        || row.try_get::<_, &str>("reward_content_id").ok() != Some(request.reward_key.as_str())
        || row.try_get::<_, &str>("currency_key").ok() != Some(request.currency_key.as_str())
        || row.try_get::<_, i64>("delta").ok() != Some(prepared.delta)
        || row.try_get::<_, &[u8]>("request_digest").ok() != Some(&prepared.digest[..])
    {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

async fn insert_receipt(
    tx: &Transaction<'_>,
    prepared: &PreparedReward,
    previous: Wallet,
    settled: Wallet,
) -> Result<bool, StorageError> {
    let request = &prepared.request;
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.reward_receipts (
                 world_id, region_run_id, spawn_ordinal, format_version, origin_region_id,
                 catalog_digest, character_id, reward_content_id, currency_key, delta,
                 request_digest, previous_balance, result_balance, previous_revision, result_revision
             ) VALUES ($1, $2::text::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
             ON CONFLICT (world_id, region_run_id, spawn_ordinal) DO NOTHING",
            &[
                &prepared.world, &prepared.run_uuid, &prepared.ordinal, &FORMAT_VERSION,
                &prepared.origin, &&request.catalog_digest[..], &prepared.character,
                &request.reward_key, &request.currency_key, &prepared.delta, &&prepared.digest[..],
                &signed(previous.balance)?, &signed(settled.balance)?,
                &signed(previous.revision)?, &signed(settled.revision)?,
            ],
        )
        .await
        .map_err(statement_failure)?;
    Ok(inserted == 1)
}

/// BE25 Decision 1: credits `wallet_accounts` with a balanced double-entry posting
/// (`SystemMint -> Character`, `SUM(delta) = 0`) in the same transaction as `reward_receipts`,
/// leaving `character_balances` frozen.
async fn credit_backend_wallet(
    tx: &Transaction<'_>,
    prepared: &PreparedReward,
    previous: Wallet,
    settled: Wallet,
) -> Result<(), StorageError> {
    let op_uuid = deterministic_uuid(b"TBG-ORIGINS-REWARD-OP", &prepared.digest);
    let tx_uuid = deterministic_uuid(b"TBG-ORIGINS-REWARD-TX", &prepared.digest);
    let char_ref = format!("char:{}", prepared.character);
    let neg_delta = prepared
        .delta
        .checked_neg()
        .ok_or(StorageError::RejectedOperation)?;

    tx.execute(
        "INSERT INTO tbg_origins.wallet_transactions (tx_id, operation_id, kind)
         VALUES ($1::text::uuid, $2::text::uuid, 'preview_reward')",
        &[&tx_uuid, &op_uuid],
    )
    .await
    .map_err(statement_failure)?;
    tx.execute(
        "INSERT INTO tbg_origins.wallet_entries (tx_id, account_kind, account_ref, delta_amount)
         VALUES ($1::text::uuid, 'SystemMint', 'preview_reward', $2),
                ($1::text::uuid, 'Character', $3, $4)",
        &[&tx_uuid, &neg_delta, &char_ref, &prepared.delta],
    )
    .await
    .map_err(statement_failure)?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.wallet_accounts
             SET available = $6, economy_revision = $7, updated_at = clock_timestamp()
             WHERE world_id = $1 AND character_id = $2 AND currency_key = $3
               AND available = $4 AND economy_revision = $5",
            &[
                &prepared.world,
                &prepared.character,
                &prepared.request.currency_key,
                &signed(previous.balance)?,
                &signed(previous.revision)?,
                &signed(settled.balance)?,
                &signed(settled.revision)?,
            ],
        )
        .await
        .map_err(statement_failure)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

pub(super) fn deterministic_uuid(domain: &[u8], seed: &[u8; 32]) -> String {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update(seed);
    let digest = hash.finalize();
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x50;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    uuid_text(u128::from_be_bytes(raw))
}

async fn update_wallet(
    tx: &Transaction<'_>,
    prepared: &PreparedReward,
    previous: Wallet,
    settled: Wallet,
) -> Result<(), StorageError> {
    let updated = tx
        .execute(
            "UPDATE tbg_origins.character_balances SET balance = $6, economy_revision = $7
             WHERE world_id = $1 AND character_id = $2 AND currency_key = $3
               AND balance = $4 AND economy_revision = $5",
            &[
                &prepared.world,
                &prepared.character,
                &prepared.request.currency_key,
                &signed(previous.balance)?,
                &signed(previous.revision)?,
                &signed(settled.balance)?,
                &signed(settled.revision)?,
            ],
        )
        .await
        .map_err(statement_failure)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

fn wallet(row: &Row, balance: &str, revision: &str) -> Result<Wallet, StorageError> {
    let balance = row
        .try_get::<_, i64>(balance)
        .map_err(|_| StorageError::Incompatible)?;
    let revision = row
        .try_get::<_, i64>(revision)
        .map_err(|_| StorageError::Incompatible)?;
    if revision <= 0 {
        return Err(StorageError::Incompatible);
    }
    Ok(Wallet {
        balance: u64::try_from(balance).map_err(|_| StorageError::Incompatible)?,
        revision: u64::try_from(revision).map_err(|_| StorageError::Incompatible)?,
    })
}

fn credit(previous: Wallet, delta: u64) -> Result<Wallet, StorageError> {
    let balance = previous
        .balance
        .checked_add(delta)
        .ok_or(StorageError::RejectedOperation)?;
    let revision = previous
        .revision
        .checked_add(1)
        .ok_or(StorageError::RejectedOperation)?;
    signed(balance)?;
    signed(revision)?;
    Ok(Wallet { balance, revision })
}

fn signed(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::RejectedOperation)
}

fn valid_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    bytes.len() <= 64
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|&byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

fn canonical_bytes(request: &RewardRequest) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(110 + request.reward_key.len() + request.currency_key.len());
    bytes.extend(CANONICAL_DOMAIN);
    bytes.extend(request.world.get().to_be_bytes());
    bytes.extend(request.origin.get().to_be_bytes());
    bytes.extend(request.region_run.get().to_be_bytes());
    bytes.extend(request.spawn_ordinal.get().to_be_bytes());
    bytes.extend(request.beneficiary.get().to_be_bytes());
    bytes.extend(request.catalog_digest);
    for key in [&request.reward_key, &request.currency_key] {
        bytes.push(key.len() as u8);
        bytes.extend(key.as_bytes());
    }
    bytes.extend(request.delta.to_be_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c016_canonical_v1_defeat_request_bytes() {
        let request = RewardRequest {
            world: WorldId::FIRST,
            origin: RegionId::new(2).unwrap(),
            region_run: RegionRunId::new(0x00112233445566778899aabbccddeeff).unwrap(),
            spawn_ordinal: SpawnOrdinal::new(3).unwrap(),
            beneficiary: CharacterId::new(4).unwrap(),
            catalog_digest: std::array::from_fn(|index| index as u8),
            reward_key: "forest-encounter-reward".to_owned(),
            currency_key: "reward_token".to_owned(),
            delta: 1,
        };
        let expected = concat!(
            "5442472d4f524947494e532d5245574152440001",
            "00000000000000010000000000000002",
            "00112233445566778899aabbccddeeff",
            "00000000000000030000000000000004",
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            "17666f726573742d656e636f756e7465722d726577617264",
            "0c7265776172645f746f6b656e",
            "0000000000000001"
        );
        let bytes: Vec<_> = expected
            .as_bytes()
            .chunks_exact(2)
            .map(|hex| u8::from_str_radix(std::str::from_utf8(hex).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(canonical_bytes(&request), bytes);
    }
}
