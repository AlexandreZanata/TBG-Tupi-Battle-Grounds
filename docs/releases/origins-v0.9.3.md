# TBG Origins 0.9.3 — Anatomical Locomotion Polish

Refinamento anatômico da locomoção dos dinossauros e animais, com articulações mais naturais, melhor integração das coxas ao corpo e redução de movimentos laterais artificiais durante a caminhada.

Creature hip, thigh, shoulder, and limb articulation has been refined across all 43 affected dinosaur, mount, and wildlife models (PR #181):

- **Anatomical two-bone limb bend planes:** Added a shared pure-Python limb IK solver (`limb_ik.py`) that orthogonalizes each knee and elbow pole against the rest limb chord, strips locomotion pelvic yaw while preserving body pitch/roll for death and rearing clips, and bounds lateral limb flare for parasagittal and semi-erect creatures while preserving naturally sprawled species (`bauruemys`, `fauna_yabeinosaurus_a`, `fauna_callobatrachus_a`).
- **Smoother hip-to-pelvis skinning:** Replaced sharp thigh-root weight cliffs and inner-groin creases on `raptor_forest*` with smooth cubic gluteal/ilium/caudofemoralis falloffs strictly below and behind the saddle (`saddle_max_thigh == 0.0`), and widened the shared limb-root cross-family blend in `sculpt/skinning.py`.
- **Stabilized runtime ground-sync IK:** Orthogonalized ankle and wrist pole hints in `tbg-world-client` against the current animated chord with a sagittal fallback near full extension so ground contact adjustments never snap limbs sideways.
- **Zero gameplay or contact regressions:** Movement speeds, stride lengths, foot planting heights (`contacts.rs`), rider seating, saddle fit, combat, and collisions remain identical to 0.9.2.

This release keeps world protocol 1.28, catalog revision 24, and server schema 13, while updating the asset registry to revision 818 with rebuilt creature assets and world surface mip chains. The Linux client is the visual reference; Windows builds are packaged by CI with visual verification pending.

[Game and downloads](https://tupibg.com/)
