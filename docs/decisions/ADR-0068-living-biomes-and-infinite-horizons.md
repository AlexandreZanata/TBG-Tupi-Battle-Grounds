# ADR-0068: Living Biomes and Infinite Horizons

- **Status:** Proposed. Environment composition (Stream E) drafted on 2026-12-08 for the owner's
  "Living Biomes, Infinite Horizons & Ancestral Arena" request; Botany (Stream B) and Fauna
  (Stream C) add their sections at integration. Every number below is proposed until measured
  and reviewed (C026).
- **Date:** 2026-12-08
- **Contracts:** [C001](../contracts/C001-product-and-scope.md), [C003](../contracts/C003-identity-and-authority.md), [C014](../contracts/C014-content-and-assets.md), [C022](../contracts/C022-rendering-and-presentation.md), [C026](../contracts/C026-validation-and-agents.md).
- **Extends:** no wire, content-catalog, manifest or migration change. Client presentation only.

## Context

The owner found the maps empty, above all Bandit City and the deserts: one generic ring of
mountains in the sky for every region, flat ground, the same marsh shore in a desert, bare
non-Frontier floors and a world that visibly ended at the walls. The request asks for biome
identity, relief, depth layers, natural formations, points of interest and continuity beyond the
limits, without random scatter, without false passages, without moving the authority and
without a frame-time regression.

## Decision

### 1. Declarative landscape profiles

`assets/presentation/landscapes.json` (schema 1) holds named **presets** and a **region** table.
A preset has six sections; a region names its preset and may replace whole sections; a region
without an entry, or a key the file does not know, falls back to its biome's preset
(`biome_defaults`). `game/landscape/profile.rs` reads it with `deny_unknown_fields`, and
`validation.rs` refuses the bundle at load (and in tests) when any value leaves the reviewed
range.

| Section | Holds | Bounds (`validation.rs`) |
|---|---|---|
| `atmosphere` | key of an atmosphere table | must exist |
| `horizon` | weights of seven silhouette families, three tiers far→near (`distance_m`, `height_m`), roughness, tint, accent, snowline, plume, up to two valley gaps | weights 0–1.5, tiers 250–4000 m strictly nearer, heights ≤ 600 m, gaps 2–60° |
| `relief` | style (`rolling`, `swells`, `hummocks`, `benches`), amplitude, wavelength, max slope, edge rise | amplitude ≤ **1.2 m**, slope ≤ **8°**, edge rise ≤ amplitude |
| `skirt` | style (`forest_hills`, `dune_sea`, `mesas`, `glacial`, `volcanic`, `arid_hills`, `river_lowland`, `escarpment`), height, reach, wavelength, wind | height ≤ 60 m, reach 30–150 m |
| `far` | cluster bands (kind, density per 100 m², distance band, scale) | band inside the skirt, density ≤ 8 |
| `near` | ground `cover`, pond `shore`, `border` | enums |

Every catalog region has its own entry, and `ancestral-arena` is ready before its region lands:
river-and-highland horizon with a valley gap toward the River Basin road, river-lowland skirt and
a level coliseum floor (relief only in the last 12 m before the bounds). When a region declares
an arena (ADR-0070), `world_layout/arena_floor.rs` reads its field: the field ellipse grown by the
kit's 4 m walkway is packed sand (the path layer without soil or turf, a shade lighter than the
plaza, with a faint tread along each duel lane; `Dirt` footsteps), and the whole coliseum, grown
by a further 9.5 m of stands, podium walk and gate passages to the outer wall, is one level flat
of trodden earth from which every natural placement (plants, tufts, landmarks, boulders) and
micro-habitat is lifted. Only the kit's architecture stands inside; the forecourt plaza is
unchanged.

### 2. Three layers

