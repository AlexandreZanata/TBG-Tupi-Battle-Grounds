//! Durable credential and character operations on the reserved identity workers.

use std::time::SystemTime;

use sha2::{Digest, Sha256};
use tbg_world_backend::pg_store::monetary;
use tbg_world_core::{CharacterId, CharacterRevision, PlayerIdentity, Position, RegionId, WorldId};
use tokio_postgres::{Client, Row, Transaction};

use super::schema::CatalogBinding;
use super::{StorageError, Wallet, commit_failure, reward::read_wallet};

pub type CredentialDigest = [u8; 32];

pub fn credential_digest(token: &[u8; 32]) -> CredentialDigest {
    let mut hash = Sha256::new();
    hash.update(b"TBG-ORIGINS-DEV-CREDENTIAL\0\x01");
    hash.update(token);
    hash.finalize().into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredCharacter {
    pub world: WorldId,
    pub character: CharacterId,
    pub region: RegionId,
    pub revision: CharacterRevision,
    pub position: Position,
    /// ADR-0024, ADR-0031: the starter mount's experience. The stored value
    /// can trail the region by unsaved gains.
    pub experience: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthenticatedCharacter {
    pub character: StoredCharacter,
    pub(crate) public_identity: Option<VersionedIdentity>,
    /// ADR-0031: what the character's other mounts earned, in mount key order.
    pub carried_weapons: u16,
    pub carriage_revision: u64,
    pub stabled: Vec<(String, u32)>,
    /// ADR-0035: the owned dinosaurs as individuals; `None` for a pre-genetics catalog.
    pub roster: Option<Vec<tbg_world_core::RosterEntry>>,
    /// ADR-0035: the weapons this character may carry or store, by catalog ordinal bit.
    pub entitled_weapons: u16,
    /// ECO04: the carried weapon instances, without their profile (the authority fills it);
    /// `None` on a schema without individual weapons, where the masks still apply.
    pub belt: Option<Vec<tbg_world_protocol::WeaponCard>>,
    /// ECO05: the gear installed on the owned dinosaurs, without catalog stats (the authority
    /// fills them); empty on a schema without mount gear.
    pub gear: Vec<tbg_world_protocol::GearCard>,
    /// ADR-0055: per-individual cosmetic skin overrides; empty before migration 1016.
    pub(crate) customization: Vec<super::customization::MountState>,
    /// ADR-0056: the attire revision and every worn piece, without catalog stats.
    pub outfit: Option<(u32, Vec<tbg_world_protocol::WearCard>)>,
    /// ECO06: the explorer's and dinosaurs' stored health and record; `None` on a schema
    /// without independent life.
    pub life: Option<super::life::StoredLife>,
    /// ADR-0035: the account is signed in but has not chosen its explorer yet.
    pub onboarding_required: bool,
    pub expires_at: SystemTime,
    pub wallet: Wallet,
    pub appearance: u8,
    /// ADR-0047: the permanent custom look, which replaces the legacy `appearance` slot.
    pub(crate) identity: Option<super::accounts::StoredIdentity>,
    pub(crate) account_session: Option<CredentialDigest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VersionedIdentity {
    pub profile: PlayerIdentity,
    pub revision: u64,
}

/// Bound on the mounts read for one character; the catalog allows 16 stable mounts.
const MAX_STABLED_ROWS: i64 = 64;

/// The starter mount's stored experience: its own row, or the value kept before ADR-0031.
pub(super) const STARTER_EXPERIENCE: &str = "GREATEST(location.experience, COALESCE((
        SELECT m.experience FROM tbg_origins.mount_experience m
        WHERE m.world_id = c.world_id AND m.character_id = c.character_id
          AND m.mount_content_id = c.mount_content_id), 0)) AS experience";

