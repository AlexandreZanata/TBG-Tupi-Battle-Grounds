# Mount Stable frame cost

[Watch one build on both capture paths](media/stable-frame-cost-061.mp4) · [Earlier motion report](ORIGINS-TEMPORAL-STABILITY.md)

The 20 FPS and roughly 50 ms per frame recorded for the Mount Stable route belong to the capture path. The same release client, route and 1920 × 1080 window ran at 144–159 FPS when the private display presented through the GPU. On the software X display used for the earlier report, the render thread spent two thirds to three quarters of its time handing finished frames to the X server. The renderer and the game logic are unchanged by this work, so players see the same frame rate as before.

## Result

Source `4fb660b1` is main after the stable-materials merge and is the base. The candidate adds the profiler listing and the scripts described below. Both ran the same scripted route against a local authority with a disposable PostgreSQL: an idle hold, a mounted run east, a reversal west, a stop, a dismount, a walk east and west, and a remount. The rider started within 20 cm of (1390, −1060) cm on the starter raptor in every run. Hardware was an NVIDIA GeForce RTX 4060 Laptop GPU on driver 595.104.02 with Vulkan and native-resolution Bevy TAA at the default detail preset. Every window opened on a private display.

| Private display | Recorder | Build | Mean FPS | Frame p50 | Frame p95 | Frame p99 | Update p50 | GPU passes | Render thread CPU per frame | GPU also used by another job |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Software X (Xvfb) | x11grab 30 Hz | base | 29.26 | 33.13 ms | 41.70 ms | 50.94 ms | 3.35 ms | 2.83 ms | 31.3 ms | yes |
| Software X (Xvfb) | x11grab 30 Hz | candidate | 29.98 | 31.97 ms | 42.00 ms | 50.75 ms | 2.99 ms | 2.86 ms | 30.5 ms | yes |
| Software X (Xvfb) | none | base | 22.29 | 44.02 ms | 49.11 ms | 66.28 ms | 4.12 ms | 10.00 ms | 40.7 ms | no |
| Software X (Xvfb) | none | candidate | 29.81 | 31.94 ms | 43.62 ms | 64.19 ms | 3.03 ms | 2.92 ms | 31.0 ms | yes |
| GPU-presented, 144 Hz | x11grab 60 Hz | base | 137.75 | 6.87 ms | 9.43 ms | 11.67 ms | 2.97 ms | 2.83 ms | 4.7 ms | yes |
| GPU-presented, 144 Hz | x11grab 60 Hz | candidate | 130.19 | 7.22 ms | 10.58 ms | 12.02 ms | 3.46 ms | 2.71 ms | 4.6 ms | yes |
| GPU-presented, 144 Hz | none | base | 151.18 | 6.04 ms | 9.70 ms | 12.28 ms | 2.94 ms | 2.17 ms | 3.9 ms | yes |
| GPU-presented, 144 Hz | none | candidate | 144.01 | 6.60 ms | 9.06 ms | 11.00 ms | 3.57 ms | 1.98 ms | 3.9 ms | yes |
| GPU-presented, 144 Hz | none | base | 158.97 | 6.05 ms | 8.49 ms | 9.61 ms | 2.61 ms | 2.71 ms | 3.9 ms | yes |
| GPU-presented, 144 Hz | none | candidate | 155.82 | 6.09 ms | 8.76 ms | 10.08 ms | 3.07 ms | 1.91 ms | 3.8 ms | no |
| GPU-presented, 144 Hz | none | base | 149.02 | 5.96 ms | 9.49 ms | 11.64 ms | 2.85 ms | 2.08 ms | 4.1 ms | no |

Each row is one 15-second profile with VSync off. Mean FPS and frame times include presentation. Render-thread CPU per frame is that thread's CPU time divided by the frames it produced, so it stays meaningful when other work shares the machine. Another project's batch job used the host's CPU and GPU in bursts. A run was kept only when the machine averaged fewer than 7.5 busy cores of 16, and the last column marks the runs during which that job also held GPU memory. Earlier ungated passes of the base on Xvfb, with the GPU otherwise idle, gave 19.73 and 21.54 FPS with the recorder and 20.34 and 24.95 FPS without it, which matches the 20.29 FPS in the earlier report.

## Where the 50 ms went

