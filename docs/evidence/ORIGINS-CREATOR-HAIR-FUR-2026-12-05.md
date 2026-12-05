# Character creator: hair and beard fur (2026-12-05)

**Scope**: the look of the existing hair and beard styles of the parametric human
([ART-016](../assets/contracts/ART-016-parametric-human.md)) in the creator portrait and wherever the look
renders. This is stage 3 of the creator polish, after [grooming](ORIGINS-CREATOR-GROOM-2026-12-05.md).

There is no catalog, slider, game rule or wire change. The owner allowed the module triangle budgets to
rise for realism; the new values are Proposed. The follow-up at the end changes one line of client code
(the alpha mode). Only Linux has been checked; Windows is not verified. Nothing is deployed.

## What was wrong

After stage 2 the owner found the beards and hair still unrealistic.

| Symptom | Cause |
| --- | --- |
| Beards read as solid dark slabs. The sideburns, mustache-and-chin and chin strap read as plates floating on the skin. | Each beard was one opaque shell a few millimetres thick. The edge broke into strand tips, but the body of the beard was a smooth surface with painted streaks. |
| Spiky teeth stood along the forehead hairline of the tied styles. | The tied styles combed locks from the hairline (`gathered_locks`). These were 3-sided strand-card prisms rooted at the hairline, and their tips stood on the forehead. |
| The crown showed light seam lines, and the hair sat on the head like a helmet. | The shell was the only hair surface. Its strand texture repeated round the head and met at seams. |
| Long hair read as stepped ribbons. | The hanging locks were 3-sided card prisms. Their waves were sampled at 12 stations over 5 periods, so each lock zig-zagged. |
| The tails looked rigid, ridged like wood. | Each tail was a solid tube with a sheath of flat strand cards. |
| The long beard hung as a dark column narrower than the jaw. | The hanging mass was a dark core tube under sparse strand cards. |

## What changed

| Change | Files |
| --- | --- |
| **Fur layers.** Beards, scalps, locks and tails are built from thin closed shells stacked a fraction of a millimetre apart (shell texturing, the usual real-time fur technique). Each layer samples a tile of hairs combed down it. Its vertex colour sets its shade, and its vertex alpha sets which length class of hair survives the alpha cutoff. Inner layers are dense and dark; outer layers are sparser, lighter and combed further. The hair therefore rises from the skin with soft edges and a soft silhouette. | `modules/mesh.py` (`face` with fur UVs, `_tiled`, `seam_rounds`, `fur_tube`, `slab`), `modules/__init__.py` (second material, `COLOR_0`) |
| **The fur tile.** A 512 px tile wrapping both ways: 260 clumps of 5–11 hairs, each clump sharing a heading, curve, tone and length class, plus 600 loose hairs. At a distance the fur reads as locks with light and dark streaks, not even noise. | `modules/strands.py` (new), `modules/texture.py` (`fur_pixels`, `fur_material`) |
| **Fur UVs.** Fur UVs repeat in metres of surface, unwrapped conformally per beard region. Faces are cut along tile lines so every UV stays in [0, 1] (ART-003-I05). Seams fall on whole tile repeats, so the surface stays closed. | `modules/mesh.py`, `modules/beard.py` (`_unwrap`) |
| **Beards.** Each style is 4–6 fur layers over its contour, clipped by marching triangles and shrinking outward. Each layer has its own edge fade, and the mouth stays clear. The long beard hangs as a fur lock (`hair.fur_lock`): a shadowed core under fur tubes whose hairs run a few centimetres down it, as wide as the jaw at the top. Strand-card tufts are gone. Under a geometry beard the stubble paints at full strength (`UNDER_BEARD`), so the skin between hairs is shadowed. | `modules/beard.py`, `overlay/face_marks.py` |
| **Scalp.** At LOD 0 the hair shell is a shadowed base under 4 fur layers. On loose styles the fur is combed toward the hairline; on tied styles it is combed back from it. Near the hairline the layers sink onto the shell. A sparse ring continues 3 mm past the hairline at the front (1 mm at the nape), so the hair thins out onto the skin. The shell's first band is short, so its strand tips stay a few millimetres long. | `modules/hair.py` (`shell`, `scalp_fur`, `_below_hairline`), `modules/hair_styles.py` |
| **Tied styles.** `gathered_locks` is removed: the fur's direction carries the combed-back look, and no tooth stands on the forehead. | `modules/hair.py`, `modules/hair_styles.py` |
| **Locks and tails.** Hanging locks and tails are fur locks with broad, flattened sections. A lock is thin at the root, so it grows out of the scalp's fur. Waved and curled locks keep a station every 16 mm, so waves stay round. The long-hair sheet is in shadow, with its top edge tucked into the shell. Lying locks take the fur's mid shade. | `modules/hair.py` (`fur_lock`, `hanging_locks`, `curtain`, `tail`, `_lock`) |
| **Budgets.** Modules may carry two materials and primitives and up to 6 MiB. The triangle budgets rise (below). | `factory/templates.py`, `factory/build.py` (`budget_of`), `identity_family.py`, ART-016 |

