//! Private aggregate health and metrics on the separate loopback listener.

use std::fmt::Write;

use axum::{Router, extract::State, http::StatusCode, routing::get};
use tbg_world_core::EncounterEvent;

use crate::{
    metrics::{ContactTotals, Latency, StepTiming},
    persistence::Database,
    runtime::WorldHandle,
    transport::Transport,
};

#[derive(Clone)]
struct Operations {
    world: WorldHandle,
    transport: Transport,
    database: Database,
}

pub(crate) fn router(world: WorldHandle, transport: Transport, database: Database) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/metrics", get(metrics))
        .with_state(Operations {
            world,
            transport,
            database,
        })
}

async fn health(State(ops): State<Operations>) -> (StatusCode, &'static str) {
    let world = ops.world.health();
    if world.draining {
        return (StatusCode::SERVICE_UNAVAILABLE, "draining\n");
    }
    if world.overloaded || !ops.database.is_available() {
        return (StatusCode::SERVICE_UNAVAILABLE, "degraded\n");
    }
    (StatusCode::OK, "ready\n")
}

async fn metrics(State(ops): State<Operations>) -> String {
    let world = ops.world.health();
    let transport = ops.transport.metrics();
    let database = ops.database.metrics();
    let mut report = String::with_capacity(24 * 1024);
    for (name, value) in [
        ("ticks_total", world.ticks),
        ("delayed_ticks_total", world.delayed_ticks),
        ("world_steps_total", world.steps),
        ("world_step_micros_total", world.step_micros_total),
        ("world_step_micros_max", world.step_micros_max),
        ("world_lag_micros_total", world.lag_micros_total),
        ("world_lag_micros_max", world.lag_micros_max),
        ("sessions", world.sessions as u64),
        ("residents", world.residents as u64),
        ("reserved_characters", world.reserved_characters as u64),
        ("public_entities", world.public_entities as u64),
        ("views_projected_total", world.views_projected),
        ("view_rows_total", world.view_rows_total),
        ("view_rows_max", world.view_rows_max as u64),
        ("view_failures_total", world.view_failures),
        ("transfers_pending", world.transfers_pending as u64),
        ("transfers_committed_total", world.transfers_committed),
        ("transfers_rejected_total", world.transfers_rejected),
        ("transfers_aborted_total", world.transfers_aborted),
        ("ground_store_retries_total", world.ground_store_retries),
        ("rewards_pending", world.rewards_pending as u64),
        ("rewards_committed_total", world.rewards_committed),
        ("rewards_unavailable_total", world.rewards_unavailable),
        ("player_respawns_total", world.player_respawns),
        (
            "creature_oldest_spawn_due_ticks",
            world.creature_oldest_spawn_due_ticks,
        ),
        ("queued_commands", world.queued_commands as u64),
        ("input_backlog_max", world.input_backlog_max as u64),
        ("reliable_backlog", world.reliable_backlog as u64),
        ("reliable_backlog_max", world.reliable_backlog_max as u64),
        ("overload_rejections_total", world.overload_rejections),
        ("rejected_commands_total", world.rejected_commands),
        ("pending_handshakes", transport.pending_handshakes as u64),
        ("active_connections", transport.active_connections as u64),
        ("admitted_connections_total", transport.admitted_connections),
        ("rejected_upgrades_total", transport.rejected_upgrades),
        ("rejected_handshakes_total", transport.rejected_handshakes),
        ("ingress_messages_total", transport.ingress_messages),
        ("ingress_bytes_total", transport.ingress_bytes),
        ("egress_messages_total", transport.egress_messages),
        ("egress_bytes_total", transport.egress_bytes),
        ("snapshots_sent_total", transport.snapshots_sent),
        ("snapshot_bytes_total", transport.snapshot_bytes),
        ("snapshot_bytes_max", transport.largest_snapshot_bytes),
        ("climate_frames_total", transport.climate_frames),
        (
            "climate_payload_bytes_max",
            transport.largest_climate_payload_bytes,
        ),
        ("protocol_errors_total", transport.protocol_errors),
        ("rtt_samples_total", transport.rtt_samples),
        ("rtt_micros_total", transport.rtt_total_micros),
        ("snapshots_replaced_total", transport.snapshots_replaced),
        ("queue_pressure_total", transport.queue_pressure),
        ("rate_limited_total", transport.rate_limited),
        ("timeouts_total", transport.timeouts),
        ("db_available", u64::from(ops.database.is_available())),
        (
            "db_identity_queue_used",
            database.identity_queue_used as u64,
        ),
        ("db_writer_queue_used", database.writer_queue_used as u64),
        ("db_queue_busy_total", database.busy),
        ("db_queue_unavailable_total", database.unavailable),
        ("checkpoint_failures_total", world.checkpoint_failures),
        ("checkpoint_recoveries_total", world.checkpoint_recoveries),
        ("checkpoints_in_flight", world.checkpoint_in_flight as u64),
        (
            "oldest_dirty_checkpoint_ms",
            world.oldest_dirty_checkpoint_ms,
        ),
    ] {
        let _ = writeln!(report, "tbg_origins_{name} {value}");
    }
    for (name, event) in [
        (
            "return_obstructed_reset",
            EncounterEvent::ReturnObstructedReset,
        ),
        ("return_invalid_home", EncounterEvent::ReturnInvalidHome),
        (
            "return_counter_exhausted",
            EncounterEvent::ReturnCounterExhausted,
        ),
        ("spawn_capacity", EncounterEvent::SpawnCapacity),
        ("spawn_occupied", EncounterEvent::SpawnOccupied),
        ("spawn_invalid_home", EncounterEvent::SpawnInvalidHome),
        (
            "spawn_counter_exhausted",
            EncounterEvent::SpawnCounterExhausted,
        ),
        ("spawn_invariant", EncounterEvent::SpawnInvariant),
    ] {
        let count = world.encounter_event_count(event);
        let _ = writeln!(report, "tbg_origins_creature_{name}_total {count}");
    }
    for (reason, count) in transport.ends {
        let _ = writeln!(report, "tbg_origins_closed_{reason}_total {count}");
    }
    write_step_timing(&mut report, "world", &world.owner_timing);
    for (region, timing) in &world.region_timings {
        write_step_timing(&mut report, region, timing);
    }
    for ((region, _), totals) in world.region_timings.iter().zip(&world.region_contacts) {
        write_contact_totals(&mut report, region, totals);
    }
    // ADR-0067: aggregate Chronicles counters, no player ids.
    world.chronicles.render(&mut report);
    write_latency(&mut report, "climate_evaluation", &world.climate_evaluation);
    write_latency(&mut report, "rtt", &transport.rtt);
    for (operation, stats) in database.operations() {
        write_latency(&mut report, &format!("db_{operation}_wait"), &stats.wait);
        write_latency(&mut report, &format!("db_{operation}_run"), &stats.run);
        let _ = writeln!(
            report,
            "tbg_origins_db_{operation}_wait_micros_total {}",
            stats.wait.total_micros
        );
        let _ = writeln!(
            report,
            "tbg_origins_db_{operation}_run_micros_total {}",
            stats.run.total_micros
        );
        let _ = writeln!(
            report,
            "tbg_origins_db_{operation}_expired_total {}",
            stats.expired
        );
        let _ = writeln!(
            report,
            "tbg_origins_db_{operation}_deadline_total {}",
            stats.timeouts
        );
        for (outcome, count) in stats.outcomes() {
            let _ = writeln!(report, "tbg_origins_db_{operation}_{outcome}_total {count}");
        }
    }
    report
}

