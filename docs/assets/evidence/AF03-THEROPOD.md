# AF03 evidence for the light theropod family

Blender 4.5.17 LTS generated three resident GLBs from one template:
`raptor_forest`, `raptor_agile` and `raptor_robust`. Independent
validation accepted each closed, grounded asset under ART-002, ART-003,
ART-009 and ART-011. They each contain 5,280 exported vertices,
2,176 triangles, one primitive and one embedded base color texture.

The three share the signature
`ac68777bc5925b7d1528a11e421fac750a6d43bb3ab5e242e6bd77bc32630367`.
It covers welded connectivity and quantized UV triangle placement. UV
interiors are disjoint. The focused Python suite passed 27 checks,
including a valid diagonal seam and a rejected overlapping UV pair.
A forced local rebuild reproduced the SHA-256 of each published GLB.

```sh
python3 tools/assets/cli.py build raptor_forest raptor_agile raptor_robust
python3 tools/assets/cli.py validate raptor_forest raptor_agile raptor_robust
for asset in raptor_forest raptor_agile raptor_robust; do
  python3 tools/assets/cli.py preview "$asset"
done
PYTHONPATH=tools/assets python3 -m unittest discover -s tools/assets/tests -p 'test_[grt]*.py'
```

Real orthographic and perspective Blender renders showed the long tail,
forward-facing head, upright lower legs and separated forelimbs. The
three variants differ in their proportions and palette. The first
wireframe export view showed spikes at acute claw and tail tips because
of the visualization modifier. The corrected fixed-width preview rendered all three with clean tips. The published GLB geometry is independent of this
preview modifier.

Preview files and logs are local under
`.local/asset-factory/previews/<asset-id>/`. Each preview reads the exact
published GLB. Two temporary GLBs with all anatomy factors at their minimum or maximum
validated at 0.8 m and 2.6 m with the same signature. The test left the
registry at revision 16. Owner review of the visual direction, rigging
and deformation are separate gates. No gameplay
definition references these static prototypes.

## Asset Lab loading

The native reference build opened the same registry on Linux under Xvfb
and Vulkan at 1280 × 720. The three selections reached `Ready`. The
observed world contained six subject entities, 2,176 indexed triangles
and one material per model. With a six-second settle interval, the
forest variant rendered its baked color and rigid detail shells in Bevy.
The first shorter capture ran before the rendering pipelines settled.
Measurement starts on subject creation, can include cached loads and
ends as soon as the loaded scene resolves. Render timing samples from
this development run remain operational observations.

The final sidebar leaves the entire model visible. Captures rendered
all three palette and proportion variants using Vulkan on the NVIDIA
GeForce RTX 4060 Laptop GPU, driver 595.104.02. The six-second settled
capture showed each textured model with its independent scene counts.
The static wireframe is visible on the forest variant after allowing
14 seconds for the extra gizmo pipeline to settle. The six-second
wireframe capture showed the grid and panel before the model pipeline.
Both observations are retained locally. They describe first-start
capture behavior on this host.

| Variant | State | Ready time | Observed triangles | Observed materials |
| --- | --- | ---: | ---: | ---: |
| Agile | Ready | 155 ms | 2,176 | 1 |
| Forest | Ready | 1,908 ms | 2,176 | 1 |
| Robust | Ready | 1,005 ms | 2,176 | 1 |

```sh
WGPU_BACKEND=vulkan xvfb-run -a -s '-screen 0 1280x720x24'   /data/tbg-origins-af-target/debug/tbg-world-client --asset-lab   --asset raptor_forest --wireframe --capture /tmp/origins-wire.png   --report /tmp/origins-wire.json --capture-after 14
```

The runtime observations count loaded scene geometry and distinct
materials. Renderer draw submissions, GPU resident bytes and steady
release frame timing have separate measurement gates.
