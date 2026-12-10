# ADR-0061: Ancestral gateways on every passage and the Ancestral Materialization

> ADR-0076 applies these effects to the two portal pairs. Ordinary trail gates have static architecture. [Island routes](ADR-0076-continuous-island.md)

- **Status:** Proposed. Nothing is deployed. The change is presentation only: no content, catalog
  revision, wire, protocol, server or migration change.
- **Date:** 2026-12-06
- **Extends:** ADR-0009 (passage authority, unchanged), ADR-0047 (living identity), ADR-0055
  (instance surface styles), ADR-0056 (human equipment).
- **Origin:** This work was first built on the unmerged Living Civilization front, where it was
  Stages 2 and 3 of that front's own decision record. This record lands those two stages on main
  without the rest of that front (the enlarged capital, the sanctuary rule, houses, residents,
  district sound beds and map tints). Where the two differ, this record describes what is on this
  branch.
- **Evidence:** [portal cues](../audio/evidence/PORTAL-CUES.md).

## Context

Only the capital's forest gate had a gateway. The other five passages drew a flat translucent
blue rectangle on the ground. A crossing swapped the region with no transition, and a traveller
who left or arrived in view of another player vanished or appeared between two frames.

## Decision

### Gateways

1. Every passage stands under a gateway drawn from one declarative catalog,
   `assets/presentation/gateways.json`. It holds four **looks** and one **placement** per passage.
   - A look names its model, the free opening, the two pylons, the energy veil (size, anchor and
     silhouette), the jewels, the lettering plaque, the palette, the rising motes and the light.
   - A placement names the passage, the road side the gateway stands on, its facade yaw, the
     distance before the trigger and the scale.
   - Adding a gateway is a data change.
2. The four looks share one blue/cyan energy. They differ in stone and in how the light moves:
   `city` (refined ruin, curtain), `forest` (roots and moss, tendrils), `basin` (basalt columns,
   ripples) and `highlands` (layered monolith and bones, shafts). Their assets are
   `ancestral_gateway_ruin`, `gateway_forest_roots`, `gateway_basin_basalt` and
   `gateway_highlands_monolith`. The Asset Factory builds all four with the same markers, LOD
   budgets and road clearance.
3. The six placements are `capital/forest-gate` (city), `outer-forest/capital-gate` and
   `outer-forest/basin-gate` (forest), `river-basin/forest-gate` and `river-basin/highlands-gate`
   (basin) and `ancient-highlands/basin-gate` (highlands). The capital's placement is the one main
   already had.
4. The plain passage plane stays only as the fallback for a passage with no placement.
5. The authority is unchanged. The trigger, the arrival pad and the transfer are server content.
   A core test reads the same catalog file to prove that the content agrees with what is drawn.

### Materialization

1. The effect is visual and derived. The authority has committed or refused every crossing and
   admission before the client reads it. A pure state machine (`game/transit/machine.rs`) watches
   the passage notices the client already receives, the region now viewed and the local avatar. It
   runs `Idle → Preparing → Dissolving → AwaitingDestination → Materializing → Complete`, or
   `Aborted` when a crossing is refused or never committed. Proposed timings: prepare 0.25 s,
   dissolve 0.85 s, materialize 0.95 s, reverse 0.50 s, longest wait for a destination 8 s. The
   gateway's energy surges for the whole crossing.
2. A login admission (an arrival with no origin region) runs the same machine once. The mount,
   saddle and explorer condense together after every equipped part has finished dressing, or after
   1.10 s at the latest. A reconnect counts notices and arrivals from the start again.
3. The scene keeps the region being left while the traveller dissolves in it, and changes to the
   destination when the dissolve ends.
4. Every worn part dissolves together: body skin, hair and beard modules, ADR-0056 wear modules,
   weapons, the mount, the saddle and mount gear. A post-update system gives each mesh a dissolve
   variant of its own material and returns the original when the effect ends.
   - A shared material is never written. Progress (8 bits), noise seed (8 bits), palette (4 bits),
     feet height (11 bits) and the charge flag live in the mesh tag, so two travellers at one
     gateway keep independent effects.
   - There are three variants: standard material, human skin and human wear. The Living
     Civilization front had no wear variant, because it predates ADR-0056.
   - Every variant draws as an alpha mask. The project's renderer runs a fragment stage in the
     shadow pass and in the depth-only prepass only for materials that may discard, so an opaque
     variant would have kept a solid shadow and solid depth. A blended original therefore draws
     unblended while its effect plays.
   - A standard original is parked on its mesh while the variant shows. Surface styles (ADR-0055)
     and body dressing (ADR-0047) read and write the parked handle, so a look applied during an
     effect is not lost and no part flashes solid.
5. Third person keeps the scene in view, with no full-screen fade. First person adds a soft
   two-band cyan glow at the screen edge and keeps camera mode, orientation and pointer capture.
   Weapon fire is blocked during the effect and for 0.35 s after it. A waiting tint appears only
   when a destination takes longer than 0.18 s to arrive.
