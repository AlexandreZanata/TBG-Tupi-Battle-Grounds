# ART-016 — Parametric human family

**ID** — `ART-016`

**Version** — 0.1.0

**Status** — Proposed (ADR-0044).

**Owner** — Origins asset pipeline maintainers.

**Consumers** — The Asset Factory `identity_human` generator; the client appearance runtime
(`crates/tbg-world-client/src/game/appearance/`).

## Objective and scope

Define the published files of the one human family that renders every customized explorer: the
canonical mesh, its shape-target sidecar, the tint mask, the overlay layers and the hair and beard
modules. Recipe semantics are in ADR-0044; anatomy ranges in ART-002; the skeleton in ART-004.

## Published files

| File | Contents |
|---|---|
| `assets/characters/identity_human/lod0.glb`, `lod1.glb` | Canonical human, `humanoid_v2` (53 joints), all sixteen clips, all ART-007 sockets, one opaque primitive named `body` with `TEXCOORD_0` (atlas) and `TEXCOORD_1` (overlay space). LOD 0 keeps the nine expression morph targets. No hair, no beard, no brows or stubble painted. |
| `assets/characters/identity_human/identity.bin` | Shape targets, joint deltas, module anchors (format below). |
| `assets/characters/identity_human/mask.png` | RGBA8 in `TEXCOORD_0`: R skin weight (1 skin, 0 garment, boot, nail), G iris, B lips, A scalp. |
| `assets/characters/identity_human/layers.png` | Overlay masks in `TEXCOORD_1`, single channel (8-bit grey), square layers stacked vertically (`width × width·N`). |
| `assets/characters/identity_modules/<module>/lod0.glb`, `lod1.glb` | One hair or beard style: primitives skinned to `humanoid_v2` joint names, `baseColorTexture` authored near white so the material colour sets the hue. LOD 1 has no strand cards. |

Registry entries: `identity_human` (type `character`) and one entry per module (type `equipment`, rig
`humanoid_v2`). Provenance follows ART-014.

## Canonical body

- Built once at the neutral recipe (all sliders 50, masculine frame, height 1.75 m, neutral expression)
  and never remeshed per look. ART-002-I03 holds for the family: every target and module refers to this
  vertex layout.
- The skin regions of the atlas are painted at the reference skin colour stored in the sidecar header;
  the iris is a neutral grey; lips are the reference lip colour. Garments, boots and nails stay their own
  colours and have R = 0 in the mask.
- `TEXCOORD_1` gives the face, ears and neck the top half of the unit square and the rest of the body the
  bottom half, so overlay layers keep about 0.4 mm per texel on the face.

## Sidecar `identity.bin`

Little endian. `"TBGI"`, `version: u16 = 1`, `reserved: u16 = 0`, `header_len: u32`, then `header_len`
bytes of UTF-8 JSON, zero-padded to a multiple of 4. Offsets in the header are byte offsets from the
first byte after the padding.

```json
{
  "family": "identity_human",
  "layout": "sha256 of LOD0 POSITION+indices, hex",
  "reference": {"height_m": 1.75, "skin_linear": [0.0, 0.0, 0.0], "lip_linear": [0.0, 0.0, 0.0]},
  "joints": ["root", "pelvis", "..."],
  "rest_joints": {"offset": 0, "count": 53},
  "lods": [{"lod": 0, "vertices": 0}, {"lod": 1, "vertices": 0}],
  "targets": [
    {"name": "body.fat+", "joints": {"offset": 0, "count": 53},
     "lods": [{"lod": 0, "offset": 0, "count": 0}, {"lod": 1, "offset": 0, "count": 0}]}
  ],
  "layers": [{"id": "brow.soft_arch", "index": 0}],
  "modules": [{"id": "hair.swept_knot", "asset": "identity_hair_swept_knot",
               "lods": [{"lod": 0, "vertices": 0, "anchors": {"offset": 0}}]}]
}
```

- `joints` is the skin joint order of the GLB. `rest_joints` is `f32×3` per joint: the canonical rest
  position in mesh space.
- A target's `joints` block is `f32×3` per joint: the joint's rest displacement at weight 1, in mesh
  space. Shape-only targets may give `count: 0`.
- A target's LOD block is `count` sparse entries of 16 bytes: `u32` vertex index, `i16×3` position
  delta in units of 0.05 mm, `i16×3` normal delta in units of 1/32767.
- Target names are `<group>.<slider><sign>`: group `body` or `face`, the slider name from ADR-0044, and
  `+` or `-` for the side of the slider (50 → 100 or 50 → 0). `body.frame+` is the feminine frame.
- Module anchors are one `u32` per module vertex: the index of the canonical vertex (same LOD) whose
  target displacement the module vertex copies.
- `layers` names every overlay mask by catalog key: `brow.<id>`, `stubble.<id>`, `scalp.<id>`,
  `freckles`, `wrinkles`, `scar.<id>`, `paint.<id>`, `tattoo.<id>`.

## Invariants

| Stable ID | Requirement |
|---|---|
| `ART-016-I01` | Every target, anchor and layer refers to the published canonical layout; the sidecar `layout` hash matches the GLB. |
| `ART-016-I02` | Any combination of slider values in range keeps the body closed, without self-intersection at rest, and within the ART-002 humanoid ranges. Extremes are tested in combination, not one at a time. |
| `ART-016-I03` | No target moves a vertex more than 0.12 m; joint deltas keep every bone length positive and the hierarchy unchanged. |
| `ART-016-I04` | Modules are skinned only to `humanoid_v2` joints and never carry their own armature in the runtime scene. |
| `ART-016-I05` | Overlay motifs are original Origins designs; none reproduces a real people's sacred or identifying pattern. |
| `ART-016-I06` | No step of the family is generated by an image model; provenance lists every third-party input (CC0 MakeHuman data). |

## Acceptance

The factory validates the layout hash, target bounds (I03), module anchors in range, and renders the
extreme combinations listed in the evidence. The client test suite loads the sidecar and rejects a
wrong magic, version, layout or out-of-range offset without panicking.
