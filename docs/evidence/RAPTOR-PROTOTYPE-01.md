# Raptor Gameplay Prototype 01 evidence

The fixture is the 96 × 96 m Ancestral Forest layout, seed 236117,
registry revision 18 and a 1280 × 720 game viewport. The source for both
runtime builds is commit `87138f7878e53d330b069b6f51512ef4e93ed016`. The Bevy
development builds use the same pilot GLB and shared scene, camera,
motion and HUD. Practice input starts at the clearing. The route can
run without a credential or game server. The P13 live route has its
own [evidence](ORIGINS-FOUNDATION-REPORT.md).

## Focused checks

Run from the repository root. The paths select the existing validation
cache used for this fixture.

```sh
git diff --check
cargo fmt --all -- --check
python3 scripts/refresh-content-catalog.py --check
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo test --locked -p tbg-world-core --test p06_core_contract -- --test-threads=1
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo test --locked -p tbg-world-client --lib prototype:: -- --test-threads=1
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools/assets \
  python3 -m unittest discover -s tools/assets/tests -p 'test_[grt]*.py'
python3 tools/assets/cli.py validate raptor_forest
python3 tools/assets/cli.py registry --check
git diff --exit-code c8159a17 -- legacy archive LICENSE .github
```

| Check | Observed result |
| --- | --- |
| Formatting, content catalog, changeset and preservation | Exit 0. The gameplay catalog is current. |
| Core movement, authority and terrain contract | 12 passed, 0 failed. |
| Client prototype | 5 passed, 0 failed. Covers state transitions, stride pacing, range, cooldown, tree sweep and camera floor clearance. |
| Factory Python tests | 27 passed, 0 failed. |
| GLB and Asset Registry | Eight registry entries, revision 18, zero findings. Pilot passes mesh, budget, rig, animation, materials, orientation, license and provenance checks. Art sign-off remains pending. |

The HUD and clearing color changes after the first pass were built
and exercised in the two desktop runtime fixtures. The focused tests
exercise the unchanged control and collision behavior.

## Blender structural and visual evidence

`raptor_forest` exported through the Asset Factory with Blender 4.5.17
LTS. The GLB is 371,540 bytes, SHA-256
`eb49bb490c23c2cbad3529787e707f93a157b9753ecd2eeec2753b603ed169d0`.
The baseline GLB at `c8159a17` and the delivered GLB have identical
oriented triangle positions and UVs across all 2,176 triangles, the
same embedded PNG bytes and the same material. Normal components differ
by at most 1.2 × 10⁻⁷ due to exporter rounding. The pilot exports one
primitive, one material, one 512 × 512 texture and 28 joints. The 1,130
welded positions have mirrored partner weights. At most three
influences occur and the largest weight sum error is 3.0 × 10⁻⁸.

The imported GLB was sampled at 30 Hz. Walk moved the root by 0 m and
matched ankle positions at the loop boundary. The greatest cancellation
error while compensating stance at 1.4 m/s was 0.61 µm. The sampled swing
foot soles stayed 5.9 to 136.0 mm above the model origin. During Attack
the sampled support feet stayed within 0.4 µm of the ground plane. The
retained jaw weights flex the closed snout during the pose. A separate
mouth cavity is outside the exported mesh.

The local output is `.local/evidence/RAPTOR-01/blender/`. It contains the
Idle render, six Walk poses, four Attack phases, the sampled measurement
JSON, the renderer script and a 4.13 s Blender render of the motions.

```sh
python3 tools/assets/cli.py build raptor_forest
flock -n -E 75 "/tmp/tbg-assets-$(id -u).lock" \
  blender --background --factory-startup --offline-mode --disable-autoexec \
    -noaudio --threads 2 --python-exit-code 1 \
    --python .local/evidence/RAPTOR-01/blender/render_clips.py -- \
    "$PWD/assets/creatures/raptor_forest/lod0.glb" \
    "$PWD/.local/evidence/RAPTOR-01/blender"
```

## Native Linux

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo build --locked -p tbg-world-client --bin tbg-world-client
xvfb-run -a -s '-screen 0 1280x720x24' \
  python3 .local/evidence/RAPTOR-01/linux/capture-driver.py \
  --binary /data/tbg-origins-af-target/debug/tbg-world-client \
  --out "$PWD/.local/evidence/RAPTOR-01/linux-reproduction" \
  --target-click 912 252 --check-range --trail
