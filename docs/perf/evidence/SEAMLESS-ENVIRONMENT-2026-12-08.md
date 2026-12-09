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

## Final integration 27bb8228

Release builds of the integration head `27bb8228` (after) against 0.9.4.2 (before: `4384108b`,
which differs from tag `origins-v0.9.4.2` only by a planning document), on the private GPU
display, 25 s `--profile-walk` per run, interleaved ABBA, the GPU lock held per run only. Each
side ran against its own loopback world (wire 1.34 after, 1.33 before) with its own server,
content and assets. Crowd cases add 25 `tbg-world-loadtest` bots (`concentrated`, 60 s, all
25 admitted in every run) started inside the run's lock; the arena stand is the south walkway,
(0, −34) m, where the walk loops between the south gate and the field. PR #198 does not touch
this machine: `gpu_quirks.rs` turns indirect draws off only for an integrated Intel GPU under
Windows, so the override was not needed.

**The window was not quiet.** The owner's desktop (browser, editor), a CUDA text-to-speech server
holding 2.4 GB on the GPU and other agents' Cargo tests kept the one-minute load at 3.5–8. The
quiet gate (no compiler, load < 3) opened for three blocks only; the other seven found no window
in 3 minutes each (about 25 minutes of waiting in total) and were then run ungated. Inside one
block identical builds varied by up to 3× in p95, so the averages below are not evidence of a
difference by themselves. Mean of the runs per side, with each run's p95 and the load at its
end:

| Case | Detail | Side | Mean ms | p95 ms | p99 ms | >16.7 ms | Mesh entities | p95 per run (load) |
|---|---|---|---:|---:|---:|---:|---:|---|
| sand-desert | Ultra | before | 5.50 | 8.72 | 10.45 | 2.5 | 746 | 6.47 (5.4), 10.97 (7.1) |
| sand-desert | Ultra | after | 9.67 | 12.95 | 14.40 | 137.5 | 1654 | 6.68 (6.0), 19.23 (7.1) |
| frozen-desert | Ultra | before | 7.67 | 15.35 | 18.09 | 78.0 | 716 | 15.29 (7.5), 15.41 (6.7) |
| frozen-desert | Ultra | after | 8.53 | 13.71 | 16.30 | 55.5 | 1771 | 16.59 (8.1), 10.83 (6.6) |
| scorched-lands | Ultra | before | 5.52 | 7.97 | 9.63 | 0.0 | 764 | 6.26 (3.5), 9.69 (5.4) |
| scorched-lands | Ultra | after | 9.13 | 12.81 | 15.10 | 91.5 | 1508 | 6.47 (4.3), 19.15 (6.0) |
| bandit-city | Ultra | before | 6.33 | 11.08 | 14.06 | 73.0 | 772 | 6.27 (4.3), 15.88 (5.8) |
| bandit-city | Ultra | after | 8.45 | 14.66 | 16.94 | 42.0 | 2009 | 13.38 (5.8), 15.94 (5.3) |
| capital | Ultra | before | 8.43 | 12.94 | 15.07 | 142.0 | 11851 | 7.61 (6.2), 18.26 (6.3) |
| capital | Ultra | after | 9.68 | 19.26 | 23.69 | 317.5 | 11906 | 18.48 (6.1), 20.05 (7.3) |
| outer-forest | Ultra | before | 12.89 | 17.08 | 18.92 | 217.5 | 9442 | 15.67 (7.7), 18.49 (7.2) |
| outer-forest | Ultra | after | 11.05 | 16.33 | 20.25 | 218.5 | 9492 | 18.86 (7.2), 13.79 (6.4) |
| bandit-city | Low | before | 5.33 | 6.33 | 7.04 | 0.0 | 760 | 6.26 (7.2), 6.40 (7.3) |
| bandit-city | Low | after | 5.66 | 6.63 | 7.35 | 0.0 | 1501 | 6.67 (6.2), 6.59 (6.6) |
| capital | Low | before | 5.38 | 6.43 | 7.24 | 0.0 | 7565 | 6.41 (6.6), 6.46 (6.5) |
| capital | Low | after | 6.13 | 7.38 | 8.82 | 0.0 | 7620 | 6.99 (6.8), 7.78 (7.5) |
| capital, crowd 25 | Ultra | before | 9.70 | 18.94 | 22.82 | 180.0 | 11998 | 16.48 (5.7), 21.40 (7.2) |
| capital, crowd 25 | Ultra | after | 9.53 | 17.70 | 21.20 | 188.0 | 12054 | 17.28 (6.1), 18.12 (7.5) |
| ancestral-arena, crowd 25 | Ultra | after | 6.97 | 8.83 | 11.38 | 5.5 | 6293 | 9.93 (7.7), 7.73 (5.9) |

Median frame time per run, which a burst of contention moves less than p95 (runs in order
before, after, after, before; runs with a median above 9 ms were taken under a burst and are
left out of the reading):

| Case | Detail | p50 ms per run |
|---|---|---|
| sand-desert | Ultra | 5.32, 5.56, 14.54, 4.91 |
| frozen-desert | Ultra | 5.37, 12.31, 5.50, 5.43 |
| scorched-lands | Ultra | 5.01, 5.48, 12.28, 5.30 |
| bandit-city | Ultra | 5.25, 6.10, 6.75, 5.97 |
| capital | Ultra | 6.30, 6.53, 7.29, 9.52 |
| bandit-city | Low | 5.19, 5.64, 5.59, 5.31 |
| capital | Low | 5.36, 5.97, 6.17, 5.20 |
| capital, crowd 25 | Ultra | 7.63, 7.94, 8.62, 8.89 |
| ancestral-arena, crowd 25 | Ultra | 7.29, 6.15 (after only) |

Reading:

- **Ultra still costs more than 0.9.4.2 in the deserts.** Where a before and an after run ran
  back to back at a similar load, the median rises by 0.1–0.45 ms (frozen, scorched, sand) and
  0.8 ms in Bandit City, and p95 by about 0.2 ms (sand 6.47 → 6.68 ms, scorched 6.26 → 6.47 ms):
  smaller than run 2's +0.35–0.62 ms before the lean pass, in line with the 740–1,240 extra
  dressing mesh entities that remain, and those runs stay under the 8.33 ms target. Frozen,
  capital and outer forest on Ultra cannot be read: every run of theirs met a burst.
- **Low:** Bandit City +0.3 ms mean and p95 (+741 mesh entities). The capital is +0.6–0.8 ms in
  median on Low although its dressing is unchanged (+55 mesh entities): its main-world update
  p50 rises from 2.53 to 2.79 ms and it gains 85 entities and six unique materials, which points
  at other work merged since 0.9.4.2 (ambient fauna, arena, kits) rather than this stream. It
  needs a quiet confirmation before it is called a regression.
- **Crowds:** capital with 25 bots is equal on both builds within the noise (median 7.6–8.9 ms).
  The arena with its 24 spectators and 25 bots, after only, runs at 6.2–7.3 ms median and
  7.7–9.9 ms p95 under load 5.9–7.7, with 6,293 mesh entities: about at the 8.33 ms p95 target
  in a contended window, so it has to be measured again before it is called within budget.

Runs, logs and rig (`qa/perf2.sh`, `qa/final2.sh`, `qa/table2.py`) are kept in the work
directory under `perf/final2`.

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
