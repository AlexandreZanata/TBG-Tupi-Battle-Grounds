# BE — Persistent Backend Foundation Roadmap

**Track** — `BE` (Persistent MMORPG Backend Foundation | Single VPS | 1,000 CCU target)
**Repository** — `TBG-Tupi-Battle-Grounds` (TBG Origins; TBG Classic remains retired in `legacy/tbg-classic/`)
**Base commit** — `6a70c604` (`phase/origins-beta`, wire 1.5, catalog revision 4, ADR-0027)

This roadmap extends the Origins foundation (`P00–P13`, `C001–C028`,
`ADR-0004–0027`) without invalidating any existing phase report, contract ID
or preview release. Phase numbers follow [BE-PHASES](phases/BE-PHASES.md) and
the commit history; contract IDs follow [BE001–BE026](contracts/BE001-BE026.md).

## 0. Where It Stands

`crates/tbg-world-backend` is a library whose domains run **in memory** inside
`BackendEngine`. Nothing is wired to the network or to PostgreSQL:

- no binary dispatches `DomainCommand`, mounts `build_admin_router` or calls
  the gateway; `tbg-world-server` has no `--role` gateway or worker mode;
- the gateway, worker and deploy-controller systemd templates are marked
  **not deployable** ([DEPLOYMENT](DEPLOYMENT.md));
- no SQL adapter reads or writes the `1004`–`1005` tables; only
  `tbg-backend-admin migrate` touches them, and they have been applied only to
  a throwaway PostgreSQL 19 test database, never on the VPS;
- the deployment journal and `owner_generation` fencing are in-memory models;
  no PostgreSQL write is fenced ([ROLLING-DEPLOY](ROLLING-DEPLOY.md)).

The live game is still the `6a70c604` preview ([STATUS](STATUS.md)).

## 1. Relation to the Foundation Track

| Foundation track | Covered scope | `BE` addition (library code unless stated) |
| --- | --- | --- |
| `P00–P02` / `C027` | TBG Classic preservation | Untouched; no Classic unit is active on `srv1387060`. |
| `P03–P06` / `C001–C014` | Deterministic 20 Hz simulation, catalog digest, binary wire | `content/backend/` declarative catalog (`BE01`), live revisions (`BE20`), Postcard domain codec (`BE12`). |
| `P07` / `C010`, `C015` | Dev credentials, PostgreSQL `0001–0003`, authority lock | In-memory Argon2id accounts and sessions (`BE02`), migrations `1004–1005` and their migrator (`BE14`). |
| `P08–P09` / `C006`, `C017`, `C018` | AOI snapshots, region handoff, recovery | In-process 20-region benchmark (`BE15`), gateway routing rules (`BE17`), region snapshots (`BE18`), in-memory dual-slot controller and fencing (`BE19`). |
| `P10` / `C012`, `C013`, `C016` | Contact combat, single encounter reward, fauna territories | In-memory items, inventory, storage, equipment, ledger, loot, abilities, NPC shops, trade, market, crafting, quests, events, social, territories (`BE04–BE11`). |
| `P11` / `C022` | Desktop Bevy client | No change. |
| `P12–P13` / `C023–C026` | Loopback `/metrics`, local bot harness, VPS preview | Bot profile definitions and ladder constants (`BE16`), unmounted admin router and CLI (`BE13`), metrics model (`BE21`), backup verification script (`BE22`). |

## 2. Phase Table (`BE00–BE23`)

Status words: **Implemented in-memory, unwired** — the code works on
`BackendEngine` state and its tests, but nothing persists it or reaches it over
a network. **Partial** — part of the phase exists. **Planned** — absent.

