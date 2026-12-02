# TBG Origins — Environment Realism Report (`ENV00–ENV12`)

- **Branch:** `phase/env-realism-outpost` (branched from `origin/main` `9f57a92b`)
- **Date:** 2026-12-02
- **Scope:** Strictly environmental art, terrain textures, vegetation, rocks/strata/logs, water shader, Explorer Outpost architecture materials, lighting/IBL/skybox/fog, and perimeter/habitat visual dressing. Zero changes to backend, server, database, multiplayer, combat, economy, humans, dinosaurs, HUD/UI, controls, or authoritative ground heights/collision footprints.
- **Reference target verified:** Linux x86_64 (`NVIDIA GeForce RTX 4060 Laptop GPU`, Vulkan, 1920×1080 High preset).
- **Cross-platform status:** Shared Rust/WESL/GLB assets updated once for Linux, Windows, and Desktop WebGL2 (`single-sided`, `OPAQUE`/`MASK` only, LUT-free `Tonemapping::AcesFitted`, single `2048 px` shadow cascade). **Windows and Desktop WebGL2 live viewport captures remain `Pending`** (recorded in `docs/ui/DESKTOP-UI-CONTRACT.md`).

---

## 1. Before vs After Performance Telemetry (1920×1080 High, NVIDIA RTX 4060 Vulkan)

Both `ENV00` (baseline `9f57a92b`) and `ENV12` (final upgraded tree) were profiled on the exact same machine, isolated Postgres fixture, server binary (`v0.3.0`), private 1920×1080 Xvfb (`:118`/`:119`), and `--profile 10 --profile-walk` + 19-frame `--outpost-tour` harness:

| Metric (1920×1080 High) | ENV00 Baseline (`9f57a92b`) | ENV12 Final (`phase/env-realism-outpost`) | Delta |
| --- | ---: | ---: | ---: |
| **GPU `main_opaque_pass_3d`** | `6.443 ms` | **`6.220 ms`** | **-0.223 ms (-3.5% faster)** |
| **GPU `per_view_shadow_pass`** | `0.530 ms` | **`1.528 ms`** | `+0.998 ms` |
| **GPU `ui` pass** | `0.349 ms` | **`0.290 ms`** | `-0.059 ms` |
| **Clipped 3D primitives / frame** | `40,508` | **`90,284`** | `+122.9%` geometric detail |
| **CPU `main_world_update` p50 / p95 / p99** | `4.09 / 8.32 / 9.70 ms` (`213.6 FPS`) | **`3.70 / 5.12 / 6.45 ms` (`260.7 FPS`)** | **+22.0% faster CPU** |
| **Entities (Total / Mesh)** | `3,114 / 1,743` | **`3,530 / 2,159`** | `+416` batched instances |
| **GPU Resident Textures** | `136` (`183.38 MiB`) | **`160` (`488.38 MiB`)** | `+305.0 MiB` (within 4× budget; ~6% of 8 GiB VRAM) |
| **Xvfb E2E Walk Mean / 1% Low** | `21.55 / 10.32 FPS` | **`21.66 / 16.62 FPS`** | **+61.0% smoother 1% low** |
| **Xvfb E2E Max Frame Spike** | `112.53 ms` | **`62.55 ms`** | **-44.4% lower spike** |
| **19-Frame Visual Tour Missing Captures** | `0` (`21.54 FPS` / `11.75` 1% low) | **`0` (`21.42 FPS` / `13.49` 1% low)** | Stable & complete |

> **Note on Xvfb E2E FPS vs Real GPU Headroom:** Xvfb software framebuffer presentation caps end-to-end display pacing near ~21.5 FPS in both baseline and after runs. The underlying hardware GPU pass budget (`main_opaque_pass_3d` `6.22 ms` + `per_view_shadow_pass` `1.53 ms` + `ui` `0.29 ms` + compute/upscale `~0.6 ms` ≈ **`8.6 ms` GPU** and **`3.7 ms` CPU**) leaves ample headroom for **115–120+ FPS** on native Linux/Windows swapchains.

---

## 2. Artistic & Technical Upgrades Implemented

