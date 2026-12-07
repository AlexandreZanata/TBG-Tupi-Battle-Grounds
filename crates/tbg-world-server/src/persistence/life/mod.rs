//! ECO06 life in PostgreSQL (ADR-0041): the explorer's own health, each dinosaur's health and
//! fall, the healing cooldowns, the life counter and the criminal record. A batched writer on
//! the single location lane stores what the region lives through; recoveries, consumption and
//! loot claims are their own transactions with one receipt per life revision.
mod action;
pub(crate) mod bags;
mod loot;
mod wanted;

use std::collections::BTreeMap;

pub(crate) use action::{Effect, Outcome, Request, perform};
pub(crate) use loot::{Seizure, expire, seize};
pub(crate) use wanted::{Bandit, page};

use super::{StorageError, statement_failure};
use tbg_world_core::{MountHealth, Reputation, Standing, TICKS_PER_SECOND};
use tokio_postgres::GenericClient;

/// What the region lives through, as the batched writer stores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub character: i64,
    pub human_hp: u16,
    pub life: u32,
    /// Instance, health, fallen.
    pub mounts: Vec<(u64, u16, bool)>,
    pub standing: Standing,
    pub region: i64,
}

impl Snapshot {
    pub(crate) fn new(
        character: i64,
        region: i64,
        (human, mounts): (tbg_world_core::HumanVitals, BTreeMap<u64, MountHealth>),
        life: u32,
        standing: Standing,
    ) -> Self {
        Self {
            character,
            human_hp: human.hp,
            life,
            mounts: mounts
                .into_iter()
                .filter_map(|(instance, h)| Some((instance, h.hp?, h.incapacitated)))
                .collect(),
            standing,
            region,
        }
    }
}

/// What a login reads back: `None` health means never stored (full).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StoredLife {
    pub human_hp: Option<u16>,
    pub life: u32,
    pub mounts: BTreeMap<u64, MountHealth>,
    pub standing: Standing,
    pub revision: u64,
    /// Seconds left: human healing, mount healing, loot protection.
    pub human_ready_s: u32,
    pub mount_ready_s: u32,
    pub protected_s: u32,
    /// Seconds before the stable may recover each fallen dinosaur.
    pub fallen_s: BTreeMap<u64, u32>,
}

/// Whether this database keeps life apart (migration 1012).
pub(crate) async fn enabled(db: &impl GenericClient) -> Result<bool, StorageError> {
    Ok(db
        .query_one(
            "SELECT to_regclass('tbg_origins.character_life') IS NOT NULL",
            &[],
        )
        .await
        .map_err(statement_failure)?
        .get(0))
}

/// The recovery delay after a fall (ECO06, Proposed).
pub(crate) const RECOVERY_DELAY_S: i32 = 120;
/// A free basic recovery stands the dinosaur up with this share of its maximum.
pub(crate) const RECOVERY_PERCENT: u32 = 25;
/// Healing cooldown per group (ECO06, Proposed).
pub(crate) const HEALING_COOLDOWN_S: i32 = 30;

fn reputation_key(r: Reputation) -> &'static str {
    match r {
        Reputation::Citizen => "citizen",
        Reputation::Vigilante => "vigilante",
        Reputation::Outsider => "outsider",
        Reputation::Fugitive => "fugitive",
        Reputation::Bandit => "bandit",
    }
}

pub(super) fn reputation_of(key: &str) -> Reputation {
    match key {
        "vigilante" => Reputation::Vigilante,
        "outsider" => Reputation::Outsider,
        "fugitive" => Reputation::Fugitive,
        "bandit" => Reputation::Bandit,
        _ => Reputation::Citizen,
    }
}

fn seconds(value: Option<f64>) -> u32 {
    value.map_or(0, |s| s.max(0.0).ceil().min(f64::from(u32::MAX)) as u32)
}