| Phase | Deliverable | Contracts | Primary paths | Status |
| --- | --- | --- | --- | --- |
| `BE00` | Audit, contracts, backend docs | `BE001–BE026` | `docs/backend/*`, `docs/contracts/INDEX.md` | Docs; corrected to the code on 2026-12-01 |
| `BE01` | Declarative content and asset validation | `BE001`, `C014` | `content/backend/**`, `src/content.rs` | Implemented; loaded only by the CLI, tests and benchmark |
| `BE02` | Accounts, Argon2id, sessions, roles, takeover | `BE014`, `C010` | `src/{accounts,auth_pool}.rs` | Implemented in-memory, unwired (Argon2id runs off engine lock via bounded `Argon2Pool`) |
| `BE03` | Progression and mounts | `C011` | `src/progression.rs` | Implemented in-memory, unwired |
| `BE04` | Items, inventory, storage, pending box | `BE001–BE003` | `src/{items,inventory,storage,reconciliation}.rs` | Implemented in-memory, unwired (includes `BindPolicy` & full stack/reserve/container/location reconciliation) |
| `BE05` | Equipment, derived stats, durability, repair | `BE004` | `src/equipment.rs` | Implemented in-memory, unwired (`BindOnEquip` enforced; wear applied only by tests) |
| `BE06` | Wallet ledger, escrow, receipts, outbox | `BE005`, `BE010`, `BE012` | `src/{ledger,transactions}.rs` | Implemented in-memory, unwired (bounded checkpointed logs; 24 h per-actor expiry watermark; outbox has no consumer) |
| `BE07` | Loot tables and consumable settlement | `BE006`, `BE013` | `src/{loot,combat_rules}.rs` | Implemented in-memory, unwired (kill rewards require same region & `<= 2_000` cm range) |
| `BE08` | NPC shops, direct trade, marketplace | `BE007–BE009` | `src/{npc_shop,trade,marketplace,maintenance}.rs`, `src/engine.rs` | Implemented in-memory, unwired (trade sub-ops & market cancel carry `OperationId` receipts; bound items refused) |
| `BE09` | Crafting and upgrades | `BE011` | `src/engine.rs`, `src/crafting.rs` | Implemented in-memory, unwired (server derives crafting station from region + proximity) |
| `BE10` | Quests and world events | `BE016`, `C020` | `src/{quests,world_events}.rs` | Partial: nothing emits `DeliverItem` or `VisitRegion` progress |
| `BE11` | Social and territories | `C019`, `C021` | `src/{social,territories}.rs` | Partial: store-level only; no source for capture points; no expired-mail sweeper |
| `BE12` | Domain protocol | `C007`, `BE014` | `src/protocol.rs` | Codec implemented; no dispatcher |
| `BE13` | Admin API, CLI, audit | `BE014`, `C023` | `src/admin.rs`, `src/bin/tbg-backend-admin.rs` | Partial: router unmounted; CLI has 4 commands; publish, rollback and mute have no route or command; audit is in memory |
| `BE14` | Migrations `1004–1005` | `BE021`, `C015` | `migrations/backend/1004-*.sql`, `1005-*.sql`, `src/persistence.rs` | SQL and migrator implemented; applied only to a throwaway PostgreSQL 19 fixture (`backend_migrations_pg`); not on the VPS; no runtime adapter |
| `BE15` | 20-region in-process capacity benchmark | `BE023`, `C024` | `src/capacity.rs`, `tests/capacity_benchmark.rs` | Implemented in-process; not a network or PostgreSQL measurement |
| `BE16` | Ten bot profiles and `10→1000` ladder | `BE023` | `crates/tbg-world-loadtest/src/profiles.rs` | Partial: types and constants only; no driver uses them |
| `BE17` | Gateway and UDS routing | `BE017`, `C008` | `src/gateway.rs`, `ops/origins/systemd/tbg-gateway.service` | In-memory library; no process, sockets or authentication; unit not deployable |
| `BE18` | Region snapshots and checkpoints | `BE019`, `C018` | `src/snapshots.rs` | Implemented in-memory (seal and verify); nothing writes `world_checkpoints` |
| `BE19` | Dual-slot rolling deploy and fencing | `BE018`, `BE020` | `src/rolling_deploy.rs`, `ops/origins/rolling-deploy.sh` | In-memory model; journal not durable; fenced `UPDATE` has no caller; script refuses after preflight |
| `BE20` | Live content management | `BE015` | `src/live_content.rs` | Implemented in-memory; no route or command |
| `BE21` | Metrics and health | `BE025`, `C024` | `src/observability.rs` | Partial: router unmounted; session, region, handoff, fencing and economic tx latency metrics fed in memory (unbacked tick fields removed until `BE24`); readiness reads a flag |
| `BE22` | Backup and restore verification | `BE022` | `ops/origins/backup-verify.sh` | Script implemented, run by hand; no timer; no off-host copy ([RECOVERY](RECOVERY.md)) |
| `BE23` | Integrity suite and honest report | All | `crates/tbg-world-backend/tests/*.rs`, `docs/backend/STATUS.md` | 73 integration tests in 7 files plus 3 unit tests; results in [BE-BASELINE](evidence/BE-BASELINE.md) |
| `BE24` | Network dispatcher, PostgreSQL adapter, fencing, loopback admin & systemd | `BE012–BE025` | `docs/backend/phases/BE24-WIRING.md` | **Planned** — specification ready for owner review before implementation |

## 3. Governance

Every `BE` change keeps to:

1. **Typed boundaries**: explicit commands, validated bounds, deterministic
   errors, no `todo!()`. No `unwrap`/`expect` decodes untrusted input; the
   remaining `unwrap()` calls in `src/` rely on internal map invariants and
   should be replaced before a dispatcher exposes the engine.
2. **Economic atomicity**: a token or item mutation checks every
   precondition first, posts balanced `WalletLedger` entries and records an
   `OperationReceipt`. All commerce, trade sub-operations, market cancels,
   crafting, mail, reward and admin mutations take an `OperationId` (only
   `equip_item`/`unequip_item` do not), and only kills, NPC purchases,
   completed trades, market sales, crafts and admin actions emit outbox events.
   Durable commit before acknowledgement is **Planned** with the SQL adapter
   ([BE24-WIRING](phases/BE24-WIRING.md)).
3. **Status honesty**: no `Verified`, `Published`, `Production-Qualified` or
   `Proven Capacity` claim without measured evidence for that exact scope.
