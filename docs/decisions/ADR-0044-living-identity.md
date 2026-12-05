# ADR-0044: Living Identity — parametric human and character creator

- **Status:** Proposed. Requested by the owner on 2026-12-04 ("TBG Origins — Living Identity, Etapa 1/2").
  Nothing is deployed.
- **Date:** 2026-12-04
- **Extends:** ADR-0035 (onboarding and mount identity), ART-002 (anatomy), ART-004 (`humanoid_v2`),
  ART-008 (modular equipment), C006 (AOI and replication), C007 (wire), C011 (characters), C015
  (persistence). Wire 1.19 → 1.20, server migration 11, content catalog revision 17.
- **Guides:** [`ONBOARDING.md`](../gameplay/ONBOARDING.md), [`CHARACTER-CREATOR.md`](../gameplay/CHARACTER-CREATOR.md),
  [ART-016](../assets/contracts/ART-016-parametric-human.md).

## Context

A new explorer picked one of three baked humans (`human_base`, `frontier_soldier`, `relic_scout`). Each
is its own 7.5 MB GLB with its own skeleton, clips and atlas, and the Asset Factory remeshes the body
for every recipe, so no two humans share a vertex layout. One more look meant one more GLB, and a look
per player was impossible. The owner asked for a character creator with body, face, hair and skin
controls, a compact authoritative recipe, a one-time customization for existing explorers and no
gameplay effect from looks.

## Decision

1. **One parametric family.** The factory publishes `identity_human`: one canonical human on
   `humanoid_v2` with a fixed vertex layout, a shared clip set, a neutral-skin atlas with tint masks, and
   a sidecar of sparse shape targets (ART-016). Every customized explorer renders from it. The three
   legacy GLBs stay for characters that have not customized yet.
2. **Shape: sparse targets baked on the CPU once per look.** Body and face sliders select weights of
   sparse vertex targets. The client bakes positions and normals once when a look appears, shares the
   result between everyone with the same look, and drops it when nobody shows it. Draws keep the plain
   skinned path; only the nine expression targets stay GPU morph targets, shared by every baked copy.
   Full GPU morphing of ~60 targets was weighed against this and rejected for crowds: Bevy evaluates
   every weighted target per vertex in each pass that draws the mesh (shadow, prepass and main), every
   frame, while the bake runs once per look (cost recorded in the evidence).
3. **Structure: the skeleton, not the vertices.** Height, leg length and limb girth change joint rest
   positions and add a per-joint scale to the inverse bind matrices (`IB'_j = S_j · (T(p_j) R_j)^-1`).
   Joint entities never carry scale, so children inherit nothing and clips stay valid. The clip's pelvis
   translation is scaled by the character's pelvis height. Sockets are children of joints and follow.
4. **Skin, eyes, lips, brows, freckles, age, scars, paint and tattoos are material parameters.** One
   extended material (`HumanSkin`) recolours the neutral atlas through a mask and composes overlay masks
   from one shared layer array by index. Materials are cached by look, textures are shared.
5. **Hair and beard are modules.** Each style is a small skinned mesh on the head and neck joints. Every
   module vertex names the canonical vertex it rides on, so face and skull targets carry it. Hair colour
   is a material colour shared per style and colour. Far LODs drop strand cards.
6. **The recipe is 48 bytes** (below), validated by `tbg-world-core`, stored by the server, and sent to
   a client once per entity and revision, never in the movement snapshot.
7. **Looks never change gameplay** (C011-I07, ART-002-I06). The collider, hitbox, reach, speed, health,
   damage and mount fit come from content, identical for every human. Visual dimensions are bounded so
   the 22 cm footprint and 4 cm margin stay within the measured visual silhouette (evidence).

### Recipe v1 (`CharacterAppearance`, 48 bytes, little endian)

