# Character creator grooming: hair, beards, stubble and brows (2026-12-05)

**Scope** — The look of the existing hair, beard, stubble and brow styles of the parametric human
([ART-016](../assets/contracts/ART-016-parametric-human.md)), in the creator portrait and everywhere
the look renders. Stage 2 of the creator polish ([stage 1](ORIGINS-CREATOR-POLISH-2026-12-05.md)). No
catalog entry, slider, game rule or wire change; the beard LOD 0 budget rises to 3200 triangles
(Proposed). Linux only; Windows is not verified. Nothing is deployed.

## What was wrong

| Symptom | Cause |
| --- | --- |
| Hair sat on the head like a helmet: bare temples, no sideburns, a bald nape, a hard ledge at the forehead | Every style stopped at the survivor's short-crop hairline, which ends on the occiput and clears a wide ear opening; the shell's rim was a 1.5 mm step with opaque UVs. |
| Ponytails, the wrapped tail, the half-tied tail and the braids floated off the head and stood off the back | Tails started a few millimetres off the hair and draped under gravity only, so they hung in air below the occiput; their roots showed a bare tube. |
| Long hair read as strings over a bare neck and back | Hanging locks only, with gaps between them. |
| Twin braids stood out like handles behind the ears | Their path ran straight from the scalp, 17 mm off the body all the way down. |
| Beards looked cut out and pasted on: stepped edges, tufts hanging over the lips, a rectangular long beard | The slab kept whole canonical triangles inside the region, its border was opaque, and tufts rooted anywhere on it. |
| Heavy stubble showed pale holes at the mouth corners | The mouth's inside shares the overlay chart with the cheek; whichever triangle was drawn last owned the texel, and the mouth's own coordinates fall inside the lip exclusion. |
| Brows read as a painted stroke; light and heavy stubble barely differed | One density for the whole brow; stubble tiers differed only in strength. |

## What changed

| Change | Files |
| --- | --- |
| One hairline for every geometry style: the forehead curving up a little into the temples, a sideburn in front of the ear, a tight arc over the ear, the nape down to the neck crease. The scalp shadow under the hair follows it and fades out 9 mm below, so hair grows out of the skin. | `identity/hairline.py`, `modules/context.py`, `overlay/face_marks.py` |
| Shells hug the scalp (1 mm at the edge) and take the scalp's skin weights, so hair on the nape bends with the neck; their edge and every solid part end in pointed strand tips (`FRINGE_V`); shells sample the strand streaks at a strand's width. | `modules/hair.py`, `modules/mesh.py`, `modules/texture.py` |
| Tails and braids start on the scalp at the back of the head, lean onto the nape and fall straight down the spine over its ridges; a sheath of strand cards covers each tail. The knot and the low bun sink into the hair under them. Twin braids leave the scalp behind the ears and lie smoothly on the shoulders and chest. | `modules/context.py` (`drape(hug, spine)`, `smooth`), `modules/hair.py`, `modules/hair_styles.py` |
| Shoulder-length and long styles add a closed sheet of hair behind the shoulders under their locks, with a V hem, at LOD 0. | `modules/hair.py` (`curtain`) |
| Beard slabs are cut along the region's contour (marching triangles), thin toward it and end in strand tips; no tuft roots over the mouth; fuller tufts on the full and short boxed beards; the long beard hangs as a tapering mass; sideburns taper toward the ear lobe. | `modules/beard.py`, `overlay/face_marks.py` |
| Under every geometry beard the stubble reaches about 5 mm past the slab at falling density, so the beard grows out of shadowed skin. Light stubble is sparse dots; heavy stubble an even growth with a feathered edge. Brows start thin at the nose and fill out toward the arch, broken into hairs. | `overlay/face_marks.py` |
| Where overlay charts overlap, the outermost surface keeps the texel: no holes at the mouth corners. | `overlay/raster.py` |
| Hair and beard strand edges use alpha to coverage: smoothed under multisampling (creator portrait, Asset Lab), the same mask as before without it (world camera). Reverted in stage 3: it let the creator portrait's backdrop show through ([fur evidence](ORIGINS-CREATOR-HAIR-FUR-2026-12-05.md)). | `crates/tbg-world-client/src/appearance/modules.rs` |

