# ADR-0025 — Fauna territories, mini-bosses, readable chases and the textured terrain

**Status** — Accepted (owner request of 2026-12-01). Numeric values are
**Proposed** and live in the catalog; balance evidence is pending.

The owner asked for: animals that never overlap; controlled spawning; an
evolved mini-boss per species that appears every so many spawns; species
that are friends and share an area or are exclusive to one; a second,
tougher farm animal that strikes back (the Toxodon); a larger map; a
minimap; a smooth, professional chase without the stop-start stutter
while a strike plays; bites that reach small prey instead of the air, with
attack animations organized per attacker and target; a professional
ground texture; and the work merged into `main`.

## Decision

1. **Species and territories** (C013 extension; supersedes the ADR-0024
   `herds`). A region lists `species` (temperament, speeds, footprint, HP,
   experience, optional strike and charge, `companions`, optional `elite`
   and `elite_every_spawns`) and `territories` (home pad, habitat,
   spread, `spawn_interval_ticks`, `exclusive`, residents with count and
   respawn time). Every pair of residents must name each other as
   companions; an exclusive territory holds one species; territories never
   overlap each other or the forest creature's habitat.
2. **Temperaments.** Passive species flee with their group. Defensive
   species chase whoever struck them or a nearby group member (leashed by
   time and the habitat) and strike back. Territorial species also engage
   characters within `aggro_cm` and may **charge**: a stationary windup
   facing one of the eight headings, then a straight run that hits each
   character it touches once. Stepping out of the line during the windup
   avoids it.
3. **Bodies never overlap.** Each species declares its body's half length
   and half width; bodies are boxes oriented along the eight facings and
   tested with an integer separating-axis test plus a 10 cm gap. A step
   that would touch another animal slides on one axis or waits, a charge
   stops at a body, and spawns pick a free spot. The square footprint
   stays the terrain and strike-reach size. Characters are not blocked.
4. **Spawn control and mini-bosses.** The first population fills at once;
   later respawns wait for the territory's interval. After
   `elite_every_spawns` regular spawns of a species in a territory, the
   next spawn is its elite form, at most one elite alive per territory.
5. **Content** (catalog revision 3). The Outer Forest grows to
   132 × 140 m with nine new groves. Capybaras become passive; the Capybara
   Elder (defensive, 60 HP, 100 XP) is their mini-boss. The **Toxodon**
   (defensive, 60 HP, headbutt 8, 60 XP) shares the Capybara Meadow and
   lives alone in the new exclusive Toxodon Wallow; the **Ancestral
   Toxodon** (territorial, 180 HP, headbutt 18, telegraphed charge 26,
   200 XP) is its mini-boss. Ponds are explicit `water` areas: impassable,
   but they do not block a strike line.
6. **Visible actions** (wire **1.4**). Each snapshot row carries `action`
   (0 none, 1 strike, 2 charge windup, 3 charge) so every viewer animates
   the same strike, windup and charge at the same tick.
7. **Chase and strikes** (presentation, C009/C022). The chase leads moving
   prey by its velocity, keeps pace beside fleeing prey instead of
   stopping, and stops where the mouth meets the target's skin. Mouth
   position and body extents are read from each model's bones. Strike
   clips are layered over the gait with an animation mask on the leg
   bones, so legs keep running while the neck and jaw bite. A pair table
   picks the strike clip per attacker and target model (the raptor bites
   capybaras low and toxodons at neck height); other pairs fall back to
   the target's height against the attacker's mouth.
8. **Minimap.** A painted sketch of the region, shown as a 64 m window
   around the player with dots for the player, players, farm animals,
   mini-bosses and the forest creature, from the existing view only.
9. **Terrain.** Four tiled PBR layers (grass, forest soil, dirt path, wet
   soil) baked offline by the Asset Factory in three proposals, blended per
   pixel in one shared `StandardMaterial` extension by per-vertex weights
   sharpened with each layer's height, plus a world-space macro tint.
   Texture arrays get CPU-built mipmaps and an 8x anisotropic sampler.
   F6 or `--terrain A|B|C` selects a proposal; without the files the
   painted ground remains.

## Consequences

- Wire 1.3 clients cannot join a 1.4 server; client, bots and server ship
  together. The catalog change needs the operator rebind: the install
  script rebinds first and, only when the schema is behind, migrates under
  the previous catalog and rebinds again. A new server may no longer parse
  an old catalog (revision 2 `herds`), so the rebind must not depend on it.
- Contract tests changed with this decision: `p06_content_contract`
  (revision 3, eight public ordinals), `adr0024_farm_contract` (species
  and territory API), and the 1.4 wire fixtures and offsets in
  `p06/p09/p10_wire_contract` and `adr0024_wire_contract`. New:
  `adr0025_fauna_contract` and `adr0025_wire_contract`.
- The owner approved proposal A (Tropical Natural) as the game's ground on
  2026-12-01; it is the default everywhere. B and C stay selectable with F6
  or `--terrain` for comparison only.
