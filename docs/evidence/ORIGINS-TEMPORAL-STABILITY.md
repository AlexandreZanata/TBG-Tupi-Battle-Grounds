# Mount Stable in motion

[Watch the side-by-side ride](media/stable-motion-060.mp4) · [Material measurements and reproduction](ORIGINS-STABLE-MATERIALS.md)

We recorded a private Linux release client at 1920 × 1080 with native Vulkan on an NVIDIA GeForce RTX 4060 Laptop GPU. A virtual X display kept the game off the physical screen. A real local authority supplied three separately provisioned riders. Each started within 40 cm of the others, on the same mount, facing the Mount Stable. The same inputs held still, moved laterally while mounted, reversed, stopped, dismounted and walked. The 10.5-second videos are sampled at 30 Hz. Simulation tick alignment, poses, notifications and wildlife can differ.

| 14-second capture at native resolution | Mean FPS | Frame time p95 | Resident image descriptors | World-camera AA |
|---|---:|---:|---:|---|
| Previous render, original models (0cdeebde) | 20.15 | 59.70 ms | 449.67 MiB | Bevy default 4× MSAA |
| New renderer and mip chains, original art | 22.09 | 49.84 ms | 555.35 MiB | Bevy TAA |
| New renderer and finished materials | 20.29 | 59.36 ms | 555.35 MiB | Bevy TAA |

These are three single passes with live screen capture and VSync off. They ran on a software X display, whose presentation and recorder account for most of each frame. [The frame-cost measurement](ORIGINS-STABLE-FRAME-COST.md) separates those costs and reports the same route on a GPU-presented private display. The final pass took 14.04 seconds for 285 frames. The small difference in average FPS between the original and final passes does not establish a speedup. The image descriptor total rose by 105.69 MiB. It covers GPU image assets only. Driver heaps, temporal-history render targets and other private allocations are outside this counter. The cost of individual changes cannot be inferred from the combined passes.

## Surface filtering

The baseline loaded embedded GLB PNGs into single-level images, while the existing terrain already used full mip chains. A mip sampler could not select a smaller surface level. The offline bake produces 233 role-specific chains shared across 71 GLBs, with 69 packed tails totalling 73,198,671 bytes on disk. The registry keeps its existing model identities. The source image supplies level zero. Medium, High and Ultra select up to 4×, 8× and 16× anisotropy, with linear minification, magnification and mip filtering. The glTF wrapping modes are retained.

The native profiler saw a 2048² stable base color and raptor skin with 12 levels, 1024² stable and farmer normals with 11, and a 512² tree LOD normal with 10. It recorded 54 representative filtered image descriptors. The terrain retained its 11-level 1024² arrays. The HUD keeps its own samplers.

## Motion and remaining scope

The native camera uses the Bevy TAA depth and motion passes, neutral mip bias and a history reset on camera cuts. Foliage uses the same animated vertex position in color, depth and shadow passes, and the previous wind phase for velocity. The follow camera samples the interpolated actor. The building and skin probes separately measure high-frequency shading response under fixed lighting. The strongest measured material change is thatch at the stable. Its sampling error fell 86.6%. The three dry raptor skins improved by 49–52%, with the original geometry, animation and eye textures preserved.

The recorded route covers one location, camera and lighting setup. It does not establish universal freedom from ghosting, shadow shimmer or LOD popping. The final GPU log selected native-resolution TAA and reported no shader errors. The WebGL2 compatibility path selects FXAA. Windows and browser motion captures remain pending.

The Asset Factory validates the generated GLBs. The standalone integrity check verifies source and mip-tail hashes, including the final art, with `python3 -S tools/assets/world_surfaces/bake.py --check`.

The final detail view shows a marked change at the eaves. The dense alternating bands along the old roof edge give way to a quieter silhouette. The stable sign and support posts remain distinct, while individual roof fibres read softer at this distance. The video includes the original route followed by a native-pixel detail view. Differing actor poses preclude a pixel-aligned comparison of trail length on the rider.
