# TBG Origins — Backend Phase Specs (`BE00–BE23`)

Specification of the 24 phases of the persistent backend foundation, aligned
with [ROADMAP](../ROADMAP.md) (which carries each phase's status) and the
contracts in [BE001–BE026](../contracts/BE001-BE026.md). Paths under `src/`
and `tests/` are in `crates/tbg-world-backend/`. "Done" lists what the code
does today; "Open" lists what the phase's gate still needs.

| Phase | Scope | Primary files | Done | Open |
| --- | --- | --- | --- | --- |
| `BE00` | Audit, contracts, baseline docs | `docs/backend/**`, `docs/contracts/INDEX.md` | VPS and repository baseline recorded; docs corrected to the code | — |
| `BE01` | Declarative backend content and asset validation | `content/backend/**`, `src/content.rs` | 17 items, 5 abilities, 4 creatures, 4 loot tables, 1 shop, 4 recipes, 3 quests, 1 event, 1 territory, 20 levels; manifest size and SHA-256 per file; internal references; `validate-content --assets` checks `assets/registry.json` | Registry check at load or publish |
| `BE02` | Accounts, Argon2id, sessions, roles, takeover | `src/accounts.rs` | Register, login, refresh rotation with chain lifetime and reuse revocation, logout, revoke, recovery, suspension, session-generation fence, bounded state | Persistence in `accounts`/`account_sessions`; Argon2 outside the engine lock |
| `BE03` | Progression and mounts | `src/progression.rs`, `content/backend/progression/levels.json` | Level from XP, starter mount, unlocks, switch, Evolution stage from mount XP | Persistence; wire handling |
| `BE04` | Items, 30-slot inventory, 60-slot storage, pending box | `src/{items,inventory,storage}.rs` | Unique instances in one location; stack move, split, merge, destroy, reserve; pending box (20) refuses overflow whole | Persistence; storage methods on the engine |
| `BE05` | Equipment, derived stats, durability, repair, upgrade | `src/equipment.rs`, `src/engine.rs` | Slot and level checks, swap, broken items give no stats, repair burns tokens, upgrades up to 15 | Durability wear from real combat |
| `BE06` | Wallet ledger, escrow, receipts, outbox | `src/{ledger,transactions}.rs` | Zero-sum postings, reserved balance, mail `EscrowPool`, SHA-256 request fingerprints, 24 h receipt retention, outbox retry and dead letter | Durable ledger and receipts; outbox consumer; retention watermark |
| `BE07` | Loot tables and consumable settlement | `src/{loot,combat_rules}.rs` | `WeightedSingle`, `WeightedMulti`, `Independent` plus guaranteed; kill reward once per key; consume-then-apply ability | Durable consumable settlement |
| `BE08` | NPC shops, nine-state trade, marketplace | `src/{npc_shop,trade,marketplace,maintenance}.rs`, `src/engine.rs` | Proximity, `price_revision`, stock; rehearsed trade settlement; market escrow, fee sink, paginated search; open-trade and listing caps; sweep | Persistence; wire handling |
| `BE09` | Crafting and upgrades | `src/engine.rs`, `src/crafting.rs` | All inputs, fee and room checked before any change; receipt | Station proximity (only an id match today) |
| `BE10` | Quest engine and world events | `src/{quests,world_events}.rs` | Event-driven progress; one claim per quest and per `(event_id, occurrence_id, character)` | Emitters for `DeliverItem` and `VisitRegion`; persistence |
| `BE11` | Social and experimental territories | `src/{social,territories}.rs` | Chat limits, mutes, blocks, friends, parties, guild roles, mail escrow claim and refund, windowed PvP, capture history | Server source for capture points; expired-mail sweeper; persistence |
| `BE12` | Versioned Postcard domain protocol | `src/protocol.rs` | 16 KiB frame bound, exact version 1, trailing-byte rejection, `Secret` redaction | A dispatcher |
| `BE13` | Admin API, CLI, audit log | `src/admin.rs`, `src/bin/tbg-backend-admin.rs` | Router with health, metrics, audit, suspend, grant; per-operator tokens; reasons; audit entries and receipts; CLI `validate-content`, `list-migrations`, `migrate`, `capacity-bench` | Mounting on loopback; routes or commands for publish, rollback, mute; durable `admin_audit_logs` |
| `BE14` | Migrations `1004–1005` | `migrations/backend/1004-*.sql`, `1005-*.sql`, `src/persistence.rs` | Own history table, checksums, server `1–3` prerequisite check, advisory locks, `lock_timeout`/`statement_timeout`, column grants, append-only audit trigger; applied, re-run and drift-refused on a throwaway PostgreSQL 19 (`tests/backend_migrations_pg.rs`) | VPS run in an approved window; a runtime adapter |
| `BE15` | 20-region x 50-player in-process benchmark | `src/capacity.rs`, `tests/capacity_benchmark.rs` | Tick and transaction percentiles, AOI reuse, reconciliation | Network and PostgreSQL measurement |
| `BE16` | Ten bot profiles and `10..1000` ladder | `crates/tbg-world-loadtest/src/profiles.rs` | Profile enum, workload mix, ladder constants | A driver that runs them |
| `BE17` | Gateway and UDS routing | `src/gateway.rs`, `ops/origins/systemd/tbg-gateway.service` | Per-IP limit, generation route checks, ordered handoff buffer, UDS frame codec | A gateway process with authentication and sockets; deployable unit |
| `BE18` | `RegionSnapshot` and checkpoint verification | `src/snapshots.rs` | Postcard payload with SHA-256, schema and header checks; excludes durable economy | Writing `world_checkpoints` |
| `BE19` | Dual-slot rolling deploy and fencing | `src/rolling_deploy.rs`, `src/persistence.rs`, `ops/origins/rolling-deploy.sh`, `ops/origins/systemd/tbg-world-worker@.service` | Headroom gate, drain generations, fenced commit, recovery that never undoes a cutover, forward rollback — all in memory; fenced `UPDATE` function | Durable `deployment_journal`; callers for the fenced update; worker role; deployable units |
| `BE20` | Live content management | `src/live_content.rs` | Monotonic revisions, recomputed digest, referenced-item check, pins block activation and rollback, rollback only to older active revisions | Route or command; durable `content_revisions` |
| `BE21` | Metrics and `/health/live`, `/health/ready` | `src/observability.rs` | Bounded-label Prometheus text, readiness from the database flag and content revision | Updating tick, handoff, fencing and session metrics; serving the router |
| `BE22` | Backup and restore verification | `ops/origins/backup-verify.sh` | `pg_dump -Fc`, checksum sidecar, isolated restore check, bounded retention ([RECOVERY](../RECOVERY.md)) | Timer; off-host encrypted copy; measured RTO |
| `BE23` | Integrity suite and honest report | `tests/*.rs`, `docs/backend/STATUS.md`, `docs/backend/evidence/BE-BASELINE.md` | 60 integration tests in 7 files plus 3 unit tests ([STATUS](../STATUS.md)) | Re-run and record results on the integrated tree |
