# EXP01–EXP14 handoff (clans, events, world bosses, Tupi Coins, market)

This note records the original audit. See the
[consolidation report](../evidence/ORIGINS-EXPANSION.md) for the implementation and evidence.

Audit state on 2026-12-02: no implementation yet. Branch
`phase/origins-clans-events-economy` from `origin/main` `4fb660b1`,
worktree `/data/tbg-origins-economy`.

## What the running game actually uses

- The live authority is `tbg-world-server serve --preview`: `tbg-world-core`
  simulation, binary wire `tbg-world-protocol` 1.11 (exact minor match,
  512 B client frames, 1 KiB control frames), tokio-postgres persistence in
  `crates/tbg-world-server/src/persistence/`.
- The Gateway/Worker roles and Domain Protocol v2 of `tbg-world-backend`
  are not used by the client. The client speaks only the binary wire.
- The live server already bridges to backend SQL tables and catalog:
  `wallet_accounts`/`wallet_transactions`/`wallet_entries` (currency key
  `reward_token`, `persistence/reward.rs`), `inventory_slots`,
  `item_definitions`, `item_instances`, `item_transactions`,
  `character_progression`, `ground_drops` (`persistence/ground/`), and
  `BackendCatalog` + `roll_loot_table` (`ground/rules.rs`). Backend
  migrations run in `Database::prepare_hunting` during `migrate`.
- Farmer barter (`runtime/farmers.rs`, `persistence/farmers.rs`, wire
  `Farm` intent + `FarmNotice`) is the only live NPC commerce: 3 fixed goods.
- In-memory domain modules (`social/guilds.rs`, `world_events.rs`,
  `npc_shop.rs`, `engine/*`) are not wired to the live runtime. Their SQL
  tables exist in backend migration 1005 (`guilds`, `guild_members`,
  `npc_shop_stock`, `world_event_occurrences`, `world_event_claims`,
  `crafting_receipts`).

## Integration plan (follow the existing bridge pattern)

1. Tupi Coins = existing `reward_token` wallet, renamed in presentation
   only (display name `Tupi Coins`, `TC`). No second wallet.
2. New backend migration `migrations/backend/1007-*.sql` (avoids the
   `0008` taken by open PR #117): clan columns (tag, description, state,
   XP/score), `Recruit` role, invites/requests, boss encounters,
   contributions, immutable reward plans and settlement rows, offer
   stock/limits, event occurrence lifecycle states.
3. Wire 1.12: new client intents (clan, shop offer, craft, event/boss
   query) and server notices (clan view, shop view, event/boss status,
   boss settlement), each within the frame limits.
4. Server: runtime modules mirroring `farmers.rs` (bounded pending slot per
   session, one PostgreSQL transaction per operation, receipts for replay).
5. World boss needs a core change: HP is `u16` (`combat.rs` `Vitals`) and
   wire rows cap `max_hp` at 10 000. Plan: a boss entity kind with a `u32`
   pool, rows projected to permille, exact values in a boss status notice;
   contribution accumulated in memory per encounter, checkpointed in batch.
6. Content: extend `content/backend/` (manifest lists every file with
   size and SHA-256; loader file names are fixed in
   `content/loader.rs`).
7. Client: panels like `game/farmers.rs` / `hunter_bag`, i18n pt-BR/en-US,
   and a visual-correspondence contract entry for every visual change.

Validation follows `docs/VALIDATION.md` (shared lock, 2 jobs, own target
dir, DB suites single-threaded through `scripts/origins-db-fixture.sh`).
