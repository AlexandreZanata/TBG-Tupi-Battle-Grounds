//! Reservations hold spendable coins for one operation. Reserved coins stay in the owner's
//! account (the ledger counts `available + reserved`), so reserving and releasing post no
//! entries; capturing pays the recipient with one balanced transaction.

use tokio_postgres::Transaction;

use super::{
    Coins, Operation, Outcome, Positions, begin, character_ref, lock_pair, lock_wallet, post,
    replayed, shift, store_wallet,
};
use crate::error::{BackendError, BackendResult};
use crate::ids::Uuid128;
use crate::pg_store::map_pg_err;

/// Who receives captured coins.
#[derive(Clone, Copy, Debug)]
pub enum Recipient<'a> {
    Character(i64),
    Burn(&'a str),
    FeeSink(&'a str),
}

/// Hold coins; the reservation id is the operation id, so a retry finds the same hold.
pub async fn reserve(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    owner: i64,
    amount: Coins,
    purpose: &str,
    expires_in_seconds: i64,
) -> BackendResult<Outcome> {
    let existing = tx
        .query_opt(
            "SELECT 1 FROM tbg_origins.resource_reservations WHERE reservation_id = $1::text::uuid",
            &[&operation.id.to_hyphenated()],
        )
        .await
        .map_err(|e| map_pg_err("check reservation", e))?;
    if existing.is_some() {
        return Ok(Outcome::Replayed);
    }
    let before = lock_wallet(tx, operation.world, owner).await?;
    let available = shift(before.available, -amount.get())?;
    let reserved = shift(before.reserved, amount.get())?;
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.resource_reservations (reservation_id, world_id, character_id,
                kind, reserved_tokens, state, expires_at, operation_id)
             VALUES ($1::text::uuid, $2, $3, $4, $5, 'Active',
                     clock_timestamp() + make_interval(secs => $6), $1::text::uuid)
             ON CONFLICT (reservation_id) DO NOTHING",
            &[
                &operation.id.to_hyphenated(),
                &operation.world,
                &owner,
                &purpose,
                &amount.get(),
                &(expires_in_seconds as f64),
            ],
        )
        .await
        .map_err(|e| map_pg_err("reserve", e))?;
    if inserted == 0 {
        return Ok(Outcome::Replayed);
    }
    let revision = store_wallet(tx, operation.world, owner, available, reserved).await?;
    Ok(Outcome::Applied {
        before,
        after: Positions {
            available,
            reserved,
            revision,
            ..before
        },
    })
}

/// Lock an active reservation; a settled one reports its final state instead.
async fn lock_active(
    tx: &Transaction<'_>,
    world: i64,
    reservation: Uuid128,
) -> BackendResult<Result<(i64, i64), String>> {
    let row = tx
        .query_opt(
            "SELECT character_id, reserved_tokens, state FROM tbg_origins.resource_reservations
             WHERE reservation_id = $1::text::uuid AND world_id = $2 FOR UPDATE",
            &[&reservation.to_hyphenated(), &world],
        )
        .await
        .map_err(|e| map_pg_err("lock reservation", e))?
        .ok_or_else(|| BackendError::NotFound("reservation".into()))?;
    let state: String = row.get(2);
    Ok(if state == "Active" {
        Ok((row.get(0), row.get(1)))
    } else {
        Err(state)
    })
}

async fn settle_state(
    tx: &Transaction<'_>,
    reservation: Uuid128,
    state: &str,
) -> BackendResult<()> {
    tx.execute(
        "UPDATE tbg_origins.resource_reservations SET state = $2
         WHERE reservation_id = $1::text::uuid",
        &[&reservation.to_hyphenated(), &state],
    )
    .await
    .map_err(|e| map_pg_err("settle reservation", e))?;
    Ok(())
}

