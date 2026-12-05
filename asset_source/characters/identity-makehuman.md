# Living Identity MakeHuman source

`identity-makehuman.npz` holds only the CC0 MakeHuman data the `identity_human` shape targets use
(ADR-0044, ART-016-I06). It was written by
`tools/assets/generators/identity/prepare_makehuman.py` from the MPFB 2.0.17 data folder
(`makehumancommunity/mpfb2`, tag `v2.0.17`, `src/mpfb/data`, release tarball sha256
`92409ef66fa1108fa13a9b842048e0568a5a7dec5983cc5ccb728e0696195bbe`), the same release the
anatomical head (`anatomical-head.npz`) comes from. MakeHuman base mesh and targets are CC0-1.0.

Contents, in hm08 decimetre units:

- `body_points`, `body_index`, `body_faces`: the `body` group of `3dobjs/base.obj` (hm08).
- `joint_names`, `joints`: 31 joint centres (mean of the `joint-*` helper groups), used as
  correspondence landmarks.
- `body__<name>__index` / `__delta`: sparse body targets from `targets/`: the young male
  average-muscle weight and muscle macros (`macrodetails/universal-male-young-*`), torso, stomach,
  buttocks, neck, arm and leg measure and muscle/fat targets (`incr` and `decr`).
- `face__<name>` / `eye__<name>`: nose, chin, cheek, eyebrow, eye, mouth, forehead, head, neck and
  ear targets from `targets/`, carried onto every vertex of `anatomical-head-runtime.npz` by its
  closest point on the hm08 head (largest gap 0.008 dm), and the mean shift of each eye helper.

The npz sha256 is `5e307accb587f8b75cb4f3d7532c6b10e2975acadd6768ecfdddf96be1eae471`. Rebuild it
with `python3 prepare_makehuman.py <MPFB 2.0.17 src/mpfb/data> asset_source/characters`.
