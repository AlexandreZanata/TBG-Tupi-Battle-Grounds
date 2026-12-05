# Living Identity factory: the `identity_human` family

The Asset Factory now builds the parametric human of the Living Identity track (ADR-0047,
[ART-016](../assets/contracts/ART-016-parametric-human.md) 0.2.0): one canonical body with shape
targets, a tint mask, an overlay layer strip and the `identity.bin` sidecar, plus 22 hair and 9 beard
modules. Everything is procedural Blender 4.5 geometry or CC0 MakeHuman data (MPFB 2.0.17); no image
model made any mesh, texture or mask (ART-016-I06). The six published humans and their recipes are
unchanged: every survivor generator change is guarded by outfit 6. The client and the server are not
part of this work; the owner's sign-off on the look is pending.

## Captures

Cycles renders of the published files (`tools/assets/previews/identity_sheet.py`), positions baked at
rest the way the client bakes a look: targets from `identity.bin`, modules placed by their anchors, layers
composed from `layers.png` through the mask's skin weight. The canonical keeps its own skin and
clothing; hair, brows, stubble, scars, paints and tattoos use fixed evidence colours.

| Case | Evidence |
| --- | --- |
| Canonical, six views | [neutral](media/origins-living-identity/factory/neutral.jpg) |
| Each body target at weight 1, front and side | [front](media/origins-living-identity/factory/targets_body.jpg) · [side](media/origins-living-identity/factory/targets_body_side.jpg) |
| Each face target at weight 1 | [face](media/origins-living-identity/factory/targets_face.jpg) |
| The 12 catalog face shapes | [face shapes](media/origins-living-identity/factory/face_shapes.jpg) |
| Combined body extremes, both frames (I02) | [combos](media/origins-living-identity/factory/body_front.jpg) |
| Heights 1.50 to 2.00 m with extreme builds | [line-up](media/origins-living-identity/factory/lineup.jpg) |
| 22 hair modules over their scalp layer | [front three-quarter](media/origins-living-identity/factory/hair.jpg) · [back](media/origins-living-identity/factory/hair_back.jpg) |
| 9 beard modules and 2 stubble layers | [beards](media/origins-living-identity/factory/beards.jpg) |
| Overlay layers | [brows](media/origins-living-identity/factory/brows.jpg) · [scars](media/origins-living-identity/factory/scars.jpg) · [paints](media/origins-living-identity/factory/paints.jpg) · [tattoos](media/origins-living-identity/factory/tattoos.jpg) · [freckles, wrinkles, scalp](media/origins-living-identity/factory/skin_layers.jpg) · [scalp detail](media/origins-living-identity/factory/scalp.jpg) |

Every capture is a JPEG under 200 KiB. Sheets are rendered with
`blender --background --factory-startup --python tools/assets/previews/identity_sheet.py -- assets
<sheet> <out.jpg>`; the self-intersection numbers below come from
`tools/assets/previews/identity_extremes.py` the same way.

## Canonical