/// ADR-0031. Experience left with every mount except the starter the login rides.
async fn stabled_experience(
    client: &Client,
    binding: &CatalogBinding,
    character: &StoredCharacter,
    backend: bool,
) -> Result<Vec<(String, u32)>, StorageError> {
    let world = i64::try_from(character.world.get()).map_err(|_| StorageError::Incompatible)?;
    let id = i64::try_from(character.character.get()).map_err(|_| StorageError::Incompatible)?;
    let legacy = "SELECT mount_content_id, experience FROM tbg_origins.mount_experience WHERE world_id=$1 AND character_id=$2";
    // The account backend may give a named mount before it earns experience. Legacy ledgers
    // can also prove ownership. A mirrored balance is counted once per coat.
    let grants = if backend {
        " UNION ALL SELECT CASE WHEN mount_id IN
        ('starter-mount','carnotaurus-forest','carnotaurus-crimson','carnotaurus-obsidian','ankylosaurus-moss','ankylosaurus-iron','ankylosaurus-ember','parasaurolophus','triceratops','tyrannosaurus-mount','brontosaurus-mount')
        THEN mount_id ELSE species_id END, mount_xp FROM tbg_origins.character_mounts WHERE world_id=$1 AND character_id=$2"
    } else {
        ""
    };
    let query = format!(
        "SELECT mount_content_id, MAX(experience) FROM ({legacy}{grants}) AS owned
        WHERE mount_content_id <> $3 GROUP BY mount_content_id ORDER BY mount_content_id LIMIT $4"
    );
    let rows = client
        .query(
            &query,
            &[&world, &id, &binding.mount_key, &MAX_STABLED_ROWS],
        )
        .await
        .map_err(super::statement_failure)?;
    rows.iter()
        .map(|row| {
            let mount: String = row.try_get(0).map_err(|_| StorageError::Incompatible)?;
            let experience = row
                .try_get::<_, i64>(1)
                .ok()
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(StorageError::Incompatible)?;
            Ok((mount, experience))
        })
        .collect()
}

