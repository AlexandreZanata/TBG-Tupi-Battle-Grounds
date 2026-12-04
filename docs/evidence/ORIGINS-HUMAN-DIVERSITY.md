# Human diversity and fidelity pass

The six humans now differ in sex, height, build, age, skin, hair, facial hair and resting expression,
and their clothing carries seams, wear and dust. The skeleton (`humanoid_v2`), hands, sockets, clips,
gameplay and the place each character is used are unchanged. The owner's sign-off on the look is
pending.

## Who is who

| Character | In the game | Body | Face and hair |
|---|---|---|---|
| Explorer (`human_base`) | Playable roster, default appearance | Man, 1.76 m, average frame | Medium-brown skin, near-black swept crop with a knot, light stubble, faint smile |
| Soldier (`frontier_soldier`) | Playable roster | Man, 1.84 m, broad and heavy | Light skin, brown hair under a boiled-leather helmet, heavy stubble, stern set brow, green-hazel eyes |
| Adventurer (`relic_scout`) | Playable roster | Woman, 1.65 m, narrow shoulders, wider hips | Light-medium skin, auburn three-strand braid, hazel eyes, one brow a little higher |
| Grower (`farmer_grower`) | Hunting Farm worker | Man, 1.69 m, wiry | Dark skin, about 65 years: folds, sun spots, grey hair, brows and short beard, under a straw hat |
| Storekeeper (`farmer_storekeeper`) | Hunting Farm worker | Woman, 1.62 m, wide hips | Deep skin, about 50 years, dark chestnut bun with a wooden pin |
| Carter (`farmer_carter`) | Hunting Farm worker | Man, 1.80 m, heavy | Full short dark beard, grey-blue eyes, gruff brow, short-peaked work cap |

## Captures

Blender renders of the published LOD 0 files under the same light and framing before and after
this pass, with an in-engine Asset Lab capture (release Linux client, Vulkan) as the last face tile.
No image is generated or painted.

| Case | Evidence |
| --- | --- |
| Before and after, body, face, hand and back | [Explorer](media/origins-human-diversity/human_base.jpg) · [Soldier](media/origins-human-diversity/frontier_soldier.jpg) · [Adventurer](media/origins-human-diversity/relic_scout.jpg) · [Grower](media/origins-human-diversity/farmer_grower.jpg) · [Storekeeper](media/origins-human-diversity/farmer_storekeeper.jpg) · [Carter](media/origins-human-diversity/farmer_carter.jpg) |
| Clip frames (Idle, Walk, Run, Aim, Reload, RideIdle, RideRun) | [Sheet A](media/origins-human-diversity/clips-a.jpg) · [Sheet B](media/origins-human-diversity/clips-b.jpg) |

## What changed

- **Female base.** One recipe value, `female`, blends the anatomy and the face between the male and
  the female base (ART-002, Proposed). The female body has a narrower waist and ribcage, a wider and
  deeper pelvis, a wider seat, slimmer limb bones and deltoids, a modest bust with a sternum bridge, a
  slimmer neck and no larynx. The face has a smaller nose and chin, a softer jaw angle and brow,
  fuller cheeks and lips, smaller ears and a slightly more open eye. Clothing is modest and
  practical: the Adventurer's chest strap is gone, and the Storekeeper's apron bib lies over the bust.
- **Diversity.** Heights run from 1.62 to 1.84 m. Shoulder, hip and build scales, skin, hair and eye
  colours, hair styles and facial hair differ, so no two humans share a silhouette or a face.
- **Faces.** `age` weathers the face with folds, jowls, sun spots and greying. `brow_set`,
  `mouth_set` and `asymmetry` bake a resting tone into the neutral face from the facial action shapes;
  there are still no facial bones. Lash lines follow the real lid margin, with a moist lower rim and a
  pink caruncle. The sclera has vessels and pinker corners, and the iris has radial fibres, crypts, a
  collarette and a limbal ring. Brows are thinner and higher on the women. Skin keeps the pores
  through the mip chain and has an oilier T-zone.
