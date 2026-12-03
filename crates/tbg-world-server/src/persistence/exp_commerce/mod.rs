//! Live PostgreSQL shop and crafting commands for the Origins preview authority.

mod craft;
mod inventory;
mod stock;
mod terms;
mod trade;
mod wallet;

#[cfg(test)]
mod pg_test;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tbg_world_backend::{
    content::{BackendCatalog, ItemQty},
    pg_store::wallet::PgWalletRow,
};
use tokio_postgres::{Client, Transaction};

use super::{StorageError, commit_failure, statement_failure};
use inventory::Inventory;
use terms::{Terms, Vendor};

pub(crate) use wallet::{lock_wallet, post_wallet};

pub(crate) struct Request {
    pub character: u64,
    pub region: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub action: Action,
    pub catalog: Arc<BackendCatalog>,
}

pub(crate) enum Action {
    Browse {
        page: u16,
    },
    BrowseVendor {
        vendor: String,
        page: u16,
    },
    Execute {
        operation: u128,
        vendor: String,
        entry: String,
        revision: u64,
        quantity: u16,
    },
    Claim {
        job: u128,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Status {
    Ready,
    Applied,
    OutOfRange,
    Unavailable,
    Stale,
    SoldOut,
    Limit,
    Level,
    InsufficientCoins,
    InsufficientItems,
    InventoryFull,
    Conflict,
    Invalid,
    Crafting,
    CraftBusy,
    NotReady,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Reply {
    pub status: Status,
    pub balance: u64,
    pub wallet_revision: u64,
    pub vendor: Option<VendorView>,
    pub entry: Option<EntryView>,
    pub page: u16,
    pub total: u16,
    pub completed_quantity: u16,
    pub pending_job: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct VendorView {
    pub id: String,
    pub name: String,
    pub x_cm: i32,
    pub z_cm: i32,
    pub interaction_radius_cm: u32,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct EntryView {
    pub id: String,
    pub name: String,
    pub revision: u64,
    pub stock: Option<u32>,
    pub required_level: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<ItemView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<ItemView>,
    pub coins_cost: u64,
    pub coins_payout: u64,
    pub available: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ItemView {
    pub id: String,
    pub quantity: u32,
    pub owned: u32,
}

impl Reply {
    pub(super) fn start(wallet: PgWalletRow) -> Self {
        Self {
            status: Status::Ready,
            balance: wallet.available as u64,
            wallet_revision: wallet.economy_revision,
            vendor: None,
            entry: None,
            page: 0,
            total: 0,
            completed_quantity: 0,
            pending_job: None,
        }
    }

    pub(super) fn outcome(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    pub(super) fn update_wallet(&mut self, wallet: PgWalletRow) {
        self.balance = wallet.available as u64;
        self.wallet_revision = wallet.economy_revision;
    }

    fn select(&mut self, vendor: Vendor<'_>, page: usize, total: usize) {
        let (name, _, x_cm, z_cm, interaction_radius_cm) = vendor.location();
        self.vendor = Some(VendorView {
            id: vendor.id().to_owned(),
            name: name.to_owned(),
            x_cm,
            z_cm,
            interaction_radius_cm,
        });
        self.page = page as u16;
        self.total = total as u16;
    }

    fn offer(
        &mut self,
        terms: &Terms<'_>,
        inventory: &Inventory,
        stock: Option<u32>,
        available: bool,
    ) {
        let view = |item: &ItemQty| ItemView {
            id: item.item_id.clone(),
            quantity: item.qty,
            owned: inventory.owned(&item.item_id),
        };
        self.entry = Some(EntryView {
            id: terms.id.to_owned(),
            name: terms.name.to_owned(),
            revision: terms.revision,
            stock,
            required_level: terms.level,
            inputs: terms.inputs.iter().map(view).collect(),
            outputs: terms.outputs.iter().map(view).collect(),
            coins_cost: terms.coins_cost as u64,
            coins_payout: terms.coins_payout as u64,
            available,
        });
    }
}

pub(super) async fn execute(client: &mut Client, request: Request) -> Result<Reply, StorageError> {
    let actor = i64::try_from(request.character).map_err(|_| StorageError::RejectedOperation)?;
    let tx = client.transaction().await.map_err(statement_failure)?;
    let wallet = lock_wallet(&tx, request.character).await?;
    let mut reply = match &request.action {
        Action::Browse { page } => browse(&tx, &request, actor, wallet, *page, None).await?,
        Action::BrowseVendor { vendor, page } => {
            browse(&tx, &request, actor, wallet, *page, Some(vendor)).await?
        }
        Action::Execute {
            operation,
            vendor,
            entry,
            revision,
            quantity,
        } => {
            trade::execute(
                &tx,
                &request,
                actor,
                wallet,
                trade::Command {
                    operation: *operation,
                    vendor,
                    entry,
                    revision: *revision,
                    quantity: *quantity,
                },
            )
            .await?
        }
        Action::Claim { job } => craft::claim(&tx, actor, wallet, *job).await?,
    };
    reply.pending_job = craft::pending(&tx, actor).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(reply)
}

async fn browse(
    tx: &Transaction<'_>,
    request: &Request,
    actor: i64,
    wallet: PgWalletRow,
    page: u16,
    vendor: Option<&str>,
) -> Result<Reply, StorageError> {
    let mut reply = Reply::start(wallet);
    let Some(vendor) = Vendor::pick(request, vendor) else {
        return Ok(reply.outcome(Status::OutOfRange));
    };
    let entries = vendor.entries(&request.catalog);
    let index = usize::from(page).min(entries.len().saturating_sub(1));
    reply.select(vendor, index, entries.len());
    let Some(terms) = entries.get(index) else {
        return Ok(reply);
    };
    let inventory = Inventory::load(tx, actor).await?;
    let stock = stock::read(tx, vendor.id(), terms, false).await?;
    let available = trade::is_available(tx, actor, terms).await?;
    reply.offer(terms, &inventory, stock, available);
    Ok(reply)
}