`asset_source/characters/identity_human.json` runs the survivor pilot once with the neutral recipe and
outfit 6: bald, bare face, a plain belted tunic, trousers and boots, no chest strap, and a finer body
mesh (11 000 body triangles). `identity/canonical.py` renames the mesh `body`, adds the overlay chart
(`TEXCOORD_1`), bakes the skin weight for the mask, and tucks the body's neck top 3 mm under the head
patch so it does not show as a dark wedge behind the ears of a bald head. `identity/seam.py` then matches
the head patch's colour and shading normals to the body across the seam (see
[Skin across the head-patch seam](#skin-across-the-head-patch-seam)).

| File | Bytes | Content |
| --- | ---: | --- |
| `lod0.glb` | 7 375 392 | `body`, 13 575 vertices, 21 470 triangles, 53 `humanoid_v2` joints, 11 sockets, 16 clips, 9 expression morphs |
| `lod1.glb` | 1 153 596 | 3 561 vertices, 4 700 triangles (the survivor distant tier, both UV maps) |
| `mask.png` | 62 329 | 2048 × 1024 RGBA tint mask in the atlas UVs |
| `layers.png` | 937 827 | 1024 × 63 488 grey strip, 62 squares |
| `identity.bin` | 3 759 500 | `TBGI` v1: layout hash, 59 targets at both LODs, rest joints, 84 layer keys, 31 modules' anchors |
| `provenance.json` | 2 731 | ART-014 provenance with the CC0 MakeHuman input |

Layout hash `1099a6302326b92c502603222124be828def34ecca189b621a67e034ce5241e1`.

## Shape targets

All 59 targets are computed on LOD 0 in the survivor's reference space and carried to LOD 1 by each
distant vertex's closest point on the LOD 0 surface of the same atlas tile. Normal deltas turn each
exported normal by the change of the welded surface normal. Positions are stored in 0.05 mm units.

- **Warp** (`shoulders`, `hips`, `mass`): the survivor's own skeleton warp through the skin weights,
  exact for every vertex and joint; `mass` adds a torso depth scale about the spine. These carry joint
  deltas.
- **Sculpt** (`frame+`, `muscle±`): the survivor's anatomical masses at `female` 1 (with a narrower
  shoulder line and a wider pelvis) or at muscularity 0.85 / 0.22, reached by moving each vertex along
  its normal onto the varied field; `muscle±` adds MakeHuman's muscle macro for definition. `frame+`
  carries joint deltas.
- **Tissue** (`fat`, `chest`, `belly`, `waist`, `arms`, `legs`, `neck`, the soft part of `hips`): CC0
  MakeHuman targets, weighted so they read at game distance, carried from the hm08 body by a landmark thin-plate map restricted per body part,
  then closest points and smoothing. Clothing patches follow the nearest body vertices; hands move
  rigidly with their wrist.
- **Face** (18 sliders, ± each): the difference of two closed-form fits of the runtime head. The varied
  fit changes one fit parameter (`width`, `jaw`, `nose_projection`, `age`), adds CC0 MakeHuman face
  targets (nose, chin, cheek, eye, brow, lip, mouth, forehead, ear, head age), or adds the head's own
  facial action units (`eye_opening`, `expression`). Deltas fade out toward the neck rim so no face
  target opens the neck seam.

Largest vertex movement per target at weight 1 (ART-016-I03 bound: 120 mm):