Xvfb has no GPU scan-out, so the NVIDIA Vulkan driver copies every finished frame through system memory. A parent-side sampler stopped the render thread about 100 times per second during the route. On Xvfb, 76.2% of 854 samples had `wgpu_core` surface presentation on the stack, with the instruction pointer in libc for 66.3% and in the NVIDIA driver for 19.6%. A second pass with the committed scripts, on a busier host, gave 67.5% of 698 samples. On the GPU-presented display the same thread showed presentation in 24.4% of 887 samples and waited for the next extraction in 40.2%.

| Part of one frame on Xvfb | Cost | Evidence |
|---|---:|---|
| Software presentation | 27–37 ms | Render-thread CPU per frame on Xvfb (30.5–40.7 ms) minus the GPU-presented value |
| Screen recorder | 0–1 ms, once 8 ms | Median frame with and without ffmpeg in the same GPU state; ffmpeg used 0.55–0.65 of a core |
| Game, render thread | 3.8–4.1 ms | Render-thread CPU per frame on the GPU-presented display |
| Game, main-world update | 2.6–3.6 ms | Profile median; runs in parallel with rendering |
| GPU passes | 1.9–2.2 ms | Sum of pass timers with the client alone on the GPU at about 2,500 MHz |

With the client alone on Xvfb the GPU was 26–36% busy and settled near 450–700 MHz, which inflates the pass timers: the same passes summed to 10.0–11.3 ms there. Xvfb also ran faster, near 30 FPS, whenever the other job kept the GPU at its full clock. Pass timings and frame rates from the software display are therefore unsuitable as absolute figures.

On the GPU-presented display the 60 Hz recorder used 1.1 cores and raised the median frame from 6.0–6.6 ms to 6.9–7.2 ms. Raising the private output from 144 Hz to 500 Hz left the frame time within the same spread (134.7 and 159.5 FPS against 147.4 and 154.2 FPS in ungated passes of the base), so the refresh rate was not the limit.

## What the game costs

On the GPU-presented display the route's median frame took 6.0–6.6 ms and the 95th percentile 8.5–9.7 ms. The 99th percentile was 9.6–12.3 ms and the slowest 1% of frames averaged 62–89 FPS. The owner's target of a stable 120 FPS needs a 95th percentile at or below 8.33 ms. Between 2% and 37% of frames exceeded that budget depending on how busy the host was, with no consistent link to a part of the route. The target remains to be confirmed on a quiet machine and on the physical display.

No single function dominates what remains. A sample of the eight compute-pool threads found them parked in 87.1% of 5,787 samples, and no game function exceeded 0.4%. The pool still consumed 1.4–1.9 cores, mostly in waking and parking for many small parallel systems. The largest GPU pass was the opaque pass at 1.15–1.36 ms, followed by TAA at 0.23–0.24 ms and the shadow pass at 0.12–0.14 ms.

## Resident image memory

The profile report now lists every resident image. The 555.35 MiB total covers GPU image assets only. It excludes driver heaps, render targets, TAA history and shadow maps. With this client alone on the GPU, `nvidia-smi` reported 1,125 MiB in use on Xvfb and 1,188 MiB with the headless compositor.

| Group | Textures | Resident MiB | Share | Mip tails MiB |
|---|---:|---:|---:|---:|
| Forest flora and rocks | 54 | 180.00 | 32.4% | 45.00 |
| Outpost buildings and props | 21 | 112.00 | 20.2% | 28.00 |
| Terrain arrays | 3 | 96.00 | 17.3% | 24.00 |
| Creatures and mounts | 9 | 63.00 | 11.3% | 15.75 |
| Riders and farmers | 9 | 48.00 | 8.6% | 12.00 |
| HUD art | 42 | 20.73 | 3.7% | 0.00 |
| Ancestral gateway | 6 | 17.00 | 3.1% | 4.25 |
| Runtime images | 22 | 15.88 | 2.9% | 0.01 |
| Weapons, saddles and bags | 6 | 2.75 | 0.5% | 0.69 |
| Total | 172 | 555.35 | 100% | 129.70 |

The terrain already carried its 24.00 MiB of mip tails. The other 105.70 MiB are the new GLB mip tails and match the reported increase from 449.67 MiB. Forest models hold 45.00 MiB of it, the outpost kit 28.00 MiB, creatures 15.75 MiB and people 12.00 MiB. Fifty-four images are 1024² with 11 levels and total 288 MiB. Four are 2048² with 12 levels and total 85.33 MiB: the raptor skin color and normal maps and the stable and lodge color maps. A wandering animal entering the area of interest added three 1024² chains (16.00 MiB) in some runs.

