# TBG Origins — Backend Architecture (`BE00–BE23`)

This page describes the modular-monolith backend library and its target
single-VPS topology for 1,000 concurrently active players on `tupibg-vps`
(`srv1387060`), next to the running `tbg-world-server` preview (`6a70c604`).
**Planned** marks target design with no deployable implementation.

## 0. Status Today

- `crates/tbg-world-backend` is a library. `BackendEngine` keeps every domain
  in memory (`BTreeMap`s and `Vec`s in one struct, `&mut self` methods); no
  binary links it, and no code reads or writes the `1004`–`1005` tables
  except the migrator.
- Its only executable is `tbg-backend-admin` (`validate-content`,
  `list-migrations`, `migrate`, `capacity-bench`).
- The live service is one `tbg-world-server serve --preview` process
  ([DEPLOYMENT](DEPLOYMENT.md)). It has no gateway or worker role, and the
  gateway, worker and controller unit templates are marked **not deployable**.

## 1. Architectural Style

- **Domain implementation**: modular monolith in `crates/tbg-world-backend`,
  following the [AI-First Modular Architecture & File Naming Policy](../AI-FIRST-ARCHITECTURE.md)
  (zero god files; cohesive `<domain>/mod.rs` façades with focused concern
  submodules), coordinated by `BackendEngine` (`engine/`). No microservices or
  message brokers.
- **Runtime topology (Planned)**: Caddy (TLS edge) -> Gateway (WebSocket
  termination, session validation, rate limits, version check, routing by
  `owner_generation`, no game authority) -> World Worker A / B (dual slots over
  Unix sockets, 20 Hz region ticks on a shared pool) with a Rolling Deployment
  Controller (drain, snapshot, handoff, cutover, durable journal). PostgreSQL 19
  would hold every durable economic and social row. See
  [ROLLING-DEPLOY](ROLLING-DEPLOY.md) for what exists of it today.
- **Presentation independence**: the crate depends on no Bevy, GPU, rendering,
  UI or Blender code. Visual bindings are opaque `visual_asset_id` strings,
  checked against `assets/registry.json` only by
  `tbg-backend-admin validate-content --assets`.

## 2. Modules (`crates/tbg-world-backend/src/`)

All multi-concern domains follow the [AI-First Modular Architecture & File Naming Policy](../AI-FIRST-ARCHITECTURE.md) (`<domain>/mod.rs` façade + focused concern submodules; zero god files):

| Domain | Module(s) | Contracts |
| --- | --- | --- |
| Engine façade & orchestration | `engine/{mod,characters,combat_loot,npc_shop,trade,trade_settlement,marketplace,crafting,quests_events,mail_social,admin,metrics,support}.rs` | `BE005`, `BE010`, `BE012`, `BE013` |
| Economy reconciliation | `reconciliation/{mod,containers,commerce,invariants}.rs` | `BE002`, `BE003`, `BE005` |
| Bounded state and sweep | `maintenance.rs` | `BE008`, `BE009`, `BE012` |
| Declarative content, live revisions | `content/{mod,types,loader,validation,asset_registry}.rs`, `live_content.rs` | `C014`, `BE001`, `BE015` |
| Receipts, fingerprints, outbox | `transactions.rs` | `C016`, `BE012` |
| Accounts, sessions, off-lock Argon2 | `accounts/{mod,types,auth_flows,sessions,recovery,validation}.rs`, `auth_pool.rs` | `C010`, `C023`, `BE014` |
| Progression and mounts | `progression.rs` | `C011` |
| Items, inventory, storage, equipment | `items.rs`, `inventory/{mod,stacks,instances,reservations}.rs`, `storage.rs`, `equipment.rs` | `C016`, `BE002`, `BE003`, `BE004` |
| Wallet ledger | `ledger/{mod,postings,escrow,checkpoints}.rs` | `C016`, `BE005`, `BE010` |
| Loot and combat abilities | `loot.rs`, `combat_rules.rs` | `C012`, `C013`, `BE006`, `BE013` |
| NPC shops, trade, marketplace, crafting | `npc_shop.rs`, `trade.rs`, `marketplace.rs`, `crafting.rs` | `C016`, `BE007`, `BE008`, `BE009`, `BE011` |
| Quests, world events, social, territories | `quests.rs`, `world_events.rs`, `social/{mod,chat,friends_parties,guilds}.rs`, `territories.rs` | `C019`, `C020`, `C021`, `BE016` |
| Domain wire protocol | `protocol.rs` | `C007`, `BE014` |
| Gateway, snapshots, rolling deploy | `gateway.rs`, `snapshots.rs`, `rolling_deploy/{mod,types,handoff,recovery}.rs` | `C017`, `C018`, `BE017`, `BE018`, `BE019`, `BE020` |
| PostgreSQL migrator and fenced update | `persistence.rs` | `C015`, `BE018`, `BE021` |
| Metrics, admin router, CLI | `observability.rs`, `admin.rs`, `bin/tbg-backend-admin.rs` | `C023`, `C024`, `BE014`, `BE025` |
| In-process capacity benchmark | `capacity/{mod,simulation,workload}.rs` | `C024`, `BE023` |
| Shared ids and errors | `ids.rs`, `error.rs` | — |

The module doc comments cite contract numbers from an earlier draft (for
example `gateway.rs` cites `BE020`); the IDs in this table follow
[BE001–BE026](contracts/BE001-BE026.md).

## 3. Authority and Failure Boundaries

1. **Simulation vs. economy (Planned)**: real-time movement, combat, AI and AOI
   would run at 20 Hz without blocking on PostgreSQL, and durable economic
   operations would run as bounded transactions with `OperationId`
   idempotency. Today the engine's economic methods are synchronous in-memory
   calls; `capacity.rs` measures them in-process together with a simplified
   tick.
2. **Database degradation**: the engine has a `db_available` switch
   (`set_db_available`). While it is `false`, methods that mint, move or spend
   value return `DatabaseUnavailable` before mutating anything (trade
   accept, lock and cancel, chat, and abilities without a consumable do not
   check it), and `/health/ready` would answer `503`. No code sets it from a
   real connection.
3. **Gateway vs. worker isolation (Planned)**: a worker restart or handoff
   pauses only the region being moved while the gateway keeps sessions and
   buffers bounded commands. `gateway.rs` implements the routing and buffer
   rules in memory; no process runs them.
4. **Fencing (`owner_generation`)**: `rolling_deploy.rs` keeps a strictly
   increasing generation per region in memory and refuses stale or draining
   owners. `persistence::fenced_advance_region_owner` is a fenced `UPDATE` of
   `tbg_origins.region_ownership` with no caller, so **no PostgreSQL write is
   fenced yet**.

## 4. Coexistence with the Preview Server (`tbg-world-server`)

The live preview server and its contracts are unchanged. The backend
migrations `migrations/backend/1004`–`1005` add new tables to the same
`tbg_origins` schema that reference `worlds`, `regions` and `characters` by
foreign key; they do not alter `0001`–`0003` objects (including `characters`
and `character_balances`) and are recorded in their own
`backend_schema_migrations` table. The migrator refuses to run unless server
versions `1`–`3` are installed with matching checksums, and holds the server
migration lock shared. `BackendEngine` allocates its own `CharacterId`s in
memory and does not read the server's characters.
