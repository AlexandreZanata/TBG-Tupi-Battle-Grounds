//! Authoritative disputable World Events engine in PostgreSQL (ADR-0057):
//! timestamp-scheduled Ancestral Treasure and Ancestral Vein occurrences with atomic claims,
//! finite shared stock, and strict per-occurrence Tupi Coins issuance budgets.

use tbg_world_backend::{
    ids::Uuid128,
    monetary::TUPI_COINS,
    pg_store::monetary::{self, Coins, Issuance, Operation},
};
use tbg_world_core::content::WorldEventConfig;
use tbg_world_protocol::{MAX_WORLD_EVENTS, WorldEventKind, WorldEventResult, WorldEventRow};
use tokio_postgres::Client;

use crate::persistence::{StorageError, commit_failure, ground::goods, statement_failure};

/// Authoritative reach for channeling a World Event objective (5.0 m).
pub(crate) const WORLD_EVENT_REACH_CM: i64 = 500;
const WORLD_EVENT_SOURCE: &str = "world_event_rewards";

#[derive(Clone, Copy)]
struct EventSpot {
    event_id: &'static str,
    kind: WorldEventKind,
    region_id: i64,
    risk_tier: &'static str,
    x_cm: i32,
    z_cm: i32,
}

/// Authored walkable contestable spots across Yellow and Red frontier zones.
const SPOTS: &[EventSpot] = &[
    EventSpot {
        event_id: "ancestral_treasure",
        kind: WorldEventKind::AncestralTreasure,
        region_id: 4, // ancient-highlands (Red)
        risk_tier: "red",
        x_cm: 1200,
        z_cm: 1200,
    },
    EventSpot {
        event_id: "ancestral_vein",
        kind: WorldEventKind::AncestralVein,
        region_id: 3, // river-basin (Red pocket)
        risk_tier: "red",
        x_cm: 1500,
        z_cm: 2500,
    },
    EventSpot {
        event_id: "ancestral_treasure",
        kind: WorldEventKind::AncestralTreasure,
        region_id: 2, // outer-forest (Yellow)
        risk_tier: "yellow",
        x_cm: 1200,
        z_cm: -2400,
    },
    EventSpot {
        event_id: "ancestral_vein",
        kind: WorldEventKind::AncestralVein,
        region_id: 4, // ancient-highlands (Red)
        risk_tier: "red",
        x_cm: 2200,
        z_cm: -1200,
    },
    EventSpot {
        event_id: "ancestral_vein",
        kind: WorldEventKind::AncestralVein,
        region_id: 2, // outer-forest (Yellow)
        risk_tier: "yellow",
        x_cm: 4800,
        z_cm: 1600,
    },
    EventSpot {
        event_id: "ancestral_treasure",
        kind: WorldEventKind::AncestralTreasure,
        region_id: 3, // river-basin (Yellow)
        risk_tier: "yellow",
        x_cm: -2600,
        z_cm: -1200,
    },
];

fn kind_from_db(s: &str) -> WorldEventKind {
    match s {
        "ancestral_vein" => WorldEventKind::AncestralVein,
        _ => WorldEventKind::AncestralTreasure,
    }
}

fn kind_to_db(kind: WorldEventKind) -> &'static str {
    match kind {
        WorldEventKind::AncestralTreasure => "ancestral_treasure",
        WorldEventKind::AncestralVein => "ancestral_vein",
    }
}

fn risk_code(s: &str) -> u8 {
    match s {
        "red" => 2,
        "yellow" => 1,
        _ => 0,
    }
}

