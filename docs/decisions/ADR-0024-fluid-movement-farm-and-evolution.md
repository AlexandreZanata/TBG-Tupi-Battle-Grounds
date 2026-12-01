# ADR-0024 — Fluid movement, the capybara farm, experience and Evolution

**Status** — Accepted (owner request of 2026-11-30). Numeric values are
**Proposed** and live in the catalog; balance evidence is pending.

The owner asked for League-style mouse movement (right click walks to the
clicked point, left click targets or follows), fluid turns with WASD,
smooth remote dinos without trembling, an open world built from the forest
kit, a farm where dinos defeat creatures for experience and evolve, a first
farm animal with full behavior and animations, strikes that land on large
and small bodies, and a raptor gait whose legs never lock while turning.

## Decision

1. **Any-heading movement.** Wire **1.3** adds the `Steer` intention
   (`dir_x`, `dir_z` in −127..=127). The server moves one full step along
   the vector, truncated toward zero; keypad vectors keep the C004 step
   exactly. `Move` stays valid. Clients plan click-to-move routes on a 25 cm
   grid (A*, then straight legs) and only choose the heading; the server
   still decides every step (C003).
2. **Strike reach between body edges** (C012-I01 amended). Contact is the
   attack range plus both bodies' footprint half extents, measured between
   centers, with the unchanged clear-line rule. `contact-strike.range_cm`
   moves from 250 to 180 so the starter mount and the forest creature keep
   their 250 cm reach; larger forms reach further, smaller bodies are not
   missed.
3. **Farm herds** (C013 extension). A region may define herds: a species
   key (a public creature definition), a home pad (`herd_home`), a count
   and behavior tuning. Members graze, wander near home, flee from a
   striker together (alarm radius), bite back once if the striker is in
   contact, stay visible as a corpse, then respawn near home. Herd members
   never pursue players and grant no currency reward.
4. **The first farm animal: the capybara** (*capivara*, a Tupi word). Herd
   of 6 in the Outer Forest's Capybara Meadow beside a pond. Proposed
   values: walk 1.2 m/s, flee 2.8 m/s (the mount moves 3.0 m/s, so a chase
   succeeds), 20 HP (two strikes), defensive bite 4 HP with a 1.5 s
   cooldown, 20 experience per defeat, corpse 3 s, respawn 15 s. Clips:
   Idle, Graze, Walk, Run, Attack, Hit, Death.
5. **Experience and Evolution** (C011 extension). Characters keep durable
   experience. A mount definition lists Evolution forms, each a public
   mount definition with its own size and HP; a character's form is the
   last one whose experience threshold it has reached, applied when the
   larger footprint fits. Proposed: Juvenile (base), Adult at 100 XP
   (footprint 46, 130 HP), Alpha at 300 XP (footprint 52, 160 HP). Forms
   share the species model and are drawn larger by their footprint ratio.
6. **Durable experience** (C015). Migration 3 adds
   `character_locations.experience`. Experience only grows, so the runtime
   writes it as `GREATEST(stored, value)` on the location writer, outside
   the revision fence; checkpoints, transfers and their receipts are
   unchanged. Snapshots carry the recipient's experience.
7. **Public definitions.** Ordinals 1 and 2 stay the first creature and the
   mount; Evolution forms and herd species follow in catalog order
   (catalog revision 2).
8. **Presentation (C009, C022).** The local character glides between its
   20 Hz predicted steps; the remote view clock follows arrivals by a tenth
   of their error instead of ratcheting forward, with a 600 ms buffer.
   Bodies turn with a critically damped spring toward their travel
   direction, bank into turns, and blend Idle, Walk and Run on one stride
   phase scaled by body size so feet stay planted. Attack, Hit and Death
   play as one-shots. Online regions are dressed with the forest kit:
   solid props only stand on authored obstacles or outside the walkable
   bounds, an obstacle touching a herd habitat is drawn as water.

## Consequences

- Wire 1.2 clients cannot join a 1.3 server; the client, bots and server
  ship together.
- Changing the catalog requires the operator's catalog rebind on the
  preview host; stored placements must stay walkable with the new pond.
- Contract tests updated with this decision: `p06_content_contract`
  (revision 2, five public ordinals), the 1.3 wire fixtures and header
  checks in `p06/p09/p10_wire_contract`, and the migration history in
  `p07_server_contract` and `p08_predecessor_contract`. New:
  `adr0024_farm_contract` and `adr0024_wire_contract`.
- `ponytail:` water is inferred from obstacles that touch a herd habitat;
  the upgrade path is an authored presentation layer per region (SR06).