```

The route uses actual X11 mouse, keyboard and wheel input. The Bevy
window runs on an NVIDIA GeForce RTX 4060 Laptop GPU through Vulkan with
driver 595.104.02. Binary SHA-256
`0bf6ef32a8c5b87f03b575250243875d7e0eb2bbea6dab96f409ab12fbeb96fe`.

| Stage | Observed result |
| --- | --- |
| Start and cameras | Idle at the opening clearing. F1, F2 and F3 show A at 12.0 m, B at 18.0 m and C at 7.5 m. Wheel input moves A from 12.0 m to 7.8 m. |
| Selection and walk | Clicking the totem at (912, 252) selects it. At 5.0 m Space is rejected with zero hits. W then D takes the pilot to 1.9 m, with Walk shown at 1.40 m/s. Releasing movement returns to Idle. |
| Strike | Space at 1.9 m shows Attack, the orange contact ring and one hit. A repeat during cooldown leaves one hit, then Idle resumes. |
| Trail and HUD | Camera B follows the pilot to 15.6 m from the totem. F4 hides diagnostics and the attribution stays visible. |

The two H.264 videos contain 7 s of the training route and 13 s of
the forest trail at 24 fps. The 22 PNGs, HUD transcript and renderer
logs are under `.local/evidence/RAPTOR-01/linux/`. The debug HUD read
498 entities and LOD 0. Individual samples ranged from 15 to 34 FPS
and 29.6 to 65.2 ms during Xvfb capture. Initial Idle showed 32 FPS and
31.4 ms. The walking samples near the clearing read 29 to 34 FPS, and
the Camera B trail walk read 27 to 32 FPS.

## Desktop web

```sh
cd crates/tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  trunk build --locked --dist /tmp/tbg-raptor-web-dist
```

The WASM SHA-256 is
`d8cb772ca1c18ecb68af2ac2860440e7c2f02ebb512081ecb6cbc17be5b32024`.
The static development bundle includes debug data. Release transfer
and gameplay memory remain to be measured.

From the repository root, start the retained Playwright driver in
a headful private Chrome window. It serves the built files on loopback.

```sh
xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 .local/evidence/RAPTOR-01/web/capture-driver.py \
  --bundle /tmp/tbg-raptor-web-dist \
  --out "$PWD/.local/evidence/RAPTOR-01/web-reproduction" \
  --target-click 912 252
```

Chrome 158.0.8127.36 displayed the 1280 × 720 WebGL2 canvas at device
pixel ratio 1. The actual game context identified ANGLE on Intel
RPL-P, OpenGL ES 3.2, with Mesa 26.1.6 reported by Chrome. The 11 PNGs and browser report record Camera A, pointer
selection, range rejection at 5.0 m, Walk at 1.40 m/s, Attack and its
contact cue at 1.9 m, cooldown rejection and the return to Idle. The
hit count stays at one after the repeat. The browser opened zero
WebSockets and logged zero page errors. Chrome reported a Trunk
preload integrity warning and an optional favicon 404.

A separate run of the same driver with `--controls-only` and an
independent output directory tested trusted F2, F3 and F4 events. It
recorded Camera B, Camera C and HUD hide and restore without leaving the
focused game canvas. Attribution remained visible. Screenshots, key
events and adapter information are under
`.local/evidence/RAPTOR-01/web-controls/`. The focused canvas shows
Chrome's native outline.

The browser HUD showed 494 entities and LOD 0. The samples after
initialization ranged from 43 to 51 FPS and 19.8 to 23.1 ms. The first
screenshot captured a cold HUD sample of 1 FPS and 877.4 ms. Capture
conditions, platform entity counts and frame rates differ. Exact color
and timing correspondence remains pending.

## Pending checks

- Windows native runtime and captures. On a Windows desktop with the
  project toolchain, build `cargo build --locked -p tbg-world-client --bin tbg-world-client`
  under the host validation policy and run
  `target/debug/tbg-world-client.exe --raptor-prototype` from the workspace.
- Exact decoded viewport and matched motion comparison across Linux,
  Windows and desktop web at synchronized scenario times and at a resized
  viewport. [C022](../contracts/C022-rendering-and-presentation.md)
- Production measurements of first-route transfers, resident memory,
  draw submissions and frame time percentiles. Debug HUD values are
  point observations.
- Family-wide visual pose checks and the AF05 Run, Hit and Death clips.
  [Asset status](../assets/STATUS.md)
