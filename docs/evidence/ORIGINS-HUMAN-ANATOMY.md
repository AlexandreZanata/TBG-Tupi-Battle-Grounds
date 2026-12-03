# Human anatomy pass

![The six humans in the Asset Lab before and after](media/human-anatomy/six-before-after.jpg)

[Explorer close-up before and after](media/human-anatomy/explorer-close.jpg) · [Mount Stable, first person and Hunting Farm in the game](media/human-anatomy/in-game.jpg) · [Re-rendered roster portraits](media/human-anatomy/roster-portraits.jpg)

The six humans are rebuilt from one generator with muscle groups, bony landmarks, real hands and fitted clothing. They cost no measurable frame time and 48 MiB more texture memory. The rig, sockets and clips are unchanged, and the owner's sign-off on the look is pending.

## What changed

- **Body.** The torso, arms and legs carry ribcage, pectorals, collarbones, shoulder blades, deltoid heads, biceps and triceps, forearm groups, a flat wrist, quadriceps, kneecap and both calf heads.
- **Hands.** Each hand is its own sculpt with palm pads, knuckles, three-joint fingers in a relaxed curl, a thumb set into its pad and nail plates.
- **Clothing.** Boots have welted soles, a raised heel and turned-down cuffs. Belt, hem panels, chest strap, pouch, vest and bracers are fitted to the body surface. The tunic has a scooped neckline and armholes with rolled hems.
- **Materials.** The atlas is 2,048 × 1,024, so the body bake keeps a full 1,024 square beside the patch tiles. Skin, cloth, leather and hair have separate roughness, and hand and neck skin match the baked body.
- **Budget.** The humanoid ceiling moved from 5,000 to 20,000 triangles at LOD 0 and from 2,500 to 5,000 at LOD 1 in `tools/assets/config/factory.json` and ART-010. LOD 1 holds 4,700 triangles and a 512 × 256 atlas, and riders still switch to it beyond 36 m.

| Character | LOD 0 triangles | LOD 1 triangles | LOD 0 file | LOD 1 file |
|---|---:|---:|---:|---:|
| Explorer (`human_base`) | 4,898 → 17,998 | 2,022 → 4,700 | 3.17 → 5.70 MiB | 0.66 → 0.95 MiB |
| Soldier (`frontier_soldier`) | 4,900 → 17,998 | 2,024 → 4,700 | 3.26 → 6.18 MiB | 0.67 → 0.99 MiB |
| Adventurer (`relic_scout`) | 4,898 → 18,000 | 2,022 → 4,700 | 3.18 → 6.10 MiB | 0.65 → 0.97 MiB |
| Grower (`farmer_grower`) | 4,898 → 17,998 | 2,022 → 4,700 | 3.15 → 5.92 MiB | 0.66 → 0.96 MiB |
| Storekeeper (`farmer_storekeeper`) | 4,898 → 17,998 | 2,022 → 4,700 | 3.16 → 6.02 MiB | 0.65 → 0.97 MiB |
| Carter (`farmer_carter`) | 4,900 → 18,000 | 2,024 → 4,700 | 3.17 → 5.78 MiB | 0.65 → 0.93 MiB |

## Defects found in review and fixed

The first rebuild looked right in soft studio renders and wrong under the game's light. Each of these was seen in the Asset Lab and fixed in the generator before the models were republished.

- **A rectangular plate on the chest.** The sculpt evaluates each mass only inside a block around it, and the block was too small for flat masses with a wide blend. The cut left a step of up to 3.67 mm; widening the block by the mass's flatness brings the block evaluation within 0.14 mm of the full union. The fix is in the shared `sculpt/sdf.py`.
- **Hard rims and a slot.** The pectoral and shoulder blade were thin discs whose rims stood proud, and the spine channel was a narrow trench. They are now deep domes and a shallow furrow, which is how they read under cloth.
- **Two lumps painted as tunic.** The Explorer carried a sculpted chest satchel and a rear pouch that the paint could not tell from the cloth under them. The fitted bandolier and hip pouch replace them.
- **Jagged hems.** The neckline and armhole hems twisted at every ridge they crossed. They are now one smoothed cord that spans the hollows.
- **A chest strap that sank into the body.** Its edges and extra stations are now fitted to the surface one by one, and its end tucks into the back.
- **Farm outfits placed for the old torso.** The Grower's pocket, the Storekeeper's apron bib and straps, and the Carter's satchel strap floated up to 46 mm off the slimmer body. They now lie on it.

