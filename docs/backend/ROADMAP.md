# BE — Persistent Backend Foundation Roadmap

**Track** — `BE` (Persistent MMORPG Backend Foundation | Single VPS | 1,000 CCU target)
**Repository** — `TBG-Tupi-Battle-Grounds` (TBG Origins; TBG Classic remains retired in `legacy/tbg-classic/`)
**Base commit** — `6a70c604` (`phase/origins-beta`, wire 1.5, catalog revision 4, ADR-0027)

This roadmap extends the Origins foundation (`P00–P13`, `C001–C028`, `ADR-0004–0027`) without invalidating any existing phase report, contract ID, or preview release.

---

## Mapping Between Earlier Planning and `BE00–BE23`

| Legacy / Foundation Track | Covered Scope | `BE` Extension |
| --- | --- | --- |
| `P00–P02` / `C027` | TBG Classic preservation in `legacy/tbg-classic/` | Preserved untouched; verified zero Classic services active on `srv1387060`. |
| `P03–P06` / `C001–C014` | Pure deterministic 20 Hz simulation, catalog digest, binary wire | Extended with `content/backend/` data-driven catalog (`BE02`, `BE18`) and reliable domain protocol (`BE12`). |
| `P07` / `C010`, `C015` | Dev credentials, PostgreSQL 19 `0001–0003`, authority advisory lock | Extended with public Argon2id accounts/sessions/characters (`BE01`), Expand-and-Contract migrations `0004–0005` (`BE19`). |
| `P08–P09` / `C006`, `C017`, `C018` | 10 Hz AOI snapshots, region handoff, recovery | Extended with 20-region shared-pool AOI optimization (`BE13`), Gateway/UDS routing (`BE15`), versioned region snapshots (`BE16`), dual-slot rolling deploy + `owner_generation` fencing (`BE17`). |
| `P10` / `C012`, `C013`, `C016` | Contact combat, single encounter reward receipt, fauna territories (`ADR-0024–0027`) | Extended with universal items, 30-slot inventory, storage, equipment, double-entry ledger, escrow, loot tables, abilities, NPC shops, trading, marketplace, crafting, quests, world events, social, territories (`BE02–BE11`). |
| `P11` / `C022` | Desktop Bevy client | Minimal dev integration hooks only; visual polish stays in its own track. |
| `P12–P13` / `C023–C026` | Loopback `/metrics`, 25-bot local load harness, VPS beta deploy | Extended with Backend Lab 10 bot profiles, progressive ladder `10→1000` (`BE14`, `BE21`), Admin CLI/API & audit (`BE12`), observability & VPS readiness (`BE20`, `BE22–BE23`). |

---

## Phase Table (`BE00–BE23`)

