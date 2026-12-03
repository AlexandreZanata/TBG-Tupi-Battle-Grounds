//! Persist cosmetic selections and real equipment instances for each owned mount.

mod inventory;
mod mutate;
mod projection;
mod receipt;

#[cfg(test)]
mod pg_test;

use serde::{Deserialize, Serialize};
use tokio_postgres::{Client, IsolationLevel, Transaction};

use super::{StorageError, commit_failure, statement_failure};

pub(crate) struct Request {
    /// The preview authority resolves the active character and owned mount before admission.
    pub character: i64,
    pub mount: String,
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

/// Item and skin keys come from validated compatibility rules in the catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) enum Change {
    Equip {
        slot: Slot,
        instance: u128,
        item: String,
        required_level: u8,
    },
    Unequip {
        slot: Slot,
    },
    Skin {
        skin: Option<String>,
    },
    SaddleSkin {
        skin: Option<String>,
    },
    Restore,
    Unlock {
        skin: String,
        item: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i16)]
pub(crate) enum Slot {
    Saddle = 0,
    HeadArmor = 1,
    BodyArmor = 2,
    LegArmor = 3,
    TailAccessory = 4,
    Accessory = 5,
}

impl Slot {
    fn stored(value: i16) -> Result<Self, StorageError> {
        const SLOTS: [Slot; 6] = [
            Slot::Saddle,
            Slot::HeadArmor,
            Slot::BodyArmor,
            Slot::LegArmor,
            Slot::TailAccessory,
            Slot::Accessory,
        ];
        usize::try_from(value)
            .ok()
            .and_then(|index| SLOTS.get(index))
            .copied()
            .ok_or(StorageError::Incompatible)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MountState {
    pub mount: String,
    pub revision: u64,
    pub skin: Option<String>,
    pub saddle_skin: Option<String>,
    pub equipment: Vec<Equipped>,
}

impl MountState {
    pub(crate) fn baseline(mount: String) -> Self {
        Self {
            mount,
            revision: 1,
            skin: None,
            saddle_skin: None,
            equipment: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Equipped {
    pub slot: Slot,
    pub instance: String,
    pub item: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BagItem {
    pub item: String,
    pub instance: Option<String>,
    /// Units currently available for transfer, excluding reservations.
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
    InventoryFull,
    SkinLocked,
    AlreadyUnlocked,
    Level,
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

/// Older storage fixtures may still have only the preview schema. Their baseline
/// appearance stays available while the additive equipment migration is pending.
pub(crate) async fn load_all(
    client: &Client,
    character: i64,
) -> Result<Vec<MountState>, StorageError> {
    projection::load_all(client, character).await
}

pub(super) async fn execute(client: &mut Client, request: Request) -> Result<Reply, StorageError> {
    if !valid_key(&request.mount) || request.character <= 0 {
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
            let reply = view(&tx, request.character, request.mount, Status::Ready).await?;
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
                &request.mount,
                operation,
                revision,
                &change,
                denial,
            )
            .await?;
            let reply = view(&tx, request.character, request.mount, status).await?;
            tx.commit().await.map_err(commit_failure)?;
            Ok(reply)
        }
    }
}

async fn view(
    tx: &Transaction<'_>,
    character: i64,
    mount: String,
    status: Status,
) -> Result<Reply, StorageError> {
    let state = projection::one(tx, character, &mount)
        .await?
        .unwrap_or_else(|| MountState::baseline(mount));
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
