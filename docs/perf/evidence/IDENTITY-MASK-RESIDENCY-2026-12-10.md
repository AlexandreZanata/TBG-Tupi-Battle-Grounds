# Single-channel appearance masks (2026-12-10)

The human identity strip is an 8-bit grayscale PNG. The world and transit materials sample the overlay's red channel as a linear mask. Load this strip as `R8Unorm` so the GPU stores those same values as a single channel. The shared body mask still uses RGBA. Asset bytes, layer indices, sampler, dimensions and shader stay the same. The ART-016 fixture checks decoded red bytes, array extent and native filterable sample type using Bevy's loader.

## Native measurements

The same release binary ran A/B/B/A in Explorer City in Medium at 1280 × 720 on an RTX 4060 Laptop with Vulkan. City surface sharing was off in all four timed rounds so the overlay change can be attributed separately.

| Capture | Overlay format | Overlay MiB | All prepared texture descriptors (MiB) |
| --- | --- | ---: | ---: |
| A1 | RGBA8 | 248 | 2,465.403 |
| B1 | R8 | 62 | 2,279.403 |
| B2 | R8 | 62 | 2,279.403 |
| A2 | RGBA8 | 248 | 2,465.403 |

Both formats used 62 layers at 1024 × 1024. The Intel native capture also reported a 62 MiB filterable `R8Unorm` image. Combined with City material sharing, the same scene and budget recorded 1,809.237 MiB total. That is 656.166 MiB fewer prepared texture descriptors than the two changes disabled. The 186 MiB appearance saving is independent of the City GLB textures.

Frozen stills showed the rider's same clothing, face and equipment. Their paired screenshots still include different idle poses, shadows and HUD values. Across a static scenery crop, the fraction of pixels differing by more than eight RGB levels was 0.005% in the controls and 0.001% / 0.005% against the candidate. The deterministic loader fixture supplies the exact texture-input comparison. Host CPU load across the timed quartet was 17.9–22.3 and GPU scope times were 1.38–1.53 ms. These captures isolate memory use. Physical Windows rendering was not measured.

The lab command was `scripts/origins-fluidity-lab.py run --repo PACKAGE_WORLD --client BIN --server SERVER --scenario explorer-city --detail Medium --size 1280x720 --seconds 20 --sway-root SWAY --env WGPU_ADAPTER_NAME=NVIDIA --out OUTPUT`. The test binary used `--env TBG_PROBE_IDENTITY_R8=0` for RGBA and `=1` for R8. The shipped loader contains no probe flag. Raw recordings were saved as `optimization-baselines/night2-identity-rtx-medium` in the QA output.
