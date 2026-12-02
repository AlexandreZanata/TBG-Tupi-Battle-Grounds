# ENV00 — Visual Baseline Audit & 1920×1080 Performance Metrics

- **Track:** `ENVIRONMENT-REALISM` (`Prehistoric Environmental Realism`)
- **Branch / Worktree:** `phase/env-realism-outpost` (`/data/tbg-origins-env-realism`, base `origin/main` `9f57a92b`)
- **Date:** 2026-12-02
- **Reference Hardware / Fixture:** NVIDIA GeForce RTX 4060 Laptop GPU (8 GiB, driver `595.104.02`, Vulkan), `1920 × 1080` private Xvfb (`:118` / `:119`, vsync off), matched release `v0.3.0` (`eadfa30`) client & server, local disposable PostgreSQL, default `High` vegetation profile.

## 1. Baseline Telemetry (`1920 × 1080`, Outpost Walk & 19-Frame Tour)

| Metric | ENV00 Baseline (`9f57a92b`) | Notes |
| --- | ---: | --- |
| Viewport | `1920 × 1080` | Verified via `xwininfo` (`prof-geom.txt` / `tour-geom.txt`) |
| Main-world CPU update (p50 / p95 / p99) | `4.09 ms` / `8.32 ms` / `9.70 ms` | `213.63 FPS` CPU mean (`0` frames > 16.7 ms) |
| GPU Opaque 3D Pass (`main_opaque_pass_3d`) | `6.443 ms` | `40,508` clipped output primitives, `2.51M` frag invocations |
| GPU Shadow Pass (`per_view_shadow_pass`) | `0.530 ms` | Single 2048 px cascade (36 m) |
| GPU UI Pass | `0.349 ms` | `535` output primitives |
| Prepared GPU Image Assets | `136` unique textures (`183.38 MiB`) | `192,289,680` descriptor bytes (`81` sRGB + `54` linear + `1` F16) |
| Observed Entities / Mesh Entities | `3,114` / `1,743` | Includes Explorer Outpost, farmers, capybaras & static props |
| End-to-End Walk FPS (mean / 1% low, Xvfb path) | `21.55` / `10.32` FPS | Xvfb software presentation readback path (`p50 44.16 ms / p95 57.52 ms / p99 70.47 ms`) |
| 19-Frame Tour (`missing_captures`) | `0` missing (`2,864` frames) | `21.54 FPS` avg / `11.75 FPS` 1% low (`avg_ik 11.86 us`) |

## 2. Visual Defect Diagnosis (Inspected Across All 19 Live 1080p Captures)

1. **Terrain (`01-plaza`, `06-farm`, `17-den`, `18-roost`):**
   - `grass` reads as a woven green synthetic carpet with uniform diagonal hatching and insufficient botanical variety (no distinct clumped blades, clover, moss pockets, or organic soil breaks).
   - `forest_soil` reads as a blurry featureless brown smudge lacking individual fallen tropical leaves, twigs, roots, bark splinters, and damp humus relief.
   - `dirt_path` and `nest_gravel` show conspicuous repeating round polka-dot pebbles on flat clay; path boundaries inherit a visible 1 m grid sawtooth.
   - `wet_soil` lacks realistic micro-puddle specular sky glints and muddy silt depth.
2. **Trees & Understory Vegetation (`04`, `15`, `16`, `17`, `18`):**
   - `forest_tree_a` and `forest_tree_b` use chunky low-poly opaque green pillow-saucers on thin pole forks with stiff straight stilt roots.
   - `forest_shrub_a` renders as smooth green play-dough melons/eggs scattered across the grass and horizon.
   - `forest_fern_a` renders as 7 stiff upward-pointing plastic spikes instead of wide gracefully arching pinnate prehistoric fronds.
   - Horizon perimeter trees are too sparse, exposing an empty flat lawn dropping abruptly into cyan-gray fog.
3. **Geology & Natural Props (`17-den`, `18-roost`):**
   - `forest_rock_a` / `forest_rock_b` are smooth rounded gray blobs with generic flat noise instead of sharp fractured basalt/sandstone planes and crevice moss.
   - `forest_strata_a` resembles smooth orange layer cakes rather than jagged eroded South American sandstone ledges.
4. **Water & Shorelines (`15-lagoon`, `16-wallow`):**
   - Pond surfaces read slightly flat and overly pale-blue/gray from the elevated camera, needing richer Beer-Lambert depth absorption (amber-olive shallows into deep emerald-teal center), subtle shallow caustics, and multi-wave capillary normals.
5. **Explorer Outpost Buildings & Lighting (`01`, `04`, `05`, `06`):**
   - Shadowed sides of `outpost_lodge_a`, `outpost_stable_a`, fences, and trunks crush toward near-black charcoal due to weak indirect sky/ground bounce illumination.
   - Outpost trimsheets rely on simple 2D sine-wave plank/thatch stripes; upgrading to rich 2048 px weathered wood, hand-layered palm thatch, mossy river-stone plinths, and soil-splash bases will ground the settlement naturally.
   - Central plaza and fence lines need richer natural dressing (creeping grass tufts, roots, mossy stones, framed canopy edges) while keeping all walkable paths, gates, and combat clearings 100% clear.
