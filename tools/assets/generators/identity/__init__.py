"""Living Identity canonical human `identity_human` (ADR-0047, ART-016).

The neutral survivor is built once and never remeshed per look: LOD 0 keeps the nine expression morphs,
LOD 1 is the distant tier, `mask.png` tints the neutral atlas, `layers.png` holds the overlay masks and
`identity.bin` the sparse shape targets and module anchors that the client bakes per look.

Submodules that need Blender (`publish`, `canonical`, `targets`, `modules`) are imported by name; the
sidecar and GLB readers (`sidecar`, `glb_arrays`) also work in plain Python for the validators.
"""
