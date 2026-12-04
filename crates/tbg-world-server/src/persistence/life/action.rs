//! One life request in one transaction: the live state is stored first, then a recovery at the
//! stable, a consumable or a loot claim is checked and applied at the next life revision with
//! an immutable receipt. A replay of a stored revision applies nothing again.
use std::sync::Arc;

use tbg_world_backend::content::{HealTarget, ItemCategory};
use tbg_world_protocol::{DeathSummary, LifeAction, LifeResult, LootOffer};
use tokio_postgres::{Client, Transaction};

use super::{
    HEALING_COOLDOWN_S, RECOVERY_DELAY_S, RECOVERY_PERCENT, Snapshot, StoredLife, load, loot,
    record,
};
use crate::persistence::{
    StorageError, commit_failure, ground::goods, ground::rules::Hunting, statement_failure,
};

pub(crate) struct Request {
    pub character: i64,
    pub revision: u64,
    pub action: LifeAction,
    /// The live state, stored before the request is judged.
    pub snapshot: Snapshot,
    pub hunting: Arc<Hunting>,
    /// The targeted body's live health and maximum (the explorer's, or the dinosaur's).
    pub target_hp: u16,
    pub target_max: u16,
    pub in_combat: bool,
    pub at_stable: bool,
}

/// What the region must apply once the transaction committed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Effect {
    None,
    Heal { mount: Option<u64>, amount: u16 },
    Recover { mount: u64, hp: u16 },
}

pub(crate) struct Outcome {
    pub result: LifeResult,
    pub effect: Effect,
    pub stored: StoredLife,
    pub loot: Vec<LootOffer>,
    pub death: Option<DeathSummary>,
}

struct Judged {
    result: LifeResult,
    effect: Effect,
    receipt: Option<Receipt>,
}

struct Receipt {
    action: &'static str,
    mount: Option<i64>,
    item: Option<String>,
    loot: Option<i64>,
    before: Option<i32>,
    after: Option<i32>,
}

fn refused(result: LifeResult) -> Judged {
    Judged {
        result,
        effect: Effect::None,
        receipt: None,
    }
}

pub(crate) async fn perform(client: &mut Client, req: Request) -> Result<Outcome, StorageError> {
    let who = req.character;
    let tx = client.transaction().await.map_err(statement_failure)?;
    record(&tx, &req.snapshot).await?;
    let row = tx
        .query_one(
            "SELECT revision, COALESCE(human_ready_at > clock_timestamp(), false),
                COALESCE(mount_ready_at > clock_timestamp(), false)
             FROM tbg_origins.character_life WHERE world_id = 1 AND character_id = $1
             FOR UPDATE",
            &[&who],
        )
        .await
        .map_err(statement_failure)?;
    let stored: i64 = row.get(0);
    let cooling = (row.get::<_, bool>(1), row.get::<_, bool>(2));
    let judged = match req.action {
        LifeAction::Inspect | LifeAction::Wanted { .. } => refused(LifeResult::Ready),
        _ => match i64::try_from(req.revision).map_err(|_| StorageError::RejectedOperation)? {
            r if r <= stored => refused(replay(&tx, who, r, req.action).await?),
            r if r != stored + 1 => refused(LifeResult::Stale),
            _ => judge(&tx, &req, cooling).await?,
        },
    };
    if let Some(receipt) = &judged.receipt {
        let revision = stored + 1;
        tx.execute(
            "UPDATE tbg_origins.character_life SET revision = $2, updated_at = clock_timestamp()
             WHERE world_id = 1 AND character_id = $1",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?;
        tx.execute(
            "INSERT INTO tbg_origins.life_receipts (world_id, character_id, revision, action,
                 mount_instance_id, item_id, loot_id, hp_before, hp_after)
             VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8)",
            &[
                &who,
                &revision,
                &receipt.action,
                &receipt.mount,
                &receipt.item,
                &receipt.loot,
                &receipt.before,
                &receipt.after,
            ],
        )
        .await
        .map_err(statement_failure)?;
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(Outcome {
        result: judged.result,
        effect: judged.effect,
        stored: load(client, who).await?,
        loot: loot::offers(client, who).await?,
        death: loot::death(client, who).await?,
    })
}

