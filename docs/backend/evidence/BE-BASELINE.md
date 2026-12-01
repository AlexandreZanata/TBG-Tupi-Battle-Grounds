# TBG Origins — Technical & Operational Baseline Evidence (`BE00` / `BE23`)

Captured directly from repository state and live `tupibg-vps` (`srv1387060`)
before and during `phase/origins-be-foundation`.

## 1. Repository & Production Release Baseline (`2026-12-01`)

- **Live production commit on `tupibg-vps`**: `6a70c604` (`phase/origins-beta`,
  wire `1.5`, catalog rev `4`, `ADR-0027`)
- **Deployed package**: `/opt/tbg-origins/releases/origins-server-6a70c604`
  (all `17` files verified with `sha256sum -c`)
- **Catalog migration rebind**: confirmed `rev 3 -> rev 4` cleanly during
  `install-release.sh` with automatic PostgreSQL backup
- **Live VPS metrics (`curl http://127.0.0.1:8788/metrics`)**:
  - `tbg_origins_sessions`: `6`
  - `tbg_origins_residents`: `6`
  - `tbg_origins_delayed_ticks_total`: `0`
  - `tbg_origins_world_step_micros_max`: `609` (`0.61 ms`)
  - `tbg_origins_transfers_committed_total`: `3`
  - `tbg_origins_protocol_errors_total`: `0`
  - `tbg_origins_db_available`: `1`
  - `tbg-origins.service` RSS: `~2.5 MB`
- **Public TLS WebSocket**: `wss://api.tupibg.com/ws` confirmed `HTTP/1.1 101 Switching Protocols`
- **Installed desktop client check**: `~/.local/share/tbg-origins/current/bin/tbg-world-client`
  connected for 15 s (`--profile 15`), `exit 0`, `4066` entities, `1.5–1.8 ms`
  ECS update, zero protocol errors.

## 2. Production Host Audit (`tupibg-vps` / `srv1387060`)

- **Kernel / OS**: Linux `6.12.113+deb13-amd64` (Debian 13)
- **CPU**: `4` vCPUs (`AMD EPYC 9354P 32-Core Processor`, KVM)
- **RAM**: `15 GiB` total (`2.7 GiB` used, `12 GiB` available, `0` swap)
- **Disk**: `197 GiB` root (`138 GiB` used, `51 GiB` free / `74%` used)
- **Database**: PostgreSQL 19 active locally
- **TBG Classic status**: Zero Classic systemd services running or enabled;
  historical artifacts preserved read-only in `legacy/tbg-classic/`.

## 3. Local Verification Evidence (`phase/origins-be-foundation`)

Executed under `/tmp/tbg-validation-$(id -u).lock` with `CARGO_BUILD_JOBS=2`
and `CARGO_TARGET_DIR=/data/tbg-origins-af-target`:

1. **Formatting & Zero-Warning Check**:
   - `cargo fmt --check -p tbg-world-backend -p tbg-world-loadtest` -> **PASS**
   - `cargo check -p tbg-world-backend --all-targets -p tbg-world-loadtest --lib` -> **PASS (`0` warnings, `6.63 s`)**
2. **Integrity, Concurrency, Fencing & Fault-Injection Suite**:
   - `cargo test -p tbg-world-backend --test integrity_and_concurrency` -> **`14 passed; 0 failed` (`0.06 s`)**
   - Covers marketplace race, simultaneous trade weapon double-offer, reserved balance guard, full inventory -> bounded pending box spillover & cap rejection, duplicate kill reward idempotency, retry replay vs SHA-256 payload conflict, atomic craft rollback + upgrade + durability/repair, disconnect trade escrow release, expired listing rejection & reclaim, session takeover `session_generation` fence, rolling deploy `owner_generation` fencing + mini-boss counter snapshot preservation + interrupted handoff crash recovery + forward-generation rollback, simulated DB outage fail-closed without phantom mint, NPC `price_revision` mismatch + live content publish/rollback, two-phase combat consumable boundary, quests, scheduled world events, chat/mutes/guilds/escrow mail, experimental territory capture, personal storage, Postcard/UDS wire bounds, and full `reconcile_economy()` assertion.
3. **Local 20-Region x 50-Player (1,000 Active Players) Benchmark** (`debug` build, in-process):
   - `cargo test -p tbg-world-backend --test capacity_benchmark -- --nocapture` -> **PASS (`0.21 s`)**
   - `total_players`: `1000` (`20` regions x `50` players), `simulation_ticks`: `100`
   - `tick_duration_us`: `p50 = 1,611 us (1.61 ms)`, `p95 = 2,684 us (2.68 ms)`, `p99 = 2,854 us (2.85 ms)`, `max = 2,999 us (3.00 ms)`
   - `delayed_ticks_over_50ms`: `0`
   - `aoi_unique_cells_projected`: `27,660` serving `50,000` player views
   - `economic_tx_count`: `1,600` (`p50 = 78 us`, `p95 = 95 us`, `p99 = 121 us` in-process)
   - `ledger_transactions`: `2,279`, `total_circulating_tokens`: `250,601`, `total_fee_sink`: `99`, `economy_reconciled`: `true`
   - **Honest scope caveat**: This proves in-process Rust simulation/AOI/economy CPU & invariant integrity at 1,000 active players locally; real network WebSocket + live PostgreSQL 19 1,000-CCU qualification on `tupibg-vps` requires an isolated staging/maintenance window.
4. **CLI Content, Asset Cross-Validation & Migration Checksums**:
   - `tbg-backend-admin validate-content --content content/backend --assets assets/registry.json`:
     - `revision=1`, `sha256=6198ccd604f79ec6532e89a0bc6cee36bae46ccdbea4aadf3857a93bd032c1c5`, `17` items, `5` abilities, `4` creatures, `4` loot tables, `1` shop, `4` recipes, `3` quests, `1` event, `1` territory
     - `25` `visual_asset_id` references verified against `assets/registry.json`
   - `tbg-backend-admin list-migrations`:
     - `0004-be-accounts-economy.sql` (`sha256=f2263898f43925d6191c89ee040d1849c770940378487d6db942d39703efdcd1`)
     - `0005-be-commerce-social-ops.sql` (`sha256=7def2242bb9add1eefe0fe6202f416baac22f819d13cb744db60b834826805fb`)
5. **Shell Syntax Verification**:
   - `bash -n ops/origins/backup-verify.sh ops/origins/rolling-deploy.sh` -> **PASS**
6. **Deferred Checks (Queued for Consolidation / Owner Maintenance Window)**:
   - Live PostgreSQL 19 execution of `tbg-backend-admin migrate` against an isolated PG 19 database
   - Existing preview server/loadtest crate regression run (`cargo test -p tbg-world-server -p tbg-world-loadtest`) at consolidation
   - Progressive external WebSocket loadtest ladder (`10 -> 1000`) and dual-slot rolling deploy rehearsal on isolated staging/maintenance host