6. Observers receive nothing on the wire. A remote explorer whose row disappears within 4 m of a
   gateway trigger dissolves in place before it is removed. One that appears within 4 m of an
   arrival pad condenses out of light. A newly viewed region settles for 2 s first, so the
   explorers already standing in it do not count as arrivals. At most six observer effects play at
   once; further travellers appear or vanish as before.
7. The motes that flow between the body and the veil are one 768-quad mesh per effect, moved in
   the shader by a pure function of time, seed and anchor. The budget per graphics profile is
   shared by all simultaneous effects, with a floor of 32 per effect: Low 96, Medium 192, High
   384, Ultra 768. At most three effects carry a light.
8. The sound is procedural (Audio Factory). Each biome has a spatial hum that plays while its
   gateway is within 14 m. The stages are a charge, a dissolve, an absorb, a materialize and an
   abort. Local stages sound at the listener and observer stages at the traveller.

## Contracts

- **C005, C017 (unchanged).** The trigger, the admission, the transfer and the arrival pad stay
  server-owned. G3 below covers C005-I06 for the arrival pads.
- **C022-I03.** The effect reads synchronized state and commits nothing. A refused crossing plays
  in reverse and leaves the explorer where the authority has them.
- **C009-I02 and C009-I06.** The synchronized view is cleared and replaced exactly as before. The
  change adds two holds in what is drawn, which the owner should accept or refuse:
  - the scene keeps drawing the region being left for at most 1.10 s (prepare and dissolve) after
    a crossing begins, even if the destination's epoch has already begun;
  - the model of an explorer who left through a gateway is drawn for at most 1.25 s while it
    dissolves. It has no row in the synchronized view.
- **C022-I06.** The intended Linux appearance was captured on the Living Civilization front only.
  Linux evidence for this branch, Windows and desktop web are pending.

## Checks

- `adr0061_gateway_clearance` in `tbg-world-core`:
  - G1: every passage has exactly one placement with a known look.
  - G2: the pylons stay outside the declared opening. The road is walkable from 9 m before the
    gate to 3.5 m past it for every mount and Evolution form. The widest form fits the opening
    with 30 cm to spare on each side. The whole trigger lies between the pylons.
  - G3: nobody arrives within 2 m of a trigger, and every arrival pad is clear for a mount.
- Client unit tests cover the catalog, the machine (every edge, abort, admission, reconnect and
  rest), the stage-to-sound edges, the particle budget, the mesh-tag packing, the first-person
  rim, the settle rule, the arrival pads, pointer capture across a crossing and the hum's
  retrigger period.
- Asset Factory: `test_gateway_biomes.py`, `registry --check` and the world mip `bake.py --check`.
- Audio Factory: `portal-bank verify`, `registry` and `test_portal_bank.py`.

No effect has been watched in the running game on this branch. The crossing, the admission and
the observer effect were captured on the Living Civilization front before the changes listed
below.

## Differences from the Living Civilization front

- The wear variant, the alpha-mask rule and the parked standard material are new.
- An effect ending never overrides a material applied while it played. An effect left on an
  avatar that nothing drives any more (a dismount mid-effect, or an observer effect over the cap)
  is released.
- The observer effect has the cap of six and the cap of three lights. A departure needs a settled
  region, a model swap of a known explorer is not an arrival, and a departure cancels an arrival
  still playing.
- Idle cost follows the frame rules: the effect systems run only while an effect exists, values
  are written only when they change, the first-person rim and the waiting tint exist in the
  interface tree only while they show, and the variant cache is dropped when no effect plays.
- The hum retriggers every 7.72 s, not every 7.85 s, so the mixer's 3% pitch variation cannot
  leave a gap. It plays only in an active session and is looked for twice a second out of
  earshot.

## Deferred

- **Solid pylons in the outer regions.** Only the capital's pylons stand on authored obstacles.
  The pylons of the five other gateways are drawn but not solid, so an explorer can walk through
  them. The road and the trigger are unaffected. Making them solid adds ten obstacle rectangles
  to three region files and bumps the content catalog revision. That needs the stored-position
  rule, so it belongs to a content change.
- **Dressing around the pylons.** The Living Civilization front kept natural props 2.6 m away
  from each pylon and kept wall trees out of the camera's view at arrival pads. Both change the
  seeded placement of every prop in a region, so neither is part of this change. On main a solid
  natural prop stands only inside an obstacle or water, and the nearest of those is 8 m from any
  outer pylon. Grass and other ground cover can still grow at a pylon's base.
- **Decorative overhang.** The roots, buttresses and bones of the three new looks reach up to
  about 2.5 m beyond the pylon footprint that the catalog records.
- **Sound sign-off.** Nobody has listened to the cues. Levels and distances are proposed values.
- **Windows.** Nothing was built or run for Windows.
