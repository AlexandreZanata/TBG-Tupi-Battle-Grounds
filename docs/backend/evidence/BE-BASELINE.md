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
and `CARGO_TARGET_DIR=/data/tbg-origins-af-target` (audit re-runs:
`/data/tbg-origins-be-target`):

1. **Formatting & Zero-Warning Check**:
   - `cargo fmt --check -p tbg-world-backend -p tbg-world-loadtest` -> **PASS**
   - `cargo check -p tbg-world-backend --all-targets -p tbg-world-loadtest --lib` -> **PASS (`0` warnings, `6.63 s`)**
2. **Integrity, Concurrency, Fencing & Fault-Injection Suite**:
   - `cargo test -p tbg-world-backend --test integrity_and_concurrency` -> **`14 passed; 0 failed` (`0.06 s`)**
   - Covers marketplace race, simultaneous trade weapon double-offer, reserved balance guard, full inventory -> bounded pending box spillover & cap rejection, duplicate kill reward idempotency, retry replay vs SHA-256 payload conflict, atomic craft rollback + upgrade + durability/repair, disconnect trade escrow release, expired listing rejection & reclaim, session takeover `session_generation` fence, rolling deploy `owner_generation` fencing + mini-boss counter snapshot preservation + interrupted handoff crash recovery + forward-generation rollback, simulated DB outage fail-closed without phantom mint, NPC `price_revision` mismatch + live content publish/rollback, two-phase combat consumable boundary, quests, scheduled world events, chat/mutes/guilds/escrow mail, experimental territory capture, personal storage, Postcard/UDS wire bounds, and full `reconcile_economy()` assertion.
3. **Local 1,000-player capacity benchmark** (in-process, re-run after the 2026-12-01 audit):
   - `cargo test --release -p tbg-world-backend --test capacity_benchmark -- --nocapture` -> **PASS**
   - `1,000` characters on `250` real accounts (`4` each, the account cap), created
     through `create_character`; `20` region instances alternating the two content
     regions (`capital`, `outer_forest`); `100` simulated ticks
   - `tick_duration_us`: `p50 = 797`, `p95 = 1,546`, `p99 = 1,767`, `max = 1,903`;
     `delayed_ticks_over_50ms = 0`
   - `aoi_unique_cells_projected = 27,660` serving `50,000` player views
   - `economic_tx_count = 1,499` committed state-changing operations, every one
     attempted and counted: farm `900`, market list `100`, market buy `99`, trade
     `200`, craft `100`, ability `100`, all with `0` failures; `100` market searches
     are reported apart as `read_ops` and are not in the latency samples
   - economic latency in-process: `p50 = 34 us`, `p95 = 106 us`, `p99 = 144 us`
   - `ledger_transactions = 2,299`, `total_circulating_tokens = 250,601`,
     `total_fee_sink = 99`, `economy_reconciled = true`
   - **Scope.** One process, one engine lock, no network, no PostgreSQL, no
     persistence, no client protocol. It measures the in-memory domain engine's CPU
     cost and invariants only. It is not a capacity claim for `tupibg-vps`: that needs
     the networked load ladder and real PostgreSQL writes in a maintenance window.
   - **Correction.** The earlier figures in this file (`1,600` transactions,
     debug build) came from a benchmark that wrote characters straight into the
     engine maps under one shared account, used region ids absent from the content
     catalog, counted searches as transactions and ignored failed operations (a
     failed buy or trade still produced a latency sample). Those numbers are retired.