| Phase | Deliverable | Contracts | Primary Paths | Status |
| --- | --- | --- | --- | --- |
| `BE00` | Audit, baseline, contracts & backend docs | `BE001–BE026`, `C001–C028` | `docs/backend/*`, `docs/contracts/INDEX.md` | Implemented & Verified |
| `BE01` | Accounts, Argon2id auth, sessions & characters | `C010`, `C011`, `BE012`, `BE014` | `crates/tbg-world-backend/src/{accounts,progression}.rs`, `migrations/backend/0004-*` | Implemented & Unit/Integration Verified |
| `BE02` | Universal item catalog, instances, 30-slot inventory & storage | `BE001`, `BE002`, `BE003`, `BE010` | `content/backend/items/*`, `crates/tbg-world-backend/src/{content,items,inventory,storage}.rs` | Implemented & Unit/Concurrency Verified |
| `BE03` | Configurable equipment, derived stats & multi-mounts | `BE004`, `C011` | `crates/tbg-world-backend/src/{equipment,progression}.rs` | Implemented & Verified |
| `BE04` | Wallet, double-entry ledger, receipts, outbox & loot tables | `BE005`, `BE006`, `BE010`, `BE012`, `BE013` | `crates/tbg-world-backend/src/{wallet,ledger,transactions,loot}.rs` | Implemented & Reconciled |
| `BE05` | Data-driven combat abilities, consumables & fauna ecology | `C012`, `C013`, `BE006`, `BE013` | `content/backend/{abilities,creatures}/*`, `crates/tbg-world-backend/src/combat_rules.rs` | Implemented & Verified |
| `BE06` | NPC commerce (stock, proximity, price revision) | `BE007`, `BE012`, `BE013` | `content/backend/shops/*`, `crates/tbg-world-backend/src/npc_shop.rs` | Implemented & Verified |
| `BE07` | Player direct trading & escrow state machine | `BE008`, `BE010`, `BE012`, `BE013` | `crates/tbg-world-backend/src/trade.rs` | Implemented & Concurrency Verified |
| `BE08` | Global fixed-price marketplace with escrow & pagination | `BE009`, `BE010`, `BE012`, `BE013` | `crates/tbg-world-backend/src/marketplace.rs` | Implemented & Concurrency Verified |
| `BE09` | Declarative atomic crafting & upgrades | `BE011`, `BE012`, `BE013` | `content/backend/crafting_recipes/*`, `crates/tbg-world-backend/src/crafting.rs` | Implemented & Verified |
| `BE10` | Quest objective engine & scheduled world events | `C020`, `BE012`, `BE016` | `content/backend/{quests,events}/*`, `crates/tbg-world-backend/src/{quests,world_events}.rs` | Implemented & Verified |
| `BE11` | Social (chat, mail, friends, party, guild) & territory control | `C019`, `C021`, `BE010`, `BE014` | `content/backend/territories/*`, `crates/tbg-world-backend/src/{social,territories}.rs` | Implemented & Verified |
| `BE12` | Admin CLI/API, audit trail, anti-exploit & domain protocol | `C007`, `C023`, `BE014` | `crates/tbg-world-backend/src/{admin,protocol}.rs`, `bin/tbg-backend-admin.rs` | Implemented & Verified |
| `BE13` | 20-region shared-pool simulation & AOI projection reuse | `C004`, `C006`, `C024` | `crates/tbg-world-backend/src/capacity.rs` | Implemented & Locally Benchmarked |
| `BE14` | Backend Lab (10 bot profiles) & 20-scenario integrity/fault suite | `BE023`, `BE024` | `crates/tbg-world-loadtest/src/profiles.rs`, `crates/tbg-world-backend/tests/*` | Implemented & Verified |
| `BE15` | Independent Gateway & local UDS region router | `BE017`, `C008`, `C023` | `crates/tbg-world-backend/src/gateway.rs` | Implemented & Verified |
| `BE16` | Versioned Region Snapshots & recovery validation | `BE019`, `C018` | `crates/tbg-world-backend/src/snapshots.rs` | Implemented & Verified |
| `BE17` | Dual-slot Rolling Deployment controller & `owner_generation` fencing | `BE018`, `BE020`, `BE026` | `crates/tbg-world-backend/src/rolling_deploy.rs`, `ops/origins/rolling-deploy.sh` | Implemented & Verified |
| `BE18` | Live Content Management (validate, stage, activate, rollback) | `BE015`, `C014` | `crates/tbg-world-backend/src/live_content.rs` | Implemented & Verified |
| `BE19` | Expand-and-Contract PostgreSQL migrations & backup/restore ops | `BE021`, `BE022`, `C015` | `migrations/backend/0004–0005`, `crates/tbg-world-backend/src/persistence.rs`, `ops/origins/backup-verify.sh` | Implemented; live PG integration gated on PG instance |
| `BE20` | Observability & Single-VPS operational units | `BE025`, `BE026`, `C024`, `C025` | `crates/tbg-world-backend/src/observability.rs`, `ops/origins/systemd/*` | Implemented; VPS baseline captured |
| `BE21` | Progressive capacity qualification (`10→1000` CCU) | `BE023`, `BE025` | `docs/backend/SINGLE-VPS-CAPACITY.md`, `crates/tbg-world-backend/tests/capacity_bench.rs` | Local 1,000-bot engine benchmarked; isolated VPS network soak pending owner authorization |
| `BE22` | Production publication & operational validation | `C025`, `BE020`, `BE026` | `docs/backend/DEPLOYMENT.md` | Preview `6a70c604` live on `tupibg-vps`; BE production cutover pending public auth gate & PG migration window |
| `BE23` | Foundation consolidation & owner handover | All | `docs/backend/STATUS.md`, `docs/backend/CONTENT-AUTHORING.md` | Consolidated on `phase/origins-be-foundation` |

---

## Per-Phase Governance & Acceptance Discipline

Every `BE` phase enforces:
1. **Typed boundaries**: explicit commands, validated bounds, deterministic errors — zero `unwrap`/`expect` on untrusted data, zero `todo!()`.
2. **Economic atomicity**: every coin/item mutation passes through `OperationReceipt` + double-entry `Ledger` + `ResourceReservation` + `OutboxEvent`.
3. **Strict status honesty**: documentation never claims `Verified`, `Published`, `Production-Qualified`, or `Proven Capacity` without measured evidence for that exact scope.
