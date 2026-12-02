//! Durable PostgreSQL persistence for accounts, sessions, recovery tokens, mutes, and characters (`BE014`, `BE25` F3).

use tokio_postgres::{GenericClient, Transaction};

use crate::accounts::{AccountRole, AccountStatus, AuthenticatedSession};
use crate::error::{BackendError, BackendResult};
use crate::ids::{
    AccountId, CharacterId, OperationId, SessionGeneration, SessionId, TimestampMs, Uuid128,
    WorldId,
};
use crate::transactions::fingerprint_payload;

use super::fencing::append_admin_audit;
use super::receipts::{DurableReceiptCheck, check_durable_receipt, record_durable_receipt};
use super::{i64_id, map_pg_err, u64_id};

/// Account row fetched from `tbg_origins.accounts`.
#[derive(Debug, Clone)]
pub struct PgAccountRow {
    pub account_id: AccountId,
    pub username: String,
    pub email: Option<String>,
    pub password_hash: String,
    pub role: AccountRole,
    pub status: AccountStatus,
    pub session_generation: SessionGeneration,
}

fn parse_role(s: &str) -> AccountRole {
    match s {
        "Admin" => AccountRole::Admin,
        "Moderator" => AccountRole::Moderator,
        _ => AccountRole::Player,
    }
}

fn parse_status(s: &str) -> AccountStatus {
    match s {
        "Suspended" => AccountStatus::Suspended,
        _ => AccountStatus::Active,
    }
}

/// Inserts a new `Player` account (hash computed off-lock by `Argon2Pool`).
pub async fn insert_account(
    tx: &Transaction<'_>,
    username: &str,
    email: Option<&str>,
    password_hash: &str,
) -> BackendResult<AccountId> {
    let row = tx
        .query_one(
            "INSERT INTO tbg_origins.accounts (username, email, password_hash)
             VALUES ($1, $2, $3)
             RETURNING account_id",
            &[&username, &email, &password_hash],
        )
        .await
        .map_err(|e| map_pg_err("insert account", e))?;
    u64_id(row.get(0), "account_id")
}

/// Looks up an account by case-insensitive username.
pub async fn find_account_by_username(
    client: &(impl GenericClient + Sync),
    username: &str,
) -> BackendResult<Option<PgAccountRow>> {
    let row = client
        .query_opt(
            "SELECT account_id, username, email, password_hash, role, status, session_generation
             FROM tbg_origins.accounts
             WHERE lower(username) = lower($1)",
            &[&username],
        )
        .await
        .map_err(|e| map_pg_err("find account by username", e))?;
    row.map(decode_account_row).transpose()
}

/// Looks up an account by `account_id`.
pub async fn find_account_by_id(
    client: &(impl GenericClient + Sync),
    account_id: AccountId,
) -> BackendResult<Option<PgAccountRow>> {
    let id = i64_id(account_id, "account_id")?;
    let row = client
        .query_opt(
            "SELECT account_id, username, email, password_hash, role, status, session_generation
             FROM tbg_origins.accounts
             WHERE account_id = $1",
            &[&id],
        )
        .await
        .map_err(|e| map_pg_err("find account by id", e))?;
    row.map(decode_account_row).transpose()
}

fn decode_account_row(row: tokio_postgres::Row) -> BackendResult<PgAccountRow> {
    let role_str: String = row.get(4);
    let status_str: String = row.get(5);
    Ok(PgAccountRow {
        account_id: u64_id(row.get(0), "account_id")?,
        username: row.get(1),
        email: row.get(2),
        password_hash: row.get(3),
        role: parse_role(&role_str),
        status: parse_status(&status_str),
        session_generation: u64_id(row.get(6), "session_generation")?,
    })
}

