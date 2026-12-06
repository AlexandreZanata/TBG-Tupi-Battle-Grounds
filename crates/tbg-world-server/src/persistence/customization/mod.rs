//! Persist per-individual cosmetic mount skins and character skin entitlements (ADR-0055).

mod mutate;
mod projection;
mod receipt;

#[cfg(test)]
mod pg_test;

use serde::{Deserialize, Serialize};
use tokio_postgres::{Client, IsolationLevel, Transaction};

use super::{StorageError, commit_failure, statement_failure};

pub(crate) struct Request {
    /// The authority verifies ownership and evolution form before admission.
    pub character: i64,
    pub mount_instance_id: i64,
    pub action: Action,
}

pub(crate) enum Action {
    View,
    Change {
        operation: u128,
        revision: u64,
        change: Change,
        denial: Option<Status>,
    },
}

/// Skin keys and token item IDs come from validated catalog compatibility rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum Change {
    Skin { skin: Option<String> },
    SaddleSkin { skin: Option<String> },
    Restore,
    Unlock { skin: String, item: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MountState {
    pub mount_instance_id: u64,
    pub revision: u64,
    pub skin: Option<String>,
    pub saddle_skin: Option<String>,
}

impl MountState {
    pub(crate) fn baseline(mount_instance_id: u64) -> Self {
        Self {
            mount_instance_id,
            revision: 1,
            skin: None,
            saddle_skin: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BagItem {
    pub item: String,
    /// Stackable units currently available to consume, excluding reservations.
    pub quantity: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Status {
    Ready,
    Applied,
    Stale,
    Conflict,
    Invalid,
    Unavailable,
    ItemUnavailable,
    SkinLocked,
    AlreadyUnlocked,
    Incompatible,
    Restricted,
}

#[derive(Debug)]
pub(crate) struct Reply {
    pub status: Status,
    pub state: MountState,
    pub skins: Vec<String>,
    pub bag: Vec<BagItem>,
}

/// Older storage fixtures may lack backend migration 1016; baseline styles stay available.
pub(crate) async fn load_all(
    client: &Client,
    character: i64,
) -> Result<Vec<MountState>, StorageError> {
    projection::load_all(client, character).await
}

pub(super) async fn execute(client: &mut Client, request: Request) -> Result<Reply, StorageError> {
    if request.character <= 0 || request.mount_instance_id <= 0 {
        return Err(StorageError::RejectedOperation);
    }
    match request.action {
        Action::View => {
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(statement_failure)?;
            let owned =
                projection::owns_individual(&tx, request.character, request.mount_instance_id)
                    .await?;
            let status = if owned {
                Status::Ready
            } else {
                Status::Unavailable
            };
            let reply = view(&tx, request.character, request.mount_instance_id, status).await?;
            tx.commit().await.map_err(commit_failure)?;
            Ok(reply)
        }
        Action::Change {
            operation,
            revision,
            change,
            denial,
        } => {
            let tx = client.transaction().await.map_err(statement_failure)?;
            let status = mutate::apply(
                &tx,
                request.character,
                request.mount_instance_id,
                operation,
                revision,
                &change,
                denial,
            )
            .await?;
            let reply = view(&tx, request.character, request.mount_instance_id, status).await?;
            tx.commit().await.map_err(commit_failure)?;
            Ok(reply)
        }
    }
}

async fn view(
    tx: &Transaction<'_>,
    character: i64,
    mount_instance_id: i64,
    status: Status,
) -> Result<Reply, StorageError> {
    let id = u64::try_from(mount_instance_id).map_err(|_| StorageError::Incompatible)?;
    let state = projection::one(tx, character, mount_instance_id)
        .await?
        .unwrap_or_else(|| MountState::baseline(id));
    Ok(Reply {
        status,
        state,
        skins: projection::collection(tx, character).await?,
        bag: projection::bag(tx, character).await?,
    })
}

fn valid_key(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key.as_bytes()[0].is_ascii_lowercase()
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}