| Target | + LOD 0 / LOD 1 (mm) | − LOD 0 / LOD 1 (mm) | Joint delta + / − (mm) | LOD 0 vertices moved + / − |
| --- | ---: | ---: | ---: | ---: |
| `body.arms` | 19.4 / 19.0 | 12.9 / 12.6 | — | 4282 / 4210 |
| `body.belly` | 80.9 / 78.5 | 20.7 / 20.4 | — | 1629 / 1570 |
| `body.chest` | 53.6 / 52.8 | 34.1 / 33.2 | — | 2873 / 2819 |
| `body.fat` | 73.7 / 73.6 | 51.5 / 50.8 | — | 9951 / 10098 |
| `body.frame` | 25.4 / 22.5 | — | 16.7 / — | 13468 / — |
| `body.hips` | 43.3 / 41.7 | 27.8 / 26.7 | 8.3 / 7.4 | 4701 / 4693 |
| `body.legs` | 22.9 / 22.4 | 14.3 / 14.2 | — | 2631 / 2591 |
| `body.mass` | 26.3 / 26.2 | 20.7 / 20.6 | 14.8 / 13.0 | 11312 / 11304 |
| `body.muscle` | 55.7 / 54.9 | 35.4 / 35.1 | — | 11313 / 10876 |
| `body.neck` | 26.9 / 24.6 | 23.2 / 22.9 | — | 1569 / 1193 |
| `body.shoulders` | 22.6 / 22.5 | 18.8 / 18.7 | 22.2 / 18.5 | 7480 / 7461 |
| `body.waist` | 43.5 / 41.8 | 37.0 / 35.5 | — | 1668 / 1651 |
| `face.age` | 3.3 / 2.7 | 5.2 / 5.0 | — | 2775 / 2277 |
| `face.brow_height` | 5.3 / 5.1 | 6.6 / 6.1 | — | 408 / 399 |
| `face.cheekbones` | 7.3 / 5.9 | 3.9 / 3.2 | — | 63 / 293 |
| `face.chin` | 10.8 / 10.6 | 7.9 / 7.8 | — | 400 / 158 |
| `face.ear_shape` | 14.2 / 12.1 | 5.9 / 5.7 | — | 222 / 294 |
| `face.ear_size` | 8.3 / 7.8 | 8.1 / 7.3 | — | 410 / 402 |
| `face.expression` | 5.5 / 5.2 | 2.5 / 2.5 | — | 1265 / 791 |
| `face.eye_height` | 4.8 / 4.8 | 2.9 / 2.9 | — | 1420 / 1408 |
| `face.eye_opening` | 2.1 / 1.9 | 1.8 / 1.8 | — | 449 / 579 |
| `face.eye_spacing` | 4.4 / 4.4 | 3.3 / 3.3 | — | 1487 / 1418 |
| `face.height` | 20.9 / 20.4 | 12.0 / 11.8 | — | 684 / 386 |
| `face.jaw` | 8.7 / 8.3 | 6.8 / 6.7 | — | 2885 / 2886 |
| `face.lips` | 4.3 / 3.3 | 2.1 / 2.1 | — | 471 / 273 |
| `face.mouth_width` | 4.9 / 4.8 | 5.3 / 5.1 | — | 707 / 685 |
| `face.nose_length` | 4.7 / 4.3 | 6.7 / 6.0 | — | 174 / 124 |
| `face.nose_projection` | 5.5 / 5.4 | 7.0 / 6.7 | — | 2134 / 2193 |
| `face.nose_width` | 4.8 / 4.1 | 5.0 / 3.8 | — | 231 / 118 |
| `face.width` | 6.2 / 6.2 | 6.2 / 6.2 | — | 3068 / 3068 |

`frame` has only `+` (the female frame); `height` is a bone scale, not a target. The largest single
target moves 80.9 mm (`body.belly+`), under the 120 mm bound. Face targets stay between 1.8 and
20.9 mm. The limb and hip tissue weights were lowered after the combination sheets showed ballooned
thighs and collapsed limbs (arms+ 25.8 → 19.4 mm, arms− 21.5 → 12.9, legs+ 33.6 → 22.9, legs− 22.8 →
14.3, hips+ 55.4 → 43.3, muscle− 46.1 → 35.4, fat− 54.3 → 51.5).

## Overlay layers

`mask.png` (2048×1024 RGBA in the atlas UVs): R skin weight, G iris, B lips, A scalp. `layers.png` is a
strip of 8-bit grey squares in `TEXCOORD_1`, drawn procedurally by `identity/overlay/`: 8 brow styles,
stubble for each of the 11 beard styles, `scalp.shaved`, `scalp.buzz` and `scalp.hairline` (each with
an ear opening), freckles, wrinkles (forehead, crow's feet, nasolabial and neck creases), 12 scars,
14 paint patterns and 12 tattoos. Geometry hair styles alias `scalp.hairline`, the braid over shaved
sides aliases `scalp.buzz`: 62 squares serve 84 keys. Paints and tattoos are original Origins motifs
taken from the game's own world (river lines, claw marks, dew dots, ferns, raptor tracks, carnotaur
teeth, ankylosaur plates, ipê blossoms, amber drops, stars, vines, chevrons); none copies Māori moko, a
Brazilian Indigenous graphic system or a feather headdress (ART-016-I05).

## Hair and beard modules