4. **CLI Content, Asset Cross-Validation & Migration Checksums**:
   - `tbg-backend-admin validate-content --content content/backend --assets assets/registry.json`:
     - `revision=1`, `sha256=6198ccd604f79ec6532e89a0bc6cee36bae46ccdbea4aadf3857a93bd032c1c5`, `17` items, `5` abilities, `4` creatures, `4` loot tables, `1` shop, `4` recipes, `3` quests, `1` event, `1` territory
     - `25` `visual_asset_id` references verified against `assets/registry.json`
   - `tbg-backend-admin list-migrations` (renumbered by the audit so they never
     collide with the preview server's versions):
     - `1004-be-accounts-economy.sql` (`sha256=f963fa4858031cb3d233ab8e11328c6e22cd8c2a0f0234edcec1d71c18699d57`)
     - `1005-be-commerce-social-ops.sql` (`sha256=fe92935f8cf8263223d9dfc8ae1714f212700b21a2b248a34b5987a0d5efc4e8`)
   - Real PostgreSQL 19 (throwaway, `scripts/origins-db-fixture.sh`):
     `tbg-world-server migrate`, then `tbg-backend-admin migrate` applied
     `[1004, 1005]`, a second run applied `[]`, and the preview migrator still
     accepted the database. `cargo test -p tbg-world-backend --test
     backend_migrations_pg` repeats this and also checks refusal without the
     preview schema and refusal of a drifted checksum -> **1 passed**.
     The runtime role has column-level `UPDATE` only where state changes, and
     ledgers, receipts and `admin_audit_logs` are `SELECT, INSERT` only.
5. **Shell Syntax Verification**:
   - `bash -n ops/origins/backup-verify.sh ops/origins/rolling-deploy.sh` -> **PASS**
6. **Deferred Checks (Queued for Consolidation / Owner Maintenance Window)**:
   - Existing preview server/loadtest crate regression run (`cargo test -p tbg-world-server -p tbg-world-loadtest`) at consolidation
   - Progressive external WebSocket loadtest ladder (`10 -> 1000`) and dual-slot rolling deploy rehearsal on isolated staging/maintenance host

## 4. Audit Follow-up Verification (`phase/origins-be-pending`, 2026-12-01)

Executed under `/tmp/tbg-validation-$(id -u).lock` with `CARGO_BUILD_JOBS=2`
and `CARGO_TARGET_DIR=/data/tbg-origins-be-pending-target`:

1. **Zero-Compile Formatting, Diff & Registry Checks**:
   - `git diff origin/main..HEAD --check` -> **PASS (`exit 0`)**
   - `cargo fmt --all -- --check` -> **PASS (`exit 0`)**
   - `python3 scripts/refresh-content-catalog.py --check` -> **PASS (`exit 0`)**
   - `python3 tools/assets/cli.py registry --check` -> **PASS (`exit 0`, revision `128`, `0` findings)**
2. **All-Targets Warning Check (`tbg-world-backend`)**:
   - `cargo check -p tbg-world-backend --all-targets` -> **PASS (`0` warnings, `3.01 s`)**
3. **Scoped Unit & Integration Tests (`tbg-world-backend`)**:
   - `cargo test -p tbg-world-backend --lib --test account_security --test economy_fixes --test security_fixes --test distributed_fixes --test integrity_and_concurrency`:
     - `--lib` (`src/admin.rs` unit): **`3 passed; 0 failed` (`0.00 s`)**
     - `account_security`: **`12 passed; 0 failed` (`1.13 s`)** (includes production-cost off-lock `Argon2Pool` semaphore bound & TOCTOU race tests)
     - `distributed_fixes`: **`22 passed; 0 failed` (`0.03 s`)** (includes recipe upgrade target / quest objective target validation & live metrics tests)
     - `economy_fixes`: **`15 passed; 0 failed` (`0.28 s`)** (includes bound-item refusals, 24 h per-actor `OperationId` expiry watermark, trade sub-op & market cancel idempotency, expanded reconciliation, bounded checkpointed ledger & item tx logs)
     - `integrity_and_concurrency`: **`14 passed; 0 failed` (`0.07 s`)**
     - `security_fixes`: **`8 passed; 0 failed` (`0.13 s`)** (includes server-derived crafting station proximity & kill reward region/range checks)
   - `cargo test -p tbg-world-backend --test capacity_benchmark` -> **`1 passed; 0 failed` (`2.85 s`)** (debug profile; zero category failures, expanded reconciliation green)
4. **Content Bundle & Asset Cross-Validation**:
   - `cargo run -p tbg-world-backend --bin tbg-backend-admin -- validate-content --content content/backend --assets assets/registry.json`:
     - `OK content bundle valid: revision=1 sha256=6add4bb8bb7a33063b8448c44f1d8a52bb0e4d1890cd9f287be0b75199e7b72c items=17 abilities=5 creatures=4 loot_tables=4 shops=1 recipes=4 quests=3 events=1 territories=1`
     - `OK visual_asset_id cross-validation passed (25 references verified against assets/registry.json)`
5. **Deferred Checks (Not Executed on This Front)**:
   - `scripts/origins-db-fixture.sh cargo test -p tbg-world-backend --test backend_migrations_pg`: deferred because `migrations/backend/1004–1005` and `src/persistence.rs` were untouched (`--all-targets` verified compile; prior PostgreSQL 19 pass recorded in §3 above).
   - Full workspace test suite / release capacity benchmark / networked `10 -> 1000` load ladder: deferred per `docs/VALIDATION.md` (requires explicit owner request).
   - `besta_tupi` alignment with ADR-0028: deferred until branch `phase/origins-aaa-visual-and-crossbow` is merged into `main`.

## 5. AI-First Modular Refactoring & Carnotaurus/ADR-0028 Integration (`phase/origins-be-pending`, 2026-12-01)

After absorbing `phase/origins-carnotaurus-mount` (including `phase/origins-aaa-visual-and-crossbow` / ADR-0028), aligning `besta_tupi` and adding all new mounts, fauna, saddles and firearms to `content/backend/`, and decomposing all 9 multi-concern backend files (`engine.rs`, `accounts.rs`, `content.rs`, `inventory.rs`, `ledger.rs`, `reconciliation.rs`, `rolling_deploy.rs`, `social.rs`, `capacity.rs`) into 74 single-responsibility files (max 383 lines, every file starting with `//!`):

- `git diff origin/main..HEAD --check` & `cargo fmt --all -- --check` -> **PASS (`exit 0`)**
- `python3 scripts/refresh-content-catalog.py --check` & `python3 tools/assets/cli.py registry --check` -> **PASS (rev `172`, `0` findings)**
- `cargo metadata --locked --no-deps --format-version 1` -> **PASS**
- `cargo test -p tbg-world-backend --lib --test account_security --test economy_fixes --test security_fixes --test distributed_fixes --test integrity_and_concurrency --test capacity_benchmark` -> **PASS (`3 + 12 + 15 + 8 + 23 + 14 + 1 = 76 passed; 0 failed`)**
- `tbg-backend-admin validate-content --content content/backend --assets assets/registry.json` -> **PASS (`23` items, `6` creatures, `6` loot tables, `8` recipes, `39` visual references verified)**
- `cargo test --locked -p tbg-world-core --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract --test adr0028_ranged_contract` -> **PASS (`12 + 7 + 9 + 2 = 30 passed; 0 failed`)**
- `cargo test --locked -p tbg-world-protocol --test p06_wire_contract --test adr0028_wire_contract` -> **PASS (`10 + 2 = 12 passed; 0 failed`)**
- `cargo check --locked -p tbg-world-server --bin tbg-world-server -p tbg-world-loadtest --bin tbg-world-loadtest` -> **PASS (`0` warnings)**
- Deferred: `backend_migrations_pg` (migrations `1004–1005` and `persistence.rs` untouched), cold native/WASM `tbg-world-client` Bevy build (`riders.rs` conflict resolved manually preserving both calibration and ADR-0028), full workspace suite (`docs/VALIDATION.md`).

## 6. BE25 Full Wiring Verification (`phase/origins-be25-wiring`, PR #92, 2026-12-01)

Executed once on the consolidated BE25 tree under `/tmp/tbg-validation-$(id -u).lock` with `CARGO_BUILD_JOBS=2` and `CARGO_TARGET_DIR=/data/tbg-origins-be25-target` (all PostgreSQL suites against fresh disposable PG 19 containers via `scripts/origins-db-fixture.sh`):

1. **Static, Formatting, Registry & Binary Checks**:
   - `cargo fmt --all -- --check` -> **PASS (`exit 0`)**
   - `git diff origin/main..HEAD --check` -> **PASS (`exit 0`)**
   - `python3 scripts/refresh-content-catalog.py --check` -> **PASS (`exit 0`)**
   - `python3 tools/assets/cli.py registry --check` -> **PASS (rev `172`, `0` findings)**
   - `cargo metadata --locked --no-deps --format-version 1` -> **PASS**
   - `bash -n` & `shellcheck` on `ops/origins/{rolling-deploy,pull-backups-offhost,backup-verify}.sh` -> **PASS (`0` warnings)**
   - `systemd-analyze verify --recursive-errors=no` on all 5 units (`tbg-gateway`, `tbg-world-worker@`, `tbg-deploy-controller`, `tbg-backup-verify.{service,timer}`) -> **PASS (zero directive errors; only expected absent `/opt/tbg-origins/current/...` paths on dev host)**
   - `cargo check --locked -p tbg-world-server --bin tbg-world-server -p tbg-world-backend --bin tbg-backend-admin -p tbg-world-loadtest --bin tbg-world-loadtest` -> **PASS (`0` warnings)**
2. **In-Memory Unit, Contract & Integrity Suites (`122 passed; 0 failed`)**:
   - `tbg-world-core`: `p06_core_contract` (`12`), `p06_content_contract` (`7`), `adr0026_navigation_contract` (`9`), `adr0028_ranged_contract` (`2`) -> **`30 passed`**
   - `tbg-world-protocol`: `p06_wire_contract` (`10`), `adr0028_wire_contract` (`2`) -> **`12 passed`**
   - `tbg-world-backend`: `--lib` (`3`), `account_security` (`12`), `economy_fixes` (`15`), `security_fixes` (`8`), `distributed_fixes` (`23`), `integrity_and_concurrency` (`14`), `protocol_v2` (`4`), `capacity_benchmark` (`1`) -> **`80 passed`**
3. **Unified World + Backend + Asset Cross-Validation**:
   - `tbg-backend-admin validate-content --content content/backend --world-content content --assets assets/registry.json`:
     - `OK content bundle valid: revision=1 sha256=29e7ac7096f60392fc541ecb38646b4710b10f3e5abff8f8f83f31076dc6071b items=23 abilities=5 creatures=6 loot_tables=6 shops=1 recipes=8 quests=3 events=1 territories=1`
     - `OK world/backend/asset cross-validation passed (regions=2 species=4 weapons=1 asset_refs=39)`
4. **In-Process 200-Player Capacity Benchmark (`2` regions × `100` players × `100` ticks, debug)**:
   - `tick_duration_us`: `p50 = 2,407`, `p95 = 4,576`, `p99 = 4,982`, `max = 5,683`; `delayed_ticks_over_50ms = 0`
   - `economic_tx_count = 1,444`, `economic_tx_us_p99 = 445`, `economy_reconciled = true`
5. **Disposable PostgreSQL 19 Suites (`scripts/origins-db-fixture.sh`, `25 passed; 0 failed` across 12 suites)**:
   - `tbg-world-backend :: backend_migrations_pg`: **`1 passed` (`0.41 s`)** (`1004–1006`, least-privilege `1006` grants, 3rd region `serra-verde` dynamic registration, drift refusal)
   - `tbg-world-backend :: be25_persistence_pg`: **`4 passed` (`1.21 s`)** (10-buyer race, 10 opposing transfers + double trade commit, watermark compaction across restart hydration, refresh reuse chain revocation, fail-closed outage, outbox relay/DeadLetter, expiry sweepers, `reconcile_sql`)
   - `tbg-world-backend :: be25_cutover_pg`: **`1 passed` (`0.71 s`)** (dry-run rollback, apply, idempotent re-run, server wallet/XP dual-writes, single-use `ClaimPreviewCharacter`, `reconcile_sql`)
   - `tbg-world-backend :: be25_admin_loopback_pg`: **`3 passed` (`0.74 s`)** (non-loopback bind refusal, 0644 token file refusal, loopback HTTP RBAC 401/403, transactional `admin_audit_logs`, PG append-only trigger refusal, `/health/ready` 200/503, migrator `publish-content`/`rollback-content` + UDS worker notify)
   - `tbg-world-backend :: be25_content_extensibility_pg`: **`2 passed` (`0.35 s`)** (ADR-0028 weapon drift rejection + JSON-only `serra-dourada` region, `serra_boar` mob, `lanca_serra` weapon end-to-end with PG 19 + `reconcile_sql`)
   - `tbg-world-server :: p07_server_contract`: **`4 passed` (`10.41 s`)**
   - `tbg-world-server :: p08_multiplayer_contract`: **`1 passed` (`11.26 s`)**
   - `tbg-world-server :: p08_predecessor_contract`: **`1 passed` (`0.80 s`)**
   - `tbg-world-server :: p09_handoff_contract`: **`2 passed` (`3.30 s`)**
   - `tbg-world-server :: p10_combat_reward_contract`: **`3 passed` (`16.96 s`)**
   - `tbg-world-server :: be25_gateway_worker_pg`: **`2 passed` (`1.18 s`)** (WS auth/takeover/fencing/metrics + real dual-slot A→B rolling deploy, forward rollback `2 -> 3`, crash recovery `3 -> 4`)
   - `tbg-world-server :: be25_load_ladder_pg` (4-thread runtime, real loopback WS -> Gateway -> UDS -> Worker -> PG 19, `1,000` live E2E RPCs across `200` bots): **`1 passed` (`1.80 s`)**:
     - `10` bots: `168 ms`, bot flow p95 `167 ms`, `4` ticks, `0` delayed, tick p99 `6 us`, DB wait p99 `15 us`, Argon2 p99 `62.1 ms`, `0` errors
     - `25` bots: `104 ms`, bot flow p95 `104 ms`, `6` ticks, `0` delayed, tick p99 `8 us`, DB wait p99 `6 us`, Argon2 p99 `62.1 ms`, `0` errors
     - `50` bots: `149 ms`, bot flow p95 `147 ms`, `9` ticks, `0` delayed, tick p99 `8 us`, DB wait p99 `6 us`, Argon2 p99 `68.1 ms`, `0` errors
     - `100` bots: `357 ms`, bot flow p95 `346 ms`, `16` ticks, `0` delayed, tick p99 `8 us`, DB wait p99 `6.93 ms`, Argon2 p99 `161.0 ms`, `0` errors
     - `200` bots: `572 ms`, bot flow p95 `564 ms`, `27` ticks, `0` delayed, tick p99 `8 us`, DB wait p99 `2.80 ms`, Argon2 p99 `283.9 ms`, `0` errors; `200` persisted characters; `reconcile_sql` clean (`0` unbalanced, `0` mismatches, `0` duplicate instances).
6. **Explicitly Deferred (Not Executed Here)**:
   - Cold Bevy client (`tbg-world-client`) native/WASM compile & visual check: `tbg-world-client` was untouched by BE25.
   - Live `tupibg-vps` deployment, production migration `1004–1006`, Caddy upstream cutover (`8787` -> `8797`), and external-network load ladder `> 200` bots: strictly awaits owner-approved merge of PR #92 and deploy window.
