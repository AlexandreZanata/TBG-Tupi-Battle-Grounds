# ADR-0057: Lawless Frontier Stage 1 — Risk Zones, PvP Loot Bags, World Events, Caravans, Clans and Extreme Optimization

- **Status:** Accepted (Stage 1)
- **Date:** 2026-12-06
- **Contracts:** `C004`, `C006`, `C012`, `C017`, `C019`, `C021`, `C026`, `ECO02`, `ECO06`, `ECO07`

## Context

TBG Origins 0.9.3 ships a working single-world authoritative Rust simulation (`tbg-world-core` + `tbg-world-server serve`), binary delta protocol (`1.28`), PostgreSQL persistence (`1004`–`1017`), regional production (`ECO07`), and frontier justice (`ECO06`). However:

1. Territory risk is binary (safe vs frontier), Explorer City has an accidental eastern gap near `forest-gate`, and portal exits lack anti-camping arrival sanctuaries.
2. PvP death loot is private-only (10% capped at 10 units), limiting emergent third-party loot disputes.
3. World events (`world_event_occurrences`), guilds/clans (`guilds`/`guild_members`), parties, and scoped chat exist only as unwired domain structs/tables in `tbg-world-backend`.
4. Mount commercial cargo and regional transport contracts do not exist yet.

## Decision

1. **Canonical 3-tier territorial risk model (`RiskTier::{Green, Yellow, Red}`):**
   - Authored once in `content/regions/*.json` via `default_risk`, `safe_zones`, `arrival_sanctuaries`, and `red_zones`, and evaluated by one deterministic O(1) spatial function (`RegionDefinition::risk_tier`) shared across server combat, justice, loot, PvE rewards, events, caravans, HUD, minimap, and full atlas.
   - `capital` is 100% `Green` (eastern gap closed); `outer-forest` is `Yellow` with `Green` sawmill and arrival sanctuaries; `river-basin` is `Yellow` with `Green` quarry/arrival sanctuaries and two explicit `Red` pockets; `ancient-highlands` has an extensive eastern `Red` lawless territory while preserving `Green` mine and arrival sanctuaries.
   - Portal crossing is blocked while PvP combat-tagged; attacks cannot originate from `Green` zones or arrival sanctuaries; legitimate PvP inside `Red` zones generates no new crimes while preserving existing criminal records.
2. **Declarative feature flags and tuning (`content/lawless/config.json`, catalog revision `25`):**
   - All toggles (red zones, PvP loot, world events, treasures, veins, caravans, contracts, cargo looting, clans, alliances, local chat), risk loot rates/caps/expiry policies, PvE reward multipliers (1.0x / 1.5x / 2.5x), mount cargo capacities (Raptor 40%, Carnotaurus 50%, Triceratops 80%, Parasaurolophus 100%, Ankylosaurus 120%), event budgets, and chat rate limits live declaratively in `content/lawless/config.json`.
3. **Unified live runtime integration (wire `1.29`, backend migration `1018-lawless-frontier.sql`):**
   - Reuse `death_loot`, `death_loot_goods`, `item_instances`, `inventory_slots`, `world_event_occurrences`, `world_event_claims`, `guilds`, `guild_members`, `parties`, `blocked_accounts`, `account_mutes`, and `merchants.treasury` inside `tbg-world-server serve` with zero parallel economies or second inventory systems.
   - Pack mount cargo visual tier (`0..=3`) into unused bits `6..7` of `EntityRow.standing` (0 extra bytes per 10 Hz snapshot row).
   - Keep movement snapshots lean: events, loot bags, caravans, clans, parties, and AOI-scoped chat use compact, event-driven control messages only when state changes.
   - Drive event/contract/loot expiry from timestamps and deadline checks rather than per-tick full scans or per-item Tokio tasks.
4. **Explicitly excluded from Stage 1:** Free base building/raiding, full territory wars, clan ownership of establishments/taxes, permanent mount theft/permadeath, new breeding systems, black markets, voice chat, and wipes.
