//! Validate clan branding and settle the configurable creation fee with the shared wallet ledger.

use tbg_world_backend::ids::Uuid128;
use tokio_postgres::Transaction;

use super::model::{Change, Scope, Status};
use crate::persistence::{
    StorageError, Wallet,
    exp_commerce::{lock_wallet, post_wallet},
    statement_failure,
};

struct Rules {
    min_name: usize,
    max_name: usize,
    min_tag: usize,
    max_tag: usize,
    member_limit: i16,
    fee: i64,
}

async fn rules(tx: &Transaction<'_>, world: i64) -> Result<Rules, StorageError> {
    let row = tx
        .query_one(
            "SELECT min_name_length, max_name_length, min_tag_length, max_tag_length,
                    member_limit, creation_fee
             FROM tbg_origins.guild_rules WHERE world_id = $1",
            &[&world],
        )
        .await
        .map_err(statement_failure)?;
    Ok(Rules {
        min_name: row.get::<_, i16>(0) as usize,
        max_name: row.get::<_, i16>(1) as usize,
        min_tag: row.get::<_, i16>(2) as usize,
        max_tag: row.get::<_, i16>(3) as usize,
        member_limit: row.get(4),
        fee: row.get(5),
    })
}

fn impersonates_staff(value: &str) -> bool {
    value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "admin" | "administrator" | "moderator" | "staff" | "gm" | "tbg"
            )
        })
}

fn name(value: &str, rules: &Rules) -> Option<String> {
    if value.len() > 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" '-".contains(&b))
    {
        return None;
    }
    let normalized = value
        .split(' ')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let valid = (rules.min_name..=rules.max_name).contains(&normalized.len())
        && normalized.starts_with(|c: char| c.is_ascii_alphanumeric())
        && normalized.ends_with(|c: char| c.is_ascii_alphanumeric())
        && !impersonates_staff(&normalized);
    valid.then_some(normalized)
}

fn tag(value: &str, rules: &Rules) -> Option<String> {
    let value = value.trim_matches(' ');
    let valid = (rules.min_tag..=rules.max_tag).contains(&value.len())
        && value.bytes().all(|b| b.is_ascii_alphanumeric())
        && !impersonates_staff(value);
    valid.then(|| value.to_ascii_uppercase())
}

fn profile(description: &str, emblem: &str) -> bool {
    let invisible = |c: char| match c {
        '\u{061c}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{feff}' => true,
        _ => c.is_control(),
    };
    let escaped = description
        .bytes()
        .filter(|byte| matches!(*byte, b'"' | b'\\'))
        .count();
    description.len() <= 140
        && description.len() + escaped <= 220
        && !description.chars().any(invisible)
        && (1..=16).contains(&emblem.len())
        && emblem.starts_with(|c: char| c.is_ascii_lowercase())
        && emblem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}

async fn lock_tag(tx: &Transaction<'_>, world: i64, tag: &str) -> Result<(), StorageError> {
    let key = format!("tbg-exp-clan-tag:{world}:{tag}");
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&key],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

pub(super) async fn create(
    tx: &Transaction<'_>,
    scope: Scope,
    operation: Uuid128,
    change: &Change,
) -> Result<(Status, Option<String>), StorageError> {
    let Change::Create {
        name: raw_name,
        tag: raw_tag,
        description,
        emblem,
        applications,
    } = change
    else {
        return Err(StorageError::Incompatible);
    };
    let rules = rules(tx, scope.world).await?;
    let (Some(name), Some(tag)) = (name(raw_name, &rules), tag(raw_tag, &rules)) else {
        return Ok((Status::Invalid, None));
    };
    if !profile(description, emblem) {
        return Ok((Status::Invalid, None));
    }
    if super::change::membership(tx, scope.world, scope.actor)
        .await?
        .is_some()
    {
        return Ok((Status::AlreadyMember, None));
    }

    lock_tag(tx, scope.world, &tag).await?;
    let wallet = if rules.fee == 0 {
        None
    } else {
        // This preview wallet lane is scoped to the first logical world.
        if scope.world != 1 {
            return Err(StorageError::Incompatible);
        }
        let character = u64::try_from(scope.actor).map_err(|_| StorageError::Incompatible)?;
        let wallet = lock_wallet(tx, character).await?;
        if wallet.available < rules.fee {
            return Ok((Status::InsufficientFunds, None));
        }
        Some(wallet)
    };
    let id = Uuid128::random_v4()
        .map_err(|_| StorageError::Unavailable)?
        .to_hyphenated();
    let inserted = tx
        .execute(
            "INSERT INTO tbg_origins.guilds (
                guild_id, world_id, name, tag, founder_id, leader_id, description, emblem,
                applications_open, member_limit
             ) VALUES ($1::text::uuid, $2, $3, $4, $5, $5, $6, $7, $8, $9)
             ON CONFLICT DO NOTHING",
            &[
                &id,
                &scope.world,
                &name,
                &tag,
                &scope.actor,
                description,
                emblem,
                applications,
                &rules.member_limit,
            ],
        )
        .await
        .map_err(statement_failure)?;
    if inserted == 0 {
        return Ok((Status::Conflict, None));
    }
    tx.execute(
        "INSERT INTO tbg_origins.guild_members (guild_id, world_id, character_id, role)
         VALUES ($1::text::uuid, $2, $3, 'Leader')",
        &[&id, &scope.world, &scope.actor],
    )
    .await
    .map_err(statement_failure)?;
    super::tickets::revoke_all(tx, scope.world, scope.actor).await?;
    if let Some(wallet) = wallet {
        post_wallet(tx, operation, "clan_creation", wallet, -rules.fee).await?;
    }
    Ok((Status::Ok, Some(id)))
}