Each module is one `equipment` asset (`assets/equipment/identity_hair_<style>/`,
`identity_beard_<style>/`) built by `tools/assets/generators/identity/modules/` against the published
canonical: one primitive, one alpha-clipped single-sided material (`MASK`, cutoff 0.45) with a
near-white 256² procedural texture, skinned only to `head`, `neck` and `spine_03` through a seven-bone
`humanoid_v2` subset that the client replaces with the look's joints.

- **Hair.** A closed scalp shell fitted by ray casts from the skull centre, stopping at the same
  hairline and ear opening as the `scalp.*` layer under it. Styles add lying locks, hanging locks
  draped under gravity and pushed out of the body (long hair clears the shoulders and back), braids,
  coils, buns, tails with leather ties, clumped curls and coils. LOD 0 locks are 3-sided strand-card
  tubes; LOD 1 keeps the shell and solid parts and turns hanging locks into a few solid masses.
- **Beards.** A closed slab over the canonical triangles of the style's `stubble.<id>` region (the
  overlay's own region function evaluated at vertices), thick on the chin and thin toward the ears,
  with strand tufts at LOD 0; the long and braided beards add a hanging mass or a braid cleared from
  the chest.
- **Anchors.** The canonical's build reads the published module files and stores one canonical vertex
  per module vertex in `identity.bin`: the nearest head-surface vertex above 1.52 m, else the nearest
  body vertex. Build order: `identity_human`, the 31 modules, `identity_human` again.

| Module | LOD 0 triangles | LOD 1 triangles | LOD 0 KiB |
| --- | ---: | ---: | ---: |
| `beard_braided` | 1884 | 312 | 100 |
| `beard_chin_strap` | 540 | 140 | 37 |
| `beard_full` | 1872 | 224 | 101 |
| `beard_goatee` | 820 | 36 | 52 |
| `beard_long` | 2144 | 284 | 114 |
| `beard_mustache` | 400 | 8 | 39 |
| `beard_mustache_chin` | 488 | 16 | 46 |
| `beard_short_boxed` | 1500 | 168 | 85 |
| `beard_sideburns` | 436 | 64 | 35 |
| `hair_coily_crown` | 5320 | 562 | 306 |
| `hair_half_tied` | 4478 | 552 | 226 |
| `hair_leather_wrapped_tail` | 2576 | 396 | 142 |
| `hair_locs` | 5088 | 640 | 233 |
| `hair_long_curls` | 5088 | 544 | 246 |
| `hair_long_straight` | 5304 | 544 | 264 |
| `hair_long_waves` | 5304 | 544 | 263 |
| `hair_low_bun` | 2838 | 398 | 150 |
| `hair_ponytail` | 2492 | 336 | 134 |
| `hair_row_braids` | 2184 | 560 | 103 |
| `hair_shaved_sides_braid` | 800 | 228 | 60 |
| `hair_short_coils` | 5770 | 598 | 333 |
| `hair_short_crop` | 2800 | 256 | 152 |
| `hair_short_curls` | 4720 | 526 | 273 |
| `hair_shoulder_straight` | 5016 | 472 | 251 |
| `hair_side_part` | 2884 | 256 | 156 |
| `hair_single_braid` | 2658 | 368 | 142 |
| `hair_swept_knot` | 3328 | 398 | 174 |
| `hair_textured_short` | 3472 | 256 | 186 |
| `hair_top_knot` | 2796 | 398 | 148 |
| `hair_tousled_waves` | 4548 | 472 | 230 |
| `hair_twin_braids` | 3084 | 464 | 162 |

Budgets (Proposed): hair ≤ 6000 (largest `short_coils` 5770), beards ≤ 2500 (largest `long` 2144),
LOD 1 ≤ 800 (largest `hair_locs` 640). Every LOD 1 is cards-free. Layer-only styles need no module:
hair `shaved` and `buzz`, beards `none`, `light_stubble` and `heavy_stubble`.

## Validation

Commands run from the worktree root (no Cargo, no client run, per `docs/VALIDATION.md`):

