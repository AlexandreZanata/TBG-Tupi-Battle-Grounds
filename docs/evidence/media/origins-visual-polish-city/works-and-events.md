# Explorer City production yards and event center

The [paired Blender render](works-and-events-blender.jpg) and
[Linux Asset Lab capture](works-and-events-asset-lab.jpg) show the
existing service buildings beside their candidates with matched cameras. The Frontier Tannery has a patinated reservoir, a branched
feed and valve handles behind the original vats. The Fiber Workshop adds a
bronze rope capstan and a striped sample above the loom entrance. A
copper signal line connects the new public announcement board to the
World Event Center's western obelisk. The existing eastern attendant
table remains the service point.

The three recipes use their original environment atlas and LOD
resolutions. Each capture and published GLB uses one mesh primitive and
one material. Sites, collision shapes, routes and counters continue to
use the existing region content. The signs depict the workshop trades,
and the service names continue to come from the existing localized
interface.

| Asset | Reference triangles LOD0 / LOD1 / LOD2 | Candidate triangles LOD0 / LOD1 / LOD2 | Additional GLB bytes |
| --- | --- | --- | ---: |
| Frontier Tannery | 3,568 / 2,628 / 1,330 | 4,136 / 2,984 / 1,456 | 80,272 |
| Fiber Workshop | 4,082 / 2,498 / 1,702 | 4,306 / 2,698 / 1,814 | 46,996 |
| World Event Center | 1,324 / 888 / 734 | 1,634 / 1,102 / 860 | 58,768 |

The Asset Factory accepted the three LODs of each model. The largest
bounding-face displacement across the nine exports was 1.87 mm at the
Fiber Workshop. The GLB delta is 186,036 bytes before world mip generation.
Blender 4.5.17 used the Asset Factory perspective preset at 512 × 512
and 24 samples. Both sides use a fixed center at (0, 0, 2.1) and a radius
of 4.4 m. The Asset Lab comparison ran on Linux with Mesa llvmpipe in an isolated Xvfb session. It supports visual
inspection. Windows, gameplay traversal and GPU frame timing remain
pending.

```sh
OPENBLAS_NUM_THREADS=2 OMP_NUM_THREADS=2 flock /tmp/tbg-blender.lock \
  python3 tools/assets/cli.py build --force \
  city_frontier_tannery_a city_fiber_workshop_a city_world_event_center_a
python3 -S tools/assets/cli.py validate \
  city_frontier_tannery_a city_fiber_workshop_a city_world_event_center_a
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json LP_NUM_THREADS=3 \
  xvfb-run -a -s '-screen 0 1280x720x24' "$client" \
  --asset-lab --asset-root "$assets" --asset "$model" --camera-distance 9.5 \
  --camera-target 0,1.60,0 --camera-yaw -0.40 --camera-pitch 0.25 \
  --no-panel --capture-after 5 --capture "$output"
```