| Bytes | Field | Valid values |
|---|---|---|
| 0–1 | `schema_version` u16 | 1 |
| 2 | `frame` | 0 masculine, 1 feminine |
| 3 | `preset` | index into `presets` (provenance only) |
| 4–16 | `body[13]` | 0–100 each, 50 neutral |
| 17–34 | `face[18]` | 0–100 each, 50 neutral |
| 35 | `face_shape` | < 12 |
| 36 | `skin_tone` | < 16 |
| 37 | `eye_color` | < 10 |
| 38 | `hair_style` | < 24 |
| 39 | `hair_color` | < 12 |
| 40 | `beard_style` | < 12 (0 clean-shaven) |
| 41 | `brow_style` | < 8 |
| 42 | `wrinkles` | 0–100 |
| 43 | `freckles` | 0–100 |
| 44 | `scar` | < 13 (0 none) |
| 45 | `paint` | < 17 (0 none) |
| 46 | `tattoo` | < 13 (0 none) |
| 47 | reserved | 0 |

Body sliders, in order: `height`, `mass`, `fat`, `muscle`, `shoulders`, `chest`, `belly`, `waist`,
`hips`, `arms`, `legs`, `neck`, `leg_ratio`. Height maps linearly from 1.50 m (0) to 2.00 m (100).

Face sliders, in order: `width`, `height`, `jaw`, `chin`, `cheekbones`, `nose_length`, `nose_width`,
`nose_projection`, `eye_height`, `eye_spacing`, `eye_opening`, `brow_height`, `lips`, `mouth_width`,
`ear_size`, `ear_shape`, `expression`, `age`. A face shape is a vector of these sliders; the recipe's
face sliders are offsets from it (`clamp(shape + slider - 50, 0, 100)`).

Counts are the catalog's (`content/appearance/catalog.json`). A catalog may append entries; it never
reorders or removes one, so a stored recipe keeps its meaning. Any other value, a different length or
a non-zero reserved byte rejects the recipe.

### Persistence

Server migration 11 adds `tbg_origins.character_appearance` (one row per character: `recipe bytea`
of exactly 48 bytes, `revision`, `origin` = `onboarding` or `first_customization`, timestamps). The
runtime role may insert and read, not update: the identity is permanent until a future barber or
artisan rule grants a narrow update path for groomable fields (hair, beard, paint) with a new revision.

- **New explorer.** `onboard` carries `identity` (96 hex characters) and inserts the row in the same
  transaction as the character, starter dinosaur, genes, saddle and weapon. A retry returns the stored
  receipt and identity and ignores new choices.
- **Existing explorer.** No row means the legacy look. The launcher offers one first customization;
  action `identity` inserts the row once (`origin = first_customization`) and touches nothing else:
  no kit, genes, inventory, experience, coins or identity of the account change. A retry returns the
  stored row.
- The legacy preset (`appearance_id`) and the in-game preset switch keep working only while no row
  exists.

### Replication (wire 1.20)

- `EntityRow.appearance` gains ordinal 3, `CUSTOM`: the look comes from an appearance notice.
- `ServerMsg::Appearance` carries `{entity, revision u32, recipe [u8; 48]}`. The server sends it when a
  custom-look entity first appears in a session's view and when its revision changes, at most eight
  per tick per session, outside the reliable queue's own capacity.
- The server forgets what a session saw on every `RegionBegin` (reconnection, region change and hot
  handoff alike), so each new view gets its notices again. It remembers at most 512 sent looks per
  session and forgets the oldest past that.
- The client keeps pending notices apart from its 16-slot reliable inbox, newest revision per entity,
  at most 1024, and drops them on `RegionBegin`. Its appearance book holds at most 4096 recipes and
  never goes back a revision.
- A look recorded while its explorer is in the world appears from the next admission.
- The client caches baked looks by recipe; snapshots never carry recipe bytes.

## Consequences

- One family GLB and one sidecar replace a GLB per look. Memory grows with the number of distinct looks
  in view, bounded by the bake cache (evidence: 10/25/50/100 humans).
- Clothing and armour (stage 2) reuse the module binding and anchor scheme for skinned garments.
- Legacy GLBs remain until every active character has customized; their removal is a later decision.
- The factory family must keep its vertex layout; a layout change is a new family version and a new
  `schema` in the sidecar.

## Rejected

- **A GLB per combination or per player.** Unbounded storage and download.
- **GPU morph targets for every slider.** Correct, but every vertex of every pass loops over the
  weights every frame, multiplied by every visible human, where a bake is paid once per look.
- **Bone scale on joint entities.** Scale propagates to children, shears under animation and moves
  attached weapons.
- **Uniform scale of the whole avatar for height.** Scales weapons, sockets and saddle fit.
