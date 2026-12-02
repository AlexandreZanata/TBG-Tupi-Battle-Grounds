# AAA-Optimized Visual Polish Method for TBG Origins

**Audience** — AI coding agents and technical artists extending TBG Origins
with new biomes, creatures, humanoids, modular weapons, props or water
features.

**Goal** — Reach sunlit stylized-realism visual fidelity (rich organic
material contrast, believable creature pelage/fur/hide, reflective ponds,
varied meadow foliage, crisp contact shadows, expressive character and weapon
animation) **without losing frame rate** and with **exact visual
correspondence across Linux (canonical reference), Windows and desktop
WebGL2** ([DESKTOP-UI-CONTRACT](../ui/DESKTOP-UI-CONTRACT.md),
[C022](../contracts/C022-rendering-and-presentation.md)).

---

## 1. Zero-Cost AAA Performance Budget Discipline

Visual quality must come from **offline baked high-frequency detail** and
**cheap world-space shader ALU**, never from heavy runtime geometry, extra
passes, or post-processing stacks that diverge on WebGL2.

| Lever | Rule | Why |
| --- | --- | --- |
| Offline procedural bake | Paint micro-detail (scales, protofeathers, guard hairs, skin pores, wood carving, metal hammer marks) into **one single-material PBR set** (`color` + `normal` + `orm`) during `tools/assets/cli.py build`. | Runtime GPU cost is identical to a flat solid texture — zero extra draw calls, zero extra shaders. |
| Equipment byte budget | Keep `color` at 512 px for crisp readable motifs (e.g., Tupi stock carvings) and downsample `normal` and `orm` to 256 px when PNG entropy approaches the 384 KiB ART-010 limit. | Preserves close-up crispness inside strict equipment limits. |
| Instanced non-shadow ground dressing | Grass, wildflowers, reeds and lily pads are small closed two-manifold meshes (`140–230` tris) spawned through `StaticProps` with `NotShadowCaster` and `VisibilityRange`. | Adds lush ground density with almost zero shadow-map cost and shared mesh/material batching. |
| Cross-target tonemapping & shadows | Use `Tonemapping::AcesFitted` (analytical, LUT-free in Bevy 0.20) and `num_cascades: 1` (`2048 px` across `42 m`). | Renders identically on Linux, Windows and WebGL2 (which supports one shadow cascade and needs no LUT asset). |
| Cheap world-space terrain & water shaders | Compute macro grass variation, canopy-edge dapple and Fresnel water reflections analytically in fragment WESL (`terrain.wesl`, `water.wesl`) with zero extra render targets or reflection cameras. | Breaks tiling and produces realistic sky-reflecting ponds at < 0.2 ms GPU cost. |

---

## 2. Eliminating Sculpt & Bake Artifacts (Mandatory Checklist)

The dark mouth-smudge bug on `toxodon` revealed four structural traps in
OpenVDB-to-Cycles procedural asset pipelines. Every sculpted creature,
humanoid and prop generator must follow these four rules:

### Rule 2.1 — Volume-Preserving Taubin Smoothing on OpenVDB Meshes
Raw OpenVDB `voxel_to_mesh` output creates concentric contour rings that bake
into visible stair-steps in the tangent normal map. Apply vectorized Taubin
$\lambda$-$\mu$ smoothing (`smooth=4`, $\lambda = 0.45$, $\mu = -0.47$) inside
`tools/assets/generators/sculpt/surface.py` (`field_mesh`) before returning
the sculpt mesh. Unlike Laplacian smoothing, Taubin preserves limb volume
and sharp silhouettes while removing voxel terraces.

### Rule 2.2 — Recesses Must Exceed $1.5\times$ Runtime Voxel Size
Never carve an anatomical seam (mouth slit, nostril, eyelid groove, ear
canal) narrower than `1.5 * RUNTIME_SOURCE_VOXEL`:
- Example bug: `toxodon` carved `MOUTH_HALF_GAP = 0.0040 m` at `RUNTIME_SOURCE_VOXEL = 0.006 m` (`0.67x`), pinching decimated triangles inside a 24 cm deep cavity.
- Fix: widen mouth grooves to $\ge 0.0095\text{ m}$, soften boolean transitions (`k >= 0.012`), keep interior cuts shallow, and use `RUNTIME_SOURCE_VOXEL <= 0.0055` for thick-skinned quadrupeds.

### Rule 2.3 — Safe Bake Cage Extrusion Around Concave Muzzles
In `tools/assets/generators/quadruped/body.py` (`cage`), never let a narrow
lip band collapse the bake cage inside the decimated sculpt surface. If the
cage sits behind a curved muzzle triangle, Cycles inward rays immediately hit
the **backface** of the opposite jaw, baking inverted red/yellow/green normal
pixels and black diffuse blotches. Keep `mouth_extrude >= 0.012 m` and avoid
overly tall lip-band compression.

