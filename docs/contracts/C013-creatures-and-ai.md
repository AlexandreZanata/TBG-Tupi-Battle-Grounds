# C013 — Creatures and AI

**ID** — `C013`

**Version** — 0.1.0

**Status** — Partially implemented. P10 exercises the authored forest encounter and distinct creature lifetimes. Comprehensive behavior and load measurements remain pending.

**Owner** — Origins world simulation and creature maintainers.

**Consumers** — Content, navigation, combat, admission, replication, settlement and capacity validation.

## Scope

Use one species, proposed content key `forest-creature`, and one authored
home in the outer forest. Define deterministic spawn, perception, pursuit,
return and defeat causes. Creature attacks use the single
[C012](C012-combat-and-life-cycle.md) contact-strike definition. Flocks,
caravans, cooperative brains, procedural spawning, expensive path search
and respawn migration across hosts are planned beyond the preview.

## Inputs and outputs

The approved [C014](C014-content-and-assets.md) registry provides creature,
home pad, habitat, movement, HP, respawn cadence and reward operation
definitions. Its region owner supplies the committed geometry and public
actors. The core receives a fresh opaque 128-bit server-issued
`RegionRunId` per regional activation and advances a checked positive
monotonic `SpawnOrdinal` in region state for each admitted life. The pair
is the `DefeatEventId` if that life is defeated. Supply the run ID and
initial ordinal counter in replay fixtures. The core does not mint
external entropy.

