# Creature Lab — Expansion 01 status

Experimental, isolated from production: GLBs under
`assets/creature_lab/creatures/<id>/`, registry at
`assets/creature_lab/registry.json`, recipes at
`asset_source/creature_lab/<id>.json`, gameplay proposals in
[GAMEPLAY-PROPOSALS.json](GAMEPLAY-PROPOSALS.json) (proposed, unapproved).
On this branch the production catalogue (`assets/registry.json`) is untouched,
which `tools/assets/tests/test_creature_lab.py` checks.

Branch: `phase/creature-lab-expansion-01` (committed and pushed on 2026-12-09 at the owner's
request; the finishing pass of the seventeen pending species followed the same day). Thirty
species are specified: the twenty of the first pass, all respecified after a
fact check, plus ten new ones. **All thirty are now finished** (rebuilt from their
final spec and inspected by the author; the thirteen first finished ones and the seventeen that
were pending until the owner asked on 2026-12-09 to finish them). One open cosmetic limit:
*Tupandactylus* has a short dark crease on the sail.

The game integration is a separate, owner-requested stage on its own branch (`phase/origins-creature-expansion`, worktree
`/home/iiii/tbg-worktrees/origins-creature-expansion`, based on `origin/main`),
recorded there as ADR-0071. It publishes the thirty species through the Asset Factory
(`visual_review: pending` for each); this branch stays the isolated lab.

> **On `main`** this directory carries only the notes (this file, [SPECIES.md](SPECIES.md) and
> [GAMEPLAY-PROPOSALS.json](GAMEPLAY-PROPOSALS.json)). The lab's `build.py` and `evidence.py`, its recipes
> under `asset_source/creature_lab/` and the evidence renders live on the branch
> `phase/creature-lab-expansion-01`; the species themselves publish through the Asset Factory
> ([ADR-0071](../decisions/ADR-0071-creature-lab-expansion.md)).

## How to use the lab

```sh
# Build / validate / register one species, a lot, or all thirty:
python3 tools/assets/generators/creature_lab/build.py unenlagia [--force]
python3 tools/assets/generators/creature_lab/build.py lot1
python3 tools/assets/generators/creature_lab/build.py all

# Evidence renders for one species (front/side/back/perspective/head close-up,
# animation poses, human + raptor + species scale lineup, LOD side-by-side)
# into docs/creature_lab/evidence/<species>/:
python3 tools/assets/generators/creature_lab/evidence.py unenlagia

# Interactive Asset Lab over the experimental registry (orbit/zoom, arrows =
# animation, K skeleton, V wireframe, L LOD, I instances, F12 capture):
cargo run -p tbg-world-client -- --asset-lab --creature-lab --asset unenlagia
```

`build.py <species>` validates every species of the lab, so it exits 1 while
any other species is unbuilt or failing; the per-species line it prints
(`<species>: passed`) is the result for the one that was built.

Species references (documented vs artistic): [SPECIES.md](SPECIES.md).

## Per-species state

Numbers are read from `assets/creature_lab/registry.json` and
`assets/creature_lab/validation-report.json` of this working tree. The ART-010
creature budget is 10000 / 5000 / 2000 triangles. "Target length" is the
adopted snout-to-tail length of [SPECIES.md](SPECIES.md); "measured" is the
LOD0 bounding box along the facing axis, which also counts tusks, sabres and
crests that reach past the snout. `visual_review` stays `pending` for every
entry until the owner approves the renders.