## Cost

Source `70694dbc` is the base. The same client binary ran both asset sets on the Mount Stable route at 1920 × 1080 on the GPU-presented private display, with an NVIDIA GeForce RTX 4060 Laptop GPU and Vulkan. Passes alternated without a recorder, with 3.0 to 3.6 of 16 host cores busy.

| Pass | Mean FPS | Frame p50 | Frame p95 | Frame p99 | GPU passes | Resident images |
|---|---:|---:|---:|---:|---:|---:|
| Previous models, pass 1 | 125.88 | 7.74 ms | 10.77 ms | 12.52 ms | 2.48 ms | 555.35 MiB |
| New models, pass 1 | 134.69 | 7.03 ms | 9.82 ms | 11.18 ms | 2.47 ms | 603.35 MiB |
| Previous models, pass 2 | 133.13 | 7.29 ms | 9.77 ms | 10.88 ms | 2.46 ms | 555.35 MiB |
| New models, pass 2 | 133.59 | 7.05 ms | 9.96 ms | 10.84 ms | 2.47 ms | 603.35 MiB |

The new models are inside the spread between passes of the old ones, so the route shows no frame cost. The route carries one rider at LOD 0, so a crowd of near humans is not measured here. Resident image memory grows by 48 MiB for the six larger atlases.

## Checks

- `cli.py validate` passes with no findings for all six characters, `cli.py registry --check` passes and `world_surfaces/bake.py --check` passes after the mip tails were rebaked.
- `python3 -m unittest tests.test_recipes tests.test_glb tests.test_registry` in `tools/assets`: 26 tests pass.
- Asset Lab, same client and light: all six at rest, and the Explorer in walk, aim, ride idle, from behind and at 1.5 m.
- The game at 1920 × 1080: mounted at the Mount Stable from the 13.5 m camera, mounted in first person with the crossbow held, and the workers at the Hunting Farm. The client logs of those captures hold only the two display warnings of the private display.

## Limits

- Faces are still stylised: the hair is a shell, eyebrows are painted strips, eyes have no upper-lid crease and ears are low in detail.
- The Adventurer and the Storekeeper share the male body. The recipes have no body variant, so a female build is new template work and a product decision.
- Trousers are painted on the legs and read as tight leggings. The tunic is painted on the torso and has no drape of its own.
- From behind, the armhole hem still turns a corner near the shoulder, and the chest strap keeps a small kink at the collarbone. Neither shows at the game camera.
- The Adventurer's neckline pendant is gone and a thin dark line remains under the neckline in the portrait.
- Not watched in the game: a rider on a mount other than the raptor, the mount and dismount clips, firing, LOD 1 at distance and the roster panel itself. The roster images were re-rendered from the final models.
- Other sculpted assets were not rebuilt after the evaluator fix. A later rebuild may shift a flat mass by a few millimetres where the old block cut it.
- Windows and browser were not run.

## Reproduce

```sh
python3 tools/assets/cli.py build human_base frontier_soldier relic_scout \
    farmer_grower farmer_storekeeper farmer_carter
python3 tools/assets/world_surfaces/bake.py && python3 -S tools/assets/world_surfaces/bake.py --check
target/release/tbg-world-client --asset-lab --asset-root assets --asset human_base \
    --animation idle --camera-distance 1.5 --no-panel --capture explorer.png
```

The cost table comes from `scripts/origins-stable-route.py` on a private display, once per asset root.