/// Read a character's life at login (or after a cutover).
pub(crate) async fn load(db: &impl GenericClient, who: i64) -> Result<StoredLife, StorageError> {
    let mut stored = StoredLife::default();
    if let Some(row) = db
        .query_opt(
            "SELECT human_hp, life_counter, revision,
                EXTRACT(EPOCH FROM human_ready_at - clock_timestamp())::float8,
                EXTRACT(EPOCH FROM mount_ready_at - clock_timestamp())::float8,
                EXTRACT(EPOCH FROM loot_protected_until - clock_timestamp())::float8
             FROM tbg_origins.character_life WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    {
        stored.human_hp = u16::try_from(row.get::<_, i32>(0)).ok();
        stored.life = u32::try_from(row.get::<_, i64>(1)).unwrap_or(u32::MAX);
        stored.revision = u64::try_from(row.get::<_, i64>(2)).unwrap_or(0);
        stored.human_ready_s = seconds(row.get(3));
        stored.mount_ready_s = seconds(row.get(4));
        stored.protected_s = seconds(row.get(5));
        // Defeated and gone before the respawn: the login is the next life, whole (as a
        // respawn would be). Stored again with the new counter, so a repeated login agrees.
        if stored.human_hp == Some(0) {
            stored.human_hp = None;
            stored.life = stored.life.saturating_add(1);
        }
    }
    for row in db
        .query(
            &format!(
                "SELECT h.mount_instance_id, h.hp, h.incapacitated_at IS NOT NULL,
                    EXTRACT(EPOCH FROM h.incapacitated_at + interval '{RECOVERY_DELAY_S} seconds'
                        - clock_timestamp())::float8
                 FROM tbg_origins.mount_health h
                 JOIN tbg_origins.mount_instances m ON m.instance_id = h.mount_instance_id
                 WHERE m.world_id = 1 AND m.owner_character_id = $1"
            ),
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    {
        let Ok(instance) = u64::try_from(row.get::<_, i64>(0)) else {
            continue;
        };
        let incapacitated: bool = row.get(2);
        stored.mounts.insert(
            instance,
            MountHealth {
                hp: Some(u16::try_from(row.get::<_, i32>(1)).unwrap_or(u16::MAX)),
                incapacitated,
            },
        );
        if incapacitated {
            stored.fallen_s.insert(instance, seconds(row.get(3)));
        }
    }
    if let Some(row) = db
        .query_opt(
            "SELECT reputation, remaining_s, streak_kills, illegal_kills, justice_kills, pvp_deaths
             FROM tbg_origins.criminal_records WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    {
        let reputation = reputation_of(row.get(0));
        let remaining = u32::try_from(row.get::<_, i32>(1)).unwrap_or(0);
        stored.standing = Standing {
            reputation,
            remaining_ticks: if reputation == Reputation::Citizen {
                0
            } else {
                remaining.max(1).saturating_mul(TICKS_PER_SECOND)
            },
            streak_kills: u16::try_from(row.get::<_, i32>(2)).unwrap_or(u16::MAX),
            illegal_kills: u32::try_from(row.get::<_, i64>(3)).unwrap_or(u32::MAX),
            justice_kills: u32::try_from(row.get::<_, i64>(4)).unwrap_or(u32::MAX),
            pvp_deaths: u32::try_from(row.get::<_, i64>(5)).unwrap_or(u32::MAX),
        };
    }
    Ok(stored)
}

/// The batched write in its own transaction.
pub(crate) async fn write(
    client: &mut tokio_postgres::Client,
    s: &Snapshot,
) -> Result<(), StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    record(&tx, s).await?;
    tx.commit().await.map_err(super::commit_failure)
}

/// The batched write: health, life counter, fallen dinosaurs and the record, as one statement
/// group. A dinosaur keeps the time it first fell until it stands again.
pub(crate) async fn record(db: &impl GenericClient, s: &Snapshot) -> Result<(), StorageError> {
    db.execute(
        "INSERT INTO tbg_origins.character_life (world_id, character_id, human_hp, life_counter)
         VALUES (1, $1, $2, $3)
         ON CONFLICT (world_id, character_id) DO UPDATE
         SET human_hp = excluded.human_hp,
             life_counter = GREATEST(character_life.life_counter, excluded.life_counter),
             updated_at = clock_timestamp()",
        &[&s.character, &i32::from(s.human_hp), &i64::from(s.life)],
    )
    .await
    .map_err(statement_failure)?;
    let ids: Vec<i64> = s
        .mounts
        .iter()
        .filter_map(|m| i64::try_from(m.0).ok())
        .collect();
    let hps: Vec<i32> = s.mounts.iter().map(|m| i32::from(m.1)).collect();
    let fallen: Vec<bool> = s.mounts.iter().map(|m| m.2).collect();
    if ids.len() == s.mounts.len() && !ids.is_empty() {
        db.execute(
            "INSERT INTO tbg_origins.mount_health (mount_instance_id, world_id, hp, incapacitated_at)
             SELECT t.id, 1, CASE WHEN t.fallen THEN 0 ELSE t.hp END,
                    CASE WHEN t.fallen THEN clock_timestamp() END
             FROM unnest($2::bigint[], $3::int[], $4::bool[]) AS t(id, hp, fallen)
             JOIN tbg_origins.mount_instances m
               ON m.instance_id = t.id AND m.world_id = 1 AND m.owner_character_id = $1
             ON CONFLICT (mount_instance_id) DO UPDATE
             SET hp = excluded.hp,
                 incapacitated_at = CASE WHEN excluded.incapacitated_at IS NULL THEN NULL
                     ELSE COALESCE(mount_health.incapacitated_at, excluded.incapacitated_at) END,
                 updated_at = clock_timestamp()",
            &[&s.character, &ids, &hps, &fallen],
        )
        .await
        .map_err(statement_failure)?;
    }
    let r = s.standing;
    db.execute(
        "INSERT INTO tbg_origins.criminal_records (world_id, character_id, reputation, remaining_s,
             streak_kills, illegal_kills, justice_kills, pvp_deaths, last_region_id)
         VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (world_id, character_id) DO UPDATE
         SET reputation = excluded.reputation, remaining_s = excluded.remaining_s,
             streak_kills = excluded.streak_kills, illegal_kills = excluded.illegal_kills,
             justice_kills = excluded.justice_kills, pvp_deaths = excluded.pvp_deaths,
             last_region_id = excluded.last_region_id, updated_at = clock_timestamp()",
        &[
            &s.character,
            &reputation_key(r.reputation),
            &i32::try_from(if r.reputation == Reputation::Citizen {
                0
            } else {
                r.remaining_seconds().max(1)
            })
            .unwrap_or(i32::MAX),
            &i32::from(r.streak_kills),
            &i64::from(r.illegal_kills),
            &i64::from(r.justice_kills),
            &i64::from(r.pvp_deaths),
            &s.region,
        ],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}