/// A stored revision: the same kind of request replays as applied, another conflicts.
async fn replay(
    tx: &Transaction<'_>,
    who: i64,
    revision: i64,
    action: LifeAction,
) -> Result<LifeResult, StorageError> {
    let kind = match action {
        LifeAction::RecoverMount { .. } => "recover",
        LifeAction::Consume { .. } => "consume",
        LifeAction::ClaimLoot { .. } => "claim",
        LifeAction::Inspect | LifeAction::Wanted { .. } => return Ok(LifeResult::Ready),
    };
    let found: Option<String> = tx
        .query_opt(
            "SELECT action FROM tbg_origins.life_receipts
             WHERE world_id = 1 AND character_id = $1 AND revision = $2",
            &[&who, &revision],
        )
        .await
        .map_err(statement_failure)?
        .map(|row| row.get(0));
    Ok(match found {
        Some(stored) if stored == kind => LifeResult::Applied,
        Some(_) => LifeResult::Conflict,
        None => LifeResult::Stale,
    })
}

async fn judge(
    tx: &Transaction<'_>,
    req: &Request,
    cooling: (bool, bool),
) -> Result<Judged, StorageError> {
    match req.action {
        LifeAction::RecoverMount { mount } => recover(tx, req, mount).await,
        LifeAction::Consume { slot, mount } => consume(tx, req, slot, mount, cooling).await,
        LifeAction::ClaimLoot { loot: id } => {
            let loot_id = i64::try_from(id).map_err(|_| StorageError::RejectedOperation)?;
            let result = loot::claim(tx, req.character, loot_id).await?;
            Ok(Judged {
                result,
                effect: Effect::None,
                receipt: (result == LifeResult::Applied).then_some(Receipt {
                    action: "claim",
                    mount: None,
                    item: None,
                    loot: Some(loot_id),
                    before: None,
                    after: None,
                }),
            })
        }
        LifeAction::Inspect | LifeAction::Wanted { .. } => Ok(refused(LifeResult::Ready)),
    }
}

/// Whether the dinosaur is the character's: `None` when not, else whether it lies fallen and
/// whether its recovery delay has passed.
async fn dinosaur(
    tx: &Transaction<'_>,
    who: i64,
    mount: i64,
) -> Result<Option<(bool, bool)>, StorageError> {
    Ok(tx
        .query_opt(
            &format!(
                "SELECT h.incapacitated_at IS NOT NULL,
                    COALESCE(h.incapacitated_at + interval '{RECOVERY_DELAY_S} seconds'
                        <= clock_timestamp(), false)
                 FROM tbg_origins.mount_instances m
                 LEFT JOIN tbg_origins.mount_health h ON h.mount_instance_id = m.instance_id
                 WHERE m.instance_id = $2 AND m.world_id = 1 AND m.owner_character_id = $1
                 FOR UPDATE OF m"
            ),
            &[&who, &mount],
        )
        .await
        .map_err(statement_failure)?
        .map(|row| (row.get(0), row.get(1))))
}

