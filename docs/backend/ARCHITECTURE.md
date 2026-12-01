# TBG Origins — Backend Architecture (`BE00–BE23`)

This document defines the modular-monolith + dual-slot single-VPS architecture
targeting 1,000 concurrently active players (`1000 CCU`) on `tupibg-vps`
(`srv1387060`) while preserving full compatibility with `C001–C028` and the
running `tbg-world-server` preview baseline (`6a70c604`).

## 1. Architectural Style

- **Domain implementation**: Modular monolith inside `crates/tbg-world-backend`,
  organized into cohesive, single-responsibility Rust modules sharing a single
  authoritative transaction boundary. No distributed microservices or external
  message brokers are required on a single VPS.
- **Runtime topology for single-VPS zero/minimal-interruption updates**:
  - **Caddy** (TLS edge, WebSocket reverse proxy) -> **Gateway** (public
    WebSocket termination, session validation, per-IP and per-session rate
    limiting, protocol version negotiation, region routing by
    `owner_generation`). The Gateway holds zero game-outcome authority.
  - **World Worker A / World Worker B** (dual-slot instances communicating with
    the Gateway over local Unix Domain Sockets, running 20 Hz deterministic
    region ticks on a shared thread pool rather than spawning unbounded threads
    per region or per connection).
  - **Rolling Deployment Controller** (orchestrates candidate startup, resource
    headroom checks, region drain/snapshot/handoff/cutover, durable
    `deployment_journal`, and monotonic `owner_generation` fencing).
  - **PostgreSQL 19** (single source of truth for accounts, characters,
    inventory, equipment, storage, pending rewards, double-entry wallet ledger,
    escrow, operation receipts, outbox events, quests, world events, commerce,
    social state, territories, region ownership, world checkpoints, content
    revisions, and admin audit logs).
- **Presentation independence**: `crates/tbg-world-backend` never depends on
  Bevy, GPU crates, rendering, UI, or Blender. Visual bindings are opaque string
  keys (`visual_asset_id`) cross-checked against `assets/registry.json`.

## 2. Domain Modules (`crates/tbg-world-backend/src/`)

| Domain | Module(s) | Primary Contracts |
| --- | --- | --- |
| Declarative Content | `content.rs`, `live_content.rs` | `C014`, `BE001`, `BE021` |
| Transactions, Receipts, Outbox | `transactions.rs` | `C015`, `C016`, `BE007`, `BE022` |
| Accounts, Sessions, Roles | `accounts.rs` | `C010`, `C023`, `BE002`, `BE024` |
| Character Progression & Mounts | `progression.rs` | `C011`, `BE003`, `BE014` |
| Items, Inventory, Storage, Equipment | `items.rs`, `inventory.rs`, `storage.rs`, `equipment.rs` | `C016`, `BE004`, `BE005`, `BE006` |
| Double-Entry Wallet & Escrow | `wallet.rs`, `ledger.rs` | `C016`, `BE007`, `BE008` |
| Loot & Combat Consumable Settlement | `loot.rs`, `combat_rules.rs` | `C012`, `C013`, `BE009` |
| NPC Commerce, Trade, Marketplace, Crafting | `npc_shop.rs`, `trade.rs`, `marketplace.rs`, `crafting.rs` | `C016`, `BE010`, `BE011`, `BE012`, `BE013` |
| Quests, World Events, Social, Territories | `quests.rs`, `world_events.rs`, `social.rs`, `territories.rs` | `C019`, `C020`, `C021`, `BE015`, `BE016`, `BE017` |
| Binary Domain Protocol | `protocol.rs` | `C007`, `C008`, `BE018` |
| Gateway, Snapshots, Rolling Deploy | `gateway.rs`, `snapshots.rs`, `rolling_deploy.rs` | `C017`, `C018`, `BE020`, `BE023` |
| PostgreSQL Persistence & Migrations | `persistence.rs` | `C015`, `BE022` |
| Observability, Admin API & CLI | `observability.rs`, `admin.rs`, `bin/tbg-backend-admin.rs` | `C023`, `C024`, `BE019`, `BE025` |
| Single-VPS 1000-Player Capacity Harness | `capacity.rs` | `C024`, `BE026` |

## 3. Authority & Failure Isolation Boundaries

1. **Real-time simulation vs. durable economy**: Real-time movement, combat
   ticks, AI, and AOI run in memory at 20 Hz without blocking on PostgreSQL.
   Durable economic operations (rewards, NPC commerce, trades, marketplace,
   crafting, mail attachments, consumable settlement, admin grants) execute
   through bounded transactional workflows with `OperationId` idempotency.
2. **Database degradation isolation**: If PostgreSQL becomes temporarily
   unavailable, economic writes fail closed (`DatabaseUnavailable`), zero
   phantom currency or items are minted in memory, active read-only simulation
   can enter degraded mode, and `GET /health/ready` reports `503`.
3. **Gateway vs. Worker isolation**: A Worker restart or rolling handoff pauses
   only the region being transferred while Gateway keeps client WebSocket
   sessions alive and buffers bounded commands within protocol timeouts.
4. **Fencing (`owner_generation`)**: Every region has a strictly monotonic
   `owner_generation` stored in `tbg_origins.region_ownership`. Stale workers
   cannot route commands, commit snapshots, write checkpoints, or mutate
   region-owned rows once a higher generation takes ownership.

## 4. Compatibility with Existing Preview Server (`tbg-world-server`)

The live preview server (`crates/tbg-world-server`) remains intact and all
`p06`–`p13` contracts continue to hold. `crates/tbg-world-backend` builds on
top of the same `tbg_origins` PostgreSQL schema via Expand-and-Contract
migrations (`migrations/backend/0004–0005`), extending `characters` and
`character_balances` without breaking `0001–0003` checksums.