fn state_code(s: &str) -> u8 {
    match s {
        "Scheduled" => 1,
        "Active" => 2,
        _ => 3,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ClaimRequest {
    pub who: i64,
    pub occurrence_id: u64,
    pub region_id: i64,
    pub pos_x_cm: i32,
    pub pos_z_cm: i32,
    pub content_revision: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct ClaimOutcome {
    pub result: WorldEventResult,
    pub summary: String,
    pub events: Vec<WorldEventRow>,
    pub changed: bool,
    pub new_wallet: Option<(u64, u64)>,
}

/// Deadline-driven maintenance + bounded spawning of disputable world events.
pub(crate) async fn sync_and_schedule(
    client: &mut Client,
    cfg: &WorldEventConfig,
    online_players: usize,
    red_enabled: bool,
    events_enabled: bool,
) -> Result<Vec<WorldEventRow>, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;

    // 1. End expired occurrences and close their issuance budgets.
    let expired = tx
        .query(
            "UPDATE tbg_origins.world_event_occurrences
             SET state = 'Ended', state_version = state_version + 1
             WHERE world_id = 1 AND state IN ('Scheduled', 'Active') AND ends_at <= clock_timestamp()
             RETURNING event_id, occurrence_id",
            &[],
        )
        .await
        .map_err(statement_failure)?;
    for row in expired {
        let ev: String = row.get(0);
        let occ: i64 = row.get(1);
        let budget_key = format!("event:{ev}:{occ}");
        let _ = monetary::close_budget(&tx, &budget_key).await;
    }

    // 2. Activate scheduled occurrences whose announce window has elapsed.
    tx.execute(
        "UPDATE tbg_origins.world_event_occurrences
         SET state = 'Active', state_version = state_version + 1
         WHERE world_id = 1 AND state = 'Scheduled' AND starts_at <= clock_timestamp()",
        &[],
    )
    .await
    .map_err(statement_failure)?;

    // 3. Spawn new occurrences if enabled, players are present, and under max_concurrent.
    if events_enabled && online_players > 0 && cfg.max_concurrent > 0 {
        let active_count: i64 = tx
            .query_one(
                "SELECT count(*) FROM tbg_origins.world_event_occurrences
                 WHERE world_id = 1 AND state IN ('Scheduled', 'Active')",
                &[],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        let target = if online_players >= 8 {
            i64::from(cfg.max_concurrent)
        } else {
            i64::from(cfg.max_concurrent).min(2)
        };
        if active_count < target {
            let next_occ: i64 = tx
                .query_one(
                    "SELECT COALESCE(max(occurrence_id), 0) + 1
                     FROM tbg_origins.world_event_occurrences
                     WHERE world_id = 1",
                    &[],
                )
                .await
                .map_err(statement_failure)?
                .get(0);
            let eligible: Vec<&EventSpot> = SPOTS
                .iter()
                .filter(|s| red_enabled || s.risk_tier != "red")
                .collect();
            if let Some(spot) = eligible.get((next_occ as usize) % eligible.len().max(1)) {
                let (max_stock, budget_coins, duration_s): (i32, i64, i32) = match spot.kind {
                    WorldEventKind::AncestralTreasure => (
                        1,
                        i64::from(cfg.treasure_coin_budget),
                        cfg.treasure_duration_s as i32,
                    ),
                    WorldEventKind::AncestralVein => (
                        i32::from(cfg.vein_stock),
                        i64::from(cfg.vein_coin_budget),
                        cfg.vein_duration_s as i32,
                    ),
                };
                // Activate immediately so explorers can engage as soon as it announces.
                tx.execute(
                    &format!(
                        "INSERT INTO tbg_origins.world_event_occurrences (
                             world_id, event_id, occurrence_id, state, starts_at, ends_at,
                             event_kind, region_id, risk_tier, pos_x_cm, pos_z_cm,
                             remaining_stock, max_stock, budget_coins, distributed_coins
                         )
                         VALUES (
                             1, $1, $2, 'Active',
                             clock_timestamp(),
                             clock_timestamp() + interval '{duration_s} seconds',
                             $3, $4, $5, $6, $7, $8, $9, $10, 0
                         )"
                    ),
                    &[
                        &spot.event_id,
                        &next_occ,
                        &kind_to_db(spot.kind),
                        &spot.region_id,
                        &spot.risk_tier,
                        &spot.x_cm,
                        &spot.z_cm,
                        &max_stock,
                        &max_stock,
                        &budget_coins,
                    ],
                )
                .await
                .map_err(statement_failure)?;
                if budget_coins > 0 {
                    let budget_key = format!("event:{}:{next_occ}", spot.event_id);
                    monetary::open_budget(&tx, 1, &budget_key, WORLD_EVENT_SOURCE, budget_coins)
                        .await
                        .map_err(|_| StorageError::Conflict)?;
                }
            }
        }
    }

    let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(events)
}

async fn list_rows(
    tx: &tokio_postgres::Transaction<'_>,
    channel_s: u8,
) -> Result<Vec<WorldEventRow>, StorageError> {
    let rows = tx
        .query(
            "SELECT occurrence_id, event_kind, region_id, risk_tier, pos_x_cm, pos_z_cm,
                    state, remaining_stock, max_stock,
                    GREATEST(0, EXTRACT(EPOCH FROM ends_at - clock_timestamp()))::float8,
                    budget_coins
             FROM tbg_origins.world_event_occurrences
             WHERE world_id = 1 AND state IN ('Scheduled', 'Active')
               AND ends_at > clock_timestamp()
             ORDER BY occurrence_id DESC
             LIMIT $1",
            &[&(MAX_WORLD_EVENTS as i64)],
        )
        .await
        .map_err(statement_failure)?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let kind = kind_from_db(r.get(1));
            WorldEventRow {
                occurrence_id: u64::try_from(r.get::<_, i64>(0)).unwrap_or(1),
                kind,
                region_id: u16::try_from(r.get::<_, i64>(2)).unwrap_or(2),
                risk_tier: risk_code(r.get(3)),
                x_cm: r.get(4),
                z_cm: r.get(5),
                state: state_code(r.get(6)),
                remaining_stock: u16::try_from(r.get::<_, i32>(7)).unwrap_or(0),
                max_stock: u16::try_from(r.get::<_, i32>(8)).unwrap_or(1),
                ends_in_s: r.get::<_, f64>(9).ceil().clamp(0.0, 65535.0) as u16,
                channel_s: match kind {
                    WorldEventKind::AncestralTreasure => channel_s,
                    WorldEventKind::AncestralVein => 2,
                },
                reward_coins: u32::try_from(r.get::<_, i64>(10)).unwrap_or(0),
            }
        })
        .collect())
}