| # | Species | Lot | Validator | Tris LOD0 / 1 / 2 | LOD0 bytes | Target length | Measured LOD0 length | Clips | Materials | visual_review |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | unenlagia | 1 | passed | 7000 / 2998 / 1098 | 3,983,804 | 2.50 m | 2.53 m | 11 | 1 | pending |
| 2 | noasaurus | 1 | passed | 6996 / 2998 / 1100 | 2,530,200 | 1.85 m | 1.84 m | 10 | 1 | pending |
| 3 | herrerasaurus | 1 | passed | 6998 / 2998 / 1098 | 3,896,796 | 4.50 m | 4.50 m | 10 | 1 | pending |
| 4 | chilesaurus | 1 | passed | 7000 / 3000 / 1100 | 3,770,816 | 3.30 m | 3.30 m | 9 | 1 | pending |
| 5 | talenkauen | 1 | passed | 6992 / 2998 / 1100 | 3,522,472 | 4.00 m | 3.99 m | 10 | 1 | pending |
| 6 | skorpiovenator | 2 | passed | 6996 / 3000 / 1100 | 3,810,420 | 6.00 m | 6.03 m | 14 | 1 | pending |
| 7 | maip | 2 | passed | 6998 / 3000 / 1098 | 3,977,424 | 9.50 m | 9.50 m | 13 | 1 | pending |
| 8 | amargasaurus | 2 | passed | 6984 / 2998 / 1098 | 3,518,580 | 9.80 m | 9.50 m | 10 | 1 | pending |
| 9 | saltasaurus | 2 | passed | 7000 / 3000 / 1100 | 3,797,224 | 8.00 m | 7.98 m | 10 | 1 | pending |
| 10 | brachytrachelopan | 2 | passed | 6998 / 2998 / 1100 | 3,771,832 | 9.90 m | 9.90 m | 9 | 1 | pending |
| 11 | smilodon_populator | 3 | passed | 6998 / 2998 / 1098 | 2,449,120 | 2.00 m | 2.05 m | 13 | 1 | pending |
| 12 | thylacosmilus | 3 | passed | 6996 / 2998 / 1100 | 1,992,748 | 1.55 m | 1.57 m | 11 | 1 | pending |
| 13 | macrauchenia | 3 | passed | 7000 / 2998 / 1100 | 2,317,680 | 2.55 m | 2.74 m | 9 | 1 | pending |
| 14 | glyptodon | 3 | passed | 6998 / 2998 / 1100 | 4,026,948 | 3.30 m | 3.40 m | 9 | 1 | pending |
| 15 | doedicurus | 3 | passed | 7000 / 3000 / 1098 | 3,951,840 | 3.20 m | 3.52 m | 10 | 1 | pending |
| 16 | purussaurus | 4 | passed | 7000 / 3000 / 1098 | 3,887,744 | 10.00 m | 10.00 m | 10 | 1 | pending |
| 17 | stupendemys | 4 | passed | 7000 / 2998 / 1100 | 3,576,376 | 3.30 m | 3.32 m | 9 | 1 | pending |
| 18 | tupandactylus | 4 | passed | 6998 / 2998 / 1100 | 3,182,676 | 0.95 m | 1.20 m | 9 | 1 | pending |
| 19 | protypotherium | 4 | passed | 7000 / 3000 / 1098 | 2,467,468 | 0.80 m | 0.81 m | 9 | 1 | pending |
| 20 | borhyaena | 4 | passed | 6998 / 2998 / 1098 | 2,426,292 | 1.65 m | 1.67 m | 11 | 1 | pending |
| 21 | notiomastodon | 5 (new) | passed | 7000 / 2998 / 1100 | 2,350,208 | 3.50 m | 5.13 m | 12 | 1 | pending |
| 22 | arctotherium | 5 (new) | passed | 6998 / 3000 / 1100 | 2,139,436 | 2.60 m | 2.95 m | 13 | 1 | pending |
| 23 | hippidion | 5 (new) | passed | 7000 / 3000 / 1098 | 2,615,996 | 2.30 m | 2.42 m | 9 | 1 | pending |
| 24 | protocyon | 5 (new) | passed | 6996 / 2998 / 1098 | 2,417,636 | 1.30 m | 1.34 m | 11 | 1 | pending |
| 25 | giganotosaurus | 5 (new) | passed | 6998 / 3000 / 1100 | 3,840,528 | 12.40 m | 12.45 m | 13 | 1 | pending |
| 26 | ubirajara | 6 (new) | passed | 6970 / 2988 / 1096 | 3,353,912 | 1.00 m | 1.00 m | 9 | 1 | pending |
| 27 | prestosuchus | 6 (new) | passed | 7000 / 3000 / 1098 | 3,975,904 | 6.00 m | 6.03 m | 11 | 1 | pending |
| 28 | dinodontosaurus | 6 (new) | passed | 7000 / 2998 / 1098 | 2,400,804 | 1.80 m | 1.85 m | 10 | - | pending |
| 29 | prionosuchus | 6 (new) | passed | 6998 / 2998 / 1098 | 2,402,888 | 5.60 m | 5.61 m | 10 | - | pending |
| 30 | pampaphoneus | 6 (new) | passed | 7000 / 2998 / 1098 | 2,470,516 | 3.10 m | 3.11 m | 11 | - | pending |