### A. 6-Layer 1024 px 3D-Scattered Seamless Terrain (`ENV01–ENV02`)
- Created `tools/assets/terrain/cycles_3d_bake.py` and wired it into `build.py` and `stone.py` (`GENERATOR_VERSION = 0.2.0`, `layer_size_px = 1024` downsampled cleanly in linear light from `2048 px` padded-interior Cycles OptiX bakes).
- Uses true linear `float_color` vertex attributes (no sRGB double-gamma), deterministic per-instance periodic clones, and per-pixel 4D-toroidal Cycles procedural micro-detail so all 6 layers across proposals `A`, `B`, `C`, and shared `STONE` pass `test_terrain.py` (`9/9 OK`, all `seam_ratio <= 1.44 < 1.60`):
  - `grass`: ~5,000 arched 3D V-fold grass blades + 240 clover/ground leaves over mossy humus (eliminated diagonal woven-carpet stripes).
  - `forest_soil`: ~960 curled tropical leaves, 145 crooked twigs, and 60 embedded stones.
  - `dirt_path`: compacted sunlit/damp trail earth with fine drying cracks, ~420 flat angular stone chips, and wind-blown leaves (eliminated uniform round polka-dots).
  - `wet_soil`: saturated riverbank silt with 20% flat mirror-wet standing puddles (`roughness = 0.11`), slick river stones, and drowned twigs.
  - `bedded_rock` & `nest_gravel`: terraced fractured sedimentary rock shelves with Voronoi cleavage and arid ochre-loam with ~620 multi-size angular sandstone/slate scree shards.

### B. Terrain, Water & Foliage Shaders (`ENV03`, `ENV07`)
- `assets/shaders/terrain.wesl`: added sub-metre continuous world-space organic boundary breakup (eliminating 1 m vertex-grid sawtooth along trails and shorelines), 3-scale anti-tiling macro moisture drift, deeper prop contact AO, slightly boosted 1024 px normal relief, and flat mirror-wet standing puddle specular response in `wet_soil`.
- `assets/shaders/water.wesl` & `crates/tbg-world-client/src/game/water.rs`: Beer-Lambert depth absorption (amber-olive clear shallows -> deep Amazonian emerald-teal center), subtle animated sunlit underwater shallow caustics, 3-wave crossing capillary/wind ripples, overhanging canopy reflection, and soft shore meniscus.
- `assets/shaders/leaf_surface.wesl`: enhanced warm sunlit golden-emerald subsurface backlight transmission and soft upward canopy bounce so shaded leaf crowns never crush to dark gray.

### C. SpeedTree-Style Prehistoric Trees, Shrubs & Layered Flora (`ENV04–ENV05`)
- Created `tools/assets/generators/forest_kit/botanical_atlas.py`: generates 1024 px RGBA `MASK` (`alphaCutoff = 0.45`, `doubleSided = false`) botanical leaf-spray atlases with 22 px RGB edge-bleed dilation (zero mipmap black fringes), 1024 px deeply furrowed mossy rainforest bark, and strictly closed outward-wound two-manifold curved 3D frond-card shells (`ART-003-I01`, `ART-009-I03`).
- Upgraded 11 vegetation models:
  - `forest_tree_a` & `forest_tree_b`: fluted buttressed trunks, 6 curved plank buttress roots, gnarled multi-tier boughs (`OPAQUE` bark) + layered alpha-cutout compound drip-tip leaf frond cards (`MASK`), LOD0 (`7,834 tris`) + LOD1 (`1,374 tris`).
  - `forest_parana_pine_a` (`4,550 tris`): authentic *Araucaria angustifolia* candelabra whorls with prickly needle-rosette `MASK` boughs.
  - `forest_cecropia_a` (`2,924 tris`): ringed pioneer trunk, curved prop roots, and 9-lobed palmate umbrella leaf fans.
  - `forest_tree_fern_a` (`900 tris`): fibrous mossy trunk with 14 arching serrated pinnate fronds.
  - `forest_shrub_a` (`920 tris`, 1 `MASK` material): replaced smooth green SDF play-dough blobs with 6 woody radiating stems and 22 arching veined tropical broadleaf sprays.
  - `forest_fern_a` (1 `MASK` material): replaced 7 stiff vertical spikes with 14 low-arching feathery pinnate sword-fern fronds.
  - `forest_grass_a`, `forest_flower_a`, `forest_reed_a`, `forest_lilypad_a`: richer 22-blade grass clumps with calibrated linear dry-tip tones, genuine 5-petal cupped wildflower blossoms (replacing 6-vertex octahedrons), 16-blade cattail reeds, and 4-pad lily clusters with a cream-rose water-lily bloom.