| Command | Result |
| --- | --- |
| `python3 tools/assets/cli.py build identity_human --force` (before and after the modules, after the sideburns fix, after the target rebalance and three times for the seam fix) | exit 0, status `built`, 6½ to 11 min; publish runs the identity validator |
| `python3 tools/assets/cli.py build <module id> --force`, once per module | 31 × exit 0, status `built` |
| `python3 tools/assets/cli.py validate identity_human` (final files) | `passed`, 0 findings; `visual_review` pending |
| `python3 tools/assets/cli.py validate <the 31 module ids>` (beards again after the sideburns fix) | 31 `passed`, 0 findings |
| `python3 tools/assets/cli.py registry --check` | 0 findings, revision 531 |
| `git diff --check` | clean |
| `validators.identity.inspect(assets/characters/identity_human, assets)` | `[]`: layout hash matches `lod0.glb`, joints match, every target ≤ 120 mm with indices in range, no bone shorter than 5 mm under any target, layer indices inside the strip, every anchor inside the canonical, anchor counts equal the module files' vertex counts, all 31 modules present |

The GLB validator holds every module to the equipment rules: closed two-manifold primitive, no
degenerate triangles, UVs in [0, 1], one material, no blending or double-sided material, `asset_root`
root, the `humanoid_v2` bone subset. Up to the seam fix, every canonical rebuild left `lod0.glb`, `lod1.glb`,
`mask.png` and the layout hash byte-identical. The seam fix changes the atlas, the mask's R on the body,
116 normals near the seam and the reference skin colour (`skin_linear` R 0.48515 to 0.49102); positions,
indices, both UV maps, joints, weights and the layout hash are unchanged, and the modules need no
rebuild.

## Self-intersection of combined extremes (ART-016-I02)

`tools/assets/previews/identity_extremes.py` applies each combined extreme to LOD 0 and counts pairs
of intersecting triangles that share no vertex, minus the pairs the neutral canonical already has
(straps over the skin, the tucked neck top under the head patch). Eyes, mouth interior and seams are
ignored.

| Look (M = male frame, F = `frame+` 1) | New pairs | New skin-on-skin pairs | Largest movement |
| --- | ---: | ---: | ---: |
| M all plus | 738 | 325 | 150.3 mm |
| F all plus | 791 | 327 | 144.9 mm |
| M all minus | 827 | 547 | 87.4 mm |
| F all minus | 1149 | 813 | 85.0 mm |
| M heavy soft | 682 | 242 | 174.4 mm |
| F heavy soft | 770 | 305 | 169.1 mm |
| M lean strong | 677 | 380 | 74.6 mm |
| F lean strong | 849 | 535 | 83.0 mm |
| M pear | 229 | 65 | 49.5 mm |
| F pear | 790 | 552 | 71.5 mm |
| M wedge | 611 | 327 | 78.5 mm |
| F wedge | 462 | 182 | 71.8 mm |
| M frail | 698 | 535 | 77.6 mm |
| F frail | 1038 | 792 | 71.4 mm |
| M mixed | 679 | 328 | 79.5 mm |
| F mixed | 774 | 363 | 100.3 mm |
| face all + | 187 | 187 | 23.8 mm |
| face all - | 123 | 123 | 16.1 mm |
| M all plus + face + | 826 | 413 | 150.3 mm |
| F all minus + face - | 1129 | 793 | 85.0 mm |

The neutral canonical has 1801 such pairs. **ART-016-I02 is not met.** Every combined
extreme adds intersections; the closed surface and the joint hierarchy hold, but the skin folds into
itself at rest. Where they come from:

- body-on-body folds in the armpits under `all minus` and `frail` (about half of what they were
  before the limb weights were lowered: 547 skin pairs for `M all minus`, down from 1154);
- the rigid hand patch against the forearm at the wrist;
- the head patch against the tucked neck top (mostly hidden inside the neck);
- straps and garment trim against the body under `fat+` and `belly+`;
- the lips touching each other under all face targets at `+` (100 of the 187 face pairs).