/// Complete a World Event interaction atomically after channel finishes (or vein pull).
pub(crate) async fn complete_interaction(
    client: &mut Client,
    cfg: &WorldEventConfig,
    req: ClaimRequest,
) -> Result<ClaimOutcome, StorageError> {
    let occ_id = i64::try_from(req.occurrence_id).map_err(|_| StorageError::RejectedOperation)?;
    let tx = client.transaction().await.map_err(statement_failure)?;
    let Some(row) = tx
        .query_opt(
            "SELECT event_id, event_kind, region_id, risk_tier, pos_x_cm, pos_z_cm,
                    state, remaining_stock, max_stock, budget_coins, distributed_coins,
                    ends_at > clock_timestamp()
             FROM tbg_origins.world_event_occurrences
             WHERE world_id = 1 AND occurrence_id = $1
             FOR UPDATE",
            &[&occ_id],
        )
        .await
        .map_err(statement_failure)?
    else {
        let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
        tx.commit().await.map_err(commit_failure)?;
        return Ok(ClaimOutcome {
            result: WorldEventResult::Expired,
            summary: String::new(),
            events,
            changed: false,
            new_wallet: None,
        });
    };

    let (
        event_id,
        kind_str,
        ev_region,
        risk_str,
        ex,
        ez,
        state,
        rem_stock,
        max_stock,
        budget,
        dist,
        live,
    ): (
        String,
        String,
        i64,
        String,
        i32,
        i32,
        String,
        i32,
        i32,
        i64,
        i64,
        bool,
    ) = (
        row.get(0),
        row.get(1),
        row.get(2),
        row.get(3),
        row.get(4),
        row.get(5),
        row.get(6),
        row.get(7),
        row.get(8),
        row.get(9),
        row.get(10),
        row.get(11),
    );
    let kind = kind_from_db(&kind_str);
    if !live || state != "Active" {
        let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
        tx.commit().await.map_err(commit_failure)?;
        return Ok(ClaimOutcome {
            result: WorldEventResult::Expired,
            summary: String::new(),
            events,
            changed: false,
            new_wallet: None,
        });
    }
    if rem_stock <= 0 {
        let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
        tx.commit().await.map_err(commit_failure)?;
        return Ok(ClaimOutcome {
            result: if kind == WorldEventKind::AncestralTreasure {
                WorldEventResult::AlreadyClaimed
            } else {
                WorldEventResult::Depleted
            },
            summary: String::new(),
            events,
            changed: false,
            new_wallet: None,
        });
    }
    let dx = i64::from(req.pos_x_cm) - i64::from(ex);
    let dz = i64::from(req.pos_z_cm) - i64::from(ez);
    if ev_region != req.region_id || dx * dx + dz * dz > WORLD_EVENT_REACH_CM.pow(2) {
        let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
        tx.commit().await.map_err(commit_failure)?;
        return Ok(ClaimOutcome {
            result: WorldEventResult::OutOfRange,
            summary: String::new(),
            events,
            changed: false,
            new_wallet: None,
        });
    }

    let is_red = risk_str == "red";
    let (items, payout, next_stock, final_result, summary): (
        Vec<(&str, i32)>,
        i64,
        i32,
        WorldEventResult,
        String,
    ) = match kind {
        WorldEventKind::AncestralTreasure => {
            // Single atomic winner claim recorded in world_event_claims.
            let op_uuid = Uuid128::random_v4().map_err(|_| StorageError::Conflict)?;
            let inserted = tx
                .execute(
                    "INSERT INTO tbg_origins.world_event_claims (
                             world_id, event_id, occurrence_id, character_id, operation_id
                         )
                         VALUES (1, $1, $2, $3, $4::text::uuid)
                         ON CONFLICT DO NOTHING",
                    &[&event_id, &occ_id, &req.who, &op_uuid.to_hyphenated()],
                )
                .await
                .map_err(statement_failure)?;
            if inserted == 0 {
                let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
                tx.commit().await.map_err(commit_failure)?;
                return Ok(ClaimOutcome {
                    result: WorldEventResult::AlreadyClaimed,
                    summary: String::new(),
                    events,
                    changed: false,
                    new_wallet: None,
                });
            }
            let coins = (budget - dist).max(0);
            let goods_list = if is_red {
                vec![("rare_minerals", 4), ("crystal_shard", 2), ("iron_ore", 12)]
            } else {
                vec![("rare_minerals", 2), ("crystal_shard", 1), ("hardwood", 8)]
            };
            let label = format!("+{coins} TC + Minérios Ancestrais");
            (goods_list, coins, 0, WorldEventResult::Claimed, label)
        }
        WorldEventKind::AncestralVein => {
            let per_pull = (budget / i64::from(max_stock.max(1)))
                .min(budget - dist)
                .max(0);
            let goods_list = if is_red {
                vec![("iron_ore", 5), ("rare_minerals", 1)]
            } else {
                vec![("copper_ore", 4), ("iron_ore", 3)]
            };
            let label = format!("+{per_pull} TC + Minério da Jazida");
            (
                goods_list,
                per_pull,
                rem_stock - 1,
                WorldEventResult::Collected,
                label,
            )
        }
    };

    if !goods::apply(&tx, req.who, &items).await? {
        let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
        tx.commit().await.map_err(commit_failure)?;
        return Ok(ClaimOutcome {
            result: WorldEventResult::Unavailable,
            summary: "Mochila cheia".to_owned(),
            events,
            changed: false,
            new_wallet: None,
        });
    }

    let mut new_wallet = None;
    if payout > 0 {
        let policy = TUPI_COINS
            .as_ref()
            .map_err(|_| StorageError::Incompatible)?;
        let budget_key = format!("event:{event_id}:{occ_id}");
        let op_uuid = Uuid128::random_v4().map_err(|_| StorageError::Conflict)?;
        let event_key = format!("event:{event_id}:{occ_id}:{}:{next_stock}", req.who);
        let op = Operation {
            world: 1,
            id: op_uuid,
            kind: "world_event_claim",
        };
        let issuance = Issuance {
            source: WORLD_EVENT_SOURCE,
            beneficiary: req.who,
            amount: Coins::new(payout).map_err(|_| StorageError::RejectedOperation)?,
            event_key: &event_key,
            content_revision: req.content_revision,
            reason: "lawless frontier world event reward",
            budget: Some(&budget_key),
        };
        if let monetary::Outcome::Applied { after, .. } =
            monetary::issue_from_budget(&tx, policy, op, &issuance)
                .await
                .map_err(|_| StorageError::Conflict)?
        {
            new_wallet = Some((
                u64::try_from(after.available).unwrap_or(0),
                u64::try_from(after.revision).unwrap_or(1),
            ));
        }
    }

    let next_state = if next_stock == 0 { "Ended" } else { "Active" };
    tx.execute(
        "UPDATE tbg_origins.world_event_occurrences
         SET remaining_stock = $2,
             distributed_coins = distributed_coins + $3,
             state = $4,
             winner_character_id = CASE WHEN $5 THEN $6 ELSE winner_character_id END,
             state_version = state_version + 1
         WHERE world_id = 1 AND occurrence_id = $1",
        &[
            &occ_id,
            &next_stock,
            &payout,
            &next_state,
            &(kind == WorldEventKind::AncestralTreasure),
            &req.who,
        ],
    )
    .await
    .map_err(statement_failure)?;

    if next_stock == 0 {
        let budget_key = format!("event:{event_id}:{occ_id}");
        let _ = monetary::close_budget(&tx, &budget_key).await;
    }

    let events = list_rows(&tx, cfg.treasure_channel_s as u8).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(ClaimOutcome {
        result: final_result,
        summary,
        events,
        changed: true,
        new_wallet,
    })
}
