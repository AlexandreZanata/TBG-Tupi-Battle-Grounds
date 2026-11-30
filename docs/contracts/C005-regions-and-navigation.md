# C005 — Regions and navigation

**ID** — `C005`

**Version** — 0.1.0

**Status** — Accepted design with proposed map content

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

## Acceptance and evidence

Future tests cover movement into obstacles and bounds, invalid or repeated passage, admission failure with source restored, and a successful round trip with one owner. Test both regions with overlapping portal timing and reload valid spawns after persisted recovery. P03 provides a proposed topology and contract evidence, not a running map.

## Planned implementation and evolution

P06 defines content and coordinate types and P09 implements region and recovery behavior under the handoff contract. Hibernation and distributed ownership require new upgrade evidence. See [world design](../WORLD-DESIGN.md), [identity](C003-identity-and-authority.md), [time and coordinates](C004-simulation-and-time.md), and the [contract index](INDEX.md).
