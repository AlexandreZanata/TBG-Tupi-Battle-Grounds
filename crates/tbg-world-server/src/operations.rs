//! Private aggregate health and metrics on the separate loopback listener.

use std::fmt::Write;

use axum::{Router, extract::State, http::StatusCode, routing::get};

use crate::{persistence::Database, runtime::WorldHandle, transport::Transport};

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
    let mut report = String::with_capacity(1024);
    for (name, value) in [
        ("ticks_total", world.ticks),
        ("delayed_ticks_total", world.delayed_ticks),
        ("sessions", world.sessions as u64),
        ("queued_commands", world.queued_commands as u64),
        ("rejected_commands_total", world.rejected_commands),
        ("pending_handshakes", transport.pending_handshakes as u64),
        ("active_connections", transport.active_connections as u64),
        ("rejected_upgrades_total", transport.rejected_upgrades),
        ("rejected_handshakes_total", transport.rejected_handshakes),
        ("ingress_messages_total", transport.ingress_messages),
        ("ingress_bytes_total", transport.ingress_bytes),
        ("egress_messages_total", transport.egress_messages),
        ("egress_bytes_total", transport.egress_bytes),
        ("snapshots_sent_total", transport.snapshots_sent),
        ("snapshots_replaced_total", transport.snapshots_replaced),
        ("queue_pressure_total", transport.queue_pressure),
        ("rate_limited_total", transport.rate_limited),
        ("timeouts_total", transport.timeouts),
        ("db_available", u64::from(ops.database.is_available())),
        ("checkpoint_failures_total", world.checkpoint_failures),
        ("checkpoints_in_flight", world.checkpoint_in_flight as u64),
        (
            "oldest_dirty_checkpoint_ms",
            world.oldest_dirty_checkpoint_ms,
        ),
    ] {
        let _ = writeln!(report, "tbg_origins_{name} {value}");
    }
    report
}