## Review 2026-12-09: defect, fix, re-inspection

The thirteen finished species were rebuilt with `build.py <species> --force`
and their evidence regenerated with `evidence.py <species>` after their last
spec change; the last column is what those renders show (side, perspective,
head close-up and walk pose inspected by the author), not an approval. 

| Species | Defect | Fix | Re-inspection of the rebuilt evidence |
|---|---|---|---|
| unenlagia | First pass not at life size; generic dromaeosaur head and arms. | Respecified at 2.5 m: long narrow snout after *Buitreraptor*, folded bird-like arms, plumage, sickle claw. | Good: slender long-snouted paravian; eye visible. |
| noasaurus | Heavy abelisaurid-style head and build; the large claw sat on the foot. | Gracile noasaurid with a long neck and small skull; the enlarged claw is on the hand. | Good: gracile noasaurid with a long neck and small skull; the hooked claw now shows on the hand (hand and claw thickened so it survives the mesh resolution); eye visible. |
| herrerasaurus | Proportions not at life size; short skull. | Long narrow skull, forelimb under half the hindlimb, stiff long tail, 4.5 m. | Good at 4.50 m: long narrow skull, forelimb under half the hindlimb, stiff tail; eye visible. Two builds failed on a non-manifold LOD2 edge; `hip_dorsal` 0.15 to 0.14 fixed it. |
| chilesaurus | Read as a beaked predator. | No beak, small skull, deep gut, robust two-fingered arms, broad four-toed feet. | Good: no beak, small blunt skull, deep gut, claws on the robust arms, broad four-toed feet; eye with iris visible. |
| talenkauen | Built as a quadruped with a large iguanodont head. | Bipedal elasmarian: small head, long neck, slender forelimbs. | Good: bipedal elasmarian with a small head, long neck and slender arms; the three old validator findings are gone; eye visible. |
| skorpiovenator | Horned head. | No horns: short, deep, blunt skull with an inflated rugose brow and a hummocky nasal roof; flank feature scales. | Good: the slit-pupil eye now shows under the inflated brow (opt-in `eye_surface` hook); blunt, deep, hornless skull. |
| maip | Grey armless form. | Megaraptoran: long light snout, robust arms with large hand claws, deep rib cage, banded hide. | Good: a short low ridge that follows the snout replaces the forehead blade; arms folded instead of hanging to the knees; eye visible. |
| amargasaurus | Deep-bellied trunk on slender legs; spines read as a single row. | Columnar limbs, shallower trunk, paired neck spines from the skull to the shoulders, bowed backward. | Good: paired spines read in side and perspective; eye visible. |
| saltasaurus | Deep-bellied trunk on slender legs; plain back. | Columnar limbs, very wide barrel, short neck, rows of keeled osteoderms. | Good: wide-barrelled small titanosaur with osteoderm dapples; eye visible. |
| brachytrachelopan | Deep-bellied trunk on slender legs; neck too long. | Columnar limbs, the short neck of the genus, low forward-leaning neck spines, no tall spikes. | Good: the neck was raised and thinned so the head and eye show; low forward-leaning neck spines; `family.LENGTHS` 9.9 to 10.5 restores the 9.9 m model. |
| smilodon_populator | Crocodile-shaped head, no ears, long tail. | Sloping back, bobtail, ears, sabres visible with the mouth closed, fur coat; nose reduced and limbs thickened after the first rebuild. | Good: reads as a heavy sabre-toothed cat; sabres, ears and bobtail visible. |
| thylacosmilus | Cat clone; the chin flanges were painted ivory like teeth. | Sparassodont build: plantigrade, small eyes, slender sabres, hide-coloured symphyseal flanges. | Good: flanges are hide-coloured; sabres read against them. |
| macrauchenia | Trunk-like nose, paws. | Hooves, three toes, short fleshy nose (no trunk), long erect neck, four tail joints. | Good: long-necked ungulate on hooves with a short fleshy nose. |
| glyptodon | Read as a turtle with a plastron bowl. | Dome cut at the rim, rosette plates, head shield, ringed tail with no club. | Good: domed carapace with rim, head shield and ringed tail read from the side. |
| doedicurus | Clubless-looking tail; the tail clipped the carapace rim. | Front hump, rigid tail tube ending in a spiked club; tail root lowered clear of the shell. | Good: hump, dome and spiked club read; tail no longer cuts the shell. |
| purussaurus | 12 m long with a narrow snout. | About 10 m, short and very broad snout, sprawling limbs, scute rows. | Good: broad-snouted giant caiman, eye visible; rebuilt unchanged from the spec after the scratch tool overwrote its GLB. |
| stupendemys | Horns missing; shell read as a generic dome. | Low carapace longer than wide with a front notch flanked by forward-facing horns on the shell. | Good: low carapace longer than wide with a front notch between two forward horns on the shell (rim lobes added). |
| tupandactylus | "Deer with paddles": no sail crest, no wing fingers. After the first rebuild the LOD0 collapse tore a triangular pocket into the sail. | Sail crest between a front spar and a rear prong, folded wing fingers, fur, dark membrane, longer beak; sail thickened and flattened to twenty-five blades so the collapse leaves it closed. | Mostly good: the sail pocket is fixed (every LOD is a closed manifold) and the head and eye show. OPEN: one short dark crease on the sail in every baked LOD; it is absent from the full-resolution hide preview, so the bake or LOD collapse (shared code) introduces it, not the spec. |
| protypotherium | Rabbit build with a short tail and hooves. | Rodent-like: long tail, short neck, long body, clawed digitigrade feet. | Good: rodent-like with a long tail and clawed digitigrade feet; the oversized black nose and the buried eye were fixed. |
| borhyaena | Long crocodile-like snout, no ears, thin legs. | Large head on a powerful neck, ears, fur, short heavy legs. | Good: large head on a powerful neck, ears, fur, short heavy legs; the eye needed the opt-in `eye_surface` hook. |
| notiomastodon | New species. First build: the eye was buried in the cheek mass. | Eye moved onto the skull surface; domed skull, one pair of nearly straight upper tusks, no lower tusks, column limbs. | Good: eye visible; tusks and trunk read. |
| arctotherium | New species. | Short broad muzzle on a huge skull, shoulders above the hips, long heavy limbs, flat-footed hindfeet. | Good: heavy bear silhouette with a short broad face. |
| hippidion | New species. | Stocky horse on short robust single-hoofed limbs; the deep nasal notch is drawn as a slightly domed, fleshy muzzle. | Good: stocky horse with a deep muzzle. |
| protocyon | New species. | Hypercarnivorous canid built like a large dhole: short strong muzzle, upright ears, long running legs, brush tail. | Good: lean long-legged canid. |
| giganotosaurus | New species. First build: the lacrimal ridge covered the eye. | Ridge lifted clear of the orbit and the eye enlarged; long low skull, squared chin, reduced three-fingered arms. | Good: the eye now shows (opt-in `eye_surface` hook); the spur at the front of the lacrimal ridge was shortened and tilted with the skull. |
| ubirajara | New species. | Chicken-sized compsognathid with a dorsal mane and stiff shoulder ribbons. | Acceptable: mane reads as a solid dorsal ridge and the ribbons as rods (no filament geometry). |
| prestosuchus | New species. | Quadrupedal loricatan on erect pillar-like limbs, hindlimbs longer than forelimbs, deep narrow skull, paired osteoderm row down the back. | Good: erect-limbed loricatan with a deeper body, shorter tail, tapered snout and a paired osteoderm row. |
| dinodontosaurus | New species. | Cow-sized dicynodont: horny beak, two tusks, barrel body, sprawled forelimbs, more upright hindlimbs, short tail. | Good: stocky beaked dicynodont with two tusks and a short thick tail; eye with iris visible. |
| prionosuchus | New species. | Gharial-snouted archegosaurid: very long narrow snout on a low flat skull, eyes far back, short weak limbs, deep swimming tail. | Good: long-snouted archegosaur; the hip hump was removed, the eyes enlarged and the limbs lengthened. |
| pampaphoneus | New species. | Anteosaurid dinocephalian: robust snout, recurved canines, boss over each eye, semi-erect limbs and long tail after better-known anteosaurs. | Good: larger head and recurved canines on a barrel body; eye boss and eye visible. |