- **Hair.** The Adventurer wears a braid fitted to her back and the Storekeeper a coiled bun, both
  weighted from the head down the neck. Gathered hair lies flat at the hairline, and the hairline
  thins into the skin instead of ending in a painted band. Beards are short slabs grown from the face
  that share its expression shapes and its texture, so they fade out at their edge.
- **Clothing.** Garment lines are authored on the 1.75 m reference body, and the bake undoes the body
  variation before drawing them, so boot tops, aprons and collars land on the same garment parts at
  every height. Trousers have flat-felled seams, pale knees, a polished seat, cloth bunched over the
  boots and creased at the knees, and red dust rising from the ground. Boots have ankle creases, a
  slouched shaft, a worn rim and scuffs. Cloth, cotton and leather have separate roughness. The
  Soldier's shirt is hand-dyed cotton, not a printed camouflage, with turned sleeve hems and a placket
  of bone toggles. The Grower and the Carter wear a patched knee.

## Budget

The `character` budget (24,000 LOD 0 triangles, 56 bones) is unchanged, and every human stays
inside it. "Before" is this branch's hand-rig commit (already on the 53-joint `humanoid_v2`
skeleton); the base branch had 27 joints and 1,300 fewer triangles per human.

| Character | LOD 0 triangles | LOD 0 file bytes | LOD 0 resident estimate | LOD 1 triangles | LOD 1 file bytes |
|---|---|---|---|---|---|
| `human_base` | 20,566 → 20,566 | 7,224,912 → 7,564,764 | 36,463,367 → 36,463,367 | 4,700 | 1,221,504 → 1,246,296 |
| `frontier_soldier` | 18,962 → 18,962 | 7,593,392 → 7,838,236 | 35,801,498 → 35,802,202 | 4,700 | 1,154,852 → 1,162,480 |
| `relic_scout` | 20,416 → 21,260 | 7,645,476 → 7,618,572 | 36,392,595 → 36,479,851 | 4,700 | 1,247,004 → 1,252,080 |
| `farmer_grower` | 18,962 → 20,072 | 7,215,112 → 7,575,388 | 35,883,514 → 36,019,886 | 4,700 | 1,128,588 → 1,164,320 |
| `farmer_storekeeper` | 20,414 → 21,628 | 7,464,936 → 7,532,580 | 36,362,135 → 36,493,147 | 4,700 | 1,241,096 → 1,244,724 |
| `farmer_carter` | 18,964 → 20,072 | 7,125,380 → 7,252,740 | 35,781,798 → 35,919,742 | 4,700 | 1,110,256 → 1,120,412 |

Textures are unchanged in size: three 2048×1024 maps at LOD 0 and three 512×256 maps at LOD 1,
plus a 256×256 hair map for the three humans with a shell hairstyle. The extra triangles are the
beard slabs on the Grower and the Carter (about 1,110 each) and the reworked hair of the Adventurer
(+844) and the Storekeeper (+1,214). File sizes follow the atlas content: seams, wear and dust
compress less well.

## Checks

- `python3 tools/assets/cli.py validate` on the six humans: 6 passed, no findings.
- `hands.py --check`: stale after the rebuild (rounding only, at most 2e-6), rewritten, then current.
- Mip-tail rebake under the bake lock, then `bake.py --check`: both exit 0.
- `python3 -m unittest tests.test_glb tests.test_registry tests.test_recipes`: 27 tests, OK.
- Blender before/after contact sheets under the same light and framing, clip frames (Idle, Walk,
  Run, Aim, Reload, RideIdle, RideRun) and an in-engine Asset Lab capture per human on Linux.
- Not checked: Windows, desktop browser, the live game, LOD 1 up close, foot sliding in motion.

## Limits

- Hair is still an opaque shell with strand ribbons, not hair cards with alpha.
- Faces are a blend of one head; the female face is a shape change of that head, not a separate scan.
- Tunics and trousers are painted on the body and have no drape of their own.
- At face close-up range the beard's upper edge on the cheeks is jagged, because the slab border
  follows the head's triangles, and the Grower's grey beard shows a regular chevron in the strand
  paint. Both soften at gameplay distance.
- The women's shell hair still reads from the front as a short cap with a hard fringe line.
- A dark notch at the head-to-neck seam behind the ear predates this pass and remains.
- Windows and browser were not run.
