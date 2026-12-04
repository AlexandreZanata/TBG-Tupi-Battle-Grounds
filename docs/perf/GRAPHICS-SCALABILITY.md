# Graphics Scalability & Performance Engineering

[PERF roadmap](ROADMAP.md) · [Rendering contract](../contracts/C022-rendering-and-presentation.md) · [Lunar Frontier](../climate/LUNAR-FRONTIER.md)

The work starts at Lunar Frontier `4eca1ce2` with Bevy `0.20.1`. Presets change
presentation under `C022-I01`–`I06`. The server, catalog and protocol keep the
same inputs. The reference target is High at native 1920×1080. Its 120 FPS
gate requires p95 ≤ 8.33 ms and 1% low ≥ 120 FPS alongside the mean.

## Audit and phase gates

| Front | Finding and acceptance |
| --- | --- |
| GFX00 · Baseline | The Lunar Frontier 21 FPS result used Xvfb. Real GPU rendering with software presentation can dominate the frame. Use the same accelerated display, build flavor, scene, preset and viewport for evaluations. |
| GFX01 · Lab | The existing profile API captures end-to-end frames, main-world update and renderer diagnostics. The lab anchors a disposable world and isolates presentation. Record the sample count, duration, renderer and unavailable counters. Compare repeated pairs with the same metadata. |
| GFX02 · CPU | The older environment audit found 8,052 City mesh entities and 15,182 in Outer Forest High, while GPU passes took 2.66 and 3.41 ms respectively. Current CPU work needs a hotspot trace before canopy broadphase, chunking or schedule changes. |
| GFX03 · GPU | Measure render passes independently. CPU preparation, GPU pass timing and presentation can overlap. Mesh counts and clipper counters are proxies for draw submissions. |
| GFX04 · Vegetation and geometry | The static loader skips distant GLBs for verified small geometry. Geometry still decides which LODs display, and authored bounds remain independent of the loading decision. Confirm same scenery visibility, colliders and photo mode before any chunk or impostor changes. |
| GFX05 · Memory | Twelve published static assets previously requested 7,266,472 bytes of distant GLBs outside their selected LOD chains. Compare decoded image descriptor bytes and counts. Report driver VRAM separately when available. |
| GFX06 · Animation | The existing Asset Lab supports controlled crowds and grip profiling. Queue matched action sequences and rig inspection before changing distant update cadence. |
| GFX07 · Lighting | The camera and shadow budgets are independent. One 2,048-pixel celestial cascade spans 36 m. Civic point-light shadow caps remain 0, 0, 1 and 2. Verify solar, lunar and artificial shadow cases before retuning. |
| GFX08 · Atmosphere and effects | The 155 m camera far plane contains the 150 m sky dome. Explicit High vegetation ranges end at up to 72 m and Extra-High at 92.16 m. Implicit LOD chains end at 134 m and the highest configured fog distance is 142 m. A new horizon, water tiers and weather effects need paired captures. |
| GFX09 · Presets | The resolved preset table supplies vegetation, wind, texture filtering, fauna, clouds, flame detail and point lights. Confirm existing High fidelity, the saved Ultra alias and repeated switches. |
| GFX10 · Hardware | The active renderer supplies adapter type, device capabilities and driver. Display, logical CPU threads, available system RAM, and Linux physical-core topology inform an advisory profile. Integrated GPU systems may report a discrete alternative. Hardware recommendation calibration and Windows observations remain open. |
| GFX11 · Settings | The shared settings modal has a bilingual graphics section, four presets, a recommendation and graphics-only reset. Keyboard traversal and clicks use the same actions. Manual resolution, internal scale and per-effect overrides remain open. |
| GFX12 · Pacing | Windowed and borderless modes, VSync, eight frame-cap states and optional background pacing persist. The benchmark bypasses saved caps and requests VSync off. Test sustained caps and active multiplayer across both native platforms. |
| GFX13 · Stability | Prolonged thermal, streaming, residency and repeated region-transfer runs remain open. The client can record up to 1,800 seconds through the profile option. |
| GFX14 · Validation | Run three or more matched captures per critical scene. Keep software presentation outside FPS evidence. Windows, hardware classes other than the reference, a repeatable combat suite and long-session acceptance remain open. |

The quality and residency changes have separate rollback boundaries. Return
the static loader to its previous eager load if authored bounds or scene
readiness regress. Display changes can be reverted independently of asset
loading. Client settings remain readable by the updated build through aliases.

## Resolved quality at native scale

