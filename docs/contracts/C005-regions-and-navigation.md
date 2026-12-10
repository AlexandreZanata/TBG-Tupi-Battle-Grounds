# C005 — Regions and navigation

**ID** — `C005`

**Version** — 0.2.0

**Status** — Partially implemented. P06 covers the authored topology and static navigation.

**Owner** — Origins region and navigation maintainers

**Consumers** — Simulation, region router, content validators, persistence, replication, and clients

## Scope

Define finite server-owned navigation spaces and their directed passages. The foundation proposes two active regions, a capital and an outer forest, within one logical world and one process. Large worlds, pathfinding across region boundaries, hibernation, and multi-host transfer are future work.

## Inputs and outputs

- A versioned region definition supplies its domain key, horizontal bounds, collision volumes, safe spawn pads, and passage trigger/destination pairs.
- A movement intent supplies a desired direction. Authoritative entry into an authored trigger produces the preview passage candidate under [C017](C017-region-handoff.md). Server geometry, current position and authority determine whether the link can be used.
- Outcomes include a valid bounded position, a blocked or invalid movement result, reserved destination admission, or a transfer failure that retains or restores source authority.

## Invariants

| ID | Rule |
| --- | --- |
| `C005-I01` | Each region has bounded authoritative world-local coordinates, obstacle geometry, and validated walkable spawns. |
| `C005-I02` | Resolve movement against bounds and obstacles on the server using movement rules from C004. A client transform or render collider does not authorize a position. |
| `C005-I03` | Entering a region requires a declared source trigger, a valid destination and spawn, current authority, and destination admission. |
| `C005-I04` | Successful transfer has one owner before and after the ownership switch. Rejection leaves the character owned and visible in its source under the normal source rules. |
| `C005-I05` | Passage retries do not create new copies or multiple active transfer attempts for a character. New client view state requires the destination epoch. |
| `C005-I06` | The capital and forest passages form a connected return route. A published world definition cannot strand initial characters with dangling links or blocked spawn pads. |

## Limits and open decisions

Proposed foundation navigation is a horizontal integer plane with finite axis-aligned bounds and static obstacles. Use simple authoritative collision and authored routes before selecting a navmesh. Exact extents, spawn pad sizes, footprint radii, terrain heights and transfer timeouts remain proposed content or C017 decisions. C006 defines visible area and per-area admission limits.

## States and errors

A region loads as a validated definition and becomes active after the runtime assigns ownership. Movement is accepted, constrained or rejected. Passage consideration progresses eligible → destination reserved → source fenced → destination active, with rejection or source restoration on failure. Fail world loading for invalid region references, overlapping or blocked required pads, invalid bounds, or a nonexistent portal. Return bounded results for a full destination, invalid passage, collision, or in-progress transfer.

## Concurrency and security

The source owner checks eligibility from authoritative state. The destination owner decides admission and reserves a valid spawn before accepting control. The router and owner commands serialize the handoff. Neither client prediction nor packets from an obsolete region can bypass admission or duplicate ownership.

## Persistence and compatibility

Persist the current stable region identity with the character's durable location and revision under C015/C017. A compatible content change preserves identity or supplies a migration and a valid spawn before loading. Do not use render-space position or a client epoch as a durable position key.

## Water (ADR-0025)

A region may list `water` areas. They block movement and placement like
obstacles but do not block a strike line.

## Click-to-move navigation (ADR-0026)

The client's pilot (`tbg_world_core::navigation`) turns a move, chase or
follow order into one steering vector per sent step. The server still
integrates each vector; these rules keep orders smooth and finite.

| ID | Rule |
|----|------|
| `C005-N1` | Every order ends: at a walkable goal within half a step plus 1 cm, or for a blocked or unreachable click, within one grid cell of the reachable point nearest it, within a bounded number of ticks. |
| `C005-N2` | The server never cuts a step the pilot chose: each leg is walked with the server's integrator from the actual position before it is followed. |
| `C005-N3` | No order trembles: the pilot never sends two reversals in a row (A, B, A), and on still geometry a route never returns to where it was. |
| `C005-N4` | Still animals on the way are walked around without touching them. |
| `C005-N5` | Animals that keep crossing the route never trap the character: the order ends, normally at the goal. |
| `C005-N6` | A row of animals closing the way ends the order cleanly (through the static fallback or a stop), never by trembling. |
| `C005-N7` | Chasing or following a moving target never trembles. |
| `C005-N8` | Held movement keys against any wall or corner never jitter: on each axis the character moves one way, then stays put. |

These rules hold for every Evolution footprint in both preview regions.

## ADR-0044 amendment (Dynamic Body Contact)

With `contact.mode: dynamic`, the server resolves contact between all living bodies, so the pilot receives every visible living body as a *yielding* obstacle made of its catalog contact capsules. Static geometry and legacy boxes stay rigid.

- Each grid cell a yielding body covers costs 30, three straight steps.
- `C005-N4` holds whenever walking around is cheaper than crossing. Otherwise the order shoulders through and the server pushes or slides.
- `C005-N5` and `C005-N6` still end every order: through the stuck fallback, on static geometry, or at the goal.
- Walked legs (`C005-N2`) check static geometry and rigid bodies only.
- Local prediction resolves simple contacts with the shared solver, so held keys against a body neither jitter nor snap back (`C005-N8`).

## ADR-0070 amendment (Ancestral Arena)

Region 15 `ancestral-arena` is reached only by the `river-basin/arena-road` road (no
portal). Its arena field, preparation points and duel marks are validated content: the
field and its entry margin stay inside the bounds, preparation points stay off the field
and walkable for the largest mount, and every mark lies on the walkable field. Nobody wakes
up on the field (a stored position there resolves to the nearest preparation point), and
only entrants stand on it (`ARENA-I10`, `ARENA-I13`). `MAX_OBSTACLES` is 192 so the
coliseum rings fit as axis-aligned rectangles.

## ADR-0076 amendment (continuous city roads)

For C005-I02 and C005-I03, the reciprocal roads between Explorer City,
Beginners' City and Outer Forest may use their validated, aligned boundary as
the passage trigger. Outward movement integrates to that edge. The receiving
owner admits the explorer at the coincident world position and preserves
facing. The local collision footprint may straddle the edge within the
validated road opening. Portals continue to use authored arrival pads.

## Acceptance and evidence

P06 fixtures load capital and outer forest, reject invalid references and
blocked pads, and exercise the walkable return route, closed obstacles and
region bounds (C005-I01, I02 and I06). See [P06 foundation evidence](../evidence/P06-FOUNDATION.md).

P09 exercises passage eligibility, invalid and repeated passage attempts,
destination admission failure with source restored, and a round trip with
one owner at a time. Recovery tests reload valid spawns after persistence
(C005-I03 through I05).

`crates/tbg-world-core/tests/adr0026_navigation_contract.rs` replays
hundreds of random orders per rule in both regions for every footprint,
with still herds, pacing animals, a wall of animals and moving targets
(C005-N1 through N8). See [ADR-0026 evidence](../evidence/ADR-0026-NAVIGATION.md).

## Planned implementation and evolution

P09 implements region handoff and recovery. Map dimensions and footprint
tuning remain proposed. Hibernation and distributed ownership require new
evidence. Refer to [world design](../WORLD-DESIGN.md),
[identity](C003-identity-and-authority.md), [time and coordinates](C004-simulation-and-time.md)
and the [contract index](INDEX.md).