pub(super) async fn settings(
    tx: &Transaction<'_>,
    scope: Scope,
    clan: &str,
    change: &Change,
) -> Result<Status, StorageError> {
    let Change::Settings {
        tag: raw_tag,
        description,
        emblem,
        applications,
    } = change
    else {
        return Err(StorageError::Incompatible);
    };
    if !profile(description, emblem) {
        return Ok(Status::Invalid);
    }

    let assigned = if let Some(raw_tag) = raw_tag {
        let rules = rules(tx, scope.world).await?;
        let Some(tag) = tag(raw_tag, &rules) else {
            return Ok(Status::Invalid);
        };
        lock_tag(tx, scope.world, &tag).await?;
        let available: bool = tx
            .query_one(
                "SELECT NOT EXISTS (SELECT FROM tbg_origins.guilds
                   WHERE world_id = $1 AND tag = $2 AND guild_id <> $3::text::uuid)",
                &[&scope.world, &tag, &clan],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        if !available {
            return Ok(Status::Conflict);
        }
        Some(tag)
    } else {
        None
    };
    let changed = tx
        .execute(
            "UPDATE tbg_origins.guilds SET description = $3, emblem = $4,
                    applications_open = $5, tag = COALESCE($6, tag)
             WHERE world_id = $1 AND guild_id = $2::text::uuid
               AND (tag IS NULL OR $6 IS NULL OR tag = $6)",
            &[
                &scope.world,
                &clan,
                description,
                emblem,
                applications,
                &assigned,
            ],
        )
        .await
        .map_err(statement_failure)?;
    Ok(if changed == 1 {
        Status::Ok
    } else {
        Status::Conflict
    })
}

pub(super) async fn wallet_projection(
    tx: &Transaction<'_>,
    scope: Scope,
) -> Result<Option<Wallet>, StorageError> {
    let row = tx
        .query_opt(
            "SELECT available AS balance, economy_revision FROM tbg_origins.wallet_accounts
             WHERE world_id = $1 AND character_id = $2 AND currency_key = 'reward_token'",
            &[&scope.world, &scope.actor],
        )
        .await
        .map_err(statement_failure)?;
    row.as_ref()
        .map(crate::persistence::reward::read_wallet)
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::{Rules, name, profile, tag};

    #[test]
    fn c019_i04_branding_is_bounded_and_rejects_control_and_reserved_identity() {
        let rules = Rules {
            min_name: 3,
            max_name: 32,
            min_tag: 2,
            max_tag: 5,
            member_limit: 30,
            fee: 0,
        };
        assert_eq!(
            name(" Forest  Guard ", &rules).as_deref(),
            Some("Forest Guard")
        );
        assert_eq!(tag("fg", &rules).as_deref(), Some("FG"));
        assert!(name("Forest\nGuard", &rules).is_none());
        assert!(name("TBG - Staff", &rules).is_none());
        assert!(tag("Admin", &rules).is_none());
        assert!(!profile("Visible\u{202e}Spoof", "default"));
        assert!(profile("Guardiões da floresta", "forest_guard"));
    }
}