### D. Sculpted Geology, Fallen Logs & 2048 px Explorer Outpost Architecture (`ENV06`, `ENV08`)
- `forest_rock_a` & `forest_rock_b` (`1,600 tris`, `1024 px`): multi-core fractured river-basalt boulders with 11 geological cleavage planes and velvety upper-ledge emerald moss.
- `forest_log_a` (`1,400 tris`, `1024 px`): gnarled crooked fallen rainforest trunk with root flares, jagged split ends, 3 broken limb stubs, shelf fungi, and annual-ring end grain.
- `forest_strata_a` (`1,040 tris`, `1024 px`): sharp angular gray-ochre sandstone/shale terraced shelves with crevice moss (eliminated bright orange wedding-cake look).
- `forest_fossil_ribs_a`, `forest_roost_nest_a`, `outpost_camp_hearth_a`: upgraded PBR maps to `1024 px`.
- `outpost_lodge_a` & `outpost_stable_a`: upgraded trimsheet to `2048 px` color (`1024 px` normal/ORM) with warmer seasoned cedar planks, mossy timber base splash, deeper normal scaling, and richer thatch/stone definition; `outpost_fence_a`, `outpost_gate_post_a`, `outpost_crates_a`, `outpost_signpost_a` upgraded to `1024 px`.

### E. Lighting, Atmosphere, Skybox & Perimeter Composition (`ENV09–ENV11`)
- `scene/mod.rs`: calibrated warm late-morning tropical sun (`10,600 lux`), balanced ambient fill (`1,240`), and golden-teal `DistanceFog` (`30–132 m`) eliminating near-black shadows inside Explorer Lodge and Mount Stable.
- `scene/sky.rs`: `384 px` procedural cubemap featuring misty South American tepui mesas, cloud-forest ridges, sunlit cumulus clouds, and soft valley horizon haze.
- `scene/sky_fill.rs`: `32 px` prefiltered hemisphere IBL (`intensity = 390.0`) blending azure sky fill with warm emerald-ochre rainforest ground bounce.
- `world_layout/flora.rs`: expanded perimeter rainforest wall (`WALL_FAR_M = 15.5 m`) with taller outer trees and denser shrub/tree-fern understory skirt framing the horizon while keeping all gates, paths, plazas, and combat clearings unobstructed (`57/57` unit tests PASS).

---

## 3. Exact Validation & Regeneration Commands

```bash
# 1. Regenerate all 6 terrain layers across Proposals A, B, C + STONE (Blender Cycles OptiX)
python3 tools/assets/cli.py terrain build

# 2. Verify terrain seamlessness, manifest hashes, normal conventions & natural surface ranges
PYTHONPATH=tools/assets python3 -m unittest discover -v -s tools/assets/terrain/tests

# 3. Regenerate all 24 upgraded environment assets (trees, flora, rocks, logs, strata, outpost kit)
python3 tools/assets/cli.py build \
  forest_tree_a forest_tree_b forest_parana_pine_a forest_cecropia_a forest_tree_fern_a \
  forest_shrub_a forest_fern_a forest_grass_a forest_flower_a forest_reed_a forest_lilypad_a \
  forest_rock_a forest_rock_b forest_log_a forest_strata_a forest_fossil_ribs_a \
  forest_roost_nest_a outpost_camp_hearth_a \
  outpost_lodge_a outpost_stable_a outpost_fence_a outpost_gate_post_a outpost_crates_a outpost_signpost_a

# 4. Validate all 61 GLB assets & Asset Registry integrity
python3 tools/assets/cli.py validate --all
python3 tools/assets/cli.py registry --check

# 5. Format, test, and build the desktop client under the shared validation lock
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 cargo fmt --check -p tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 cargo test -p tbg-world-client --lib
```

---

## 4. Known Limitations & Next Opportunities
- **Windows & Desktop WebGL2 live viewport captures are `Pending`:** all shaders, materials (`OPAQUE`/`MASK`, single-sided, LUT-free ACES), and single shadow cascade were authored for strict three-target parity, but live captures on Windows DX12/Vulkan and Desktop Chrome WebGL2 await consolidation testing.
- **Uncompressed GPU terrain arrays (`96 MiB`):** `1024×1024×6` RGBA8 terrain arrays remain uncompressed PNG -> RGBA8 until KTX2/BC7 support is enabled in a future asset-delivery phase.
- **Native Wayland/X11 FPS verification:** Xvfb readback caps end-to-end display FPS around `21.7 FPS` in headless CI capture; real native monitor FPS on RTX 4060 (expected `~115–125+ FPS` from the measured `8.6 ms` GPU frame time) should be verified on a live desktop session.
- **Future biome expansion:** once the owner approves this Explorer Outpost + Outer Forest pilot baseline, the same `cycles_3d_bake.py` + `botanical_atlas.py` pipeline can drive future biomes (Highland Cliffs, Volcanic Basin, River Delta) with zero renderer architecture changes.