All 22 geometry hair modules and the 9 beard modules were rebuilt from the factory. Triangle counts at
LOD 0, before and after:

| Modules | Before | After |
| --- | --- | --- |
| Short, curly and coily hair | ≤ 5,770 | 11,648–15,556 |
| Tails, buns, knots and braids with a scalp | ≤ 5,662 | 10,164–26,300 (half-tied the largest) |
| Long styles | ≤ 5,768 | 25,916–44,868 (long waves the largest) |
| Row braids, shaved-sides braid (no shell, no fur) | 2,184 / 800 | unchanged |
| Beards | ≤ 2,984 | 2,224 (mustache) to 20,924 (long) |

At LOD 1, hair has at most 704 triangles (no scalp fur) and beards at most 1,144 (two fur layers). A
module's LOD 0 file is 0.45–2.91 MB, against at most 0.35 MB before; each LOD file carries both
textures.

Proposed budgets (ART-016):

- hair: 50,000 triangles at LOD 0;
- beards: 22,000 triangles at LOD 0;
- every module: 1,200 triangles at LOD 1, two materials, two primitives, and 6 MiB for all its files.

## Captures

Capture setup:

- Release client of stage 2 with the committed assets (no client change): `--asset-lab --asset
  identity_human --animation idle --look <hex>`.
- Xvfb on the RTX 4060 (stills only), 1280 × 720, the lab's neutral light and 4× MSAA.
- Hair on the sand tone with light brown hair; beards with dark brown hair on a buzz cut.
- Before: the stage 2 modules (f8596d23).

Each comparison sheet has before on the left and after on the right. Hair columns are front
three-quarter, side and back; beard columns are front three-quarter, front and side.

| Case | Evidence |
| --- | --- |
| Short, curly and coily styles | [short](media/origins-creator-fur/hair-short.jpg) |
| Long styles | [long](media/origins-creator-fur/hair-long.jpg) |
| Ponytail, wrapped tail, half-tied, low bun, top knot | [tied](media/origins-creator-fur/hair-tied.jpg) |
| Single, twin, row and shaved-sides braids | [braids](media/origins-creator-fur/hair-braids.jpg) |
| Full, long, braided and short boxed beards | [full](media/origins-creator-fur/beard-full.jpg) |
| Goatee, mustache, mustache and chin, chin strap, sideburns | [partial](media/origins-creator-fur/beard-partial.jpg) |
| After only, close: short crop, ponytail, long waves, tousled waves; full, short boxed and long beards, sideburns | [close-ups](media/origins-creator-fur/close-ups.jpg) |
| After only, on narrow and wide faces, a heavy body (mass and fat 100, neck 100) and the feminine frame: ponytail side, long waves back, full beard, short boxed beard | [variants](media/origins-creator-fur/variants.jpg) |

What the sheets show:

- **Beards** read as hair rooted in shadowed skin, with soft, uneven edges and a fuzzy silhouette. There
  are no slabs or floating plates.
- **Tied styles** have no teeth on the forehead.
- **Short styles** have a fuzzy outline and a hairline that thins onto the skin.
- **Long styles** fall in broad soft locks over a shadowed mass, and the tails are full, soft locks.
- **Hair colour** keeps the chosen swatch's brightness.
- **Faces and bodies:** on every face and body tested, the modules stay on the skin.

Remaining look limits: in close-ups the beard hairs show as distinct dark strokes, and the sideburns on a
buzz cut read as a sparse patch beside the ear.

## Validation

Work-front mode (`docs/VALIDATION.md`), Linux only, under the shared factory host lock and the GPU
capture lock. There is no Rust change, so there was no Cargo run; the release client of stage 2
(alpha to coverage, f8596d23) renders the new modules.

| Command | Result |
| --- | --- |
| `python3 tools/assets/cli.py build identity_<module> --force` (31 modules) | all published |
| `python3 tools/assets/cli.py validate identity_<module> identity_human` | 32 passed (closed shells, no zero-area triangles, UVs in [0, 1], budgets) |
| `python3 tools/assets/cli.py build identity_human --force` | built |
| `python3 tools/assets/cli.py registry --check` | 0 findings, revision 749 |
| `python3 tools/assets/world_surfaces/bake.py` then `--check` | the module mip chains rebaked; check passes |
| `git diff --check` | clean |

The first official build rejected the long beard, the ponytail and the leather-wrapped tail as not closed.
Their fur tubes' end caps were cut along tile lines that the caps' neighbouring faces did not share. The
mustache and chin had a zero-area triangle where two cuts met beside a tile corner. Two fixes closed them:

- fur tubes use a whole number of repeats round every section that divides the section's sides;
- a corner within the snap distance of a tile line counts as on it.

No new tests: the change is to generated geometry and textures, checked by the factory validators and
the captures above.

## Limitations and pending checks

