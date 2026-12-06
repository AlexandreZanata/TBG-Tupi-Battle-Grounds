# ART-017 — Human wear modules

**ID** — `ART-017`

**Version** — 0.1.0

**Status** — Proposed (ADR-0056).

**Owner** — Origins asset pipeline maintainers.

**Consumers** — The Asset Factory wear generator (`tools/assets/generators/identity/wear/`); the
client appearance runtime (`crates/tbg-world-client/src/appearance/`).

## Objective and scope

This contract defines the published files of wearable clothing, armour and accessories for the
parametric human (ART-016): what each module is, how it follows every body, and which body regions
it hides. Gameplay data stays in the gameplay catalog (ART-008-I05). The item's `wear` block in
`content/backend/items/items.json` names:

- the slot;
- the visual ordinal;
- the module asset;
- the hidden regions;
- the hair rule;
- dyeability.

## Published files

| File | Contents |
|---|---|
| `assets/equipment/wear_<item_id>/lod0.glb`, `lod1.glb` | One wearable piece, built on the canonical `identity_human` in its rest pose and mesh space, and skinned to `humanoid_v2` joint names. There is one primitive and one material, `OPAQUE` or `MASK` (feathers, fringes, straps). A `metallicRoughnessTexture` is present when the piece is dyeable; its **R channel is the dye mask** (1 takes the dye, 0 keeps the authored colour; glTF ignores R). There is no occlusion texture in that slot. |
| `assets/characters/identity_human/identity.bin` | Each module adds a `modules["wear.<item_id>"]` entry with its asset id and per-LOD anchors (the ART-016 format). |
| `assets/ui/field-kit/wear/<item_id>.png` | A 256 × 256 RGBA icon for every wearable, including those without a module (rings). |

Registry entries:

- Each piece is `type: equipment` with `attach: {"mode": "skinned", "rigs": ["humanoid_v2"]}`,
  built from template `identity_wear_v1`. Provenance follows ART-014.
- The two counter buildings, `city_explorer_outfitter_a` and `city_ancestral_armory_a`, are
  `environment` buildings like their crafts-row siblings. Each has a 660 × 460 cm footprint with
  its front toward +Z at yaw 0.

## Fit

- **Cloth and leather** follow the body vertex by vertex. Each module vertex is anchored to the
  nearest canonical body vertex (ART-016 rule), and its skin weights are copied from that vertex.
- **Rigid pieces** (bone, osteoderm, shell or metal plates, buckles, lantern, canteen, spyglass)
  are islands. Every vertex of an island shares one anchor, the body vertex nearest the island's
  centroid, and one joint at weight 1. A plate therefore moves with the body without stretching.
  A heavier body pushes a plate out rather than inflating it.
- **Offset.** Pieces are authored at least 4 mm off the canonical skin. After the bake at the
  factory's extreme bodies (ART-016 combined extremes), penetration of the visible body by any
  module stays at most 3 mm at the 95th percentile, measured outside hidden regions.
- **Covering.** A piece covers every region it hides, with a margin of at least 15 mm past each
  region border, so dropped triangles never show a gap.
- **Head.** Pieces on the head use the `head` joint only, so the first-person mask removes them.
  They never come closer than 40 mm in front of the eyes.

## Hidden regions

The client hides body triangles whose three vertices all have their dominant joint in a hidden
region:

| Region | Joints |
|---|---|
| `torso` | `spine_02`, `spine_03`, `clavicle_l`, `clavicle_r` |
| `belly` | `spine_01` |
| `hips` | `pelvis` |
| `upper_arms` | `upperarm_l`, `upperarm_r` |
| `forearms` | `forearm_l`, `forearm_r` |
| `hands` | `hand_*`, `thumb_*`, `index_*`, `middle_*`, `ring_*`, `pinky_*` |
| `thighs` | `thigh_l`, `thigh_r` |
| `shins` | `shin_l`, `shin_r` |
| `feet` | `foot_l`, `foot_r`, `toe_l`, `toe_r` |

The head and neck are never hidden. `hair: "hide"` drops the hair module and keeps beards and brows.

## Budgets (Proposed)

| Slot | LOD 0 triangles | LOD 1 triangles |
|---|---|---|
| chest (with covers) | 4 500 | 800 |
| legs, back, backpack | 3 500 | 600 |
| head | 2 500 | 400 |
| shoulders | 2 000 | 400 |
| arms, feet | 1 600 | 300 |
| hands, waist, utility | 1 200 | 250 |
| amulet | 800 | 150 |

All of these sit inside the ART-010 equipment ceiling. There is one material and one primitive,
and textures are at most 1024². Pieces of one set share one atlas where the generator allows it.

## Invariants

- **I01** Every module is skinned to `humanoid_v2` joint names with the canonical rest pose and
  inverse binds (ART-008-I03).
- **I02** Every published module has anchors for each LOD it ships, one per vertex.
- **I03** A rigid island has one anchor and one joint.
- **I04** Gameplay values never come from assets: slot, visual, hides and dye flag are read from the
  gameplay catalog (ART-008-I05).
- **I05** Original designs only: no real-world brand, uniform or sacred regalia is reproduced. The
  Guardian motifs are Origins inventions.
- **I06** No image model makes a mesh, texture or mask (ART-016-I06).