/// Return held coins to spendable. Releasing twice changes nothing.
pub async fn release(
    tx: &Transaction<'_>,
    world: i64,
    reservation: Uuid128,
) -> BackendResult<Outcome> {
    let (owner, amount) = match lock_active(tx, world, reservation).await? {
        Ok(active) => active,
        Err(state) if state == "Released" || state == "Expired" => return Ok(Outcome::Replayed),
        Err(state) => {
            return Err(BackendError::InvalidState(format!(
                "reservation is {state}"
            )));
        }
    };
    let before = lock_wallet(tx, world, owner).await?;
    let available = shift(before.available, amount)?;
    let reserved = shift(before.reserved, -amount)?;
    let revision = store_wallet(tx, world, owner, available, reserved).await?;
    settle_state(tx, reservation, "Released").await?;
    Ok(Outcome::Applied {
        before,
        after: Positions {
            available,
            reserved,
            revision,
            ..before
        },
    })
}

/// Pay the held coins to their recipient, exactly once.
pub async fn capture(
    tx: &Transaction<'_>,
    operation: Operation<'_>,
    reservation: Uuid128,
    recipient: Recipient<'_>,
) -> BackendResult<Outcome> {
    let (owner, amount) = match lock_active(tx, operation.world, reservation).await? {
        Ok(active) => active,
        Err(state) if state == "Captured" => return Ok(Outcome::Replayed),
        Err(state) => {
            return Err(BackendError::InvalidState(format!(
                "reservation is {state}"
            )));
        }
    };
    if replayed(tx, &operation).await? {
        return Ok(Outcome::Replayed);
    }
    let (before, payee) = match recipient {
        Recipient::Character(to) if to == owner => {
            return Err(BackendError::SelfActionForbidden("capture to owner".into()));
        }
        Recipient::Character(to) => {
            let (owner_wallet, payee) = lock_pair(tx, operation.world, owner, to).await?;
            (owner_wallet, Some((to, payee)))
        }
        _ => (lock_wallet(tx, operation.world, owner).await?, None),
    };
    let reserved = shift(before.reserved, -amount)?;
    let received = match payee {
        Some((_, wallet)) => Some(shift(wallet.available, amount)?),
        None => None,
    };
    let Some(tx_id) = begin(tx, &operation).await? else {
        return Ok(Outcome::Replayed);
    };
    let account = match recipient {
        Recipient::Character(to) => ("Character", character_ref(to)),
        Recipient::Burn(reason) => ("SystemBurn", format!("burn:{reason}")),
        Recipient::FeeSink(purpose) => ("SystemFeeSink", format!("fee:{purpose}")),
    };
    post(
        tx,
        &tx_id,
        &[
            ("Character", character_ref(owner), -amount),
            (account.0, account.1, amount),
        ],
    )
    .await?;
    let revision = store_wallet(tx, operation.world, owner, before.available, reserved).await?;
    if let (Some((to, wallet)), Some(received)) = (payee, received) {
        store_wallet(tx, operation.world, to, received, wallet.reserved).await?;
    }
    settle_state(tx, reservation, "Captured").await?;
    Ok(Outcome::Applied {
        before,
        after: Positions {
            reserved,
            revision,
            ..before
        },
    })
}

/// Expire overdue reservations (bounded batch), returning their coins to spendable.
pub async fn expire(tx: &Transaction<'_>, world: i64, limit: i64) -> BackendResult<usize> {
    let rows = tx
        .query(
            "SELECT reservation_id::text FROM tbg_origins.resource_reservations
             WHERE world_id = $1 AND state = 'Active' AND expires_at < clock_timestamp()
             ORDER BY expires_at LIMIT $2 FOR UPDATE SKIP LOCKED",
            &[&world, &limit],
        )
        .await
        .map_err(|e| map_pg_err("find expired reservations", e))?;
    for row in &rows {
        let id = Uuid128::parse_hyphenated(row.get::<_, &str>(0))?;
        if let Outcome::Applied { .. } = release(tx, world, id).await? {
            settle_state(tx, id, "Expired").await?;
        }
    }
    Ok(rows.len())
}