- **Windows** is not verified. **Desktop web** is deferred with the web phase.
- **GPU cost** is unmeasured. LOD 0 modules now carry several times the triangles of stage 2, and fur
  layers overdraw the head. The world uses LOD 1 beyond close range (no scalp fur, beards with 2
  layers), but a close crowd of bearded, long-haired players has not been profiled against the 120 FPS
  goal.
- **Load time**: each LOD 0 module is 1–3 MB, against 0.1–0.4 MB before. In the Asset Lab under Xvfb a
  new module took up to about 7 s to appear before the world mip chains were rebaked.
- **Edges**: since the follow-up, hair and fur keep the alpha mask on every camera, so their edges show
  the mask's steps; multisampling smooths only geometric edges.
- **The hair colour** multiplies the shades: very dark colours give beards and long beards little
  contrast between hairs; the long beard's hanging mass still reads dark from the front.
- **Repository and download size**: the 31 modules grow from about 7 MB to 56 MB, and their mip chains
  add about 21 MB.
- **No fur**: the row braids and the shaved-sides braid have no scalp shell, so they keep their solid
  braids; all braids stay solid.

## Follow-up: opacity in the creator and hair over the face

The owner installed 5a8ff85f and found, in the creator, long straight black hair that was see-through
and a short boxed beard that made parts of the face disappear. Driving the launcher's creator screen
reproduced it, and showed two more faults the Asset Lab captures above had hidden.

| Symptom | Cause | Change |
| --- | --- | --- |
| Hair and beards were translucent in the creator portrait: the backdrop showed through them. | Since stage 2 the client switched the modules' alpha mask to alpha to coverage. That mode has no cutoff and writes each fragment's alpha. The creator portrait renders into a transparent image that is laid over its illustrated backdrop, so every hair fragment with alpha below 1 let the backdrop through. It also ignored the cutoff that picks each fur layer's hairs, so every layer showed as a faint veil. The Asset Lab renders to an opaque window, which hid both. | `appearance/modules.rs`: the authored mask (cutoff 0.45) stays on every camera. |
| Locks hung over the eyes, the nose and the mouth (shoulder-length, long straight, long curls, half-tied). | Locks rooted high on the crown in the front sector took the scalp's downhill heading, which points at the brow, and fell down the face. | `hair.py` (`hanging_path`, `_off_face`): the root heading never points forward. From the brow to the chin, hanging hair keeps at least 55° (`FACE_GUARD`) from the front of the head, set back on the skin beside the cheek, fading out over 5 cm above and below. |
| Close up, beards showed skin in long stripes between strokes. | The fur tile has hairs on about half its area (52% at full density, 29% at the outer layers' 0.72), and every layer sampled it at the same place, so the layers stacked on the same hairs and their gaps lined up. | `beard.py`: each layer is shifted in the tile by golden-ratio steps (`LAYER_SHIFT`), so the layers fill each other's gaps. |

Rebuilt from the factory: the 7 styles with hanging locks (shoulder-length, long straight, long waves,
long curls, tousled waves, half-tied, locs), the 9 geometry beards and the `identity_human` anchors.

| Case | Evidence |
| --- | --- |
| Launcher creator, long straight black hair and the short boxed beard: full body, face, side and back. Top: the installed 5a8ff85f build. Bottom: this change. | [creator](media/origins-creator-fur/creator-before-after.jpg) |
| Asset Lab at 0.42 m, copper skin, black hair, buzz cut: short boxed, full, mustache, goatee. Left: before, right: shifted layers. | [beard close-ups](media/origins-creator-fur/beard-close.jpg) |

Capture setup:

- **Creator.** A script drives the launcher on a private Xvfb display (1280 × 720, RTX 4060). It runs
  against a disposable local server and database and creates a throwaway account. It then picks the hair
  tab, long straight, black and the short boxed beard, and shoots each view button.
- **Asset Lab.** The release client of this change.

What they show:

- **Opacity.** Hair and beard are opaque, and no backdrop shows through them.
- **Face.** The face is clear: the long locks frame it beside the cheeks.
- **Beard.** The beard reads as dense growth with small specks of skin instead of stripes.

The Asset Lab sheets above were taken with the stage 2 client (alpha to coverage); with the mask, their
hair edges are a little harder.

| Command | Result |
| --- | --- |
| `cargo fmt -p tbg-world-client -- --check` | clean |
| `cargo build --release --locked -p tbg-world-client` (2 jobs, validation lock) | pass, 2 min 18 s |
| `cli.py build identity_<module> --force` (16 modules), then `build identity_human --force` | all built |
| `cli.py validate` of the 16 modules and `identity_human` | 17 passed |
| `cli.py registry --check` | 0 findings, revision 766 |
| `world_surfaces/bake.py` then `--check` | pass |
| Face probe: module pieces in front of the face (\|x\| < 3.5 cm, 1.52–1.68 m) | before: long straight 4, shoulder-length 4, long curls 3, half-tied 3; after: 0 in all 7 styles |
| `git diff --check` | clean |

Pending: Windows, the other hair colours and body shapes in the creator (the Asset Lab variants above
predate the face guard), and GPU cost.