The follow camera sits 13.5 m from the rider, where a 45° lens at 1080 rows resolves 97 pixels per metre. The table gives the median texel density of each color map on its mesh and the mip level that density selects, before foreshortening raises it further.

| Surface | Color map | Median texels per metre | Level at 13.5 m | Level at 3 m | Level at 1.2 m |
|---|---|---:|---:|---:|---:|
| Forest raptor skin | 2048² | 843 | 3.1 | 1.0 | 0.0 |
| Mount Stable | 2048² | 1,318 | 3.8 | 1.6 | 0.3 |
| Outpost lodge | 2048² | 1,494 | 3.9 | 1.8 | 0.5 |
| Rider skin | 1024² | 1,317 | 3.8 | 1.6 | 0.3 |
| Sword fern | 1024² | 1,570 | 4.0 | 1.9 | 0.5 |
| Tree bark | 1024² | 548 | 2.5 | 0.3 | 0.0 |
| Tree foliage | 1024² | 156 | 0.7 | 0.0 | 0.0 |

In third person the two finest levels of the raptor, building, rider and fern maps are never sampled. Those two levels hold 93.75% of each chain. First person, mounting and the stable portraits bring the camera within 1.2–3 m, where levels 0 and 1 are used. Tree foliage needs its full resolution at the follow distance. The resident maps are therefore sized for the close views, and the sampled level at play distance already comes from the baked chain. This change keeps every texture at its authored resolution.

## What the footage shows at the real frame rate

The comparison plays the base on Xvfb beside the candidate on the GPU-presented display, first in full view and then as native-pixel crops of the stable and the rider. Both use the same renderer and assets, so the differences come from how many frames TAA receives per second. The Xvfb pane ran at 29 FPS and the other at 130 FPS while being recorded.

On a fixed 1,020 × 440 crop, Laplacian variance at rest was 782.5 on the GPU-presented capture and 784.5 on Xvfb. During the mounted run it was 637.2 against 604.5, and during the walk 621.8 against 566.4. A second pair gave 619.3 against 587.7 and 612.9 against 569.6. The pale hatched trail behind the player ring, clear at 20 FPS, is faint at the real frame rate. The stable posts, sign and crate edges hold their lines through the run and the reversal, and no trail follows the raptor's tail.

Three defects remain visible. The whole image is softer while the camera moves than when it rests: the same crop loses about 19% of its Laplacian variance between rest and the mounted run. A faint ring-shaped ghost appears beside the player ring for a few frames after the dismount, when the ring jumps from the mount to the rider. Wind-driven grass tufts and fern tips flicker slightly at rest. The follow camera looks down at the roof, so this route does not show thatch against the sky.

## Reproduce

Build the two release binaries separately, then start the local authority and one private display. `sway` and `Xwayland` provide the GPU-presented output through the existing private-display script.

```sh
cargo build --release --locked -p tbg-world-client
cargo build --release --locked -p tbg-world-server
control=$(mktemp -d /tmp/tbg-staging.XXXXXXXX)/control && mkdir "$control"
TBG_STAGE_COORD=$control scripts/origins-frontier-fixture.sh target/release/tbg-world-server \
    content target/release/tbg-world-server /tmp/stable-fixture tunnel &
```

```sh
scripts/origins-private-display.py scripts/origins-stable-route.py \
    --client target/release/tbg-world-client --assets assets --control "$control" \
    --out /tmp/stable-gpu --no-record
```

```sh
Xvfb :197 -screen 0 1920x1080x24 -nolisten tcp &
DISPLAY=:197 scripts/origins-stable-route.py --client target/release/tbg-world-client \
    --assets assets --control "$control" --out /tmp/stable-xvfb --record-fps 30
```

Drop `--no-record` to capture `route.mp4` at 60 Hz. Add `--sample-thread 'Render thread'` and summarize the result with `scripts/origins-thread-sampler.py /tmp/stable-xvfb/stack-samples.json target/release/tbg-world-client`. Stop the authority with `touch "$control/stop"`. Each run prints its frame statistics, per-thread CPU and GPU clock, and writes `frames.json` with the `resident_images` list.

## Limits

These are Linux measurements on one laptop and one route, camera and lighting setup. The headless compositor is not the owner's physical 165 Hz panel, and a recorder was running for the published video. Windows and browser runs were not made, so this report makes no claim about those targets. The stack sampler reads return addresses heuristically and reports which subsystem a sample belongs to, not exact call chains. The sway binary on the reference host came from an unpacked package outside the system path.