The combined movements above 120 mm (up to 174.4 mm) come from adding several targets; each single
target stays under the bound.

## Skin across the head-patch seam

The client recolours skin as `tone * clamp(base / reference, 0, 2.2)` wherever the mask's R is set
(`assets/shaders/human_skin.wesl`). Under the palest catalog tone (`ivory`), a bare head showed a darker
grey-brown patch behind and below the ear, down to the jaw and at the nape, with a straight vertical edge
near the temple; dark tones hid it.

**Cause: the head patch's albedo and shading normals, not the mask.** Measured on the published files
(the head and neck unwrapped in head angle and height and recoloured like the client, and rays cast at
the mesh):

- The mask covers all skin behind the ears, at the nape and on the neck; below the seam, R is low only
  on the necklace and the tunic. The body bake's skin weight was 0.969 (247/255) instead of 1, so the
  client kept 3 % of the painted base on the body and none on the head patch: a small step.
- The head patch (the `face` atlas tile) is painted on its own and the body is a Cycles bake. Where the
  patch meets the body (1.55 m at the front, 1.57 to 1.59 m at the sides and nape), the body skin was
  5 % darker to 14 % brighter than the patch depending on the head angle, red shifted up to 6 points more
  than blue, and the patch's blotches ran right up to the seam.
- The bare canonical's patch carried the survivor's ear flush: a redder rectangle on the head chart
  (head angle 59° to 117°, 1.622 to 1.712 m) cut hard at its back and top. Recoloured, it read as a
  darker patch with a vertical edge.
- The patch's skirt faces down where it tucks into the neck, and the neck just below faces up: the
  shading normals on either side of the seam behind the jaw and at the nape were 15° to 50° apart.
  Any key light from above drew that crease as a hard edge, darkest on pale tones.

**Fix (positions, UVs, the index order and the layout hash unchanged).**

