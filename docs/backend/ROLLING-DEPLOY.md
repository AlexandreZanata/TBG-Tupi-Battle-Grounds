# TBG Origins — Dual-Slot Rolling Deploy & Authority Handoff (`BE020`, `BE023`)

For the public desktop game and its persistent WebSocket edge, follow the [Origins live deployment guide](LIVE-ORIGINS.md). This document covers the separate domain-envelope worker runtime.

## 0. Status Today (BE25 F5 & F7 — Verified in Disposable PG 19 Fixture; Pending VPS Cutover)

Dual-slot rolling deploy is **implemented and verified end-to-end against PostgreSQL 19** (`crates/tbg-world-server/tests/be25_gateway_worker_pg/rolling_handoff_and_recovery.rs`), though not yet activated on `tupibg-vps` (which remains on `install-release.sh` until the owner's deploy window):

- `crates/tbg-world-backend/src/runtime_wire/rolling_controller.rs` (`tbg-backend-admin rolling-deploy`): polls candidate loopback `/health/ready`, opens `tbg_origins.deployment_journal`, drains source regions over UDS, writes `tbg_origins.world_checkpoints`, advances ownership via `persistence::fenced_advance_region_owner` (`G -> G+1`), switches Gateway over `gateway-control.sock`, drops source regions, supports forward rollback (`--rollback`, `G+1 -> G+2`) and forward crash recovery (`--recover`).
- `crates/tbg-world-server/src/roles_cli.rs`: implements `--role gateway` (`127.0.0.1:8797` game, `127.0.0.1:8789` metrics) and `--role worker --slot a|b` (`127.0.0.1:8790/8791` loopback admin/readiness, UDS `/run/tbg-origins/worker-{a,b}.sock`).
- `ops/origins/rolling-deploy.sh`, `ops/origins/polkit/50-tbg-origins-workers.rules`, and deployable units in `ops/origins/systemd/` (`tbg-gateway.service`, `tbg-world-worker@.service`, `tbg-deploy-controller.service`) are validated with `shellcheck`, `bash -n`, and `systemd-analyze verify`.

## 1. Goal (Planned)

Upgrade compatible server releases on a single VPS without dropping Gateway
WebSocket connections, losing persistent economy state, or duplicating region
authority.

## 2. Dual-Slot Architecture (Planned)

- **Gateway** (`tbg-gateway.service`) remains continuously running, holding
  public TLS-proxied WebSocket sessions.
- **Worker Slot A** (`tbg-world-worker@a`) and **Worker Slot B**
  (`tbg-world-worker@b`) alternate as `Active` and `Candidate` slots over local
  Unix Domain Sockets (`/run/tbg-origins/worker-{a,b}.sock`).
- **Rolling Deployment Controller** (`tbg-world-backend::rolling_deploy`, run by
  `tbg-deploy-controller.service` through `ops/origins/rolling-deploy.sh`)
  coordinates every transition and persists each step in
  `tbg_origins.deployment_journal`.
- The controller runs as `tbg-origins`, which cannot `systemctl start/stop`
  units on its own: systemd asks polkit, and with no rule and no interactive
  agent it denies the call. A polkit rule must allow only `tbg-origins` to
  manage `tbg-world-worker@a.service` and `tbg-world-worker@b.service`.
  Running the controller as root is rejected because it would execute a
  script from the release tree with full privileges.

## 3. Handoff Sequence Per Region (Planned)

1. **Preflight headroom check**: Verify free RAM (`>= 2.0 GiB` headroom), CPU
   load, disk space (`>= 10 GiB` free), and schema/protocol compatibility.
   Only the RAM and disk checks exist today, in `rolling-deploy.sh`.
2. **Start Candidate Worker** in the inactive slot (`Worker B`) and poll a
   readiness endpoint until it reports ready; stop the candidate and leave the
   active slot untouched on timeout.
3. **For each region owned by Active Worker (`Worker A`, generation `G`)**:
   - Record `HandoffStarted(region_id, from=A, to=B, gen=G -> G+1)` in
     `deployment_journal`.
   - Pause new real-time ticks on `Worker A` for `region_id` and drain
     in-flight durable economic commits (bounded timeout).
   - Export a versioned `RegionSnapshot` (SHA-256 checksummed, carrying
     characters, creatures, HP/combat/aggro/cooldowns, spawn timers, mini-boss
     counters, RNG state, active world events, pending transfer reservations,
     and active content revision — **never** durable wallet/inventory/ledger
     state, which remains in PostgreSQL).
   - Load `RegionSnapshot` on `Worker B`, verify checksum & schema version.
   - Atomically advance `region_ownership.owner_generation` from `G` to `G+1`
     with `owner_worker_id = 'worker-b'` in PostgreSQL
     (`fenced_advance_region_owner`, not yet called).
   - Instruct Gateway to switch route `(region_id -> worker-b, gen=G+1)` and
     flush buffered client commands tagged for `G+1`.
   - Resume 20 Hz ticks on `Worker B`; release region memory on `Worker A`.
   - Record `RegionCutoverComplete` in `deployment_journal`.
4. **Drain & Stop Old Slot**: Once zero regions remain on `Worker A`, stop it
   cleanly and mark deployment `Completed`.

## 4. Monotonic `owner_generation` Fencing (Planned)

Today these checks exist only inside the in-memory model. Planned: every
region mutation checks `request_generation == current_owner_generation`:

- Gateway rejects outbound replies/route updates from stale generations.
- Workers refuse to tick, emit snapshots, or write checkpoints if fenced.
- PostgreSQL writes to `world_checkpoints` and region-fenced rows include
  `WHERE owner_generation = $expected_gen`, preventing split-brain even under
  process stalls or delayed packets.

## 5. Crash Recovery & Rollback (Planned)

Today recovery is modelled in memory only; a real controller restart would find
no journal to replay.

- **Crash mid-handoff**: On controller restart, `deployment_journal` is
  replayed. Regions still at generation `G` stay on (or resume on) `Worker A`;
  regions already committed at `G+1` run on `Worker B`. Zero regions are
  duplicated or orphaned.
- **Rollback**: Never reuses an old generation number. Rolling back a region
  from `Worker B` (`G+1`) back to `Worker A` advances generation strictly
  forward to `G+2`.
- **Incompatible releases**: Breaking schema or wire protocol releases declare
  `ReleaseCompatibility::MaintenanceWindowRequired` and refuse rolling handoff
  cleanly.
