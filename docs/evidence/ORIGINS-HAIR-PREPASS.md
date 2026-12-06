# Hair that showed the sky through it

The explorer's hair looked see-through in play: pale, with the frame's clear
colour where the outer strands should be. The character creator and the Asset
Lab showed the approved, solid hair. This note records the cause, the fix and
what was measured. It is stage 1 of the 2026-12-06 expansion request.

## Cause

The identity hair modules (`assets/equipment/identity_hair_*`) draw hair cards
and fur shells with an alpha mask at cutoff 0.45. The fur shells thin their
outer layers through vertex-colour alpha (0.36 to 1.0), so fewer hairs pass the
cutoff on each shell further from the scalp.

The main pass multiplies the vertex colour into the base colour before its
alpha test (`pbr_fragment.wesl`). The depth prepass and the shadow pass share
`prepass_sample_color_and_alpha_discard`, which tested the material colour and
the texture only. Every world camera profile runs a depth prepass
(`game/scene/antialias.rs`). A hair the main pass discarded therefore still
wrote depth. The inner shells and whatever stood behind failed the depth test
and the clear colour stayed on screen.

The Asset Lab and the creator render without a prepass, which is why the
defect never appeared in an asset capture.

## Fix

- `third_party/bevy_pbr/src/render/pbr_prepass_functions.wesl`: the prepass
  applies the vertex colour before its alpha test, as the main pass does. The
  change is recorded in `third_party/bevy_pbr/ORIGINS-PATCH.md`. Foliage and
  every other masked material share the function. Their vertex colours already
  reach both passes, so their depth now follows the pixels they draw as well.
- Asset Lab: `--depth-prepass` renders a capture through the world camera's
  depth path (no MSAA), so this class of defect is visible in a lab capture.
- `appearance::modules::tests::c022_the_prepass_tests_the_vertex_alpha_the_main_pass_tests`
  pins the shader contract (C022-I02).

No asset, material, texture or cutoff changed.

## Measured

Native Linux, RTX 4060, Vulkan, private headless display
(`scripts/origins-private-display.py`) under the GPU capture lock.

**Asset Lab**, `identity_human`, long black hair (`long_waves`), camera behind
the head. Pixels within 30 levels of the clear colour inside the character's
silhouette (12 428 px, taken from the capture without a prepass):

| Capture | Clear-colour pixels |
| --- | --- |
| Before, with `--depth-prepass` | 3 355 |
| After, with `--depth-prepass` | 315 |
| After, no prepass (the reference silhouette itself) | 0 |
| Before, no prepass (same approved look, another run) | 422 |

The two captures without a prepass show the same approved look and differ only
by the idle animation's phase, which gives the noise floor. After the fix the
prepass capture sits inside it.

![Asset Lab before and after](media/origins-hair-prepass/lab-before-after.jpg)

**In play**, a mounted explorer with the same hair in the Explorer City, frozen
still (`--profile-still`) on each graphics profile, same camera. Mean luminance
of the 28 × 34 px box around the head, and pixels brighter than 140 in it:

| Profile | Before | After |
| --- | --- | --- |
| Low | 114.9, 238 px | 104.4, 150 px |
| Medium | 118.8, 258 px | 109.0, 206 px |
| High | 117.1, 282 px | 99.2, 147 px |
| Ultra | 116.9, 283 px | 102.9, 180 px |

The box includes skin and ground, so the numbers only confirm the picture
below: pale hair in every profile before, dark hair in every profile after.

![In play before (top) and after (bottom)](media/origins-hair-prepass/game-before-after.jpg)

## Commands

All builds ran under `flock -n -E 75 /tmp/tbg-validation-$(id -u).lock` with
`CARGO_BUILD_JOBS=2` and a private `CARGO_TARGET_DIR`.

```sh
cargo build --release --locked -p tbg-world-client
cargo test --release --locked -p tbg-world-client --lib -- appearance:: asset_lab::
cargo build --release --locked -p tbg-world-server
cargo fmt --check
git diff --check
```

Results: both builds finished; 19 tests passed, 1 ignored, 0 failed; format and
whitespace checks clean.

Asset Lab capture (add `--depth-prepass` for the world camera's path):

```sh
tbg-world-client --asset-lab --asset-root assets --no-panel --asset identity_human \
  --look 01000100323232323232323232323232323232323232323232323232323232323232320004000c000000000000000000 \
  --camera-distance 2.2 --camera-yaw 2.6 --camera-pitch 0.25 --camera-target 0,1.55,0 \
  --capture-after 6 --capture hair.png --report hair.json
```

In-play capture: a disposable loopback world (`scripts/origins-db-fixture.sh`,
`tbg-world-server migrate`, `issue --dev`, `serve --dev`), one appearance row
with the recipe above, then the client with `--connect`, `--token-file`,
`--profile 14 --profile-report r.json --profile-still still.png` and the
profile set in `settings.json`.

## Not verified

- Windows. The shader is shared and the change is not platform specific, but no
  Windows build was run.
- Frame time. The prepass and shadow fragment shaders of vertex-coloured masked
  meshes gain one multiply. No timing run was made.
- Beards, brows and the other hair styles were not captured one by one. They
  use the same material path as the captured style.
- Remote players at LOD1 and beyond were not captured separately.