### Rule 2.4 — AO Floor Clamping & Tangent-Normal Backface Healing
Inside `tools/assets/generators/sculpt/bake.py`:
- Clamp baked ambient occlusion with `AO_FLOOR = 0.24` and moderate albedo darkening (`COLOR_OCCLUSION = 0.36`) so deep mouth/nostril/armpit seams read as warm shaded skin rather than pitch black (`0.0`).
- Always run `_heal_backfaces(images, roughness)` after Cycles baking: any pixel inside a UV island whose tangent-space normal blue channel is `< 0.53` ($Z \le 0.06$, inverted backface hit) is iteratively inpainted from valid neighboring island pixels and re-normalized.
- Verify programmatically after every creature rebuild:
  - `bad_backface_pixels (B < 135) == 0`
  - `low_ao_inside_islands (AO < 55) == 0`

---

## 3. Realistic Creature Pelage, Fur, Hide & Human PBR Calibration

### Prehistoric Dino Pelage / Protofeathers (`theropod_sr`)
To make dinosaurs look alive and tactile rather than smooth plastic reptiles:
1. **Silhouette hint**: add subtle sculpted dorsal quill/protofeather ridges along the neck and nape in `flesh.py`.
2. **Dual-layer procedural pelage (`_pelage` in `shading.py`)**: combine fine short bristle streaks (`Scale 220`, directional along dorsal flow) with coarser overlapping protofeather tufts (`Scale 68`, wavy vector distortion) masked smoothly over crown, nape, back, shoulders, upper thighs and tail base, transitioning cleanly to reptilian scales on the snout, shins, feet and tail tip.
3. **Color & mask hygiene**: keep mouth-gum masks strictly behind the upper snout tip (`X` and `Z` clipped to the actual jaw seam) so pink gum color never bleeds onto the nose tip.
4. **Eye realism**: darken the orbital socket rim subtly and paint a crisp wet cornea (`roughness = 0.08`) with a subtle catchlight.

### Calibrated PBR Roughness Ranges (Under ACES Tonemapping)
Never leave roughness flat or too glossy on organic surfaces:

| Surface | Roughness range | Metallic | Notes |
| --- | --- | --- | --- |
| Reptilian scales | `0.58 – 0.74` | `0.0` | Slight satin sheen on ridge crests, matte in creases |
| Dino pelage / capybara fur | `0.78 – 0.90` | `0.0` | Diffuse micro-fiber scatter; warm sunlit guard-hair tips |
| Thick hide (Toxodon) | `0.74 – 0.90` | `0.0` | Two-scale crackle + coarse bristle dust in creases |
| Human skin | `0.68 – 0.76` | `0.0` | Eliminates plastic/wax look under strong sunlight |
| Woven cloth & cordage | `0.86 – 0.94` | `0.0` | High diffuse softness |
| Oiled / stitched leather | `0.50 – 0.64` | `0.0` | Rich mid-sheen contrast against cloth and wood |
| Carved aged bone / horn | `0.46 – 0.62` | `0.0` | Subtle organic specular with darkened fissures |
| Forged hammered iron | `0.24 – 0.46` | `0.84` | True PBR metallic channel (`ORM.B`) with worn bright edges |
| Wet eye cornea | `0.06 – 0.10` | `0.0` | Immediate life in closeups |

---

## 4. Environment: Sunlit Lighting, Macro Terrain, Organic Ponds & Foliage

1. **Lighting (`crates/tbg-world-client/src/game/scene.rs`)**:
   - Warm golden afternoon key light (`Color::srgb(1.0, 0.92, 0.76)`, `10_200 lux`) from an oblique angle (`EulerRot::YXZ, -0.78, -0.92, 0.0`) to cast long, sculptural shadows across grass and boulders.
   - Cool sky-bounce ambient fill (`Color::srgb(0.64, 0.78, 0.95)`, `620`) so shadows stay cool and readable instead of muddy gray.
   - `Tonemapping::AcesFitted` + soft warm atmospheric fog (`46 m – 132 m`).
2. **Terrain Shader (`assets/shaders/terrain.wesl`)**:
   - Blend three world-space noise octaves for sunlit meadow patches, lush moss pockets, and soft dappled canopy shadows near groves.
   - Darken and gloss mud/bank surfaces (`wet` channel) along organic pond rims so dirt transitions convincingly into water.
3. **Organic Ponds & Analytical Water (`water.wesl`, `water.rs`, `world_dressing.rs`)**:
   - Shape every catalog water rectangle into a rounded organic pond silhouette (`pond_rim_offset` + `pond_signed_distance`) staying strictly inside the authoritative `water` bounds so collision and walkable tests (`solid_props_never_stand_where_characters_walk`) never regress.
   - Encode shoreline distance in vertex color red (`depth`) and render analytical dual-wave ripples, shallow-to-deep absorption tint, Fresnel sky + cloud reflections, and soft shoreline feathering in `water.wesl`.
4. **Foliage Layering (`forest_kit`, `world_dressing.rs`)**:
   - Pair arched grass tufts (`forest_grass_a`) with scattered white/yellow wildflowers (`forest_flower_a`), shoreline cattails/reeds (`forest_reed_a`), floating lily pads (`forest_lilypad_a`), mossy granite boulders (`forest_rock_a/b`, `512 px` maps + exported tangents) and ferns clustered around organic pond banks and boulder rims.