## What was run (2026-12-09)

- `python3 tools/assets/generators/creature_lab/build.py <species> --force` and
  `python3 tools/assets/generators/creature_lab/evidence.py <species>`, one species at a
  time, Blender limited to two threads. The validator line of each finished species read
  `passed`.
- `python3 -m unittest tests.test_creature_lab tests.test_gait` in `tools/assets`: 16 tests OK
  (run after the last spec edits).
- `git diff -- tools/assets/generators/paleo/flesh.py`: empty. `paleo/shading.py` and
  `paleo/motion.py` carry additive, spec-gated lab hooks only.
- Finishing pass (same day, owner request): the seventeen species that were pending were rebuilt
  with `build.py <species> --force`, their evidence regenerated and inspected (side, perspective,
  head close-up, front/back, walk, run, rest, idle, scale lineup). Three builds at most per species.
- Not run: the final sha256 comparison of production assets against the session baseline, and any
  Rust build of the Asset Lab against the thirty-species registry.

`assets/creature_lab/` (GLBs, skins, lab registry, validation report: about 190 MB) is a
local build output and is not committed; `build.py all` recreates it. All thirty
models are published through the Asset Factory on the integration branch.

## Known limits

- Fur, manes and filaments are painted hide, not strand geometry: the *Ubirajara* mane reads
  as a solid ridge and its ribbons as rods.
- Glyptodont and turtle shells are a dome over a pale underside; the rim seam is modelled, the
  plate tint under it is mirrored.
- *Tupandactylus* stands quadrupedally with folded wing fingers; flight is not built.
- Mammal muzzles, trunks and ears are added masses on the shared head builder, so faces are
  simpler than the production raptor's sculpt.
- On deep skulls the wide blends swell the skin past the eyeball, so the painted eye never reached
  the surface. `eye_surface=True` in a spec opts into `creature_lab/__init__.py::_eyes_on_surface`,
  which moves the paint out to the skin; *Skorpiovenator*, *Giganotosaurus* and *Borhyaena* use it.
- *Tupandactylus*: one short dark crease on the sail in every baked LOD (not in the clay hide
  preview); a fix needs the LOD collapse or bake to protect thin flat sheets.
- Gameplay numbers in GAMEPLAY-PROPOSALS.json are proposals copied from the integration
  generator, not measured balance.
- Visual approval stays `pending` for every entry; a passing validator is not visual approval.
