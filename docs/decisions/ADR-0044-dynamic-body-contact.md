# ADR-0044: Dynamic Body Contact — anatomical volumes and deterministic pushes

- **Status:** Proposed. Requested by the owner on 2026-12-04 after the body-collision audit (PR #152). Targeted core checks pass; nothing is deployed.
- **Date:** 2026-12-04
- **Amends:** MOTION08–MOTION10 (GAME-DESIGN, authoritative space blocking), ADR-0025 (fauna bodies that never overlap, now measured on contact volumes), ADR-0026 (the click-to-move pilot's body obstacles), ADR-0030 MOTION09 (mounted players that never overlap, now measured on contact volumes). Region catalog gains one `physics` definition; wire version and checkpoints are unchanged.

## Context

The audit in [`docs/evidence/ORIGINS-BODY-COLLISION-AUDIT.md`](../evidence/ORIGINS-BODY-COLLISION-AUDIT.md) measured invisible barriers between living bodies:

- MOTION08 blocks every explorer, mount, parked mount and farm animal with a circle of its footprint plus a 4 cm margin. A long raptor stops a walker a body-width before its flank is reached.
- Fauna boxes added another rigid shape.
- No body could ever move another.

The owner asked for the following:

- Visible bodies that meet at their surfaces.
- Heavier bodies that push lighter ones within bounded budgets.
- No pass-through, no full physics engine, and no change to attack reach.
- A rollback path.

## Decision

1. **Contact volumes are declarative capsules.** A body is one to three collinear capsules along its facing (`radius_cm`, `from_cm`, `to_cm`). They live in `content/physics/bodies.json` (definition kind `physics`), one entry per living content key: rider, farmers, every mount Evolution form and coat, the forest creature, and every species and elite form.
   - The values are calibrated offline from the Asset Factory models by `tools/assets/previews/body_extents.py` (10 cm slices) and `tools/assets/previews/fit_body_capsules.py`.
     - Torso: the run of slices at least 60 % of the widest, radius at the 75th percentile.
     - Head: radius no larger than the torso.
     - Tails: colossal families only.
     - Upright humans: a circle.
   - The server never loads a mesh, skeleton or model.
2. **Four volumes stay separate.**
   - **Contact** is the capsules above.
   - **Navigation** is the unchanged footprint circle against static geometry.
   - **Combat** keeps the unchanged reach formulas and colossal spines.
   - **Visual** is the rendered mesh.
3. **`BodyPhysicsProfile` per content key.**
   - Fields: `mass_kg`, `mobility_permille`, `resistance_permille`, `friction_permille`, `max_push_cm_per_tick`, `body`, and an optional `tether` for service NPCs.
   - Validation rejects:
     - missing or unknown keys and duplicates;
     - mass outside 1–100,000 kg, resistance above 950 ‰, a push above 40 cm per tick;
     - a capsule radius outside 5–250 cm, an offset beyond ±900 cm, a body reaching beyond 1,000 cm;
     - a tether on anything but a farmer, or a farmer without one;
     - mass that decreases along an Evolution line, or an elite lighter than its species.
   - Tuning: grid cell 200–400 cm, 2–4 iterations, skin 0–8 cm, push boost 1,000–4,000 ‰, parked mobility ≤ 1,000 ‰.
   - Profiles are per species and form, never per individual: genetic rarity gives no physical advantage.
4. **One physical set per explorer.** A mounted (or dismounting) explorer is the mount's capsules with the mount's mass plus the rider's mass.
   - A rider or parked mount that is mounting or dismounting has mobility 0, so the animation stays aligned with the saddle.
   - Parked mounts move at `parked_mobility_permille` of their mobility. The catalog sets 0: a parked mount is anchored, so nobody can drag another explorer's mount away, and walkers round it by sliding.
   - A disconnected rider in grace has no body.
5. **Broad phase: a per-tick uniform grid.** The cell is 256 cm by default. Each body enters every cell its swept bounds cover, grown by its largest push and the skin.
   - A pair is kept only in the cell holding the low corner of the two bounds' intersection. This gives no duplicates and a canonical `(low, high)` order, then a sorted list.
   - Buffers are reused between ticks.
   - The 32 m spatial index that drives AOI and replication is untouched.
6. **A kinematic position solver (PBD-like, integer, X/Z).** It runs in this order:
   1. **Prepare:** take each body's start and proposed pose.
   2. **Sweep (simple CCD):** sub-sample fast moves so a charge cannot tunnel through a small body.
   3. **Iterate:** up to `iterations` passes, with an early exit when no pair overlaps. Each pass:
      - splits the overlap by weight, `mobility × (1000 − resistance) / mass`;
      - bounds each push by the body's own step plus `max_push × mobility`, boosted by the partner's mass ratio up to `push_boost_max`;
      - on the first touch, slides the yielding body along the other's surface by up to 82 % of its own step (the remainder of whatever tangential travel it already had), on the side it is already offset to, then applies friction;
      - moves pushed bodies with axis-separated static sweeps, so no push crosses a wall.
   4. **Fallback:** for up to three passes, revert the movers (position and facing) of any pair that ended deeper than it started. A turn that would deepen an overlap is undone.
   5. **Finish:** write each body's resolved pose.

   Coincident centres separate on a deterministic axis. Pushes never change facing and never bounce. With the same inputs, the same positions come out.
7. **One resolver for every authoritative living body.** The region:
   - records each live body's pose at the start of the tick;
   - lets players, riding, the creature and farmers propose moves against static geometry only, while fauna keep steering around bodies, measured on contact volumes (no step that brings an animal within 10 cm of another animal or 4 cm of anyone else, and closer than it was);
   - runs one `resolve_contacts` pass before combat.

   A body that appeared or changed riding state this tick starts where it is (a teleport, not a push). Explorers in anti-blocking zones (passages, the stable yard, ±140 cm of arrival pads) are ghosts, so nobody can wall off a chokepoint.

   A push is never an attack, damage or a crime: it emits no attack result, no hit and no notoriety. A passage entry survives only if the explorer is still inside the trigger after contacts are resolved, so a shove can never send anyone through a passage. Farmers follow their schedule; a push may move one up to `tether.radius_cm` off it, and it recovers at `recovery_cm_per_tick`. Decorative fauna stays client-side.
8. **Reach is never shortened by the collider.**
   - Reach numbers and formulas are unchanged.
   - In dynamic mode an attack (player, fauna strike, creature) also reaches when the edge-to-edge gap between the two contact volumes is within its range, with a clear line. This only adds to the footprint-circle reach, so a body held at another's surface can always strike it.
   - A fauna charge strikes whoever its contact volume runs into (gap ≤ `BODY_GAP_CM`).
9. **Client.** The Pilot treats every yielding body (all living bodies under dynamic contact) as a cost of 30 per 25 cm cell it covers, never as a wall. Static geometry and legacy boxes stay rigid.
   - Plans are still kept for at least 8 ticks; body checks run every 4.
   - Local prediction resolves each predicted step with the same solver against the last snapshot's bodies, held where they were seen, and uses only its own result. Positions of others stay authoritative.
   - Authoritative corrections up to 60 cm glide over two ticks.
   - The F8 overlay draws the contact capsules and the edge-to-edge contact gap.
10. **Rollback.** `contact.mode: "legacy"` in `bodies.json`, or removing the `physics` catalog entry, restores MOTION08–09 circles, fauna boxes and the old pilot boxes exactly. The contract test `c4` guards this.

## Consequences

- Explorers meet at visible surfaces: a walker stops about 46 cm from a raptor's spine instead of at its footprint circle plus 4 cm.
- A mounted explorer shoulders a walker aside at up to its push budget per tick. A walker barely moves a toxodon.
- Facings are the eight C007 directions, so diagonal contacts round to whole centimetres per axis and settle up to 5 cm wider.
- Contact is 2D. Heights are not modelled: the brontosaurus neck is left out because it passes high above riders.
- A walker pressing straight into a body slides along its surface, as MOTION08 circles did, so two walkers meeting head-on sidestep each other and an explorer rounds a parked mount. A deliberate block needs the blocker to keep stepping into the walker's path.
- Fauna no longer keep a 10 cm box gap among themselves in dynamic mode; they keep their contact volumes apart within the solver's 2 cm residual.
- The contact pass is per-tick scratch state; nothing is persisted or sent on the wire.

## Verification

- Solver, shape and grid unit tests: frontal, lateral, rear and diagonal contacts; walls; tunnelling; coincident centres; determinism.
- `tests/adr0044_body_contact_contract.rs` (c1–c7):
  - c1: walkers meeting head-on touch at their surfaces and sidestep each other;
  - c2: a mounted explorer shoulders a walker, with no attack;
  - c3: a walker meets a parked raptor's flank at its surface, then slides along it;
  - c4: the legacy rollback;
  - c5: determinism;
  - c6: a farmer stays inside its tether;
  - c7: a defensive secernosaurus held at its muzzle still strikes back.
- ADR-0025's overlap contract and ADR-0030's MOTION09 head-on contract are measured on contact volumes: two mounted raptors that sidestep pass flank to flank, closer than their footprint circles.
- Fleeing herds now take other paths, so the ECO04 weapon contract shoots the nearest capybara the mounted rider can aim at, rather than one that may stand behind it.
- Benchmarks and limits: [`docs/evidence/ORIGINS-BODY-CONTACT-DYNAMIC.md`](../evidence/ORIGINS-BODY-CONTACT-DYNAMIC.md).