async fn recover(tx: &Transaction<'_>, req: &Request, mount: u64) -> Result<Judged, StorageError> {
    let id = i64::try_from(mount).map_err(|_| StorageError::RejectedOperation)?;
    if !req.at_stable {
        return Ok(refused(LifeResult::Unavailable));
    }
    match dinosaur(tx, req.character, id).await? {
        None => return Ok(refused(LifeResult::NotOwned)),
        Some((false, _)) => return Ok(refused(LifeResult::NotNeeded)),
        Some((true, false)) => return Ok(refused(LifeResult::Recovering)),
        Some((true, true)) => {}
    }
    let hp = u16::try_from(u32::from(req.target_max) * RECOVERY_PERCENT / 100)
        .unwrap_or(u16::MAX)
        .max(1);
    tx.execute(
        "UPDATE tbg_origins.mount_health SET hp = $2, incapacitated_at = NULL,
             updated_at = clock_timestamp()
         WHERE mount_instance_id = $1",
        &[&id, &i32::from(hp)],
    )
    .await
    .map_err(statement_failure)?;
    Ok(Judged {
        result: LifeResult::Applied,
        effect: Effect::Recover { mount, hp },
        receipt: Some(Receipt {
            action: "recover",
            mount: Some(id),
            item: None,
            loot: None,
            before: Some(0),
            after: Some(i32::from(hp)),
        }),
    })
}

async fn consume(
    tx: &Transaction<'_>,
    req: &Request,
    slot: u8,
    mount: u64,
    (human_cooling, mount_cooling): (bool, bool),
) -> Result<Judged, StorageError> {
    let who = req.character;
    let row = tx
        .query_opt(
            // The position in the field inventory's list, which lists every slot in order.
            "SELECT item_id, quantity - reserved_qty FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1
             ORDER BY slot_index OFFSET $2 LIMIT 1",
            &[&who, &i64::from(slot)],
        )
        .await
        .map_err(statement_failure)?;
    let Some((item, free)) = row.map(|r| (r.get::<_, String>(0), r.get::<_, i32>(1))) else {
        return Ok(refused(LifeResult::NotOwned));
    };
    let Some(def) = req
        .hunting
        .catalog
        .items
        .get(&item)
        .filter(|d| d.category == ItemCategory::Consumable && d.heal_amount > 0)
    else {
        return Ok(refused(LifeResult::WrongTarget));
    };
    let on_mount = mount != 0;
    if free < 1 {
        return Ok(refused(LifeResult::NotOwned));
    }
    if (def.heal_target == HealTarget::Mount) != on_mount {
        return Ok(refused(LifeResult::WrongTarget));
    }
    if req.in_combat {
        return Ok(refused(LifeResult::InCombat));
    }
    if (on_mount && mount_cooling) || (!on_mount && human_cooling) {
        return Ok(refused(LifeResult::Cooldown));
    }
    let target = if on_mount {
        let id = i64::try_from(mount).map_err(|_| StorageError::RejectedOperation)?;
        match dinosaur(tx, who, id).await? {
            None => return Ok(refused(LifeResult::NotOwned)),
            Some((true, _)) => return Ok(refused(LifeResult::Recovering)),
            Some((false, _)) => Some(id),
        }
    } else {
        None
    };
    if req.target_hp >= req.target_max {
        return Ok(refused(LifeResult::NotNeeded));
    }
    if !goods::apply(tx, who, &[(item.as_str(), -1)]).await? {
        return Ok(refused(LifeResult::NotOwned));
    }
    let column = if on_mount {
        "mount_ready_at"
    } else {
        "human_ready_at"
    };
    tx.execute(
        &format!(
            "UPDATE tbg_origins.character_life
             SET {column} = clock_timestamp() + interval '{HEALING_COOLDOWN_S} seconds'
             WHERE world_id = 1 AND character_id = $1"
        ),
        &[&who],
    )
    .await
    .map_err(statement_failure)?;
    let amount = u16::try_from(def.heal_amount).unwrap_or(u16::MAX);
    let after = req.target_hp.saturating_add(amount).min(req.target_max);
    Ok(Judged {
        result: LifeResult::Applied,
        effect: Effect::Heal {
            mount: on_mount.then_some(mount),
            amount,
        },
        receipt: Some(Receipt {
            action: "consume",
            mount: target,
            item: Some(item),
            loot: None,
            before: Some(i32::from(req.target_hp)),
            after: Some(i32::from(after)),
        }),
    })
}
