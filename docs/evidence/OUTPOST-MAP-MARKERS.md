# Outpost map marker positions on Linux

The native **1920 × 1080** gameplay captures show the same pixel positions for the local player, a second player and all five Outpost landmarks on both map scales. The four player icon crops were identical in every RGB channel.

| Map | Local and remote players | Landmark result | Independent world movement |
| --- | --- | --- | --- |
| Minimap, 202 × 202 px | Both offsets (0, 0) px | Farm, stable, lodge, forest gate and plaza each had offset (0, 0) px. The forest gate's time-driven opacity changed the highest color channel by four levels. | Three farmers and four capybaras occupied different world coordinates between captures. |
| Tactical map, 438 × 438 px | Both offsets (0, 0) px | All five offsets were (0, 0) px. The farm caption's 93 × 22 px interior was identical across both frames. | Three farmers and five capybaras occupied different world coordinates between captures. |

## Paired capture

The pre-change client had SHA-256 prefix `d0969aaf` and the candidate `2ef07f28` included the marker change `34397f20`. Both connected to the same private server and database, used the same PT-BR profile settings, Vulkan GPU, asset tree, authenticated avatar and stationary peer. The same physical window size was confirmed by X11 before both sets of screenshots. The peer observed positions and facing throughout each readback. The local avatar stayed at (600, 420) cm and the peer at (−700, 630) cm. The M key opened the tactical map in both ordinary clients.

The four private framebuffer captures remained in the same server timeline. The minimap images were sampled at ticks 424–436 and 598–608. The tactical map images were sampled at ticks 456–470 and 628–640. Autonomous actors continued walking. The charts contained 898 changed minimap pixels and 815 changed tactical-map pixels, including animal markers, workers and the gate pulse.

## Farm icon occlusion

Capybaras passed directly over the farm symbol. Template matching on the entire minimap crop followed an animal nine pixels away. To measure the farm separately, the comparison used 27 earlier native captures from inside the stable, where the view was clamped to a known map edge. Colors present in at least 18 of those frames defined the reference. A search within five pixels of the projected farm location used the remaining 19 opaque, high-contrast symbol pixels. The unique best match was (0, 0) for both builds, with seven matching pixels before and eleven after. The second-best translation matched only two pixels in each case. All 2,046 tactical farm caption pixels remained identical. The full-resolution captures also retain the existing overlap between the lodge and stable captions.

The durable Linux evidence is in `/data/tbg-origins-beta-builds/humanoid-refinement-evidence/verification/outpost-map/`. `before/` and `after/` contain the original four PNGs. `captures.json` contains the server observations and both binary hashes, `comparison.json` contains per-feature positions, and `farm-anchor.json` records the occlusion-aware search. The side-by-side sheet is `comparacao-dos-mapas.webp`. This capture covers the Outpost at the reference desktop UI scale. Windows and desktop-browser framebuffer correspondence remains pending.
