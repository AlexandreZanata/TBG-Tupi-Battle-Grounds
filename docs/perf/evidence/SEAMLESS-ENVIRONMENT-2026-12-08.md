# Seamless environment composition (2026-12-08)

Evidence for [ADR-0068](../../decisions/ADR-0068-living-biomes-and-infinite-horizons.md),
Stream E (environment composition) of Seamless Frontier stage 2: landscape profiles, FAR
silhouettes in the sky dome, the MID skirt and far clusters, playable relief, atmosphere
profiles, natural borders and NEAR biome dressing. Client presentation only; the authority,
wire, catalog and migrations are unchanged.

## Method

- **Machine.** i7-13620H, RTX 4060 Laptop 8 GB (driver 595.104.02, Vulkan), 32 GB, Pop!_OS, on
  AC. A desktop shared with other streams and agents; Limits records the load around each run.
- **Builds.** Release. *Before* is `4384108b` (the stage 2 plan on `origin/main` 29c9ad9d,
  0.9.4.2). *After* is this stream's own work before the integration merge: `b7b20ab9` plus the
  lighter dressing of `9f4a35d7`. The merged branch speaks wire 1.34 (the arena core of the
  integration branch) and cannot join the before world (1.33); it adds only other streams' arena
  and outlaw kits. The before client ran with the before asset tree, the after client with the
  after tree.
- **Display.** The private headless Sway output of `scripts/origins-private-display.py`
  (2048×1200 at 144 Hz) presented by the RTX 4060, window 1280×720, VSync off, under the
  shared GPU capture lock. Not Xvfb. The owner's COSMIC session was not measured.
- **Scene.** A disposable local world (PostgreSQL fixture and a release authority on
  loopback), one development explorer on a mount. Before every run the explorer is moved by SQL
  to the region's spawn and the authority restarted. The client records 25 s after the view is
  ready with `--profile 25 --profile-walk` (a mounted run around eight headings, two seconds
  each) and `TBG_CLIMATE_PREVIEW=1`.
- **Order.** Per region and detail: before, after, after, before (ABBA), so drift and thermal
  state cancel. The table gives the mean of the two runs of each side.
- **Details.** Ultra and Low, fixed (`detail_auto` off). The automatic choice on this machine
  is Ultra (`graphics.recommended` in every report), so the automatic row is the Ultra row; Low
  is the floor.
- **Rig.** `/data/tbg-origins-seamless-work/env/qa/` (`perf.sh`, `play.sh`, `move.sh`,
  `table.py`, `census_entities.py`); raw reports stay in the work directory and are not
  committed. *GPU ms* is the sum of the top-level render pass GPU timers; *mesh entities* is the
  scene's mesh entity count.

## Frame times

Run 2, 2026-12-08 18:43–18:59, on AC, with no Blender job or other capture running. Mean of
two runs per side (ABBA); every after row is the `b7b20ab9` + `9f4a35d7` build.

| Region | Detail | Side | Mean ms | p95 ms | p99 ms | >16.7 ms | GPU ms | Mesh entities | p95 per run |
|---|---|---|---:|---:|---:|---:|---:|---:|---|
| sand-desert | Ultra | before | 4.89 | 5.51 | 6.04 | 1.5 | 1.60 | 746 | 5.00, 6.01 |
| sand-desert | Ultra | after | 5.35 | 5.86 | 6.32 | 0.0 | 1.79 | 1960 | 5.04, 6.67 |
| sand-desert | Low | before | 4.41 | 5.04 | 5.47 | 0.5 | 1.01 | 687 | 5.82, 4.25 |
| sand-desert | Low | after | 3.74 | 4.19 | 4.54 | 0.0 | 0.90 | 1520 | 4.20, 4.19 |
| frozen-desert | Ultra | before | 4.95 | 5.79 | 6.30 | 0.0 | 1.65 | 716 | 5.57, 6.01 |
| frozen-desert | Ultra | after | 5.81 | 6.41 | 6.84 | 0.0 | 1.76 | 2209 | 6.38, 6.45 |
| frozen-desert | Low | before | 4.36 | 4.97 | 5.56 | 0.0 | 1.00 | 658 | 5.98, 3.95 |
| frozen-desert | Low | after | 4.31 | 5.13 | 5.46 | 0.0 | 0.89 | 1585 | 6.12, 4.15 |
| scorched-lands | Ultra | before | 5.73 | 7.15 | 9.60 | 1.5 | 1.66 | 764 | 8.18, 6.12 |
| scorched-lands | Ultra | after | 5.87 | 6.42 | 6.78 | 0.0 | 1.78 | 1690 | 6.40, 6.45 |
| scorched-lands | Low | before | 4.38 | 4.95 | 5.38 | 0.0 | 1.01 | 707 | 5.89, 4.02 |
| scorched-lands | Low | after | 4.25 | 5.12 | 5.55 | 0.0 | 0.88 | 1275 | 6.07, 4.18 |
| bandit-city | Ultra | before | 5.58 | 6.31 | 7.04 | 0.0 | 1.73 | 772 | 6.28, 6.34 |
| bandit-city | Ultra | after | 6.15 | 6.88 | 7.62 | 0.0 | 1.85 | 2133 | 6.76, 6.99 |