---

## 5. Modular Weapons, World-Space Aim Poses & Dynamic Target Tracking

When adding a new weapon (following `besta_tupi` and ADR-0028):

1. **Socket-Space Origin**: Author the weapon mesh (`tools/assets/generators/equipment/crossbow.py`) with its origin `(0, 0, 0)` directly at the grip (`socket_weapon_right`), weapon forward along `-Y` in Blender (`+Z` in glTF), up along `+Z` (`+Y` in glTF). Validate as a single closed two-manifold mesh with exported tangents (`export_tangents: True`).
2. **World-Space Hand Orientation Solver (`weapon_rot` in `humanoid/motion.py`)**:
   - Because `socket_weapon_right` is parented to `hand_r`, naive forearm-local hand rotations cause the weapon to tilt unpredictably across clips.
   - Pass explicit world-space target rotations `weapon_rot` into `Rig.arm(...)` so `hand_r` solves for the exact rotation that aligns `socket_weapon_right` dead-level forward during `Aim`/`Shoot`/`RideAim`/`RideShoot`, tilted across the chest during `Reload`/`RideReload`, and safe low-ready during locomotion.
   - While mounted (`Ride*`), anchor the left hand near the saddle horn during idle/run and clear the bow prod well above the raptor's neck while aiming.
3. **Layered On-Foot Upper Body (`assets/layers.rs`)**:
   - Assign human leg bones (`thigh`, `shin`, `foot`, `toe`) to animation mask group `1` (`HUMAN_LEGS`) and mask `aim`, `shoot`, `reload` against it so on-foot players can aim, shoot and reload seamlessly while walking or running.
4. **Post-Animation Target Tracking (`aim_upper_body` in `riders.rs`)**:
   - Resolve `spine_02` and `spine_03` once at scene-bind time into `AimBones`.
   - Run `aim_upper_body` in `PostUpdate.after(bevy::app::AnimationSystems).before(bevy::transform::TransformSystems::Propagate)`.
   - Compute relative yaw (`clamp(-75°, +75°)`) and elevation pitch (`clamp(-32°, +24°)`) from the shooter's shoulder to the live target's torso, damp smoothly, and apply `45%` to `spine_02` and `55%` to `spine_03` along the verified glTF bone axes (local `+Y` = world up/yaw, local `+Z` = world left/pitch-down).
   - Because it runs between animation evaluation and transform propagation, the entire upper body (torso, shoulders, arms, head, `socket_weapon_right` and weapon) aims directly at moving animals on the same frame with zero lag.

---

## 6. Mandatory Verification Before Claiming Visual Completion

Never trust code or compilation alone for visual quality. Every visual change must:
1. Pass `python3 tools/assets/cli.py validate` and the unit tests in `tools/assets/`.
2. Render headless Blender inspection sheets (closeups of faces/mouths/pelage, weapon turnarounds, mounted + on-foot animation keyframe strips, terrain game-camera view) and visually inspect every PNG.
3. Update `docs/ui/DESKTOP-UI-CONTRACT.md` in the same change, listing Linux evidence and marking unverified Windows and desktop web targets as `Pending`.

## Extending the survival roster and equipment

Start a humanoid variation in `asset_source/characters/` with the existing
`humanoid_base_v1` template. Keep the body, authored clips and equipment sockets
in the shared family. Change anatomical proportions, colors and garments in
the recipe. A new silhouette can then use the same saddle, held weapon and
multiplayer appearance path. Build one character while reviewing a design.

```sh
python3 tools/assets/cli.py build human_base
python3 tools/assets/cli.py inspect human_base
python3 tools/assets/cli.py validate --all
python3 tools/assets/cli.py registry --check
```

For a weapon, the recipe and icon supply its appearance. The ordered definition
in `content/mounts/starter-mount.json` supplies its simulation slot, range,
damage and timing. The client resolves the slot to an asset, localized text,
a grip pose, audio and pooled effects. Keep the authoritative numbers in the
catalog. Use the existing item, recipe and trader documents to grant the item
through the economy.

Inspect authored grip alignment and sling clearance with the Blender roster
matrix. Its images show the exported clips and socket transforms. The client
tour adds the runtime off-hand solver, release stroke and live projectile.

```sh
blender --background --factory-startup -t 2 --python-exit-code 1 \
  --python tools/assets/previews/ranged_fit.py -- \
  --assets assets --characters assets/characters --output /tmp/origins-grip-review
```

Compare a proposed GLB directory and the current one with the same
private-display benchmark. Pass `--compare study=/path/to/study` to interleave
profiles within each crowd size and rotate their order across the series. Each run uses the same camera, clip, weapon
and spacing for the same number of characters. The JSON distinguishes model
geometry from visible mesh instances, process memory from file size, and the
CPU off-hand solver from elapsed wall time around Bevy's animation schedule.

```sh
python3 scripts/origins-private-display.py \
  python3 scripts/origins-humanoid-profile.py --client /path/to/release/tbg-world-client \
  --assets assets --model assets/characters/human_base --output /tmp/origins-crowd-review
```
