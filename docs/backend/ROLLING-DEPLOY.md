# TBG Origins — Dual-Slot Rolling Deploy & Authority Handoff (`BE020`, `BE023`)

## 1. Goal

Upgrade compatible server releases on a single VPS without dropping Gateway
WebSocket connections, losing persistent economy state, or duplicating region
authority.

## 2. Dual-Slot Architecture

- **Gateway** (`tbg-gateway.service`) remains continuously running, holding
  public TLS-proxied WebSocket sessions.
- **Worker Slot A** (`tbg-world-worker@a`) and **Worker Slot B**
  (`tbg-world-worker@b`) alternate as `Active` and `Candidate` slots over local
  Unix Domain Sockets (`/run/tbg-origins/worker-{a,b}.sock`).
- **Rolling Deployment Controller** (`tbg-world-backend::rolling_deploy` +
  `ops/origins/rolling-deploy.sh`) coordinates every transition and persists each
  step in `tbg_origins.deployment_journal`.

## 3. Handoff Sequence (Per Region)

1. **Preflight headroom check**: Verify free RAM (`>= 2.0 GiB` headroom), CPU
   load, disk space (`>= 10 GiB` free), and schema/protocol compatibility.
2. **Start Candidate Worker** in inactive slot (`Worker B`) and poll its
   `/health/ready` endpoint.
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
     with `owner_worker_id = 'worker-b'` in PostgreSQL.
   - Instruct Gateway to switch route `(region_id -> worker-b, gen=G+1)` and
     flush buffered client commands tagged for `G+1`.
   - Resume 20 Hz ticks on `Worker B`; release region memory on `Worker A`.
   - Record `RegionCutoverComplete` in `deployment_journal`.
4. **Drain & Stop Old Slot**: Once zero regions remain on `Worker A`, stop it
   cleanly and mark deployment `Completed`.

## 4. Monotonic `owner_generation` Fencing

Every region mutation checks `request_generation == current_owner_generation`:
- Gateway rejects outbound replies/route updates from stale generations.
- Workers refuse to tick, emit snapshots, or write checkpoints if fenced.
- PostgreSQL writes to `world_checkpoints` and region-fenced rows include
  `WHERE owner_generation = $expected_gen`, preventing split-brain even under
  process stalls or delayed packets.

## 5. Crash Recovery & Rollback

- **Crash mid-handoff**: On controller restart, `deployment_journal` is
  replayed. Regions still at generation `G` stay on (or resume on) `Worker A`;
  regions already committed at `G+1` run on `Worker B`. Zero regions are
  duplicated or orphaned.
- **Rollback**: Never reuses an old generation number. Rolling back a region
  from `Worker B` (`G+1`) back to `Worker A` advances generation strictly
  forward to `G+2`.
- **Incompatible releases**: Breaking schema or wire protocol releases declare
  `CompatibilityMode::MaintenanceWindow` and refuse rolling handoff cleanly.