All 22 geometry hair modules, the 9 beard modules and `identity_human` (anchors, layer strip) were
rebuilt from the factory. Budgets hold: hair at most 5770 triangles at LOD 0 (long styles 5016–5304 →
5696–5768 with the curtain, tails 2492–4478 → 3332–5662 with the sheath), beards at most 2984 (full
1872 → 2708, long 2144 → 2984), every LOD 1 at most 640.

## Captures

Release client, `--asset-lab --asset identity_human --animation idle --look <hex>` under Xvfb on the
RTX 4060 (stills only), 1280 × 720, the lab's neutral light and 4× MSAA. Hair on the sand tone with
light brown hair, beards with dark brown hair on a buzz cut. Before: `phase/origins-creator-polish`
03e52002 (stage 1). Each sheet: before on the left, after on the right; columns front three-quarter,
side, back (hair) or front three-quarter, front, side (beards).

| Case | Evidence |
| --- | --- |
| Short styles: hairline, temples, sideburn, nape | [short](media/origins-creator-groom/hair-short.jpg) |
| Long styles: back mass and hem | [long](media/origins-creator-groom/hair-long.jpg) |
| Ponytail, wrapped tail, half-tied, low bun | [tied](media/origins-creator-groom/hair-tied.jpg) |
| Single, twin and shaved-sides braids, swept knot | [braids](media/origins-creator-groom/hair-braids.jpg) |
| Light and heavy stubble, short boxed beard, chin strap | [stubble](media/origins-creator-groom/beard-stubble.jpg) |
| Full, long and braided beards | [full](media/origins-creator-groom/beard-full.jpg) |
| Goatee, mustache, mustache and chin, sideburns | [partial](media/origins-creator-groom/beard-partial.jpg) |
| After only, on narrow and wide faces, a heavy body (mass and fat 100, neck 100) and the feminine frame: ponytail side, long waves back, full beard, short boxed beard | [variants](media/origins-creator-groom/variants.jpg) |

What the sheets show: hair now covers the temples, a sideburn and the nape instead of sitting on the
head like a cap; tails, buns and braids sit on the scalp and lie on the nape and back instead of
standing off; long hair reads as a mass behind the shoulders; beards no longer hang tufts over the
lips or end in stepped edges, and heavy stubble has no pale holes. On every face and body tested the
modules stay on the skin, without gaps or visible intersections.

## Validation

Work-front mode (`docs/VALIDATION.md`), Linux only, under the shared validation and GPU capture locks.

| Command | Result |
| --- | --- |
| `cargo fmt -p tbg-world-client -- --check` | clean |
| `cargo build --release --locked -p tbg-world-client` (2 jobs) | pass |
| `python3 tools/assets/cli.py build identity_<module> --force` (31 modules) | all built |
| `python3 tools/assets/cli.py validate identity_<module>` (31 modules) | all passed (closed shells, budgets) |
| `python3 tools/assets/cli.py build identity_human --force` | built (507 s without other load) |
| `python3 tools/assets/cli.py validate identity_human` | passed, 0 findings |
| `python3 tools/assets/cli.py registry --check` | 0 findings, revision 710 |
| `python3 tools/assets/world_surfaces/bake.py` then `--check` | the 31 module mip chains rebaked; check passes |
| `git diff --check` | clean |

No new tests: the change is to generated geometry and painted masks, checked by the factory validators
and the captures above.

## Limitations and pending checks

- **Windows**: not verified. **Desktop web**: deferred with the web phase; WebGL2 alpha to coverage
  is unverified.
- **World camera**: it renders without MSAA, so strand edges there keep the alpha mask's steps.
- **Creator screen**: captured in the Asset Lab (same modules, anchors and material); the launcher's
  creator page was not driven end to end.
- **Beard colour**: dark hair colours make geometry beards read much darker than the painted buzz cut
  beside them (the scalp paint mixes only part of the way to the hair colour); the sideburns style on a
  buzz cut shows it most.
- **Remaining shape limits**: the full beard's upper edge is ragged rather than feathered; tails and the
  single braid follow the idle clip's spine and sway a little to one side in it.
- **Creator lighting**: unchanged.
