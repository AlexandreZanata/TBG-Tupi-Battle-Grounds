# TBG Origins — Dual-Slot Rolling Deploy & Authority Handoff (`BE020`, `BE023`)

## 0. Status Today

No rolling deploy exists. Releases are installed by
`ops/origins/install-release.sh`, which stops the live service, backs up,
migrates and restarts it ([OPERATIONS](../OPERATIONS.md)); players are
disconnected for that window.

What exists:

- `crates/tbg-world-backend/src/rolling_deploy.rs`: an **in-memory model** of
  the controller, the deployment journal (a `BTreeMap`), region ownership,
  `owner_generation` fencing and crash recovery, exercised by
  `tests/integrity_and_concurrency.rs`. Nothing persists it; no binary runs it.
- `crates/tbg-world-backend/src/persistence.rs`: `fenced_advance_region_owner`,
  a fenced `UPDATE` of `tbg_origins.region_ownership`. It has **no caller**.
- `migrations/backend/1005`: the `region_ownership`, `world_checkpoints` and
  `deployment_journal` tables. No code writes `world_checkpoints` or
  `deployment_journal`, so **no PostgreSQL write is fenced yet**.
- `ops/origins/rolling-deploy.sh`: validates `ACTIVE CANDIDATE` (each exactly
  `a` or `b`, and different), checks available RAM and free disk, then
  **refuses** with exit code `3`. It starts and stops nothing, performs no
  handoff and writes no journal row. `systemctl is-active` was removed as a
  readiness signal: it only proves a process started.
- `ops/origins/systemd/tbg-gateway.service`, `tbg-world-worker@.service` and
  `tbg-deploy-controller.service`: **not deployable** templates guarded by
  `AssertPathExists=` on markers that must never exist
  ([DEPLOYMENT](DEPLOYMENT.md)). `tbg-world-server` has no gateway or worker
  role and no binary serves a worker readiness endpoint.

Everything below is **Planned** target design.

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
