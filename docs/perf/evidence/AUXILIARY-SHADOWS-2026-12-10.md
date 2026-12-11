# Auxiliary shadow scheduling (2026-12-10)

The point and spot shadow roots already shared their first preprocessing stages. Every view still dispatched the whole `Core3d` schedule, including many systems for which a non-camera view had no work. The frame core now selects an ordered single-threaded schedule for these shared roots on native desktop. Allocation, unpacking, preprocessing, indirect parameters and both shadow passes keep their dependencies. The camera and directional cascade path still runs in `Core3d`. The existing diagnostic multithreaded override keeps the upstream path.

## Native capture

The first probe placed both execution paths in one release binary. Alternating four 1080p Ultra visits with two shadowed point lights yielded 1.671 and 2.319 ms of auxiliary render-thread work on the control and 0.359 and 0.404 ms on the short schedule. Load on the host varied between rounds. The isolated scope improved in both candidate runs. Total-frame tails from this first series are inconclusive.

The integrated schedule was then built and measured over four alternating Ultra visits at 1280×720 on an RTX 4060 Laptop, Vulkan 595.104.02. Both builds used the same private accelerated Sway output, scene, authority, settings and two local shadowed point lights. Texture reuse was disabled. Climate was set to clear at 20:30. The control is the corrected local 0.9.6.4 candidate at `0eb89f2e`.

| Round | Aux CPU (ms) | Aux GPU (ms) | Frame p95 (ms) | Frame p99 (ms) | Host load |
| --- | ---: | ---: | ---: | ---: | ---: |
| A1 | 4.512 | 0.844 | 24.00 | 28.34 | 5.1 |
| B1 | 0.259 | 0.512 | 13.21 | 21.29 | 5.9 |
| B2 | 0.214 | 0.432 | 14.89 | 21.32 | 6.0 |
| A2 | 1.406 | 0.432 | 15.43 | 24.58 | 6.1 |

The second control and both candidate visits have nearby load readings. They confirm lower CPU dispatch cost with no repeatable change in the GPU shadow work. Whole-frame times also move with CPU pressure, so these results apply to the capture conditions.

At the same location, frozen stills use one world crop from x=24–80% and y=18–81%. The fraction of pixels that differ by more than eight RGB levels in any channel was 2.463% between controls and 1.357% / 2.523% between the candidate and the two controls. Inspection showed the same terrain, torches, structures and shadows with the expected animation and fixture variation. The test does not isolate a spot or a directional shadow and does not cover a physical Windows adapter.

The lab command was `scripts/origins-fluidity-lab.py run --repo PACKAGE_WORLD --client BIN --server SERVER --scenario city-night --size 1280x720 --detail Ultra --seconds 22 --sway-root SWAY --env WGPU_ADAPTER_NAME=NVIDIA --env TBG_CLIMATE_PREVIEW=1 --env TBG_TIME_OF_DAY=20:30 --env TBG_WEATHER=clear --out OUTPUT`. The still captures use `--still --seconds 18`. Timing and pixel matrices were recorded as `optimization-baselines/night-integrated` in the QA output.