Reading:

- **Targets.** Every after row stays far inside the 8.33 ms p95 budget (Ultra p95 5.9–6.9 ms,
  163–187 FPS mean) and no frame passes 16.7 ms. Automatic is Ultra on this machine, so the
  ≥ 60 FPS automatic target holds with a wide margin.
- **Regression.** On Ultra the after build is 0.14–0.86 ms slower in mean frame time and
  0.35–0.62 ms in p95 (scorched p95 improves, inside the before runs' own 2 ms spread). On Low
  it is equal or faster in mean frame time and within 0.2 ms in p95. On Ultra the GPU adds
  0.1–0.2 ms; the rest is CPU work that grows with the mesh entities (these regions go from
  about 750 to 1,700–2,200), heavier on Ultra, where every entity also feeds the normal and
  motion-vector prepass of SSAO and TAA besides the sun shadow and the main pass. The owner's
  "no frame-time regression" therefore holds on Low and within the budget, but not to the
  millisecond on Ultra.
- **Lean pass.** After run 2 the dressing was thinned once more without changing its kinds
  (`2dec5f77`): multi-level accents (ephedra, frost heath, horsetails) are half their former
  share of a drift, the arid, glacier, basalt and badland walls carry half as many snags, thorn
  scrub, cycads and conifers (rock, strata and fossils take their place), tundra and badland
  drifts are a little sparser with larger tussocks, and wall members more than 6 m outside the
  bounds cast no sun shadow. Census of dressing mesh entities (`census_entities.py`, one entity
  per LOD0 primitive and LOD level shown):

  | Region | Before the lean pass | After the lean pass | Change |
  |---|---:|---:|---:|
  | sand-desert | 1,568 | 1,270 | −19 % |
  | frozen-desert | 1,832 | 1,433 | −22 % |
  | scorched-lands | 1,309 | 1,151 | −12 % |
  | bandit-city | 2,253 | 1,850 | −18 % |

  Of these, 247 (sand), 270 (frozen), 266 (scorched) and 672 (Bandit City, with its outlaw
  quarters) cast a sun shadow. The lean pass's frame times are not measured: see Limits.

## Landscape stills

`TBG_LANDSCAPE_SNAP_DIR` (native only, [`landscape/capture.rs`](../../../crates/tbg-world-client/src/game/landscape/capture.rs))
takes eight stills per region with the interface hidden through photo mode and exits: the
mounted third-person view, the four compass horizons at eye height 4.5 m ahead of the avatar,
the nearest bound looking out, a grazing relief view and an aerial overview. Ultra, afternoon
(`TBG_TIME_OF_DAY`), climate preview. Contact sheets of every region (8 views each) and full
stills are in [`docs/evidence/media/origins-seamless-environment/`](../../evidence/media/origins-seamless-environment/).

Final stills, 2026-12-09, branch head `2dec5f77` (client) against a merged-branch world, one
sheet per region (views 01 third person … 08 aerial):

[capital](../../evidence/media/origins-seamless-environment/capital-sheet.jpg) · [outer-forest](../../evidence/media/origins-seamless-environment/outer-forest-sheet.jpg) · [river-basin](../../evidence/media/origins-seamless-environment/river-basin-sheet.jpg) · [ancient-highlands](../../evidence/media/origins-seamless-environment/ancient-highlands-sheet.jpg) · [beginners-city](../../evidence/media/origins-seamless-environment/beginners-city-sheet.jpg) · [trail-forest-1](../../evidence/media/origins-seamless-environment/trail-forest-1-sheet.jpg) · [trail-forest-2](../../evidence/media/origins-seamless-environment/trail-forest-2-sheet.jpg) · [trail-forest-3](../../evidence/media/origins-seamless-environment/trail-forest-3-sheet.jpg) · [trail-forest-4](../../evidence/media/origins-seamless-environment/trail-forest-4-sheet.jpg) · [trail-forest-5](../../evidence/media/origins-seamless-environment/trail-forest-5-sheet.jpg) · [sand-desert](../../evidence/media/origins-seamless-environment/sand-desert-sheet.jpg) · [frozen-desert](../../evidence/media/origins-seamless-environment/frozen-desert-sheet.jpg) · [scorched-lands](../../evidence/media/origins-seamless-environment/scorched-lands-sheet.jpg) · [bandit-city](../../evidence/media/origins-seamless-environment/bandit-city-sheet.jpg) · [ancestral-arena](../../evidence/media/origins-seamless-environment/ancestral-arena-sheet.jpg)

Selected full stills:

![Bandit City, looking south](../../evidence/media/origins-seamless-environment/bandit-city-04-first-south.jpg)
![Sand desert oasis, looking east](../../evidence/media/origins-seamless-environment/sand-desert-03-first-east.jpg)
![Frozen desert tarn, looking east](../../evidence/media/origins-seamless-environment/frozen-desert-03-first-east.jpg)
![Scorched lands ash pool and volcano, looking east](../../evidence/media/origins-seamless-environment/scorched-lands-03-first-east.jpg)
![Outer forest, looking north](../../evidence/media/origins-seamless-environment/outer-forest-02-first-north.jpg)
![Capital, looking south](../../evidence/media/origins-seamless-environment/capital-04-first-south.jpg)
![Ancestral Arena sand field, looking east](../../evidence/media/origins-seamless-environment/ancestral-arena-03-first-east.jpg)
![Ancestral Arena coliseum from above](../../evidence/media/origins-seamless-environment/ancestral-arena-08-aerial.jpg)

## Art iterations

1. First stills: the horizon views stood inside the player's own mount and the interface was
   still drawn. The capture now stands 4.5 m ahead and engages photo mode.
2. The sky shader failed to compile under the WESL front end (an unparenthesised `^` / `*`
   mix that naga accepts): the dome had silently fallen back to the clear colour. Fixed; the rig
   now parses `sky.wesl` with `wgsl-parse` as well as naga.
3. Spires and buttes were machined prisms: now jittered ring stacks with a talus apron, pinched
   hoodoo columns and caprocks, banded cliffs and flat mesa tops.
4. Basalt clusters read as a skyline of dark towers in the scorched lands: now broad lava
   outcrops with a few stubby columns; sandstone spires left the scorched far bands.
5. Snow conifers read as white paper cones: frosted needles instead.
6. Frontier banks beyond the bounds showed pale bedrock on every steep face: Frontier rock
   exposure is now 0.4, the banks keep their turf.
7. Low-poly tree clusters stood 6–8 m beyond the bounds where the eye can study them: trees now
   start 18–20 m out (tree ferns 12 m, shrubs 8 m), behind the dressed wall and the bank crest;
   crowns and stones are smooth-shaded.
8. Bandit City's open ground was bare: badland drifts are denser.
9. The first interleaved captures (run 1, `b7b20ab9`) showed the deserts, frozen and scorched
   lands and Bandit City 1–2 ms slower on Ultra, with about 1,700 more mesh entities: every
   multi-level, two-material plant costs six. Drifts are now carried by single-level tussocks
   with ephedra, heath and horsetails as accents; borders lean on rock and strata; one sheltered
   plant per outcrop; outskirts stands of four (`9f4a35d7`, badland drift threshold 0.57,
   density 0.15). Run 2 measures that build.
10. The Ancestral Arena (integration request): the field and walkway rendered as meadow with
    tufts poking through the kit's paving. The field ellipse plus the 4 m walkway is packed sand
    with a faint duel-lane tread, the ring under the stands is trodden earth, the whole
    coliseum is one level flat without natural placements (`cc1cb30a`, `8d611442`).
11. The lean pass (`2dec5f77`, after run 2): fewer multi-level accents and wall snags, no sun
    shadow on wall members beyond 6 m. The final stills were taken with it; the deserts keep
    their drifts, oases and walls.

## Botany species placement (2026-12-09)

The twelve Seamless Botany assets that were published but unused now dress their biomes by
substitution (ADR-0068 §7, `wall_accents.rs`, outcrop crowns, oasis corners and points of
interest). A wall accent keeps the member's spot and rotation and is chosen by a hash of the spot,
so no random draw moves and every later placement is identical; mesas, hoodoos and basalt
outcrops take the boulders buried in their base with them. Points of interest more than 6 m out
lose their sun shadow like the wall around them, and sheltered plants no longer stand on Bandit
City's buildings (they were placed on every blocking box, architecture included).

Dressing census (`census_tmp`, every placement of `world_layout::build`; mesh entities estimated
with `qa/census_entities.py`: LOD0 primitives × LOD levels shown). Baseline is `dfca367c`, whose
`world_layout` equals the lean pass `2dec5f77`:

| Region | Placements | Mesh entities | Shadow-casting entities | New species |
|---|---|---|---|---|
| sand-desert | 777 → 776 | 1,270 → 1,263 (−7) | 247 → 224 | 16 hoodoos, 2 mesas, 6 fan palms, 6 cycadeoids |
| frozen-desert | 966 → 966 | 1,433 → 1,430 (−3) | 270 → 242 | 16 snow-capped boulders, 3 frozen deadfall |
| scorched-lands | 701 → 695 | 1,151 → 1,150 (−1) | 266 → 242 | 7 basalt outcrops, 17 cinder, 3 charred deadfall |
| bandit-city | 1,173 → 1,121 | 1,850 → 1,580 (−270) | 672 → 309 | 8 hoodoos, 2 mesas, 4 basalt, 14 cinder, 3 charred deadfall, 2 fan palms, 2 cycadeoids |
| Frontier regions and the arena (11) | unchanged | unchanged (±0) | unchanged | 12–30 conifers (`pityophyllum_c`) and 2–13 deadfall per region |

The four `cluster_*` HLODs stay unplaced: statics have `visible_until` but no near fade, so a
cluster would also draw, with its LOD chain, inside the bounds; it needs a `visible_from` in
`scenery/statics.rs`, outside this stream. Frame times were not re-measured; the mesh-entity
and shadow-caster counts, which tracked the Ultra cost in run 2, are flat or lower in every
region.
Real-client stills (Ultra, afternoon, private GPU display, release client of this change against
a loopback world) from stands chosen to face the new species with the work directory's
`qa/accent_stand.py` (sand (2, 30) m, frozen (−54, 34), scorched (12, 42), Bandit (−37, −61),
outer forest (46, 64), trail forest 1 (−54, −14)); one sheet per region:
[sand-desert](../../evidence/media/origins-seamless-environment/botany-sand-desert-sheet.jpg) ·
[frozen-desert](../../evidence/media/origins-seamless-environment/botany-frozen-desert-sheet.jpg) ·
[scorched-lands](../../evidence/media/origins-seamless-environment/botany-scorched-lands-sheet.jpg) ·
[bandit-city](../../evidence/media/origins-seamless-environment/botany-bandit-city-sheet.jpg) ·
[outer-forest](../../evidence/media/origins-seamless-environment/botany-outer-forest-sheet.jpg) ·
[trail-forest-1](../../evidence/media/origins-seamless-environment/botany-trail-forest-1-sheet.jpg)

![Sand desert: hoodoos and a mesa beyond the bounds, looking north](../../evidence/media/origins-seamless-environment/botany-sand-desert-02-first-north.jpg)
![Frozen desert: snow-capped boulders, a conifer and frozen deadfall, looking north](../../evidence/media/origins-seamless-environment/botany-frozen-desert-02-first-north.jpg)
![Scorched lands: a basalt outcrop crowning an outcrop, looking east](../../evidence/media/origins-seamless-environment/botany-scorched-lands-03-first-east.jpg)
![Bandit City: fan palm and hoodoo at the edge](../../evidence/media/origins-seamless-environment/botany-bandit-city-06-edge.jpg)
![Trail forest: a conifer and deadfall on the forest edge](../../evidence/media/origins-seamless-environment/botany-trail-forest-1-06-edge.jpg)

## Limits

- **Desktop in use.** Run 1 (`b7b20ab9`, all six regions, 2026-12-08 afternoon) ran while other
  streams rendered Blender sheets and compiled: its before runs of one region varied by up to
  20× and it is superseded by run 2; it only located the cost (mesh entities from six-entity
  plants), which `9f4a35d7` reduced.
- **Suspend.** The laptop lid closed at 18:59:51 during run 2 and the machine slept until 06:51
  the next morning, then ran briefly on battery. Runs after the resume (Bandit City Low,
  capital, outer forest) ran with the CPU package held near 2.4 GHz and the owner's browser,
  package installs and native builds on the machine: p95 of identical builds varied from 8 to
  57 ms. They are kept in the work directory (`perf/run2-degraded`) but are not evidence. Two
  attempts at a run 3 (the lean pass against before) met the same load (a C++ build, a package
  install and other agents' Cargo jobs) and were stopped.
- **Not measured cleanly:** Bandit City Low, capital and outer forest (both details), and every
  frame time of the lean pass. Capital and outer forest are Frontier regions whose dressing does
  not change (their mesh entities move by +56 and +38 in the degraded runs); the lean pass only
  removes and unshadows dressing, so it cannot add cost, but its saving is not quantified. The
  next quiet window should repeat run 2 with the branch head for all six regions.
- **Residual Ultra cost.** After the lean pass each non-Frontier region still holds about
  800–1,100 more mesh entities than main (run 2's increase minus the census saving): the price
  of the living drifts and walls. Removing them without thinning the look needs
  merged or instanced dressing (one mesh per kind and sector, or Botany's HLOD clusters), a
  renderer change outside this stream.
- **Placeholders.** The far clusters are procedural low-poly shapes, `terrain.wesl` is unchanged,
  and the blocky wall trees at the Beginners' City edge are the pre-existing tree LODs, not the
  new layers.