| Budget | Low | Medium | High | Extra-High |
| --- | ---: | ---: | ---: | ---: |
| Texture anisotropy | 2× | 4× | 8× | 16× |
| Explicit vegetation distance | 0.55× | 0.72× | 1× | 1.28× |
| Decorative cover retained | 50% | 75% | 100% | 100% |
| Birds / ground fauna / insects | 4 / 3 / 6 | 8 / 5 / 10 | 12 / 8 / 16 | 16 / 10 / 20 |
| Active civic point lights | 4 | 8 | 12 | 24 |
| Active civic point-light shadows | 0 | 0 | 1 | 2 |

All tiers keep the authored textures and mip chains. The existing native TAA
path uses depth, motion and temporal history on eligible devices. FXAA is
the fallback. The camera resets TAA on cuts, physical resize and region
changes. No dynamic internal resolution is active during these measurements.

## Laboratory method

Use the same release artifacts throughout a run. Record the source revision,
client hash, content, resolved preset, weather seed, spawn, route, backend,
driver and viewport. Use 15–30 seconds of warm-up and 60–120 seconds of
capture for formal comparisons. Alternate revisions on the same machine
and record three or more repetitions. Short captures are smoke evidence.
Baseline `4eca1ce2` uses the fixed five-second warm-up, so match that value
when comparing directly against its binary. The profiler records render and
asset counters with distinct scopes. A texture descriptor total measures described
image layouts, while RSS is process-side memory and VRAM residency remains a
driver measurement. Individual pass timings can overlap.

The first private Sway attempt selected the NVIDIA render node and logged
software XWayland presentation. The client still selected Vulkan on NVIDIA.
Changing the private compositor to the Intel render node avoided the
fallback. The client continued rendering on the NVIDIA GPU. The display
remained isolated from the primary desktop during subsequent validation.

```sh
python3 scripts/origins-performance-lab.py list
python3 scripts/origins-performance-lab.py run --client /path/to/client \
  --server /path/to/server --scenario city-night --preset High \
  --duration 60 --warmup 20 --repeat 3 --revision CANDIDATE_SHA --out /tmp/gfx-candidate
python3 scripts/origins-performance-lab.py compare /tmp/gfx-baseline /tmp/gfx-candidate \
  --out /tmp/gfx-report
```

Use `--legacy --warmup 5` for the original baseline client and `--warmup 5`
for the matching candidate. Set `WLR_RENDER_DRM_DEVICE` to the local render
node when auto-selection causes a compositor fallback. Compare the resulting
`display.log` and `manifest.json`. `compare --diagnostic` reports only asset
and ECS counters for software or unconfirmed presentation. The runner
writes one manifest and one profile per repeat. The comparator emits JSON,
CSV and Markdown, with medians and ranges across repetitions.

## Review follow-up (2026-12-04)

A review of `29b15c76..3543d52f` added local, separately revertible changes on
`phase/origins-gfx-review`. None changes the server, the protocol or a preset
table.

| Gap found | Change | Closing check still needed |
| --- | --- | --- |
| A click on the hidden graphics panel in F10 photo mode saved `Low` | Every settings panel and the field selector ignore input while `PhotoMode` is active | A photo-mode run on hardware with a recorded click |
| The report comparator accepted rounds that disagreed with the manifest (preset, warm-up, duration), the same capture as three rounds, and legacy files without saying what they lack | `compare` validates every round against its manifest, rejects shared samples and states the gaps of legacy reports | One three-round pair per scenario on the accelerated display |
| `ProfileReady` only gated the start, and a scripted walk counted as route evidence | Report version 3 records connected frames, disconnects, regions, missing local frames and the route; the comparator rejects a lost session, another region or a stalled route | The same pair on a disposable PostgreSQL fixture |
| The current client wrote `ExtraHigh`, the previous client resets the whole file on it | The top preset is written as `Ultra`; `ExtraHigh` and `Extra-High` still load; a damaged field resets only itself | Rollback to the previous release build on a real settings file |
| F11 and the panel persisted fullscreen at once | Fullscreen is a ten-second trial that is never stored until kept; the panel scrolls at short windows | Capture at 1024×520 and a compositor where fullscreen fails |
| A preset change rebuilt ground, water, portals, map and props; a failed GLB left placements pending | Only vegetation is retuned; a failed model is dropped with a warning | Peak RSS and frame-time spike of a preset switch in City and Outer Forest |
| `--profile` always disabled VSync and the frame limit | `--profile` stays the capacity capture; `--profile-respect-display` (lab: `--capture-mode presented`, `--vsync`, `--frame-limit`) records with the active controls | Presented High 1920×1080 runs on 60 Hz and 144 Hz displays |

Capacity captures answer how much the renderer can do. Presented captures
answer what the player sees under the chosen VSync and cap. A report states
its mode and the comparator refuses to mix them.

## Local validation

Results and limits are recorded in
[GFX baseline and residency evidence](evidence/GFX00-GFX12.md).
