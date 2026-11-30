//! Serialize local handoff and terminal abort on the durable location row (C015/C017).

use sha2::{Digest, Sha256};
use tbg_world_core::{
    CharacterId, CharacterRevision, Position, RegionId, WorldId, preview_region_key,
};
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};

use super::{
    StorageError, StoredCharacter,
    checkpoint::{bigint, load},
    commit_failure,
    schema::CatalogBinding,
    statement_failure,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferRequest {
    pub world: WorldId,
    pub character: CharacterId,
    pub transfer_id: u128,
    pub source: RegionId,
    pub destination: RegionId,
    pub expected_revision: CharacterRevision,
    pub position: Position,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferDecision {
    Commit,
    Abort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferReceipt {
    pub transfer_id: u128,
    pub disposition: TransferDecision,
    pub region: RegionId,
    pub position: Position,
    pub revision: CharacterRevision,
    /// Current durable placement observed under the same row lock. A replay
    /// can have a historical receipt and a newer current route.
    pub current: StoredCharacter,
}

pub(super) struct PreparedTransfer {
    request: TransferRequest,
    world: i64,
    character: i64,
    source: i64,
    destination: i64,
    expected: i64,
    revision: CharacterRevision,
    next: i64,
    uuid: String,
    digest: [u8; 32],
}

impl PreparedTransfer {
    pub(super) fn new(request: TransferRequest) -> Result<Self, StorageError> {
        if request.transfer_id == 0
            || request.world != WorldId::FIRST
            || request.source == request.destination
            || preview_region_key(request.source).is_none()
            || preview_region_key(request.destination).is_none()
        {
            return Err(StorageError::InvalidPlacement);
        }
        let revision = request
            .expected_revision
            .checked_next()
            .ok_or(StorageError::InvalidPlacement)?;
        Ok(Self {
            request,
            world: bigint(request.world.get())?,
            character: bigint(request.character.get())?,
            source: bigint(request.source.get())?,
            destination: bigint(request.destination.get())?,
            expected: bigint(request.expected_revision.get())?,
            revision,
            next: bigint(revision.get())?,
            uuid: uuid_text(request.transfer_id),
            digest: request_digest(request),
        })
    }
}

pub(super) async fn settle(
    client: &mut Client,
    binding: &CatalogBinding,
    transfer: PreparedTransfer,
    decision: TransferDecision,
) -> Result<TransferReceipt, StorageError> {
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .map_err(statement_failure)?;
    // Lock the location before the separate receipt query. Under Read
    // Committed that query can see a prior lock holder's durable decision.
    let current = load(&tx, binding, transfer.world, transfer.character).await?;
    let receipt = match find_receipt(&tx, &transfer, current).await? {
        Some(replay) => replay,
        None => record_decision(&tx, binding, &transfer, decision, current).await?,
    };
    tx.commit().await.map_err(commit_failure)?;
    Ok(receipt)
}

async fn find_receipt(
    tx: &Transaction<'_>,
    transfer: &PreparedTransfer,
    current: StoredCharacter,
) -> Result<Option<TransferReceipt>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT source_region_id, destination_region_id, destination_x_cm,
                destination_z_cm, expected_revision, request_digest, disposition,
                result_region_id, result_x_cm, result_z_cm, result_revision
         FROM tbg_origins.transfer_receipts
         WHERE world_id = $1 AND character_id = $2 AND transfer_id = $3::text::uuid",
            &[&transfer.world, &transfer.character, &transfer.uuid],
        )
        .await
        .map_err(statement_failure)?;
    row.map(|row| decode_receipt(&row, transfer, current))
        .transpose()
}

fn decode_receipt(
    row: &Row,
    transfer: &PreparedTransfer,
    current: StoredCharacter,
) -> Result<TransferReceipt, StorageError> {
    check_request(row, transfer)?;
    let disposition: &str = row
        .try_get("disposition")
        .map_err(|_| StorageError::Incompatible)?;
    let (disposition, region, region_db) = match disposition {
        "committed" => (
            TransferDecision::Commit,
            transfer.request.destination,
            transfer.destination,
        ),
        "aborted" => (
            TransferDecision::Abort,
            transfer.request.source,
            transfer.source,
        ),
        _ => return Err(StorageError::Incompatible),
    };
    let x = row
        .try_get("result_x_cm")
        .map_err(|_| StorageError::Incompatible)?;
    let z = row
        .try_get("result_z_cm")
        .map_err(|_| StorageError::Incompatible)?;
    let position = Position::new(x, z);
    if row.try_get::<_, i64>("result_region_id").ok() != Some(region_db)
        || row.try_get::<_, i64>("result_revision").ok() != Some(transfer.next)
        || (disposition == TransferDecision::Commit && position != transfer.request.position)
    {
        return Err(StorageError::Incompatible);
    }
    if current.revision < transfer.revision
        || (current.revision == transfer.revision
            && (current.region != region || current.position != position))
    {
        return Err(StorageError::Incompatible);
    }
    Ok(TransferReceipt {
        transfer_id: transfer.request.transfer_id,
        disposition,
        region,
        position,
        revision: transfer.revision,
        current,
    })
}

fn check_request(row: &Row, transfer: &PreparedTransfer) -> Result<(), StorageError> {
    let request = transfer.request;
    if row.try_get::<_, i64>("source_region_id").ok() != Some(transfer.source)
        || row.try_get::<_, i64>("destination_region_id").ok() != Some(transfer.destination)
        || row.try_get::<_, i32>("destination_x_cm").ok() != Some(request.position.x_cm)
        || row.try_get::<_, i32>("destination_z_cm").ok() != Some(request.position.z_cm)
        || row.try_get::<_, i64>("expected_revision").ok() != Some(transfer.expected)
        || row.try_get::<_, &[u8]>("request_digest").ok() != Some(&transfer.digest[..])
    {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

async fn record_decision(
    tx: &Transaction<'_>,
    binding: &CatalogBinding,
    transfer: &PreparedTransfer,
    decision: TransferDecision,
    current: StoredCharacter,
) -> Result<TransferReceipt, StorageError> {
    let request = transfer.request;
    if current.region != request.source || current.revision != request.expected_revision {
        return Err(StorageError::Conflict);
    }
    binding.validate_placement(request.world, request.destination, request.position)?;
    let (region, region_db, position, label) = match decision {
        TransferDecision::Commit => (
            request.destination,
            transfer.destination,
            request.position,
            "committed",
        ),
        TransferDecision::Abort => (request.source, transfer.source, current.position, "aborted"),
    };
    update_location(tx, transfer, region_db, position).await?;
    insert_receipt(tx, transfer, region_db, position, label).await?;
    Ok(TransferReceipt {
        transfer_id: request.transfer_id,
        disposition: decision,
        region,
        position,
        revision: transfer.revision,
        current: StoredCharacter {
            region,
            position,
            revision: transfer.revision,
            ..current
        },
    })
}

async fn update_location(
    tx: &Transaction<'_>,
    transfer: &PreparedTransfer,
    region: i64,
    position: Position,
) -> Result<(), StorageError> {
    let updated = tx
        .execute(
            "UPDATE tbg_origins.character_locations
         SET region_id = $5, x_cm = $6, z_cm = $7, character_revision = $8,
             checkpoint_at = clock_timestamp()
         WHERE world_id = $1 AND character_id = $2
           AND region_id = $3 AND character_revision = $4",
            &[
                &transfer.world,
                &transfer.character,
                &transfer.source,
                &transfer.expected,
                &region,
                &position.x_cm,
                &position.z_cm,
                &transfer.next,
            ],
        )
        .await
        .map_err(statement_failure)?;
    if updated != 1 {
        return Err(StorageError::Conflict);
    }
    Ok(())
}

async fn insert_receipt(
    tx: &Transaction<'_>,
    transfer: &PreparedTransfer,
    region: i64,
    position: Position,
    disposition: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.transfer_receipts (
             world_id, character_id, transfer_id, source_region_id, destination_region_id,
             destination_x_cm, destination_z_cm, expected_revision, request_digest,
             disposition, result_region_id, result_x_cm, result_z_cm, result_revision
         ) VALUES ($1, $2, $3::text::uuid, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        &[
            &transfer.world,
            &transfer.character,
            &transfer.uuid,
            &transfer.source,
            &transfer.destination,
            &transfer.request.position.x_cm,
            &transfer.request.position.z_cm,
            &transfer.expected,
            &&transfer.digest[..],
            &disposition,
            &region,
            &position.x_cm,
            &position.z_cm,
            &transfer.next,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

fn request_digest(request: TransferRequest) -> [u8; 32] {
    // The versioned request uses fixed-width network byte order. Commit and
    // abort compete over this same request, so the decision is not a field.
    let mut digest = Sha256::new();
    digest.update(b"tbg-origins/transfer-request/v1\0");
    digest.update(request.world.get().to_be_bytes());
    digest.update(request.character.get().to_be_bytes());
    digest.update(request.transfer_id.to_be_bytes());
    digest.update(request.source.get().to_be_bytes());
    digest.update(request.destination.get().to_be_bytes());
    digest.update(request.expected_revision.get().to_be_bytes());
    digest.update(request.position.x_cm.to_be_bytes());
    digest.update(request.position.z_cm.to_be_bytes());
    digest.finalize().into()
}

fn uuid_text(id: u128) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        id >> 96,
        id >> 80 & 0xffff,
        id >> 64 & 0xffff,
        id >> 48 & 0xffff,
        id & 0xffff_ffff_ffff,
    )
}
