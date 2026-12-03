# Frontier look

![Plaza, Mount Stable and lodge before and after](media/frontier-look/outpost-before-after.jpg)

[Watch the Mount Stable route before and after](media/frontier-look/stable-route.mp4) · [Native-pixel crop of the stable](media/frontier-look/stable-native-pixels.jpg)

The world camera now grades, glows, sharpens and shades contacts, and sunlit turf is green where it used to read as straw. The reference for the direction is a hand-painted fantasy world with modern lighting: saturated but natural color, visible depth where objects meet, and a crisp image while moving. Models, textures, animation and the HUD are unchanged.

## What changed

| Change | Value | Targets |
|---|---|---|
| HDR camera with one LUT-free ACES tonemap | Linear light until the tonemap pass | All |
| Color grade | Post saturation 1.05, midtone contrast 1.04 | All |
| Bloom | 8% energy-conserving scatter, no threshold | All |
| Contrast-adaptive sharpening | Strength 0.35, after antialiasing | All |
| Turf tint in the terrain shader | Sunlit grass × (0.80, 1.02, 0.78), 40% on cool patches to 100% on warm ones | All |
| Screen-space ambient occlusion | Medium quality, default radius | Renderers with compute passes and TAA |

HDR alone reproduces the previous image: at the stable the mean color of a fixed region moved by about 1 of 255 levels. Ambient occlusion affects only indirect light, so it deepens the space under roofs, between planks and inside canopies and leaves sunlit faces alone. A first grade at saturation 1.15 and contrast 1.08 turned the meadow neon and was rejected. The turf tint follows the terrain's existing warm-to-cool field, so the meadow keeps its drift between patches.

## Cost

Source `4fb660b1` is the base. Both builds ran the Mount Stable route at 1920 × 1080 on the GPU-presented private display, with an NVIDIA GeForce RTX 4060 Laptop GPU on driver 595.104.02 and Vulkan.

| Build | Mean FPS | Frame p50 | Frame p95 | GPU passes | Render thread CPU per frame |
|---|---:|---:|---:|---:|---:|
| Base | 94.63, 98.17, 86.39 | 9.73, 9.41, 10.68 ms | 16.41, 15.40, 17.96 ms | 2.77, 2.74, 2.71 ms | 5.02, 4.98, 5.45 ms |
| Frontier look | 83.51, 85.07, 82.46 | 11.05, 10.87, 11.24 ms | 18.24, 18.44, 18.12 ms | 3.61, 3.30, 3.36 ms | 5.82, 5.78, 6.12 ms |

Three passes of each build were interleaved without a recorder. Another project's jobs kept about 12 of the host's 16 cores busy throughout and held GPU memory, so every figure is slower than on a quiet machine: the base ran this route at 144–159 FPS earlier that day. The comparison between the two builds is the result, not the absolute numbers.

The look costs 0.69 ms of GPU time and 0.76 ms of render-thread CPU per frame. Mean FPS fell from 93.1 to 83.7, about 10%, and the median frame grew from 9.94 to 11.05 ms. The new passes are ambient occlusion at 0.54–0.61 ms, bloom at 0.26–0.28 ms, the tonemap at 0.10–0.11 ms and sharpening at 0.08–0.09 ms. The opaque pass itself fell from 1.71–1.77 to 1.36–1.49 ms, most likely because tonemapping left its shader. Bloom also encodes the most render passes, so it is the first thing to drop if the frame budget needs the time back. Resident image descriptors stay at 555.35 MiB because no texture changed. A run on a quiet host and on the physical display is still needed against the 120 FPS target.

Laplacian variance of the reference crop stayed within 2% of the base at rest and in motion (775 against 790 at rest, 627 against 621 in the mounted run), so the softness in motion reported earlier is not solved by the sharpening pass.

## What it shows and what it does not

The plaza and the stable approach lose the straw cast. The lodge meadow was already green and changes little. Posts, the sign, the barrel and crate edges read slightly crisper to the eye at native pixels, although the sharpness measure above did not move, and the interior of the stable separates from its sunlit front. The stills come from one rider position per view and are not pixel-aligned: the rider stops within about 20 cm of the same cell.

The grade, bloom, sharpening and turf tint are shared code for every target. Ambient occlusion needs compute passes, which WebGL2 lacks, so the browser renders without it. That difference needs the owner's approval under the visual correspondence rule. Windows and browser captures were not made. The look is a proposal for the owner's sign-off, not a measured match to any other game.

Still open from the earlier reports: the image is softer in motion than at rest, a faint ring ghost follows the dismount, and grass tufts flicker slightly in the wind. Terrain detail, foliage density, water and character models are untouched by this pass.

## Reproduce

Run the base and this branch on the route with `scripts/origins-stable-route.py` from the frame-cost change, on a private display:

```sh
scripts/origins-private-display.py scripts/origins-stable-route.py \
    --client target/release/tbg-world-client --assets assets --control "$control" \
    --out /tmp/look --no-record
```

The stills are the game window after five seconds at rest at (140, 180), (1390, −1060) and (−1250, −1040) cm, the second one in first person.
