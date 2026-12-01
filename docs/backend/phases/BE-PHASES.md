# TBG Origins — Backend Phase Specs (`BE00–BE23`)

Consolidated executable specification for all 24 phases of the persistent
MMORPG backend foundation, aligned with `docs/backend/ROADMAP.md` and
`docs/backend/contracts/BE001-BE026.md`.

| Phase | Scope | Primary Files | Acceptance Gate |
| --- | --- | --- | --- |
| `BE00` | Audit, contracts `BE001–BE026`, baseline docs | `docs/backend/**`, `docs/contracts/INDEX.md` | Real VPS + repo baseline documented; zero contradiction with `C001–C028` |
| `BE01` | Declarative backend content & asset validation | `content/backend/**`, `crates/tbg-world-backend/src/content.rs` | 16 items, abilities, creatures, loot, shop, recipes, quests, event, territory, levels pass SHA-256 & `assets/registry.json` check |
| `BE02` | Public accounts, Argon2id, sessions, roles, takeover | `src/accounts.rs`, `migrations/backend/0004-*.sql` | Register/login/refresh/logout/revoke/recover/suspend; session generation fence rejects stale commands |
| `BE03` | Persistent character progression & multi-mount | `src/progression.rs`, `content/backend/progression/levels.json` | Level/XP/stats/mounts/active mount/Evolution unlock server-authoritative |
| `BE04` | Universal items, 30-slot inventory, 60-slot storage, pending box | `src/items.rs`, `src/inventory.rs`, `src/storage.rs` | Single-occupancy unique instances, stack ops, bounded spillover to pending box |
| `BE05` | 10-slot equipment, derived stats, durability/repair/upgrade | `src/equipment.rs` | Level/slot checks, atomic swap, broken item gives 0 stats, repair/upgrade atomic |
| `BE06` | Double-entry wallet ledger, escrow, receipts, outbox | `src/wallet.rs`, `src/ledger.rs`, `src/transactions.rs` | Exact zero-sum ledger, reserved cannot be double-spent, SHA-256 idempotency, deadlock-free lock order |
| `BE07` | Configurable loot tables & combat consumable settlement | `src/loot.rs`, `src/combat_rules.rs` | `WeightedSingle`/`WeightedMulti`/`Independent` + guaranteed; two-phase consumable boundary |
| `BE08` | NPC shops, 9-state direct trade, global marketplace | `src/npc_shop.rs`, `src/trade.rs`, `src/marketplace.rs` | Proximity + `price_revision` + stock; 9-state trade escrow; market escrow + fee sink + paginated search |
| `BE09` | Atomic crafting & deterministic upgrades | `src/crafting.rs` | Inputs + fee consumed atomically; failure rolls back cleanly; receipt persisted |
| `BE10` | 6-type quest engine & scheduled world events | `src/quests.rs`, `src/world_events.rs` | Event-driven progress; idempotent one-time rewards per quest and `(event_id, occurrence_id)` |
| `BE11` | Social (chat, friends, blocks, parties, guilds, escrow mail) & experimental territories | `src/social.rs`, `src/territories.rs` | Rate-limited chat, mute/block enforcement, guild roles, mail escrow claim/refund, opt-in PvP territory |
| `BE12` | Versioned Postcard domain protocol | `src/protocol.rs` | Bounded `16 KiB` frame check, version gate, trailing-byte rejection, zero panics |
| `BE13` | Restricted Admin API, `tbg-backend-admin` CLI, audit log | `src/admin.rs`, `src/bin/tbg-backend-admin.rs` | Mandatory reason + immutable `admin_audit_logs` + CLI subcommands |
| `BE14` | Expand-and-Contract PostgreSQL migrations (`0004–0005`) | `migrations/backend/0004-*.sql`, `0005-*.sql`, `src/persistence.rs` | Preserves `0001–0003` checksums; `CHECK` constraints, indexes, least-privilege grants, lock/statement timeouts |
| `BE15` | 20-region x 50-player shared-pool engine & AOI reuse | `src/capacity.rs`, `tests/capacity_benchmark.rs` | Real 1,000-player 20-region benchmark measures tick & tx percentiles + economy reconciliation |
| `BE16` | Expanded `tbg-world-loadtest` 10 bot profiles & ladder | `crates/tbg-world-loadtest/src/profiles.rs` | All 10 profiles + weighted mix + `10..1000` ladder without breaking preview `p12` bounds |
| `BE17` | Independent Gateway & UDS routing layer | `src/gateway.rs`, `ops/origins/systemd/tbg-gateway.service` | Session/IP rate limits, `owner_generation` route checks, UDS frame codec, zero game authority |
| `BE18` | Versioned `RegionSnapshot` & checkpoint verification | `src/snapshots.rs` | SHA-256 verified snapshot carrying runtime state & mini-boss counters, excluding durable ledger |
| `BE19` | Dual-slot Rolling Deploy Controller & `owner_generation` fencing | `src/rolling_deploy.rs`, `ops/origins/rolling-deploy.sh`, `ops/origins/systemd/tbg-world-worker@.service` | Preflight headroom check, durable `deployment_journal`, crash recovery, forward-generation rollback |
| `BE20` | Live Content Management (validate/stage/activate/rollback) | `src/live_content.rs` | Safe-boundary activation, in-flight revision pinning, referenced-ID removal rejection, audited rollback |
| `BE21` | Observability metrics & `/health/live`, `/health/ready` | `src/observability.rs` | Bounded-cardinality Prometheus metrics covering all §47 counters/histograms + readiness probes |
| `BE22` | Backup/restore verification ops automation | `ops/origins/backup-verify.sh` | `pg_dump -Fc` + SHA-256 + isolated temporary restore check + bounded disk retention |
| `BE23` | Integrity/concurrency/fault-injection verification & honest final report | `tests/integrity_and_concurrency.rs`, `docs/backend/STATUS.md`, `docs/backend/evidence/BE-BASELINE.md` | All 20 §43 scenarios pass + `reconcile_economy()`; honest separation of Verified vs Pending Production |
