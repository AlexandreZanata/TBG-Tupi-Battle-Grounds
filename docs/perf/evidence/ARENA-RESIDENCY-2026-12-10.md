# Arena scenery residency

The corrected renderer at `0eb89f2e` was the control. The first trial pruned cached
static model and foliage handles whenever the client replaced its dressed scene.
Both binaries used the verified `0.9.6.4.1` data and dedicated authority, catalog
36, High, and the same 1280 × 720 window. A disposable local database seeded the
same coordinates and revealed atlas. The client followed a real atlas order and
the server persisted the expected region. The Xvfb runs were used for resource
measurements and functional checks. Frame-duration comparisons use the native
GPU-presented lab.

## Arena arrival

`nvidia-smi pmon` sampled the framebuffer allocation of the game process after a
12-second settlement window. Both versions rendered 3,259 placements, 5,609
meshes and 449 canopy groups in the arena. Allocation units and the amount of
memory reserved in the city varied between runs.

| Order | City (MiB) | Arena (MiB) |
| --- | ---: | ---: |
| A1, retained cache | 2626 | 3394 |
| B1, scene pruning | 2882 | 2882 |
| B2, scene pruning | 2882 | 2882 |
| A2, retained cache | 2882 | 3138 |

The matched city round trip ended at 3,394 MiB for A and 2,882 MiB for B. The
CPU scenery settlement on the return took approximately 1.2 s longer relative
to arrival than the control, using each outbound arrival as its timing anchor.
The player returned using ordinary walking input through the portal.

## Frozen Desert control

Both clients used 2,626 MiB in the city and 2,882 MiB in the desert and after
return. In that comparison, the broad pruning variant added about 2.7 s to
relative CPU settlement on return. The shipping change applies the pruning
only when a world replacement involves an authored arena. Shared models and
their foliage materials keep their existing handles. Real road crossings reuse
the warmed scenery root, including both sides of each crossing.
