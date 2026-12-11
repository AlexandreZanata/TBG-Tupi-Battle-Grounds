# City surface texture reuse (2026-12-10)

Several City buildings and the two physical road gates carry the same baked surface pixels in their GLBs. The native loader now shares an image when its full base and authored mip bytes, format, view, sampling and other authored GPU properties match. Texture labels remain available for direct requests. The normal glTF and standard-material labels keep their existing identity. The cache holds only weak handles and up to 16 MiB of exact comparison bytes. The world quality system continues managing anisotropy for all loaded surfaces.

## Memory measurement

The same release executable ran with sharing off and on in alternated 1920 × 1080 High captures, on an RTX 4060 Laptop using Vulkan and accelerated private presentation. All four captures completed.

| Round | Prepared texture descriptors (MiB) | Unique textures | Host GPU memory (MiB) | Ready (s) | Frame p95 (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| A1 | 2,462.863 | 1,139 | 6,939 | 2.95 | 6.08 |
| B1 | 1,992.697 | 735 | 6,427 | 3.11 | 11.02 |
| B2 | 1,992.697 | 735 | 6,411 | 5.69 | 20.40 |
| A2 | 2,462.863 | 1,139 | 6,923 | 5.84 | 16.54 |

Prepared descriptors fall by 470.166 MiB. The aggregate NVIDIA host counter falls by 512 MiB. The two control captures each had 416 original City-family GPU labels, all replaced by the shared material references in the candidates. Moving host load coincides with different frame and CPU times. This experiment establishes reduced image residency and does not establish a change in sustained frame time.

## Visual and quality checks

A second release build included comparison across different globally managed anisotropy clamps. RTX Medium stills at 1280 × 720 confirm the 470.166 MiB image reduction again. In the static scenery crop (x=304–990 and y=35–310) the mean absolute RGB difference was 0.055 levels. Pixels differing by more than eight levels in any channel accounted for 0.002% of the crop. Whole-image differences include the randomized player and creature states, grass and HUD. The second control at that detail and size exhausted VRAM under ambient pressure. Other 1080p still attempts also exhausted VRAM in both variants. These failures delimit the available validation and show that sharing cannot absorb all competing GPU allocations.

On Intel, the native settings test successfully applied Ultra → Low → Ultra with sharing active and the UI showing the restored Ultra card. The first synthetic close key was missed by the private window. This evidence supports the preset switch. Keyboard focus in the tested private window and physical Windows image parity are outside that result.

The laboratory command was `scripts/origins-fluidity-lab.py run --repo PACKAGE_WORLD --client BIN --server SERVER --scenario explorer-city --detail High --size 1920x1080 --seconds 28 --sway-root SWAY --env WGPU_ADAPTER_NAME=NVIDIA --out OUTPUT`. The A/B build enabled sharing by `--env TBG_PROBE_CITY_TEXTURE_REUSE=1`. The final asset loader shares only the scoped native City surfaces. The raw native captures are in `optimization-baselines/city-textures` and `optimization-baselines/night2-city-textures-rtx-medium` in the QA output.