- `identity/seam.py` (new) casts horizontal rays at the canonical to find the visible seam at each head
  angle (the patch's skirt runs on hidden inside the neck, down to 1.51 m).
  - Colour: it averages the body skin 2 to 20 mm below the seam and pulls the face tile's low frequencies
    (8 mm blur) to that colour, fully up to 10 mm above the seam and fading out by 45 mm. Pores and grain
    stay.
  - Normals: the corner normals on both sides turn toward the mean of the two shading normals at the
    seam, fully at the seam and not at all 30 mm above (patch) or 20 mm below (body). The hidden side
    within 20 mm (the skirt below the seam, the body's tucked top above it) turns fully, because it
    shares the triangles that cross the seam. The turn fades in between 50° and 80° from the front, so
    the chin keeps its jaw line. 116 vertices turn, by at most 31.5°.
  - `publish` runs both before the sidecar's reference colours are taken and before the export, so the
    targets' normal deltas start from the new normals.
- `identity/mask.py` divides the body's skin weight by its median on skin, so bare skin is exactly 1
  on the body as on the patch tiles.
- `survivor/face_paint.py` gives outfit 6 (the canonical only) an elliptical ear flush with a soft
  rim. The six humans are unchanged.

Body over face at the visible seam, per 15° of head angle (colour: linear albedo 20 mm each side;
normal: angle between the shading normals just below and just above the seam, 75° to 180° on both
sides):

| | Brightness ratio | Largest gap between channels | Normal jump |
| --- | --- | --- | --- |
| Before | 0.952 to 1.138 | 0.057 | 15° to 50° |
| After | 0.956 to 1.035 | 0.012 | 5° to 12° |

| Case | Before | After |
| --- | --- | --- |
| `ivory` and `jacaranda`, bare and under `scalp.buzz`: front three-quarter, side, back, sheet light | [before](media/origins-living-identity/factory/skin_tones_before.jpg) | [after](media/origins-living-identity/factory/skin_tones_after.jpg) |
| The same under flat light (suns off): albedo only | [before](media/origins-living-identity/factory/skin_tones_flat_before.jpg) | [after](media/origins-living-identity/factory/skin_tones_flat_after.jpg) |

Both columns are rendered with the current sheet code: the `skin_tones` sheet sets the tone the way the
client does at commit `32b597c7` (luminance above 0.35 halved, then `recolor` through the mask's R, lips
by B with the client's lip factor); every other sheet keeps the canonical's own skin.

What remains under the sheet's low key light is a cast shadow. Behind the jaw and below the ear
(head angle 90° to 120°, 1.60 to 1.63 m) the surface lies 2 to 2.5 cm inside the ear and the jaw
(radius 5.0 to 5.7 cm against 7.4 to 8.1 cm), and the ear shades that recess. Filling it would move
vertices, which this fix does not do.

## One skin across the patch tiles (creator polish, 2026-12-05)

After the seam transfer the colours met, but the head still read as another skin set on the body: the
head, hand and ear patches are painted tiles and the body is a Cycles bake, and the two surfaces
differed in shine, grain and blotchiness. Measured on bare skin texels only (mask R above 0.98, no
iris or lips), with a normalised blur so cloth and gaps never count:

| | Body bake | Patch tiles before | Patch tiles after |
| --- | --- | --- | --- |
| Roughness (mean ± sd) | 0.659 (median) | 0.598 ± 0.033 | 0.659 ± 0.005 |
| Luminance grain finer than 3 texels | 2.9 % | 5.5 % | 3.0 % |
| Head occlusion, 1st percentile | | 0.875 | 0.937 |

`identity/skin.py` (new) runs in `publish` right after the seam transfer, before the sidecar's
reference colours are taken:

- the patch tiles keep half of their luminance finer than a 2-texel blur (the stipple);
- their skin roughness takes the body's median and keeps 40 % of the variation finer than an
  8-texel blur;
- the head tile's blotches between 10 mm and 60 mm on the chart keep 35 % beyond 45° to 80° from the
  front, below the chin (1.535 to 1.555 m) and above the brows (1.695 to 1.715 m): scalp, temples,
  nape and neck even out while the painted eyes, brows, lips and cheeks stay;
- thin dark lines and specks in the head tile's occlusion close (a 2-texel grey closing).

Every edit is weighted by the mask's bare-skin weight, so lips, iris, scalp hair and cloth keep their
texels. Positions, UVs, normals, the index order and the layout hash are unchanged, so no hair or
beard module rebuilds. The client fades the baked relief on soft bodies (see the
[visual contract](../ui/DESKTOP-UI-CONTRACT.md)); this pass only evens the published atlas.

## The head's skirt under body targets (creator polish, 2026-12-05)

With the neck slider above about 75, and under the feminine frame, a jagged edge showed under the jaw
and at the nape. The head patch's skirt runs on hidden inside the neck below the visible seam; `neck+`
moves the head through the head model's `neck_incr` and the neck through MakeHuman's body target, and the
head moved faster. `identity/skirt.py` (new) finds the seam per 10° round the neck (the highest head
vertex inside the neck), and `body_targets.compute` gives every head vertex below it the neck's motion
(inverse-distance mean of the six nearest neck vertices), blending back to the head's own motion over
15 mm above it. Face targets are unchanged.

Head vertices hidden inside the neck that a target brings out, and how far (LOD 0, measured along the
nearest neck normal, offline on the published targets):

| Target | Weight | Before | After |
| --- | --- | --- | --- |
| `neck+` | 0.6 / 1.0 / 1.3 | 18 (7.0 mm) / 68 (13.7 mm) / 72 (18.8 mm) | 0 / 1 (0.1 mm) / 1 (0.6 mm) |
| `frame+` | 0.6 / 1.0 | 10 (4.6 mm) / 30 (9.9 mm) | 0 / 0 |
| `neck-`, `fat±`, `muscle+` | 1.0 | 13 (4.3 mm), 1–8 (≤ 1.4 mm), 5 (0.4 mm) | 0 |

Rebuilt with the fix, the published targets keep the skirt inside the neck at every body target up to
1.3 times full weight (largest: one vertex, 0.6 mm, at `neck+` 1.3). The body's own top, hidden under
the head, stays under it within 1 mm at full weight (`neck+` 1.0 mm, `neck-` 0.8 mm, `frame+` 0.5 mm).
Offline, on the previous targets, making the body's top follow the head as well moved the problem
elsewhere (`neck+` and `frame+` then pushed it out), so only the skirt follows.

What remains at the seam is light, not geometry: at the nape, under a key light from above, the skull's
shadow on the neck starts at the patch's edge, which is jagged. Albedo, occlusion and the normal map
match across it (normal-map tilt under 3° on both sides, occlusion 0.97 to 0.99). Smoothing that edge
would move canonical vertices and rebuild all 31 modules.

## Deviations

- **Module paths.** ART-016 0.1.0 named `assets/characters/identity_modules/<module>/`. The registry
  path rule is `<type dir>/<id>/lod<N>.glb` and modules are `equipment`, so they live under
  `assets/equipment/identity_*` with `attach: {"mode": "skinned", "rigs": ["humanoid_v2"]}`. ART-016
  0.2.0 (Proposed) records this, the layout hash definition, the scalp aliases, the anchor rule, the
  build order and the module budgets.
- **Module budgets** are Proposed in ART-016: hair 6000, beards 2500, LOD 1 800 triangles.
- **Seam normals.** The seam fix was asked to change no geometry. Positions, indices and the layout
  hash are unchanged, but 116 shading normals near the seam turn: with the albedo matched alone, the
  crease still drew a hard edge under every key light.
- **Code layout.** The canonical's Blender build moved from `identity/__init__.py` to
  `identity/publish.py`, so the factory's plain-Python validator can import `sidecar` and `glb_arrays`
  without Blender. The survivor skin material's mask parameter is named `skin_weight` (a loop variable
  shadowed the old name).
- **Notices.** The module provenance lists the MakeHuman CC0 input through the canonical; the wording
  of `THIRD_PARTY_NOTICES` for the identity family is left as a follow-up outside this scope.

## Limitations

- **I02 self-intersection** (above): the armpit, wrist and lip contacts need target-side fixes
  (collision relaxation per target pair or corrective combination targets) before the slider ranges
  are final.
- **Head shape.** The canonical inherits the survivor fit's long occipital and crown; hair shells
  follow it. Changing it would break the head-model correspondence the face targets use.
- **Expression morphs.** Modules carry no morph targets: the canonical's nine expression morphs
  (`JawOpen`, `SmileSubtle`, blinks…) do not move a beard or a fringe. Shape targets do, through the
  anchors.
- **Distant beards.** LOD 1 `mustache` (8 triangles), `mustache_chin` (16) and `goatee` (36) are
  thin; the stubble layer carries them at distance.
- **Extreme builds.** Even after the rebalance, `frail` and `all minus` stack four thinning targets
  on the limbs (`mass−`, `muscle−`, `fat−`, `arms−`/`legs−`) and read as emaciated, and `pear` and
  `mixed` widen the hips and thighs strongly. The client's slider harmonization budgets bulk but not
  thinning or hip width; such a budget is a call for the client track.
- **Single targets.** `fat+` and `hips+` bulge the upper thigh, and `muscle+` folds the tunic at the
  belt.
- **Look.** Beard slabs show a ragged rim toward the ears and the sideburns are a flat patch; clumped
  coils read as bumps; gathered-lock roots look frayed near the crown; under a low side light the ear
  casts a hard shadow into the recess behind the jaw (see the seam section). Owner sign-off pending.
- **Build order.** Module provenance does not record the canonical GLB it was fitted to; after a
  canonical change the factory does not mark the modules stale. Rebuild `identity_human`, the modules,
  then `identity_human` again (the validator fails on a vertex-count mismatch).
- **Client.** No in-engine capture: the client and Rust code are outside this work, so the Linux,
  Windows and web presentation of these files is unverified.