pub(super) async fn authenticate(
    client: &Client,
    binding: &CatalogBinding,
    digest: CredentialDigest,
) -> Result<AuthenticatedCharacter, StorageError> {
    let row = client
        .query_opt(
            &format!("SELECT d.world_id, d.character_id, location.region_id, location.character_revision,
                    location.x_cm, location.z_cm, c.mount_content_id, d.expires_at,
                    w.balance, w.economy_revision, {STARTER_EXPERIENCE}, d.appearance_id, d.managed
             FROM (
                SELECT world_id, character_id, expires_at, 'human_base' AS appearance_id, false AS managed
                FROM tbg_origins.dev_credentials WHERE token_digest = $1 AND revoked_at IS NULL
                UNION ALL
                SELECT world_id, character_id, session_expires, appearance_id, true AS managed
                FROM tbg_origins.preview_accounts WHERE session_digest = $1
             ) d
             JOIN tbg_origins.characters c USING (world_id, character_id)
             JOIN tbg_origins.character_locations location USING (world_id, character_id)
             JOIN tbg_origins.character_balances w USING (world_id, character_id)
             WHERE d.expires_at > clock_timestamp()
               AND w.currency_key = $2"),
            &[&&digest[..], &binding.currency_key()],
        )
        .await
        .map_err(|_| StorageError::Unavailable)?
        .ok_or(StorageError::RejectedCredential)?;
    let character = read_character(&row, binding)?;
    let expires_at: SystemTime = row.try_get(7).map_err(|_| StorageError::Incompatible)?;
    if expires_at <= SystemTime::now() {
        return Err(StorageError::RejectedCredential);
    }
    let mut wallet = read_wallet(&row)?;
    let backend: bool = client
        .query_one(
            "SELECT to_regclass('tbg_origins.wallet_accounts') IS NOT NULL",
            &[],
        )
        .await
        .map_err(super::statement_failure)?
        .get(0);
    if monetary::authority(client)
        .await
        .map_err(|_| StorageError::Unavailable)?
        == monetary::Authority::Ledger
    {
        wallet = ledger_wallet(client, &row, binding, wallet).await?;
    }
    let stabled = stabled_experience(client, binding, &character, backend).await?;
    let super::roster::Loaded {
        onboarding_required,
        roster,
    } = super::roster::load(client, binding, &character, &stabled).await?;
    let vault = client
        .query_opt(
            &format!(
                "SELECT carried | physical, revision, {} FROM tbg_origins.outpost_vaults
                 WHERE world_id = $1 AND character_id = $2",
                if roster.is_some() {
                    "entitled"
                } else {
                    "65535"
                }
            ),
            &[
                &row.get::<_, i64>("world_id"),
                &row.get::<_, i64>("character_id"),
            ],
        )
        .await
        .map_err(super::statement_failure)?;
    let (mut carried_weapons, carriage_revision, mut entitled_weapons) =
        vault.map_or((3, 1, u16::MAX), |row| {
            (
                u16::try_from(row.get::<_, i32>(0)).unwrap_or(0),
                u64::try_from(row.get::<_, i64>(1)).unwrap_or(1),
                u16::try_from(row.get::<_, i32>(2)).unwrap_or(u16::MAX),
            )
        });
    // ECO04: once weapons are instances, the belt is what the bag holds and masks grant nothing.
    let belt = if super::armory::instanced(client).await? {
        let belt = super::armory::belt(client, row.get::<_, i64>("character_id")).await?;
        carried_weapons = belt
            .iter()
            .filter_map(|c| 1u16.checked_shl(u32::from(c.weapon_id)))
            .fold(0, |mask, bit| mask | bit);
        entitled_weapons = carried_weapons;
        Some(belt)
    } else {
        None
    };
    let gear = if roster.is_some() && super::mount_gear::enabled(client).await? {
        let who = row.get::<_, i64>("character_id");
        let mut cards = super::mount_gear::cards(client, who).await?;
        cards.retain(|c| c.place == tbg_world_protocol::GEAR_INSTALLED);
        cards
    } else {
        Vec::new()
    };
    let customization = if roster.is_some() {
        super::customization::load_all(client, row.get::<_, i64>("character_id")).await?
    } else {
        Vec::new()
    };
    let outfit = if super::outfit::enabled(client).await? {
        let who = row.get::<_, i64>("character_id");
        let mut cards = super::outfit::cards(client, who).await?;
        cards.retain(|c| c.place == tbg_world_protocol::WEAR_WORN);
        Some((super::outfit::attire_revision(client, who).await?, cards))
    } else {
        None
    };
    let life = if roster.is_some() && super::life::enabled(client).await? {
        Some(super::life::load(client, row.get::<_, i64>("character_id")).await?)
    } else {
        None
    };
    let identity =
        super::accounts::stored_identity(client, binding, row.get::<_, i64>("character_id"))
            .await?;
    let public_identity = load_public_identity(client, &character).await?;
    Ok(AuthenticatedCharacter {
        identity,
        belt,
        gear,
        customization,
        outfit,
        life,
        public_identity,
        carried_weapons,
        carriage_revision,
        character,
        stabled,
        roster,
        entitled_weapons,
        onboarding_required,
        expires_at,
        wallet,
        account_session: row
            .try_get::<_, bool>("managed")
            .map_err(|_| StorageError::Incompatible)?
            .then_some(digest),
        appearance: super::accounts::appearance_index(
            row.try_get("appearance_id")
                .map_err(|_| StorageError::Incompatible)?,
        )
        .ok_or(StorageError::Incompatible)?,
    })
}

async fn load_public_identity(
    client: &Client,
    character: &StoredCharacter,
) -> Result<Option<VersionedIdentity>, StorageError> {
    let world = i64::try_from(character.world.get()).map_err(|_| StorageError::Incompatible)?;
    let character =
        i64::try_from(character.character.get()).map_err(|_| StorageError::Incompatible)?;
    let row = match client
        .query_opt(
            "SELECT display_name, player_id, revision FROM tbg_origins.player_identities
             WHERE world_id = $1 AND character_id = $2",
            &[&world, &character],
        )
        .await
    {
        Ok(row) => row,
        Err(error) if error.code() == Some(&tokio_postgres::error::SqlState::UNDEFINED_TABLE) => {
            return Ok(None);
        }
        Err(error) => return Err(super::statement_failure(error)),
    };
    row.map(|row| {
        let display_name = row
            .try_get::<_, &str>(0)
            .map_err(|_| StorageError::Incompatible)?;
        let player_id = row
            .try_get::<_, &str>(1)
            .map_err(|_| StorageError::Incompatible)?;
        let profile =
            PlayerIdentity::new(display_name, player_id).map_err(|_| StorageError::Incompatible)?;
        let revision = row
            .try_get::<_, i64>(2)
            .ok()
            .and_then(|value| u64::try_from(value).ok())
            .filter(|&revision| revision > 0)
            .ok_or(StorageError::Incompatible)?;
        Ok(VersionedIdentity { profile, revision })
    })
    .transpose()
}

pub(super) fn read_character(
    row: &Row,
    binding: &CatalogBinding,
) -> Result<StoredCharacter, StorageError> {
    let world = positive(row, 0)
        .and_then(WorldId::new)
        .ok_or(StorageError::Incompatible)?;
    let character = positive(row, 1)
        .and_then(CharacterId::new)
        .ok_or(StorageError::Incompatible)?;
    let region = positive(row, 2)
        .and_then(RegionId::new)
        .ok_or(StorageError::Incompatible)?;
    let revision = positive(row, 3)
        .and_then(CharacterRevision::new)
        .ok_or(StorageError::Incompatible)?;
    let position = Position::new(
        row.try_get(4).map_err(|_| StorageError::Incompatible)?,
        row.try_get(5).map_err(|_| StorageError::Incompatible)?,
    );
    if row.try_get::<_, &str>(6).ok() != Some(binding.mount_key.as_str()) {
        return Err(StorageError::Incompatible);
    }
    binding
        .validate_placement(world, region, position)
        .map_err(|_| StorageError::Incompatible)?;
    let experience = row
        .try_get::<_, i64>("experience")
        .ok()
        .and_then(|value| u32::try_from(value).ok())
        .ok_or(StorageError::Incompatible)?;
    Ok(StoredCharacter {
        world,
        character,
        region,
        revision,
        position,
        experience,
    })
}

fn positive(row: &Row, column: usize) -> Option<u64> {
    u64::try_from(row.try_get::<_, i64>(column).ok()?).ok()
}

pub(super) async fn issue(
    client: &mut Client,
    binding: &CatalogBinding,
    digest: CredentialDigest,
    ttl_micros: i64,
) -> Result<StoredCharacter, StorageError> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let row = tx
        .query_one(
            "INSERT INTO tbg_origins.characters (world_id, mount_content_id)
         VALUES (1, $1) RETURNING character_id",
            &[&binding.mount_key],
        )
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let id: i64 = row.try_get(0).map_err(|_| StorageError::Incompatible)?;
    let character = positive(&row, 0)
        .and_then(CharacterId::new)
        .ok_or(StorageError::Incompatible)?;
    let position = binding.capital_spawn_for(character);
    initialize_character(&tx, id, position).await?;
    insert_credential(&tx, id, digest, ttl_micros).await?;
    // ECO04: a development explorer starts with the historical default (two weapons carried,
    // every catalog weapon owned) as bound instances, like a converted legacy character.
    if super::armory::instanced(&tx).await? {
        tx.execute(
            "INSERT INTO tbg_origins.outpost_vaults (world_id, character_id, carried, entitled)
             VALUES (1, $1, 3, 65535)",
            &[&id],
        )
        .await
        .map_err(super::statement_failure)?;
        tx.execute(
            "SELECT tbg_origins.convert_weapon_entitlements(1, $1)",
            &[&id],
        )
        .await
        .map_err(super::statement_failure)?;
    }
    tx.commit().await.map_err(commit_failure)?;
    Ok(StoredCharacter {
        world: WorldId::FIRST,
        character,
        region: RegionId::FIRST,
        revision: CharacterRevision::FIRST,
        position,
        experience: 0,
    })
}

