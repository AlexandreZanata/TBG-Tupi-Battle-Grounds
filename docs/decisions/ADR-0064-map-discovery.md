# ADR-0064: Authoritative Map Discovery (Fog of War) and Purchasable Regional Charts

- **Status:** Proposed. Requested by the owner on 2026-12-06 (Frontier Expansion Stage 5).
- **Date:** 2026-12-06
- **Contracts:** [C005](../contracts/C005-world-and-geometry.md), [C007](../contracts/C007-wire-protocol.md), [C015](../contracts/C015-persistence-and-checkpoints.md), [C016](../contracts/C016-economy-and-settlement.md).
- **Extends:** Wire `1.31 -> 1.32`, backend migration `1020`, content catalog revision `26 -> 27`.

## Context

Previously, the minimap and tactical map (`M`) revealed the entire geometry, roads, landmarks, and live entities of every region immediately. The owner asked for map discovery:

1. The map only shows where the explorer has already walked (within a radius of X meters).
2. Map information can be bought in Explorer City for resources or Tupi Coins (TC).

The owner's final sentence regarding purchased map information leaves room for two readings (whether a bought chart reveals everything permanently or only the static geography). This ADR records the **Proposed** interpretation explicitly for owner review.

## Decision

### 1. Spatial Discovery Grid (Proposed)

- Every region is partitioned into an integer grid of **`800 cm` (`8 m × 8 m`) cells** (`DISCOVERY_CELL_CM`, Proposed) derived deterministically from `RegionDefinition::bounds()`.
- As an explorer spawns or moves authoritatively on the server, every cell whose center lies within **`2,000 cm` (`20 m`)** (`DISCOVERY_RADIUS_CM`, Proposed) of the explorer's position is marked visited (`1`) in a per-`(world_id, character_id, region_id)` row-major bitset (`<= 512` bytes, covering up to `512 m × 512 m` per region).
- Grid updates run in pure integer O(1) math (`~25` cells checked per step) and flip a dirty flag **only** when a previously unvisited cell transitions `0 -> 1`. Standing still or walking inside already-visited ground generates zero wire traffic and zero SQL writes.

### 2. Purchased Regional Charts — Proposed Reading of the Owner's Requirement

- **Proposed decision (owner may overrule):** Buying a region's **Survey Chart** (*Carta de Exploração*) at Joana the Cartographer's counter (`explorer_lodge`, capability `"charts"`) in Explorer City permanently marks that region `charted = true` for the character:
  - **Unvisited & Uncharted:** Covered by dark cartographic fog; terrain, roads, buildings, landmarks, and live entities are hidden.
  - **Charted & Unvisited:** Reveals **terrain relief, zone boundaries, roads, buildings, and landmark pins** in a warm sepia/vellum charted style, so the purchase immediately helps plan routes and locate regions without replacing on-foot exploration. **Live details** (other explorers, parked mounts, creatures, elites, world events, physical PvP loot bags) stay hidden until the explorer actually walks those cells.
  - **Walked (within `20 m` of visited positions):** Reveals full vibrant map detail, landmarks, **and** all live markers.
- **Proposed Chart Prices (`tbg_world_core::discovery::chart_cost_for`):**
  - Explorers may pay with **either** Resources (`wood` + `plant_fiber`) **or** Tupi Coins (`TC`):
    - `capital` (Explorer City): `10 wood + 10 plant_fiber` or `25 TC`
    - `outer-forest`: `15 wood + 10 plant_fiber` or `40 TC`
    - `river-basin`: `25 wood + 20 plant_fiber` or `65 TC`
    - `ancient-highlands`: `35 wood + 25 plant_fiber` or `95 TC`
    - Future regions fall back cleanly by `default_risk` (`Green`: `25 TC` / `10+10`, `Yellow`: `50 TC` / `20+15`, `Red`: `100 TC` / `40+30`).

### 3. Durable Settlement & Persistence (`C015`, `C016`, Migration `1020`)

- Backend migration `1020-map-discovery.sql` adds:
  - `tbg_origins.map_discovery (world_id, character_id, region_id, cols, rows, visited_bits, charted, updated_at)`
  - `tbg_origins.map_chart_revisions (world_id, character_id, revision, updated_at)`
  - `tbg_origins.map_chart_receipts (world_id, character_id, revision, region_id, payment, tc_spent, wood_spent, fiber_spent, created_at)`
- Walked cell bitsets flush asynchronously on dirty change (at most once every `5 s`, and immediately on disconnect, transfer, or graceful drain) — zero per-tick SQL.
- Purchasing a chart executes in a single PostgreSQL transaction with savepoint rollback, per-character monotonic `revision` replay/conflict detection, `monetary::fee` (`SystemFeeSink`) for TC payments or `goods::apply` for resource payments, and an immutable receipt. No economic effect is acknowledged until durable `COMMIT` succeeds (`C016-I01`, `C016-I02`).

### 4. Wire Protocol `1.32` (`C007`)

- Client intent kind `0x1d Discovery`: `{ revision: u64, action: Inspect | BuyChart { region_id: u16, payment: Resources | Coins } }`.
- Server opcode `0xa4 Discovery`: `DiscoveryView` carrying `epoch`, `revision`, `result`, `reveal_radius_cm`, `cell_size_cm`, per-region `(region_id, cols, rows, charted, visited_bits)`, and `offers` with current prices and ownership flags.
- Zero bytes added to `Snapshot` or `EntityRow`; crowded server p99 tick latency stays unchanged.

### 5. Client Presentation (`docs/perf/RULES.md`)

- `MapSketch` retains its painted base survey pixels and recomposites the GPU fog texture **only** when the server's discovery state for the displayed region changes (`F3`), using smooth radial feathering around walked cells.
- Landmark pins show only where `walked || charted`; live entity/event/loot markers (excluding the local explorer) show only where `walked`.
- The Cartographer counter (`Handler::Charts` at `explorer_lodge`) spawns its modal only while open and despawns on close (`F8`).

## Follow-up

[ADR-0076](ADR-0076-continuous-island.md) increases the radius to 28.28 m and
retains this decision's grid and persistence format.

## Reopen When

- The owner decides whether bought charts should also reveal live landmarks/creatures, whether Explorer City should start fully charted for new characters, or adjusts reveal radius (`20 m`) or chart prices.
