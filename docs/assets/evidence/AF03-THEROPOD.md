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
published GLB. Owner review of the visual direction, extreme-range
sampling, rigging and deformation are separate gates. No gameplay
definition references these static prototypes.