/// ADR-0036: under the ledger authority the wallet is the only balance. A character whose
/// wallet is missing (created by an older server during a release) receives an empty one
/// only if its frozen legacy balance is zero; otherwise login is refused, never shown a
/// stale balance.
async fn ledger_wallet(
    client: &Client,
    row: &Row,
    binding: &CatalogBinding,
    legacy: Wallet,
) -> Result<Wallet, StorageError> {
    let (world, character) = (
        row.get::<_, i64>("world_id"),
        row.get::<_, i64>("character_id"),
    );
    if legacy.balance == 0 {
        client
            .execute(
                "INSERT INTO tbg_origins.wallet_accounts
                     (world_id, character_id, currency_key, available, reserved, economy_revision)
                 VALUES ($1, $2, $3, 0, 0, 1) ON CONFLICT DO NOTHING",
                &[&world, &character, &binding.currency_key()],
            )
            .await
            .map_err(super::statement_failure)?;
    }
    let current = client
        .query_opt(
            "SELECT available AS balance, economy_revision FROM tbg_origins.wallet_accounts
             WHERE world_id = $1 AND character_id = $2 AND currency_key = $3",
            &[&world, &character, &binding.currency_key()],
        )
        .await
        .map_err(super::statement_failure)?
        .ok_or(StorageError::Incompatible)?;
    read_wallet(&current)
}

