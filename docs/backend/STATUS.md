# TBG Origins — Backend Foundation Status

- **Updated**: 2026-12-01
- **Branch**: `phase/origins-be-foundation` (branched from `phase/origins-beta` `6a70c604`)
- **Live VPS release**: `origins-server-6a70c604` on `srv1387060` (`tupibg-vps`, wire 1.5 / catalog rev 4 / ADR-0027). The live release contains none of `crates/tbg-world-backend`.

## Status Words

1. **Implemented in-memory, unwired** — Rust code in `crates/tbg-world-backend`
   works on `BackendEngine` state and its tests; nothing persists it and no
   network path reaches it.
2. **Partial** — part of the scope exists; the gap is named.
3. **Planned** — target design with no implementation.
4. **Tested** — a named test in the crate asserts it; see the result record in
   [BE-BASELINE](evidence/BE-BASELINE.md).
5. **Published / Production-qualified / Proven capacity** — deployed on
   `tupibg-vps`, passed live PostgreSQL and soak gates, or measured at target
   CCU over real sockets. **No backend scope has reached any of these.**

| Domain | Phases | State | Published |
| --- | --- | --- | --- |
| Preview core, wire 1.5, ADR-0024–0027 | foundation | Live preview (6 bots on the VPS) | Yes (`6a70c604`) |
| Audit, contracts `BE001–BE026`, docs | `BE00` | Docs, corrected to the code | Not applicable |
| Declarative catalog and asset check | `BE01` | Implemented; used by CLI, tests, benchmark | No |
| Accounts, sessions, progression, mounts | `BE02–BE03` | Implemented in-memory, unwired | No |
| Items, inventory, storage, equipment | `BE04–BE05` | Implemented in-memory, unwired | No |
| Wallet ledger, escrow, receipts, outbox, loot, abilities | `BE06–BE07` | Implemented in-memory, unwired | No |
| NPC shops, trade, marketplace, crafting | `BE08–BE09` | Implemented in-memory, unwired | No |
| Quests, world events, social, territories | `BE10–BE11` | Partial (see [ROADMAP](ROADMAP.md)) | No |
| Domain protocol, admin router, CLI | `BE12–BE13` | Codec and router unwired; CLI has `validate-content`, `list-migrations`, `migrate`, `capacity-bench` | No |
| Migrations `1004–1005` | `BE14` | SQL and migrator implemented; applied only to a throwaway PostgreSQL 19 (`backend_migrations_pg`); not on the VPS; no runtime adapter | No |
| In-process capacity benchmark, bot profiles | `BE15–BE16` | Benchmark implemented in-process; profiles are definitions only | No |
| Gateway, snapshots, rolling deploy, live content | `BE17–BE20` | In-memory models; journal not durable; no fenced PostgreSQL write; units not deployable | No |
| Metrics and health | `BE21` | Partial; router unmounted | No |
| Backup verification | `BE22` | Script implemented, run by hand; no timer; no off-host copy | No (added after `6a70c604`) |
| Integrity suite | `BE23` | Tests written (below) | Not applicable |

## Baseline VPS Audit (`srv1387060`, measured 2026-12-01)

- **Hardware**: 4 vCPUs (`AMD EPYC 9354P 32-Core Processor`, KVM), 15 GiB RAM (`2.7 GiB` used, `12 GiB` available, `0` swap), 197 GiB root volume (`138 GiB` used, `51 GiB` free / 74%).
- **OS & services**: Debian 13 (`6.12.113+deb13-amd64`), PostgreSQL 19 (`postgresql@19-main`), Caddy, `tbg-origins.service` (active, `sessions=6`, `delayed_ticks=0`, `max_step=0.61 ms`), `tbg-origins-bots.service` (active).
- **TBG Classic**: no Classic systemd unit enabled or running; legacy code preserved in `legacy/tbg-classic/`.

## Tests in `crates/tbg-world-backend`

| File | Tests | Scope |
| --- | --- | --- |
| `tests/integrity_and_concurrency.rs` | 14 | Scenarios 01–14: market race, double-offered weapon, reserved balance, pending box, idempotency, crafting, trade disconnect, expired listing, session takeover, rolling-deploy fencing and recovery, database-outage switch, price revision and content publish/rollback, consumables, quests, events, social, mail, territories, wire bounds |
| `tests/distributed_fixes.rs` | 20 | Gateway handoff order and buffers, drain and commit fencing, recovery, generations, content revisions and pins, windowed PvP, territory and shop resync, snapshot tamper checks |
| `tests/economy_fixes.rs` | 10 | Reclaim once, stack paths, trade rollback into full inventory, mail escrow and refund, reward rehearsal, admin replays and content rights |
| `tests/account_security.rs` | 10 | Refresh rotation and chain lifetime, session cap, login oracles (a locked account answers wrong passwords like an unknown one), per-account lock, recovery, email rules, registration throttle, Debug redaction |
| `tests/security_fixes.rs` | 6 | Server-side PvP, guild chat ownership, commerce caps, maintenance sweep, secret redaction, audit ids unique after trimming |
| `tests/capacity_benchmark.rs` | 1 | In-process 20 × 50 player benchmark on 250 accounts, per-category failure counts, reconciliation |
| `tests/backend_migrations_pg.rs` | 1 | `1004–1005` on a throwaway PostgreSQL 19 (`scripts/origins-db-fixture.sh`): refused without the preview schema, applied, re-run as a no-op, preview migrator still accepted, checksum drift refused |
| `src/admin.rs` (unit) | 3 | Operator token mapping, weak-token refusal, JSON errors |

"Two concurrent buyers" and similar scenarios call one engine sequentially;
the engine is single-threaded, so no test runs operations in parallel. The
capacity benchmark registers accounts with the fast test Argon2 profile, seeds
goods and tokens directly and calls engine methods without logging in.

## Recorded Measurements

[BE-BASELINE](evidence/BE-BASELINE.md) holds the recorded commands and
results: formatting and `cargo check`, the integrity suite, the in-process
benchmark re-run after the audit (its earlier figures are retired there),
`validate-content`, `list-migrations` for `1004–1005`, and the PostgreSQL 19
migration run. Commit `c06bcdea` records the other suites passing (lib 3,
`account_security` 9, `capacity_benchmark` 1, `distributed_fixes` 20,
`economy_fixes` 10, `integrity_and_concurrency` 14, `security_fixes` 5). The
benchmark is an in-memory CPU measurement, not a capacity claim for the VPS.

## Pending Before Any Production Claim

- A dispatcher and a SQL adapter that persist accounts, sessions, wallets,
  items, receipts and audit rows in the `1004–1005` tables, with Argon2 outside
  the engine lock.
- `tbg-backend-admin migrate` on the VPS in an approved window (the throwaway
  PostgreSQL 19 run passed).
- Gateway and worker roles, a durable deployment journal and fenced writes
  before any unit template becomes deployable.
- The external-network `10 → 1000` ladder in an approved staging or
  maintenance window.
