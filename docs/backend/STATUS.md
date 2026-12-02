# TBG Origins — Backend Foundation Status

- **Updated**: 2026-12-01
- **Branch**: `phase/origins-be25-wiring` (PR #92, branched from `origin/main` `84fa4def`)
- **Live VPS release**: `origins-server-6a70c604` on `srv1387060` (`tupibg-vps`, wire 1.5 / catalog rev 4 / ADR-0027). **BE25 has NOT been deployed to `tupibg-vps` yet** (awaiting owner-approved deploy window).

## Status Words

1. **Implemented & PG-verified (local fixture)** — Wired end-to-end across WebSocket, Gateway, UDS, World Worker, loopback Admin HTTP, and real PostgreSQL 19 via `scripts/origins-db-fixture.sh`.
2. **Implemented in-memory** — Verified on `BackendEngine` and in-memory suites (also run in CI `server` lane).
3. **Partial** — Part of the scope exists; the gap is named explicitly.
4. **Published / Production-qualified** — Deployed on `tupibg-vps` and observed under external traffic in an approved maintenance window. **BE25 has NOT reached Published yet.**

| Domain | Phases | State | Published on VPS |
| --- | --- | --- | --- |
| Preview core, wire 1.5, ADR-0024–0027 | foundation | Live preview (`tbg-origins.service` on `8787`/`8788`, untouched by BE25) | Yes (`6a70c604`) |
| Audit, contracts `BE001–BE026`, docs | `BE00` | Updated to BE25 reality | Not applicable |
| Declarative catalog, world/backend/assets cross-check | `BE01`, `BE25 F8` | Implemented & PG-verified (`validate-content --world-content --assets`, JSON-only region/mob/weapon proof) | No |
| Accounts, sessions, progression, mounts | `BE02–BE03`, `BE25 F3/F5` | Implemented & PG-verified (`Argon2Pool`, `accounts`, `account_sessions`, takeover, refresh rotation, recovery, `ClaimPreviewCharacter`) | No |
| Items, inventory, storage, equipment, pending box | `BE04–BE05`, `BE25 F2/F3` | Implemented & PG-verified (`BindPolicy`, storage/inventory façades, SQL mint/commerce/hydration) | No |
| Wallet ledger, escrow, receipts, watermarks, outbox | `BE06–BE07`, `BE25 F3` | Implemented & PG-verified (canonical ASC lock order `BE013-I01`, zero-sum postings, `operation_watermarks`, `FOR UPDATE SKIP LOCKED` outbox relay & sweepers) | No |
| NPC shops, trade, marketplace, crafting, quests, events, social, territories | `BE08–BE11`, `BE25 F2/F3/F5` | Implemented & PG-verified (all façades exposed over Protocol v2 + dispatcher; SQL commerce/trade/market/mail verified) | No |
| Domain Protocol v2 (`DOMAIN_PROTOCOL_VERSION = 2`) | `BE12`, `BE25 F2` | Implemented & tested (golden hex fixture `domain_v2.hex`, v1 refused, zero-leakage `DomainReply`) | No |
| Loopback Admin API, RBAC, 0640 tokens, CLI | `BE13`, `BE25 F6` | Implemented & PG-verified (`/health/live`, live PG `/health/ready`, `/metrics`, `/admin/*`, append-only `admin_audit_logs`, `publish-content`/`rollback-content`) | No |
| Migrations `1004–1006` + idempotent cutover | `BE14`, `BE25 F1/F4` | Implemented & PG-verified (`1004–1006`, content-driven regions, `tbg-backend-admin cutover --dry-run\|--apply`, server wallet/XP dual-writes) | No |
| Capacity benchmark & local 200-bot loopback ladder | `BE15–BE16`, `BE25 F9` | Verified locally (`capacity-bench` 200p @ 4.98 ms p99; real loopback WS->GW->UDS->Worker->PG 200-bot ladder: 0 errors, 0 delayed ticks, 8 µs tick p99) | No (external VPS ladder pending) |
| Gateway, Workers (`--role gateway\|worker`), UDS, fencing, rolling deploy | `BE17–BE19`, `BE25 F5/F7` | Implemented & PG-verified (`tbg-world-server --role gateway\|worker`, `fenced_advance_region_owner`, `world_checkpoints`, `deployment_journal`, forward rollback & crash recovery, deployable systemd units + polkit rule) | No |
| Live content publish/rollback (migrator-only) | `BE20`, `BE25 F6` | Implemented & PG-verified (`content_revisions` migrator-only, worker UDS reload/rollback) | No |
| Metrics and `/health/ready` | `BE21`, `BE25 F5/F6` | Implemented & PG-verified (real 20 Hz tick, SQL pool, Argon2 queue metrics; live DB + shutdown readiness) | No |
| Backup timer & off-host pull script | `BE22`, `BE25 F7` | Implemented (`tbg-backup-verify.{service,timer}` daily 7-day retention + `pull-backups-offhost.sh` over SSH/rsync + SHA-256) | No (install on VPS pending) |
| Hosted CI (3 lanes, ADR-0017 Decision 10) | `BE25 F7` | Implemented (`tbg-world-backend` in-memory suites added to `server` lane; PG suites stay local) | Active on PR #92 |

## Baseline VPS Audit (`srv1387060`, measured 2026-12-01)

- **Hardware**: 4 vCPUs (`AMD EPYC 9354P 32-Core Processor`, KVM), 15 GiB RAM (`2.7 GiB` used, `12 GiB` available, `0` swap), 197 GiB root volume (`138 GiB` used, `51 GiB` free / 74%).
- **OS & services**: Debian 13 (`6.12.113+deb13-amd64`), PostgreSQL 19 (`postgresql@19-main`), Caddy, `tbg-origins.service` (active, `sessions=6`, `delayed_ticks=0`, `max_step=0.61 ms`), `tbg-origins-bots.service` (active).
- **TBG Classic**: no Classic systemd unit enabled or running; legacy code preserved in `legacy/tbg-classic/`.

## Test Inventory (Modularized — Zero King Files)

### In-Memory Suites (run in CI `server` + `core` lanes & locally)

| Crate / Target | Tests | Scope |
| --- | --- | --- |
| `tbg-world-core` (`p06_core`, `p06_content`, `adr0026_navigation`, `adr0028_ranged`) | 30 | Deterministic sim, content catalog, navigation, ADR-0028 Besta Tupi ranged combat |
| `tbg-world-protocol` (`p06_wire`, `adr0028_wire`) | 12 | Binary wire v1.6 contract & ranged intent codes |
| `tbg-world-backend` (`--lib`) | 3 | Operator token lookup, weak-token refusal, JSON errors |
| `tbg-world-backend` (`account_security/`) | 12 | Auth, refresh rotation, reuse revocation, recovery, `Argon2Pool` off-lock concurrency |
| `tbg-world-backend` (`economy_fixes/`) | 15 | Bound items, 24 h `OperationId` expiry watermark, trade sub-ops, expanded reconciliation, bounded logs |
| `tbg-world-backend` (`security_fixes/`) | 8 | Server-derived crafting station, kill reward proximity, PvP authority, secret redaction |
| `tbg-world-backend` (`distributed_fixes/`) | 23 | Gateway handoff, fencing, content revisions, ADR-0028 `besta_tupi` & animals/mounts/firearms pack |
| `tbg-world-backend` (`integrity_and_concurrency/`) | 14 | Scenarios 01–14 end-to-end domain integrity |
| `tbg-world-backend` (`protocol_v2/`) | 4 | Domain Protocol v2 golden hex fixtures, v1 rejection, zero-leakage `DomainReply`, engine façades |
| `tbg-world-backend` (`capacity_benchmark`) | 1 | In-process 20 × 50 player AOI + economy benchmark |

### Disposable PostgreSQL 19 Suites (`scripts/origins-db-fixture.sh`, local)

| Crate / Target | Tests | Scope |
| --- | --- | --- |
| `tbg-world-backend` (`backend_migrations_pg`) | 1 | Migrations `1004–1006`, idempotent re-run, preview compat, `1006` least-privilege grants, dynamic 3rd region `serra-verde`, checksum drift refusal |
| `tbg-world-backend` (`be25_persistence_pg/`) | 4 | 10-buyer market race, 10 opposing transfers + double trade commit, watermark compaction across restart hydration, refresh reuse revocation, fail-closed outage, outbox relay/DeadLetter, expiry sweepers, `reconcile_sql` |
| `tbg-world-backend` (`be25_cutover_pg`) | 1 | `cutover --dry-run` rollback, `--apply`, idempotent re-run, server wallet/XP dual-writes, single-use `ClaimPreviewCharacter`, `reconcile_sql` |
| `tbg-world-backend` (`be25_admin_loopback_pg/`) | 3 | Non-loopback bind refusal, 0644 token file refusal, loopback HTTP RBAC 401/403, transactional `admin_audit_logs`, PG append-only trigger refusal, `/health/ready` 200/503, migrator `publish-content`/`rollback-content` + UDS worker notify |
| `tbg-world-backend` (`be25_content_extensibility_pg/`) | 2 | ADR-0028 weapon drift rejection + JSON-only new region (`serra-dourada`), new mob (`serra_boar`), new weapon (`lanca_serra`) end-to-end on PG 19 |
| `tbg-world-server` (`p07`–`p10` contracts) | 11 | Preview server contract regression (migrations, multiplayer, predecessor, handoff, combat reward) |
| `tbg-world-server` (`be25_gateway_worker_pg/`) | 2 | Live WS -> Gateway -> UDS -> Worker -> PG session/takeover/fencing/metrics + dual-slot A→B rolling deploy, forward rollback (`2 -> 3`), crash recovery (`3 -> 4`) |
| `tbg-world-server` (`be25_load_ladder_pg`) | 1 | Local loopback 10 → 25 → 50 → 100 → 200 bot load ladder (`1,000` live E2E RPCs, 0 errors, 0 delayed ticks, 8 µs tick p99, `reconcile_sql` clean) |

## Recorded Measurements

Full recorded commands and outputs are in [BE-BASELINE](evidence/BE-BASELINE.md) §6.

## Pending Before Any Production Claim

1. Owner merge of PR #92 (`phase/origins-be25-wiring` -> `main`).
2. Owner-approved VPS deployment window to install release binaries, apply `tbg-backend-admin migrate` (`1004–1006`), run `tbg-backend-admin cutover --dry-run` then `--apply`, install `/etc/tbg-origins/admin-tokens.json` (`0640`), install polkit rule & systemd units (`tbg-gateway`, `tbg-world-worker@a`, `tbg-backup-verify.timer`), and perform Caddy upstream cutover (`8787` -> `8797`).
3. Off-host backup pull test from owner's PC (`ops/origins/pull-backups-offhost.sh`) and external staging/maintenance load validation beyond 200 local bots.