/// Advances `accounts.session_generation`, revokes prior sessions, and inserts one live session (`BE014-I01`).
pub async fn create_session_with_takeover(
    tx: &Transaction<'_>,
    account_id: AccountId,
    token_hash: [u8; 32],
    refresh_hash: [u8; 32],
    ttl_ms: u64,
) -> BackendResult<(SessionId, SessionGeneration)> {
    let id = i64_id(account_id, "account_id")?;
    let ttl = i64_id(ttl_ms, "ttl_ms")?;
    let row = tx
        .query_one(
            "UPDATE tbg_origins.accounts
             SET session_generation = session_generation + 1,
                 failed_login_count = 0,
                 updated_at = clock_timestamp()
             WHERE account_id = $1 AND status = 'Active'
             RETURNING session_generation",
            &[&id],
        )
        .await
        .map_err(|e| map_pg_err("bump session_generation", e))?;
    let generation = u64_id(row.get(0), "session_generation")?;

    tx.execute(
        "UPDATE tbg_origins.account_sessions
         SET revoked_at = clock_timestamp()
         WHERE account_id = $1 AND revoked_at IS NULL",
        &[&id],
    )
    .await
    .map_err(|e| map_pg_err("revoke prior sessions", e))?;

    let session_id = Uuid128::random_v4()?;
    let sid_str = session_id.to_hyphenated();
    let gen_i64 = i64_id(generation, "session_generation")?;
    tx.execute(
        "INSERT INTO tbg_origins.account_sessions
             (session_id, account_id, token_hash, refresh_token_hash,
              session_generation, chain_started_at, issued_at, expires_at)
         VALUES ($1::text::uuid, $2, $3, $4, $5, clock_timestamp(), clock_timestamp(),
                 clock_timestamp() + ($6::bigint * interval '1 millisecond'))",
        &[
            &sid_str,
            &id,
            &token_hash.as_slice(),
            &refresh_hash.as_slice(),
            &gen_i64,
            &ttl,
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert account_session", e))?;
    Ok((session_id, generation))
}

/// Verifies a bearer access token hash and optional command `session_generation` against PostgreSQL.
pub async fn authenticate_session(
    client: &(impl GenericClient + Sync),
    token_hash: [u8; 32],
    expected_gen: Option<SessionGeneration>,
) -> BackendResult<AuthenticatedSession> {
    let row = client
        .query_opt(
            "SELECT s.account_id, s.session_generation,
                    s.revoked_at IS NOT NULL AS revoked,
                    s.expires_at <= clock_timestamp() AS expired,
                    a.role, a.status, a.session_generation,
                    (SELECT ac.character_id FROM tbg_origins.account_characters ac
                     WHERE ac.account_id = s.account_id
                     ORDER BY ac.character_id ASC LIMIT 1) AS active_character_id
             FROM tbg_origins.account_sessions s
             JOIN tbg_origins.accounts a ON a.account_id = s.account_id
             WHERE s.token_hash = $1",
            &[&token_hash.as_slice()],
        )
        .await
        .map_err(|e| map_pg_err("authenticate session", e))?
        .ok_or_else(|| BackendError::Unauthorized("unknown session".into()))?;

    let account_id = u64_id(row.get(0), "account_id")?;
    let sess_gen = u64_id(row.get(1), "session_generation")?;
    let revoked: bool = row.get(2);
    let expired: bool = row.get(3);
    let role_str: String = row.get(4);
    let status_str: String = row.get(5);
    let current_gen = u64_id(row.get(6), "account session_generation")?;
    let active_opt: Option<i64> = row.get(7);
    let active_character_id = active_opt
        .map(|v| u64_id(v, "active_character_id"))
        .transpose()?;

    if parse_status(&status_str) == AccountStatus::Suspended {
        return Err(BackendError::AccountSuspended("account suspended".into()));
    }
    if sess_gen != current_gen {
        return Err(BackendError::SessionSuperseded {
            expected: current_gen,
            provided: sess_gen,
        });
    }
    if let Some(provided) = expected_gen
        && provided != current_gen
    {
        return Err(BackendError::SessionSuperseded {
            expected: current_gen,
            provided,
        });
    }
    if revoked {
        return Err(BackendError::Unauthorized("session revoked".into()));
    }
    if expired {
        return Err(BackendError::Expired("session expired".into()));
    }
    Ok(AuthenticatedSession {
        account_id,
        role: parse_role(&role_str),
        session_generation: current_gen,
        active_character_id,
    })
}

/// Rotates a refresh token; presenting an already-revoked refresh token revokes the entire chain (`BE014`).
pub async fn rotate_refresh_session(
    tx: &Transaction<'_>,
    old_refresh_hash: [u8; 32],
    new_token_hash: [u8; 32],
    new_refresh_hash: [u8; 32],
    ttl_ms: u64,
    max_chain_ms: u64,
) -> BackendResult<(AccountId, SessionId, SessionGeneration)> {
    let row = tx
        .query_opt(
            "SELECT s.session_id::text, s.account_id, s.session_generation,
                    s.revoked_at IS NOT NULL AS revoked,
                    (s.chain_started_at + ($2::bigint * interval '1 millisecond')) <= clock_timestamp() AS chain_expired,
                    a.status, a.session_generation
             FROM tbg_origins.account_sessions s
             JOIN tbg_origins.accounts a ON a.account_id = s.account_id
             WHERE s.refresh_token_hash = $1
             FOR UPDATE OF s",
            &[&old_refresh_hash.as_slice(), &i64_id(max_chain_ms, "max_chain_ms")?],
        )
        .await
        .map_err(|e| map_pg_err("select refresh session", e))?
        .ok_or_else(|| BackendError::Unauthorized("invalid refresh token".into()))?;

    let old_sid: String = row.get(0);
    let account_id = u64_id(row.get(1), "account_id")?;
    let acct_i64 = i64_id(account_id, "account_id")?;
    let sess_gen = u64_id(row.get(2), "session_generation")?;
    let revoked: bool = row.get(3);
    let chain_expired: bool = row.get(4);
    let status_str: String = row.get(5);
    let current_gen = u64_id(row.get(6), "current_gen")?;

    if parse_status(&status_str) == AccountStatus::Suspended {
        return Err(BackendError::AccountSuspended("account suspended".into()));
    }
    if revoked {
        // Reuse of a rotated refresh token triggers full session chain revocation.
        tx.execute(
            "UPDATE tbg_origins.account_sessions SET revoked_at = clock_timestamp()
             WHERE account_id = $1 AND revoked_at IS NULL",
            &[&acct_i64],
        )
        .await
        .map_err(|e| map_pg_err("revoke compromised chain", e))?;
        return Err(BackendError::Unauthorized(
            "refresh token reuse detected; session chain revoked".into(),
        ));
    }
    if chain_expired || sess_gen != current_gen {
        return Err(BackendError::Expired(
            "refresh chain expired or superseded".into(),
        ));
    }

    tx.execute(
        "UPDATE tbg_origins.account_sessions
         SET revoked_at = clock_timestamp()
         WHERE session_id = $1::text::uuid",
        &[&old_sid],
    )
    .await
    .map_err(|e| map_pg_err("retire old session", e))?;

    let new_sid = Uuid128::random_v4()?;
    let new_sid_str = new_sid.to_hyphenated();
    let gen_i64 = i64_id(current_gen, "session_generation")?;
    let ttl_i64 = i64_id(ttl_ms, "ttl_ms")?;
    tx.execute(
        "INSERT INTO tbg_origins.account_sessions
             (session_id, account_id, token_hash, refresh_token_hash,
              session_generation, chain_started_at, issued_at, expires_at)
         SELECT $1::text::uuid, account_id, $2, $3, $4, chain_started_at, clock_timestamp(),
                clock_timestamp() + ($5::bigint * interval '1 millisecond')
         FROM tbg_origins.account_sessions
         WHERE session_id = $6::text::uuid",
        &[
            &new_sid_str,
            &new_token_hash.as_slice(),
            &new_refresh_hash.as_slice(),
            &gen_i64,
            &ttl_i64,
            &old_sid,
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert rotated session", e))?;
    Ok((account_id, new_sid, current_gen))
}

/// Inserts a hashed single-use password recovery token (replacing any unused token for `account_id`).
pub async fn insert_recovery_token(
    tx: &Transaction<'_>,
    account_id: AccountId,
    token_hash: [u8; 32],
    ttl_ms: u64,
) -> BackendResult<()> {
    let acct = i64_id(account_id, "account_id")?;
    let ttl = i64_id(ttl_ms, "ttl_ms")?;
    tx.execute(
        "DELETE FROM tbg_origins.account_recovery_tokens WHERE account_id = $1",
        &[&acct],
    )
    .await
    .map_err(|e| map_pg_err("clear old recovery token", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.account_recovery_tokens (token_hash, account_id, expires_at)
         VALUES ($1, $2, clock_timestamp() + ($3::bigint * interval '1 millisecond'))",
        &[&token_hash.as_slice(), &acct, &ttl],
    )
    .await
    .map_err(|e| map_pg_err("insert recovery token", e))?;
    Ok(())
}

/// Consumes a valid unused recovery token, stores `new_password_hash`, bumps `session_generation`,
/// and revokes all active sessions.
pub async fn consume_recovery_token(
    tx: &Transaction<'_>,
    token_hash: [u8; 32],
    new_password_hash: &str,
) -> BackendResult<AccountId> {
    let row = tx
        .query_opt(
            "SELECT account_id, used_at IS NOT NULL AS used,
                    expires_at <= clock_timestamp() AS expired
             FROM tbg_origins.account_recovery_tokens
             WHERE token_hash = $1
             FOR UPDATE",
            &[&token_hash.as_slice()],
        )
        .await
        .map_err(|e| map_pg_err("lock recovery token", e))?
        .ok_or_else(|| BackendError::Unauthorized("invalid recovery token".into()))?;
    let acct_i64: i64 = row.get(0);
    let used: bool = row.get(1);
    let expired: bool = row.get(2);
    if used || expired {
        return Err(BackendError::Expired(
            "recovery token expired or used".into(),
        ));
    }
    tx.execute(
        "UPDATE tbg_origins.account_recovery_tokens SET used_at = clock_timestamp()
         WHERE token_hash = $1",
        &[&token_hash.as_slice()],
    )
    .await
    .map_err(|e| map_pg_err("mark recovery token used", e))?;
    tx.execute(
        "UPDATE tbg_origins.accounts
         SET password_hash = $2,
             session_generation = session_generation + 1,
             updated_at = clock_timestamp()
         WHERE account_id = $1",
        &[&acct_i64, &new_password_hash],
    )
    .await
    .map_err(|e| map_pg_err("update recovered password", e))?;
    tx.execute(
        "UPDATE tbg_origins.account_sessions
         SET revoked_at = clock_timestamp()
         WHERE account_id = $1 AND revoked_at IS NULL",
        &[&acct_i64],
    )
    .await
    .map_err(|e| map_pg_err("revoke sessions on recovery", e))?;
    u64_id(acct_i64, "account_id")
}

/// Suspends or reinstates an account durably, revoking live sessions when suspended.
pub async fn set_account_suspension(
    tx: &Transaction<'_>,
    account_id: AccountId,
    suspended: bool,
    reason: Option<&str>,
) -> BackendResult<()> {
    let acct = i64_id(account_id, "account_id")?;
    let status = if suspended { "Suspended" } else { "Active" };
    let updated = if suspended {
        tx.execute(
            "UPDATE tbg_origins.accounts
             SET status = $2, suspension_reason = $3,
                 session_generation = session_generation + 1, updated_at = clock_timestamp()
             WHERE account_id = $1",
            &[&acct, &status, &reason],
        )
        .await
    } else {
        tx.execute(
            "UPDATE tbg_origins.accounts
             SET status = $2, suspension_reason = NULL, updated_at = clock_timestamp()
             WHERE account_id = $1",
            &[&acct, &status],
        )
        .await
    }
    .map_err(|e| map_pg_err("update account suspension", e))?;
    if updated != 1 {
        return Err(BackendError::NotFound(format!("account {account_id}")));
    }
    if suspended {
        tx.execute(
            "UPDATE tbg_origins.account_sessions
             SET revoked_at = clock_timestamp()
             WHERE account_id = $1 AND revoked_at IS NULL",
            &[&acct],
        )
        .await
        .map_err(|e| map_pg_err("revoke suspended sessions", e))?;
    }
    Ok(())
}

/// Upserts a durable chat mute in `tbg_origins.account_mutes` (`1006`).
pub async fn upsert_account_mute(
    tx: &Transaction<'_>,
    account_id: AccountId,
    duration_ms: u64,
    reason: &str,
) -> BackendResult<()> {
    let acct = i64_id(account_id, "account_id")?;
    let dur = i64_id(duration_ms, "duration_ms")?;
    tx.execute(
        "INSERT INTO tbg_origins.account_mutes (account_id, muted_until, reason, updated_at)
         VALUES ($1, clock_timestamp() + ($2::bigint * interval '1 millisecond'), $3, clock_timestamp())
         ON CONFLICT (account_id) DO UPDATE
           SET muted_until = EXCLUDED.muted_until,
               reason = EXCLUDED.reason,
               updated_at = clock_timestamp()",
        &[&acct, &dur, &reason],
    )
    .await
    .map_err(|e| map_pg_err("upsert account_mutes", e))?;
    Ok(())
}

/// Creates a persistent character across preview (`characters`, `character_locations`,
/// `character_balances`) and backend (`account_characters`, `character_progression`,
/// `character_mounts`, `wallet_accounts`) tables in a single idempotent transaction.
#[allow(clippy::too_many_arguments)]
pub async fn create_character_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    account_id: AccountId,
    display_name: &str,
    region_content_id: &str,
    mount_content_id: &str,
    starter_mount_species: &str,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<CharacterId> {
    let actor = format!("acct:{account_id}");
    let fp = fingerprint_payload(
        "create_character",
        &(world_id, account_id, display_name, region_content_id),
    )?;
    if let DurableReceiptCheck::Replay(json) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return serde_json::from_str(&json).map_err(|e| {
            BackendError::InvalidState(format!("decode create_character replay: {e}"))
        });
    }

    let world = i64_id(world_id, "world_id")?;
    let acct = i64_id(account_id, "account_id")?;
    let region_row = tx
        .query_opt(
            "SELECT region_id FROM tbg_origins.regions
             WHERE world_id = $1 AND region_content_id = $2",
            &[&world, &region_content_id],
        )
        .await
        .map_err(|e| map_pg_err("lookup region", e))?
        .ok_or_else(|| BackendError::NotFound(format!("region {region_content_id}")))?;
    let region_id: i64 = region_row.get(0);

    let char_row = tx
        .query_one(
            "INSERT INTO tbg_origins.characters (world_id, mount_content_id)
             VALUES ($1, $2) RETURNING character_id",
            &[&world, &mount_content_id],
        )
        .await
        .map_err(|e| map_pg_err("insert character", e))?;
    let char_i64: i64 = char_row.get(0);
    let character_id = u64_id(char_i64, "character_id")?;

    tx.execute(
        "INSERT INTO tbg_origins.character_locations
             (world_id, character_id, region_id, x_cm, z_cm, character_revision)
         VALUES ($1, $2, $3, 0, 0, 1)",
        &[&world, &char_i64, &region_id],
    )
    .await
    .map_err(|e| map_pg_err("insert character_locations", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.character_balances
             (world_id, character_id, currency_key, balance, economy_revision)
         VALUES ($1, $2, 'reward_token', 0, 1)",
        &[&world, &char_i64],
    )
    .await
    .map_err(|e| map_pg_err("insert character_balances", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.account_characters
             (account_id, world_id, character_id, display_name)
         VALUES ($1, $2, $3, $4)",
        &[&acct, &world, &char_i64, &display_name],
    )
    .await
    .map_err(|e| map_pg_err("insert account_characters", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.character_progression
             (world_id, character_id, level, xp, active_mount_id, respawn_region_content_id)
         VALUES ($1, $2, 1, 0, $3, $4)",
        &[
            &world,
            &char_i64,
            &starter_mount_species,
            &region_content_id,
        ],
    )
    .await
    .map_err(|e| map_pg_err("insert character_progression", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.character_mounts
             (world_id, character_id, mount_id, species_id, evolution_stage, mount_xp)
         VALUES ($1, $2, $3, $3, 0, 0)",
        &[&world, &char_i64, &starter_mount_species],
    )
    .await
    .map_err(|e| map_pg_err("insert character_mounts", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.wallet_accounts
             (world_id, character_id, currency_key, available, reserved, economy_revision)
         VALUES ($1, $2, 'reward_token', 0, 0, 1)",
        &[&world, &char_i64],
    )
    .await
    .map_err(|e| map_pg_err("insert wallet_accounts", e))?;

    record_durable_receipt(
        tx,
        operation_id,
        &actor,
        "create_character",
        fp,
        &character_id,
    )
    .await?;
    Ok(character_id)
}

/// Single-use, audited preview character claim in PostgreSQL (`BE25` Decision 4).
pub async fn claim_preview_character_tx(
    tx: &Transaction<'_>,
    world_id: WorldId,
    account_id: AccountId,
    dev_credential_digest: [u8; 32],
    display_name: &str,
    starter_mount_species: &str,
    operation_id: OperationId,
    now_ms: TimestampMs,
) -> BackendResult<CharacterId> {
    let actor = format!("acct:{account_id}");
    let fp = fingerprint_payload(
        "claim_preview_character",
        &(world_id, account_id, dev_credential_digest),
    )?;
    if let DurableReceiptCheck::Replay(json) =
        check_durable_receipt(tx, &actor, operation_id, fp, now_ms).await?
    {
        return serde_json::from_str(&json)
            .map_err(|e| BackendError::InvalidState(format!("decode claim replay: {e}")));
    }

    let world = i64_id(world_id, "world_id")?;
    let acct = i64_id(account_id, "account_id")?;
    let cred = tx
        .query_opt(
            "SELECT world_id, character_id, revoked_at IS NOT NULL AS revoked,
                    expires_at <= clock_timestamp() AS expired
             FROM tbg_origins.dev_credentials
             WHERE token_digest = $1
             FOR UPDATE",
            &[&dev_credential_digest.as_slice()],
        )
        .await
        .map_err(|e| map_pg_err("lock dev_credentials", e))?
        .ok_or_else(|| BackendError::Unauthorized("invalid preview dev credential".into()))?;
    let cred_world: i64 = cred.get(0);
    let char_i64: i64 = cred.get(1);
    let revoked: bool = cred.get(2);
    let expired: bool = cred.get(3);
    if cred_world != world || revoked || expired {
        return Err(BackendError::Expired(
            "preview dev credential expired or already used".into(),
        ));
    }

    let already_owned = tx
        .query_opt(
            "SELECT account_id FROM tbg_origins.account_characters
             WHERE world_id = $1 AND character_id = $2",
            &[&world, &char_i64],
        )
        .await
        .map_err(|e| map_pg_err("check preview character ownership", e))?;
    if already_owned.is_some() {
        return Err(BackendError::AlreadyExists(
            "preview character already claimed".into(),
        ));
    }

    tx.execute(
        "UPDATE tbg_origins.dev_credentials
         SET revoked_at = GREATEST(clock_timestamp(), issued_at)
         WHERE token_digest = $1",
        &[&dev_credential_digest.as_slice()],
    )
    .await
    .map_err(|e| map_pg_err("revoke claimed dev_credential", e))?;

    tx.execute(
        "INSERT INTO tbg_origins.account_characters
             (account_id, world_id, character_id, display_name)
         VALUES ($1, $2, $3, $4)",
        &[&acct, &world, &char_i64, &display_name],
    )
    .await
    .map_err(|e| map_pg_err("link claimed preview character", e))?;

    // Ensure progression, mount, and wallet exist if cutover has not yet run on this character.
    tx.execute(
        "INSERT INTO tbg_origins.character_progression
             (world_id, character_id, level, xp, active_mount_id, respawn_region_content_id)
         SELECT $1, $2, 1, COALESCE(l.experience, 0), $3, 'capital'
         FROM tbg_origins.character_locations l
         WHERE l.world_id = $1 AND l.character_id = $2
         ON CONFLICT (world_id, character_id) DO NOTHING",
        &[&world, &char_i64, &starter_mount_species],
    )
    .await
    .map_err(|e| map_pg_err("ensure progression on preview claim", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.character_mounts
             (world_id, character_id, mount_id, species_id, evolution_stage, mount_xp)
         VALUES ($1, $2, $3, $3, 0, 0)
         ON CONFLICT (world_id, character_id, mount_id) DO NOTHING",
        &[&world, &char_i64, &starter_mount_species],
    )
    .await
    .map_err(|e| map_pg_err("ensure mount on preview claim", e))?;
    tx.execute(
        "INSERT INTO tbg_origins.wallet_accounts
             (world_id, character_id, currency_key, available, reserved, economy_revision)
         VALUES ($1, $2, 'reward_token', 0, 0, 1)
         ON CONFLICT (world_id, character_id, currency_key) DO NOTHING",
        &[&world, &char_i64],
    )
    .await
    .map_err(|e| map_pg_err("ensure wallet on preview claim", e))?;

    let character_id = u64_id(char_i64, "character_id")?;
    let after = serde_json::json!({
        "owner_account_id": account_id,
        "character_id": character_id,
    })
    .to_string();
    append_admin_audit(
        tx,
        &actor,
        AccountRole::Moderator,
        "claim_preview_character",
        &format!("char:{character_id}"),
        "single-use preview character claim via dev credential",
        operation_id,
        r#"{"owner_account_id":null}"#,
        &after,
    )
    .await?;
    record_durable_receipt(
        tx,
        operation_id,
        &actor,
        "claim_preview_character",
        fp,
        &character_id,
    )
    .await?;
    Ok(character_id)
}