fn write_latency(report: &mut String, family: &str, latency: &Latency) {
    let _ = writeln!(
        report,
        "tbg_origins_{family}_samples_total {}",
        latency.samples
    );
    for (percentile, value) in [50, 95, 99].into_iter().zip(latency.percentiles()) {
        let _ = writeln!(report, "tbg_origins_{family}_micros_p{percentile} {value}");
    }
}

/// ADR-0044 contact work per region: cumulative counters and maxima.
fn write_contact_totals(report: &mut String, region: &str, totals: &ContactTotals) {
    for (name, value) in [
        ("ticks_total", totals.ticks),
        ("bodies_max", totals.bodies_max),
        ("pairs_total", totals.pairs),
        ("touches_total", totals.contacts),
        ("swept_total", totals.swept),
        ("reverted_total", totals.reverted),
        ("residual_max_cm", totals.residual_max_cm),
    ] {
        let _ = writeln!(report, "tbg_origins_{region}_contact_{name} {value}");
    }
}

fn write_step_timing(report: &mut String, family: &str, timing: &StepTiming) {
    for (name, latency) in [("step", &timing.processing), ("lag", &timing.lag)] {
        let metric = format!("{family}_{name}");
        write_latency(report, &metric, latency);
        // With cumulative counters, a workload can subtract an earlier
        // scrape before estimating percentiles for just that interval.
        for (bound, count) in latency.buckets() {
            let _ = writeln!(
                report,
                "tbg_origins_{metric}_micros_bucket_le_{bound}_total {count}"
            );
        }
        let _ = writeln!(
            report,
            "tbg_origins_{metric}_micros_bucket_inf_total {}",
            latency.samples
        );
    }
}