| Layer | Distance | What | Cost rules |
|---|---|---|---|
| NEAR | the walkable bounds and the wall just outside | dressed props (`world_layout`), relief, cover, shores, borders, points of interest | the existing LOD chain, wind, shadows by kind |
| MID | bounds to the fog end (≤ 150 m) | skirt mesh over decorative relief; far clusters | one terrain material, merged sector meshes with one vertex-coloured material, no shadows, wind, physics or AI |
| FAR | 250 m to 4 km rings drawn by the sky dome | silhouettes, snow, strata, plumes, gaps | a fragment-shader term on the existing dome draw |

### 3. FAR: profile silhouettes in the sky dome

`sky.wesl` replaces the generic ridge noise with three tiers per profile. Each tier is a ring
around the region centre; the view ray meets the ring at an azimuth that shifts with the eye's
offset from the centre (updated with the 30 Hz atmosphere tick, quantised to 0.25 m), which gives
true parallax between the tiers as the player walks. Families: rounded hills, asymmetric dune
chains, flat-topped mesas with strata, ridged peaks with snowlines, volcanic cones with ash
plumes, canopy crowns with conifer spires, and fortification walls with towers. Feature counts
per ring are integers so the azimuth wraps without a seam; hashes are seeded per region so no two
regions repeat. Tiers are lit by the sun (front and flank lambert, sunward rim) and veiled by
distance (aerial perspective) and by the region's ridge mist, so day/night, weather and region
blending keep working through the existing `TimeOfDay` and `RegionBlend` paths.

### 4. MID: skirt and far clusters

The fine terrain chunks stop at a chunk-aligned extent; the **skirt** continues the same terrain
material out to `reach_m` as a tensor grid whose lines include every fine-ground metre at the seam
(crack-free by construction) and grow outward to 12 m rows. Its height is the floor's edge plus
`exterior.rs`: a 0.6–15 m bank that closes the bounds, then the style's landforms (dunes across
the prevailing wind, mesa terraces, glacial ridges, escarpment steps, arid benches, volcanic
shelves and cones). Every passage keeps a low valley that widens outward, and the far clusters,
walls and points of interest stay out of it: the land only reads as passable where the
authority has a passage. Steep decorative slopes expose bedrock (basalt in scorched lands; at
0.4 strength on the Frontier, whose wooded banks keep their turf) through the existing terrain
inputs; `terrain.wesl` is unchanged (Q3).

Far clusters (`far.rs`, `far_kinds.rs`) are procedural low-poly forests, conifer stands, tree
ferns, deadwood, scrub, boulders, spires, buttes, basalt columns, ruins, towers, camps and ice,
at most 160 triangles each (rock masses are jittered ring stacks: a talus apron, banded cliffs, a
caprock), grouped in groves by noise, seated on the skirt and merged into 12
wedges × 2 rings per region.

### 5. Playable relief and the one height function

`landscape::Relief` is the only ground height function of a dressed region:

- inside the bounds, a one-metre lattice sampled with the ground mesh's own triangle split, so the
  rendered surface and every query agree exactly;
- shaped by the profile's style, held level (height 0) at water (+2 m), structure footprints
  (+1 m) or discs, the plaza, arrival pads, sanctuaries, stables, passage triggers and expansion
  plots, with a 9 m soft bank;
- levelled across every worn path (2.2 m tread, 4.5 m blend), embanked on the downhill side, then
  slope-limited by a lowering-only chamfer pass;
- outside the bounds, the analytic skirt height added to the floor's edge.

Consumers: the ground mesh and skirt, every avatar root (`AvatarTarget.position`) and therefore
the camera follow, foot contact (`locomotion::ground`), remote aim points, picking capsules,
cursor and reticle ground rays (`Dressing::ray_hit`: growing steps and bisection), the chase
camera's 0.6 m ground clearance, nameplates, target and follow rings (tilted to the slope), shot
contact points, creature warnings (fitted to the ground plane under them), the move marker,
props, gateways, structures, ground items, Chronicles prints and markers, city attendants, ranch
exhibits and ambient life. `world_dressing::update` now runs before `scene::update` so a new
region is dressed before its avatars sample it.

**Consistency with the two-dimensional authority.** The server keeps `Position { x_cm, z_cm }`
and never reads a height (invariant LB-10). The presentation stays true because:

1. peak-to-peak relief ≤ 1.2 m and both ends of every shot are lifted by the same function, so a
   crest between two characters stays below the 1.36 m (on foot) and 1.48 m (mounted) aim
   heights: a visible line of fire is never blocked by ground the server ignores;
2. slopes ≤ 8°: across a 3 m weapon reach the height changes by at most 0.42 m and the 3D path
   is at most 1 % longer than the planar one the server integrates, below what a player can see;
3. everything that marks a gameplay place (pads, passages, plaza, water, structures, plots,
   paths) is level, so arrival, trade, gates and markers look exactly where they act;
4. the cursor ray lands on the visible surface and is converted back to planar centimetres, so a
   click means the planar point under the pointer.

### 6. Atmosphere profiles

Every region and biome has a table (`profiles.rs`, `regional.rs`): sand desert, frozen desert,
scorched lands, bandit city, trail forest, beginners' city and the arena join capital, outer
forest, river basin and highlands. Each keeps fog ending inside the 150 m dome (test), day/night
and weather apply on top, and region blending mixes the silhouettes too.

### 7. NEAR: borders, shores, cover and points of interest

- **Borders** (`border.rs`) follow the profile: Frontier forest edges as before; dune margins of
  sandstone, boulders, snags, thorn scrub and cycads; glacier margins of snow-laden conifers and
  frost-split rock; basalt margins with burnt snags; outlaw badlands of broken rock, thorn and
  dead wood. Gate gaps are kept.
- **Biome accents** (`wall_accents.rs`, 2026-12-09): once the wall is laid, a share of its
  members turn into the Seamless Botany biome species where the wider footprint is clear,
  wholly outside the bounds and off the passage gaps: hoodoos, mesas, fan palms and
  cycadeoids on the dunes; snow-capped boulders and frozen deadfall on the glacier; basalt
  outcrops, cinder and charred deadfall on the ash; all of these among the outlaw badlands; the
  odd conifer and deadfall on the Frontier forest edge. A swap keeps the member's spot and
  rotation and is chosen by a hash of the spot, not by the layout's random sequence, so every
  later placement is unchanged; a mesa, hoodoo or basalt outcrop takes the boulders buried in
  its base with it. Non-Frontier rock outcrops are crowned by the biome rock (hoodoo,
  snow-capped boulder or basalt) instead of a sandstone ledge.
- **Shores** (`shores.rs`): Frontier marsh unchanged; desert oasis with horsetails, tussocks, arid
  ferns, aquatic archaefructus and fan palms and cycads in turn on the dry corners of the water
  footprint; frozen tarns with frost tussocks, heath and club moss; ash pools with horsetail
  pioneers and burnt snags.
- **Cover** (`biome_cover.rs`): non-Frontier regions gain walk-through communities by
  micro-habitat — noise drifts on open ground, the lee of rock outcrops and the foot of the
  border — using the Seamless Botany tussocks, ephedra and frost heath, plus sheltered snags,
  thornbushes and conifers on the natural outcrops (never on buildings or other architecture).
- **Points of interest** (`outskirts.rs`) stand 7–12 m beyond the bounds, 22 m from every
  passage: outlaw camps with a firewood trunk around Bandit City, fossil digs under a hoodoo at
  the dune margin, conifer stands with frozen deadfall and a snow-capped boulder in the cold, and
  dead groves with charred deadfall and cinder on the ash.
- **Cost rule.** Every placement of a multi-level, two-material plant is six mesh entities whose
  per-frame CPU cost grows with each pass that draws them (prepass, sun shadow, main pass).
  Drifts are carried by single-level tussocks; ephedra, frost heath and horsetails are at most
  7 % of a drift; snags, thorn scrub, cycads and conifers at most 14 % of a non-Frontier wall;
  one sheltered plant per outcrop; wall members and points of interest more than 6 m outside
  the bounds cast no sun shadow. New species enter by substitution, never addition: the dressing
  mesh-entity census of every region stays flat or lower (measured per region in the evidence
  document), and mesas, hoodoos, basalt outcrops and snow-capped boulders stand only on natural
  outcrops or outside the bounds. The far `cluster_*` HLODs stay unplaced: statics have no
  near fade (`visible_from`), so they would draw at every distance.