Outputs are a spawn or despawn, desired direction, due strike candidate,
transition status and a defeat entitlement request for a qualifying C012
event. Proposed operation key `forest-encounter-reward` is bound to the
pinned catalog and sent to [C016](C016-inventory-and-economy.md). Only C016
defines the amount, atomic effect, receipt and retry outcome.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C013-I01` | Validate home footprint and encounter habitat before startup. Require clearance from C005 obstacles and keep the habitat plus contact reach away from authored safe arrival pads and passages. Reserve a C006 replicated-entity slot before any spawn. |
| `C013-I02` | Idle perception selects a target from living, currently attached eligible characters inside the habitat and perception range. Choose nearest by checked squared distance and break ties by ascending runtime handle and generation. Keep one sticky target during an eligible pursuit. |
| `C013-I03` | Steer with the C011 integer axis rule, capping each component to its remaining distance to the last selected authoritative center. Apply C005 movement checks every tick. Stop when contact range is reached and offer a strike candidate to C012. Leave wall-clock timing and graph search outside the AI. |
| `C013-I04` | Enter Returning if the focus is invalid, outside the habitat or ineligible under C012, or if pursuit is stalled. Clear the focus and due strike work. Returning creates no damage or reward and disallows further targeting of the creature until it reaches home. Restore initial HP and clear cooldown at the valid home center without minting a new life ID. |
| `C013-I05` | Respect C024's deterministic budget and one pending noncritical decision per entity. On stale steering, hold position and defer new intent instead of persisting a stale chase direction. Always execute required lifecycle exits and invalidate ineligible combat targets even when perception work waits. |
| `C013-I06` | Associate each successful spawn with a never-reused `(RegionRunId, SpawnOrdinal)` and one live handle. A return, leash reset or retry holds that identity. An actual respawn obtains a new ordinal and fresh runtime lifetime. Only the first C012 lethal transition for a life produces an entitlement to settlement. |
| `C013-I07` | Retire a defeated live entity before the next projection. A subsequent real respawn needs a fresh admission and pad validation. Despawn, invalid geometry, reset, or an unadmitted spawn never counts as a defeat. |

## Limits and open decisions

| Preview parameter | Proposed default | Proposed validation bound |
| --- | --- | --- |
| Occupied forest home slots | One configured and at most one living occupant | Exactly one in the preview catalog. All spawning remains subject to C006 admission. |
| Home habitat | Authored obstacle-free square with a 1,200 cm half-side | Positive integer extent that fits the region and maintains safe-area separation |
| Perception reach | 600 cm inclusive | Positive and no larger than the habitat half-side |
| Creature maximum HP | 30 | Integer 1–10,000 HP |
| Horizontal step and footprint | 12 cm per tick, square half extent 30 cm | Same movement parameter bounds as C011 |
| Idle perception and pursuit/return planning cadence | 10 and 2 logical ticks respectively | Integer 1–60 ticks |
| Maximum steering age before neutral fallback | 10 logical ticks | Integer not less than the pursuit planning cadence |
| Pursuit stall threshold and respawn delay | 40 and 200 logical ticks respectively | Positive bounded integers. For the preview neither exceeds 12,000 ticks. |

The habitat bound includes its edge. Validate the whole feasible creature
movement area with footprint clearance. Center positions outside the
habitat are ineligible for pursuit. Clamp steering near the home center
so arithmetic cannot oscillate around the pad. AI expedience does not
expand authority or the configured entity cap. Parameter changes require
catalog validation and update of the relevant fixtures. C024 owns the
independent per-tick AI ceiling and delayed-decision measurements.

## States and errors

`WaitingForSpawn → Idle → Pursuing → Returning → Idle` describes an
encounter that does not end in defeat. Pursuing may pause movement, face its
focus and submit a due strike under C012. A valid strike against an idle
creature engages its hitter when there is no focus. A targeted player who
detaches is never newly acquired. A pre-existing combat relationship can
continue only under C012's retained eligibility. If pursuit needs movement outside a valid strike position but makes no
progress for the stall threshold, force return even under backlog sizing.
Time spent intentionally holding a valid strike position is exempt. If
return makes no progress for the same threshold, check the authored pad
and report a bounded obstruction fault. When the pad is valid, reset at
home with a fresh runtime handle and the same undefeated encounter ID.
When it is invalid, retire the live handle without reward and keep the
slot faulted until compatible content or an authorized reset resolves the
geometry.

Defeat leads to `WaitingForSpawn` after removing the old handle and
starting the respawn timer. If the slot or pad is temporarily unavailable
the owner defers spawn and emits a bounded reason. Ordinal exhaustion or
invalid geometry prevents new spawning instead of reusing a life ID.

## Concurrency and security

The owning region serializes admission, state changes, combat and removal.
Observers and client intent cannot set focus, spawn coordinates, AI
cadence or reward ownership. Process due noncritical decisions under
C024 using due tick and stable handle ordering, with no duplicate waiting
decision per actor. Count deferral and oldest due age. Apply required
life-cycle and combat invalidation under C004 on each tick regardless of
perception backlog.

## Persistence and compatibility

Creature movement, scheduler, HP and focus are transient. Startup under
C018 creates a fresh regional run and admits new living entities from the
approved bundle. It cannot recreate a defeat that was only volatile.
C016 stores the durable outcome keyed by `WorldId` and the stable admitted
`DefeatEventId`. Within one run `SpawnOrdinal` fits a positive signed
PostgreSQL `BIGINT` so increasing it cannot wrap into a previously
settled identity. A retained unsettled event preserves its admitted ID
and operation across retries. An actual later spawn is a distinct life.

## Herds (ADR-0024)

A region may define up to four herds. Each member runs a fixed-step plan:
graze, wander to a seeded spot within `spread_cm` of home, or flee from a
striker at the run step for `flee_ticks`. A strike alarms every live member
within `alarm_cm`. A struck member bites its striker once if it is in
contact and its bite is ready. Members never leave the habitat square and
never pursue players. A defeated member stays visible as `Defeated` for
`corpse_ticks`, is removed, and respawns near home after `respawn_ticks`.
Herd habitats are clear of obstacles, arrivals and passages.

## Species and territories (ADR-0025)

Herds are replaced by species and territories. Temperaments: passive
(flee with the group), defensive (chase the striker within the habitat for
`pursue_ticks` and strike back), territorial (also engage characters within
`aggro_cm`; a charge winds up facing one of eight headings, then runs
straight and hits each character it touches once). Animal bodies, boxes of
half length and half width oriented along the eight facings, never come
closer than 10 cm. Respawns are paced by the
territory's `spawn_interval_ticks`; every `elite_every_spawns` regular
spawns the next spawn is the species' elite, at most one alive per
territory. Residents must be mutual companions; exclusive territories hold
one species. Visible strikes, windups and charges appear as the row action
of C007 1.4.

## ADR-0044 amendment (Dynamic Body Contact)

With `contact.mode: dynamic`:

- The creature and farmers propose moves against static geometry only. Fauna also keep steering around bodies, measured on contact volumes: no step that brings an animal within 10 cm of another animal or 4 cm of anyone else, and closer than it was. One region pass resolves all body contacts before combat.
- "Bodies never overlap" (ADR-0025) is measured on the catalog contact volumes, within the solver's 2 cm residual. The legacy mode keeps the oriented boxes and their 10 cm gap.
- A fauna AI's "blocked" detection sees static geometry and that body courtesy; the solver resolves whatever still touches.
- Farmers keep their schedule. A push may move one at most `tether.radius_cm` (60 cm) off its work path, and it recovers at `recovery_cm_per_tick` (2 cm).
- Decorative fauna stays client-side and has no authoritative body.

## Acceptance and evidence

P10 fixtures exercise equal-distance target ordering, boundary and
invalid-route release, exact bounded return, stale steering under a full
AI budget, no fresh acquisition after detach, and safe home reset without
entitlement. Force a full region to defer respawn. Verify C012 defeat removes
the old handle immediately and the next admitted life has a different
ordinal. A follow-up retry of the first defeat must still resolve under its
original C016 identity. P12 verifies explicit work/latency ceilings under
distributed and concentrated workloads. P05 provides design evidence only.

## Planned implementation and evolution

P06 validates the defined habitat and encounter content in
`tbg-world-core` with stable inputs. P10 implements the owning regional
scheduler and creature life cycle. C016 receives only admitted defeat
effects. Additional species, route graphs, richer behaviors and lifetime
migration need independent contract and performance evidence.
