# Forest surface residency on Linux

The native GLB loader shares a texture across LODs of the same authored tree only when the full mip data, image format, layout, and sampler match. The three families are `forest_cecropia_a`, `forest_tree_a`, and `forest_tree_b`. Each tree has a 24 MiB comparison budget independent of the City kit. Weak handles allow the renderer to unload a texture when its materials release it.

## Native comparison

The same Linux release binary alternated comparison disabled, enabled, enabled, and disabled on the Intel Vulkan adapter in Outer Forest at 1280 × 720, Medium. The authority and database were disposable. The scene, camera, and clear weather configuration matched. Results in MiB use the sizes of prepared image descriptors.

| Capture | Prepared image bytes (MiB) | Original tree image handles | Peak process RSS (MiB) | Time to ready (s) |
| --- | ---: | ---: | ---: | ---: |
| A1 | 1,706.08 | 54 | 3,552 | 21.06 |
| B1 | 1,556.74 | 0 | 3,727 | 21.58 |
| B2 | 1,562.08 | 0 | 3,642 | 7.85 |
| A2 | 1,703.41 | 54 | 3,531 | 17.98 |

The four cross-comparisons saved 141.33–149.33 MiB of prepared image descriptors. RSS peaked higher with sharing enabled. The comparison copies and loading overlap contribute to CPU memory use. Frame-time and readiness results varied under concurrent host load. A separate NVIDIA control ran out of VRAM during asset upload under higher concurrent card usage.

The visual comparison used the Intel Vulkan adapter in Low at 1280 × 720, with the game camera frozen in the same place. In the first A/B pair, the tree-root and canopy-shadow crop and a separate trail crop had exact pixel equality. The second control differed by the same amounts from the first control and from the sharing capture. These crops exclude the rider, UI, and changing event notices.

## Profile changes during asset loading

The sampler uses the current preset for world images arriving from the loader. When the GPU upload budget delays a texture across a second profile change, its sampler is restored before materials bind the prepared texture. The original texture data already queued for upload stays with the render asset.

The two regression tests cover image registration after a profile change and render-queue descriptor tracking over a preset transition. A real Linux Intel Vulkan session logged pending uploads during entry, then exercised Ultra, Low, and Ultra through the settings UI. The renderer acknowledged both profile changes, and the normal HUD was visible after closing Settings.
