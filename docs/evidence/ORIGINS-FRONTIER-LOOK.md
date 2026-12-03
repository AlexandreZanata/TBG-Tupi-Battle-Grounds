# Frontier look

![Plaza, Mount Stable and lodge before and after](media/frontier-look/outpost-before-after.jpg)

[Watch the Mount Stable route before and after](media/frontier-look/stable-route.mp4) · [Native-pixel crop of the stable](media/frontier-look/stable-native-pixels.jpg)

The world camera now grades and sharpens its image and shades contacts, and sunlit turf is green where it used to read as straw. The direction is a hand-painted fantasy world with modern lighting: saturated but natural color, visible depth where objects meet, and a crisp image while moving. Models, textures, animation and the HUD are unchanged.

## What changed

| Change | Value | Targets |
|---|---|---|
| Color grade | Post saturation 1.05, midtone contrast 1.04 | All |
| Contrast-adaptive sharpening | Strength 0.35, after antialiasing | All |
| Turf tint in the terrain shader | Sunlit grass × (0.80, 1.02, 0.78), 40% on cool patches to 100% on warm ones | All |
| Screen-space ambient occlusion | Medium quality, default radius | Renderers with compute passes and TAA |

Ambient occlusion affects only indirect light, so it deepens the space under roofs, between planks and inside canopies and leaves sunlit faces alone. A first grade at saturation 1.15 and contrast 1.08 turned the meadow neon and was rejected. The turf tint follows the terrain's existing warm-to-cool field, so the meadow keeps its drift between patches.

## Cost and what was dropped

Source `4fb660b1` is the base. Both builds ran the Mount Stable route at 1920 × 1080 on the GPU-presented private display, with an NVIDIA GeForce RTX 4060 Laptop GPU on driver 595.104.02 and Vulkan. Three passes of each were interleaved without a recorder on a quiet host, with about 3.5 of 16 cores busy.

| Build | Mean FPS | Frame p50 | Frame p95 | GPU passes | Render thread CPU per frame |
|---|---:|---:|---:|---:|---:|
| Base | 135.63, 139.15, 138.20 | 7.25, 6.95, 7.13 ms | 10.05, 9.85, 9.84 ms | 1.96, 2.08, 1.90 ms | 4.23, 4.16, 4.20 ms |
| Frontier look | 121.37, 124.48, 123.84 | 8.22, 7.93, 8.06 ms | 11.08, 10.80, 10.72 ms | 2.44, 2.44, 2.46 ms | 4.89, 4.80, 4.87 ms |

The look costs 10% of the frame rate here: 137.7 to 123.2 FPS on average, a median frame 0.96 ms longer. Ambient occlusion takes 0.43 ms of GPU time and sharpening 0.06 ms. The mean stays above 120 FPS on this route. The 95th percentile was already above the 8.33 ms that a stable 120 FPS needs and is now about 1 ms further from it.

The first version of this look also rendered in HDR with 8% bloom. One pass per variant on the same quiet host showed where the time went:

| Variant | Mean FPS | Frame p50 |
|---|---:|---:|
| No look | 136.07 and 134.77 | 7.14 and 7.37 ms |
| HDR only | 130.80 | 7.54 ms |
| HDR, grade, sharpening | 131.21 | 7.42 ms |
| … with bloom | 121.73 | 8.10 ms |
| … with ambient occlusion | 121.49 | 7.97 ms |
| … with bloom and ambient occlusion | 108.54 | 9.34 ms |
| … with 256 px bloom and low-quality occlusion | 108.89 | 9.35 ms |
| Grade, sharpening and occlusion without HDR | 121.64 | 8.08 ms |

Bloom and ambient occlusion each cost about 7% and HDR about 3%. Cheaper settings of either did not help, because the frame is bound by the render thread and each extra pass costs its encoding and submission, not its pixels. Bloom at 8% could not be told apart from no bloom in the daylight stills, so bloom and HDR were removed. Ambient occlusion stayed because it is the change that adds visible depth. Resident image descriptors are unchanged at 555.35 MiB because no texture changed.

Sharpening now shows in the measure used by the earlier reports. Laplacian variance of the reference crop rose from 782 to 983 at rest and from 624 to 768 in the mounted run, so the moving image is about as crisp as the old one was at rest. It still drops by about a fifth between rest and motion.

## What it shows and what it does not

The plaza and the stable approach lose the straw cast. The lodge meadow was already green and changes little. The interior of the stable separates from its sunlit front, and posts, the sign, the barrel and crate edges are crisper. The stills come from one rider position per view and are not pixel-aligned: the rider stops within about 20 cm of the same cell.

The grade, sharpening and turf tint are shared code for every target. Ambient occlusion needs compute passes, which WebGL2 lacks, so the browser renders without it. That difference needs the owner's approval under the visual correspondence rule. Windows and browser captures were not made. The look is a proposal for the owner's sign-off, not a measured match to any other game.

Still open from the earlier reports: a faint ring ghost follows the dismount, and grass tufts flicker slightly in the wind. Terrain detail, foliage density, water and character models are untouched by this pass.

## Reproduce

Run the base and this branch on the route with `scripts/origins-stable-route.py` from the frame-cost change, on a private display:

```sh
scripts/origins-private-display.py scripts/origins-stable-route.py \
    --client target/release/tbg-world-client --assets assets --control "$control" \
    --out /tmp/look --no-record
```

The stills are the game window after five seconds at rest at (140, 180), (1390, −1060) and (−1250, −1040) cm, the second one in first person.