### Invariants

- **LB-01** Every catalog region, and `ancestral-arena`, resolves its own profile; an unknown key
  falls back to its biome preset.
- **LB-02** The bundled profiles pass `validation::check`; values outside the reviewed bounds are
  refused at load.
- **LB-03** One height function: every consumer listed in §5 reads `Relief` through
  `Layout::height` or `Dressing`.
- **LB-04** The walkable floor stays within the profile's amplitude (≤ 1.2 m) and slope (≤ 8°).
- **LB-05** Water, pads, structures, plaza, passages, plots and an arena's coliseum are level;
  path treads are level across.
- **LB-06** The skirt meets the floor without a step; heights are deterministic per region.
- **LB-07** Every passage keeps an open valley beyond the bounds; walls, far clusters and points
  of interest stay out of it.
- **LB-08** Shadow-casting props stand on obstacles, water footprints or outside the bounds; no
  natural placement stands inside an arena's coliseum; walk-through cover keeps off paths, pads,
  the plaza and plots.
- **LB-09** MID and FAR layers cast no shadows and carry no wind, physics or AI.
- **LB-10** The authority never reads a height.

### Asset registry size (Proposed)

The stage adds 28 plants, rocks and far clusters, 55 coliseum and outlaw kit pieces and three
ambient animals. The canonical registry (sorted keys, two-space indent) grows to about 404 KB,
past the 384 KiB set by ADR-0056. The limit rises to 1 MiB in the factory (`registry_bytes`), the
client (`MAX_REGISTRY_BYTES`) and ART-011; the 1,024-asset limit is unchanged. At the current
mean of about 1.24 KB per entry the byte limit still binds before the asset count does, and it
stays a bound checked before parsing. The updater only checks that the file exists, so installs
of earlier releases update unchanged. Sharding or compacting the registry is the path past it.

## Validation

Measured in
[`docs/perf/evidence/SEAMLESS-ENVIRONMENT-2026-12-08.md`](../perf/evidence/SEAMLESS-ENVIRONMENT-2026-12-08.md)
(release builds, private GPU display, interleaved ABBA against `4384108b`):

- Sand desert, frozen desert, scorched lands and Bandit City on Ultra: p95 5.9–6.9 ms after
  (budget 8.33 ms), no frame over 16.7 ms, 163–187 FPS mean; automatic is Ultra on the
  reference laptop. On Low the after build is equal or faster in mean frame time.
- Regression on Ultra before the lean pass: +0.35–0.62 ms p95 (+0.14–0.86 ms mean) from about
  900–1,500 extra dressing mesh entities. The lean pass removes 12–22 % of the dressing
  entities; its frame times, Bandit City Low, capital and outer forest still need a quiet
  measurement window (the reference laptop slept and then carried other workloads).
- Stills of every region (eight views each) in
  [`docs/evidence/media/origins-seamless-environment/`](../evidence/media/origins-seamless-environment/).

## Consequences

- Regions read as places inside landscapes; deserts, cold and ash look like themselves.
- Art direction moves into one JSON file; a new region gets a believable default from its biome.
- The ground is no longer flat: future systems that place things on the ground must use
  `Dressing::height_at` / `lift` (LB-03).
- The far clusters are procedural placeholders; Botany's HLOD clusters can replace them per kind
  without changing placement.

## Alternatives rejected

- **Real 3D relief in the authority.** Out of scope for the preview and unnecessary inside the
  bounds above (§5).
- **Distant terrain meshes to the horizon.** Many more vertices and a far plane past 155 m; the
  dome draws the same silhouettes for one fragment term.
- **Random scatter of desert plants.** Rejected by the owner; placement follows micro-habitats.