pub(super) async fn initialize_character(
    tx: &Transaction<'_>,
    id: i64,
    position: Position,
) -> Result<(), StorageError> {
    initialize_character_in(tx, id, 1, position).await
}

/// Seeds a new character's location, balances and wallet in `region` (`ADR-0067` C-E01).
pub(super) async fn initialize_character_in(
    tx: &Transaction<'_>,
    id: i64,
    region: i64,
    position: Position,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.character_locations
             (world_id, character_id, region_id, x_cm, z_cm, character_revision)
         VALUES (1, $1, $4, $2, $3, 1)",
        &[&id, &position.x_cm, &position.z_cm, &region],
    )
    .await
    .map_err(|_| StorageError::Unavailable)?;
    tx.execute(
        "INSERT INTO tbg_origins.character_balances
             (world_id, character_id, currency_key, balance, economy_revision)
         VALUES (1, $1, 'reward_token', 0, 1)",
        &[&id],
    )
    .await
    .map_err(|_| StorageError::Unavailable)?;
    // ADR-0036: a new explorer starts with an empty canonical wallet (initial balance 0).
    if monetary::authority(tx)
        .await
        .map_err(|_| StorageError::Unavailable)?
        == monetary::Authority::Ledger
    {
        tx.execute(
            "INSERT INTO tbg_origins.wallet_accounts
                 (world_id, character_id, currency_key, available, reserved, economy_revision)
             VALUES (1, $1, 'reward_token', 0, 0, 1)",
            &[&id],
        )
        .await
        .map_err(|_| StorageError::Unavailable)?;
    }
    Ok(())
}

async fn insert_credential(
    tx: &Transaction<'_>,
    character: i64,
    digest: CredentialDigest,
    ttl_micros: i64,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.dev_credentials
             (token_digest, world_id, character_id, issued_at, expires_at)
         SELECT $1, 1, $2, issued, issued + $3::bigint * interval '1 microsecond'
         FROM (SELECT clock_timestamp() AS issued) stamp
         ON CONFLICT (token_digest) DO NOTHING",
        &[&&digest[..], &character, &ttl_micros],
    )
    .await
    .map_err(|_| StorageError::Unavailable)
    .and_then(|inserted| {
        if inserted == 1 {
            Ok(())
        } else {
            Err(StorageError::Conflict)
        }
    })
}

pub(super) async fn revoke(
    client: &mut Client,
    digest: CredentialDigest,
) -> Result<(), StorageError> {
    let tx = client
        .transaction()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let updated = tx
        .execute(
            "UPDATE tbg_origins.dev_credentials
         SET revoked_at = COALESCE(revoked_at, GREATEST(clock_timestamp(), issued_at))
         WHERE token_digest = $1",
            &[&&digest[..]],
        )
        .await
        .map_err(|_| StorageError::Unavailable)?;
    if updated != 1 {
        return Err(StorageError::RejectedCredential);
    }
    tx.commit().await.map_err(commit_failure)
}
