# TBG Origins — Backend Foundation Status

**Updated**: 2026-12-01  
**Branch**: `phase/origins-be-foundation` (branched from `phase/origins-beta` `6a70c604`)  
**Live VPS Release**: `origins-server-6a70c604` on `srv1387060` (`tupibg-vps`, wire 1.5 / catalog rev 4 / ADR-0027)

---

## Status Classification Rules

Every capability below distinguishes strictly among five independent states:
1. **Implemented** — Real executable Rust/SQL/ops code exists (zero mocks, zero `todo!()`).
2. **Verified** — Passed targeted automated unit, concurrency, fault-injection, or compile checks locally.
3. **Published** — Packaged and deployed on `tupibg-vps`.
4. **Production-Qualified** — Passed live PostgreSQL 19 migration, security gate, and soak testing under production topology.
5. **Proven Capacity** — Independently measured at target CCU over real sockets on production hardware.

| Domain / Track | Implemented | Verified | Published | Production-Qualified | Proven Capacity |
| --- | --- | --- | --- | --- | --- |
| Preview Core + Wire 1.5 + ADR-0024–0027 | Yes | Yes | Yes (`6a70c604`) | Protected Preview only | 6 bots live + 8-bot local P12 |
| `BE00` Audit, Contracts (`BE001–BE026`), Docs & Authoring Guide | Yes | Yes | Pending cutover | N/A (Docs) | N/A |
| `BE01` Public Accounts (Argon2id), Sessions, Characters & Progression | Yes | Yes (unit/integration) | Pending cutover | Pending live PG 19 + public auth review | Pending |
| `BE02–BE03` Data-Driven Catalog, Items, Inventory (30), Storage, Equipment & Mounts | Yes | Yes (unit/concurrency) | Pending cutover | Pending live PG 19 | Pending |
| `BE04` Wallet, Double-Entry Ledger, Escrow, Receipts, Outbox & Loot Tables | Yes | Yes (reconciled) | Pending cutover | Pending live PG 19 | Pending |
| `BE05–BE09` Combat Abilities, NPC Shops, Direct Trade, Global Market & Crafting | Yes | Yes (20-scenario suite) | Pending cutover | Pending live PG 19 | Pending |
| `BE10–BE11` Quests, Scheduled World Events, Chat/Mail/Party/Guild & Territories | Yes | Yes (unit/integration) | Pending cutover | Pending live PG 19 | Pending |
| `BE12` Admin CLI/API, Audit Log & Domain Binary Protocol | Yes | Yes (codec + auth tests) | Pending cutover | Pending TLS/ops wiring | Pending |
| `BE13–BE14` 20-Region Shared-Pool Engine + Backend Lab (10 Bot Profiles) | Yes | Yes (local 1,000-player sim benchmark) | Pending cutover | Pending external VPS network soak | **Local in-process 1,000-player sim measured; VPS network 1,000 CCU NOT YET PROVEN** |
| `BE15–BE18` Gateway/UDS Router, Region Snapshots, Dual-Slot Rolling Deploy & Fencing, Live Content | Yes | Yes (handoff + stale-owner fencing tests) | Pending cutover | Pending dual-slot VPS rehearsal | Pending |
| `BE19–BE20` Expand-and-Contract Migrations (`0004–0005`), Backup/Restore Scripts, Observability | Yes | SQL + checksums + unit verified | Scripts ready | Pending live PG 19 migration run | Pending |

## Baseline VPS Audit (`srv1387060`, measured 2026-12-01)
- **Hardware**: 4 vCPUs (`AMD EPYC 9354P 32-Core Processor`, KVM), 15 GiB RAM (`2.7 GiB` used, `12 GiB` available, `0` swap), 197 GiB root volume (`138 GiB` used, `51 GiB` free / 74%).
- **OS & Services**: Debian 13 (`6.12.113+deb13-amd64`), PostgreSQL 19 (`postgresql@19-main`), Caddy, `tbg-origins.service` (active, `sessions=6`, `delayed_ticks=0`, `max_step=0.61 ms`), `tbg-origins-bots.service` (active).
- **TBG Classic**: Verified zero Classic systemd units enabled or running; legacy code preserved in `legacy/tbg-classic/`.

## Latest Local Verification Measurements (2026-12-01, `phase/origins-be-foundation`)
- `cargo fmt --check` & `cargo check -p tbg-world-backend --all-targets -p tbg-world-loadtest --lib`: **PASS (`0` warnings)**
- `integrity_and_concurrency`: **`14/14` passed (`0.06 s`)**, `reconcile_economy()` verified after every scenario
- `capacity_benchmark` (1,000 players across 20 regions, `debug` build): `tick p95 = 2.68 ms`, `p99 = 2.85 ms`, `0` delayed ticks, `2,279` balanced ledger tx, `economy_reconciled = true`
- `tbg-backend-admin validate-content`: `17` items + `25` `visual_asset_id` references verified against `assets/registry.json`
- **Pending Production Gates**: Live PG 19 `0004–0005` migration rehearsal, consolidation test pass on unchanged crates, and external-network 1,000-CCU progressive ladder (`10 -> 1000`) in an approved maintenance/staging window.
