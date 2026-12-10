# Expansion 01 baseline review

The [head and LOD contact sheet](baseline-heads-and-lods.jpg) uses the owner's published 0.9.6 review frames. The rows follow the six lots in [the species reference](../../../../creature_lab/SPECIES.md). The observations describe the rendered art. Proposed refinements remain artistic interpretations unless supported by that reference. Framing of the baseline LOD thumbnails permits a silhouette check and leaves close-range texture and deformation to the paired review.

| Species | Observation in the supplied render | Review at the next bake |
|---|---|---|
| Unenlagia | Narrow snout and barred body read. The brow and feathers share a similar band cadence. | Taper feather flow across the nape and separate the snout's fine scales from the plumage. |
| Noasaurus | Slender neck, narrow head and hand claws read. The orange facial shading is nearly uniform. | Keep the hand claw readable in low poses and increase muzzle and orbital separation. |
| Herrerasaurus | Long skull and three visible claws read. Facial stripes compete with the eye. | Soften the marking at the orbit and check jaw closure against the marked face. |
| Chilesaurus | Plain blunt mouth and deep belly read. Fine face detail fades into the green coat. | Keep the beakless profile and articulate the nostril and compressed skin at the forelimbs. |
| Talenkauen | Tall neck and compact head read. The dark beak blends gradually into the muzzle. | Make the keratin boundary and cheek transition legible close up. |
| Skorpiovenator | Broad blunt skull and low brow read. A continuous ivory stripe runs along the closed mouth. | Separate the lip and oral color around teeth while keeping the brow hornless. |
| Maip | Forelimbs and hand claws read. A bright continuous strip follows the jaw. | Keep the front claws in silhouette and recess the tooth color behind the outer lip. |
| Amargasaurus | Separate neck spines read at all three shown distances. | Check sheath-to-hide transitions and spine bases in extreme neck poses. |
| Saltasaurus | The large dorsal scales read in the silhouettes. The face and forelimbs use similar smooth treatment. | Separate facial mosaic from trunk scales and inspect column-limb folds at close range. |
| Brachytrachelopan | Very short neck and the dorsal spine line read. | Keep the short neck and verify the spine silhouette against the limbed outline from behind. |
| Smilodon populator | Sabres and large front body read. The facial coat appears as broad soft clumps. | Shorten fur at the muzzle and compare eye and lip edges in attack and rest. |
| Thylacosmilus | Lower jaw flanges and upper sabres are distinct. | Check that the flanges enclose the sabres through jaw motion and at LOD2. |
| Macrauchenia | Tall neck, enlarged nasal volume and narrow lower limbs read. | Separate directional face fur from the neck coat and inspect the nasal opening close up. |
| Glyptodon | Rosette dome and ringed, clubless tail read. | Keep shell and fur distinct and avoid bleaching the small rosettes around the head shield. |
| Doedicurus | Club and hump distinguish the silhouette. | Inspect the tail club transition and its extreme sweep against the hard shell boundary. |
| Purussaurus | Wide snout and dorsal plates read. Bands are stronger than the small face details. | Check plate-to-hide gradients and keep the nasal basin legible in shade. |
| Stupendemys | Large shell, notch and front horns read. Shell seams are bright at distance. | Keep seams visible through LOD blending and focus weathering at exposed plate rims. |
| Tupandactylus | The 0.9.6 crest has the short dark crease shown in the head crop. | See the [paired sail rebuild](../tupandactylus-anatomy.jpg) and [pose/LOD review](../tupandactylus-pose-and-lod.jpg). |
| Protypotherium | Small limbs and long tail read. Face and ears share nearly one tone. | Test finer fur alongside the eye and ear margins. |
| Borhyaena | Sturdy neck and canine outline read. The light and dark coat boundary cuts around the orbit. | Preserve the dorsal saddle while softening the shift into the cheek. |
| Notiomastodon | Tusks, trunk and thick legs read. Leg and trunk share the same broad hide grain. | Follow the thickness and direction of the mobile skin with anisotropic folds and dust at ground level. |
| Arctotherium | Short face, strong forelimbs and dark body read. The dark orbital area hides the eye at this angle. | Add a clearer eyelid and shorter facial fur while retaining the giant bear silhouette. |
| Hippidion | Long head, mane and heavy cannon bones read. The muzzle and face use similar texture. | Separate nostril and mouth edges from the longer head and mane hairs. |
| Protocyon | Saddle coloring and pointed ears read. The face shows a strong dark mass over the orbital area. | Keep the saddle on the body and refine fur direction around the orbit. |
| Giganotosaurus | Rugose brow and long narrow skull read. The pale tooth row looks continuous with the mouth closed. | See the [paired mouth capture](giganotosaurus-mouth-asset-lab.jpg). Jaw relief and regional scale tuning remain open. |
| Ubirajara | Neck plumage and shoulder ornaments stand away from the body. | Examine shoulder ribbons in alert and run, particularly when lower LODs simplify the attachment. |
| Prestosuchus | Erect limb silhouette and dorsal armor read. An ivory stripe over the jaws reads as an exposed band. | Soften the painted mouth seam and preserve the visible back plates under movement. |
| Dinodontosaurus | Tusks and beak occupy distinct shapes. | Break up the shiny round muzzle into softer lip, nare and beak zones. |
| Prionosuchus | Spatulate snout, dorsal eyes and tiny limbs read. Skin is relatively uniform along the snout and flanks. | Keep amphibian skin free of scute rows and vary roughness over the exposed surface. |
| Pampaphoneus | Orbital boss and long upper canines read. The light lip tint bleeds around the lower mouth. | Keep teeth and oral tissue within the mouth edge while preserving the heavy skull profile. |

## Native baseline check

[Notiomastodon in the Linux Asset Lab](notiomastodon-asset-lab-baseline.jpg)
uses the published 0.9.6 GLB, camera distance 8.8 m and the Rest state.
The development client from the visual-polish branch was run with
`VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json LP_NUM_THREADS=3`
under an isolated Xvfb display. The Asset Lab reported `Ready`, 7,000
triangles, one primitive and one material. The first capture attempt on
the NVIDIA driver ended in device loss. The software-rendered image is
visual evidence only.

A subsequent Notiomastodon surface trial used
`flock /tmp/tbg-blender.lock python3 tools/assets/cli.py build notiomastodon --force`.
The host reached 36 GiB of swap in use during the first Cycles map and
Blender was stopped after 18 minutes to make the lock available for the
ranch and titan builds. The factory exited before publishing. The roster's full anatomy and material pass remains open. The existing
Tupandactylus candidate has a paired sail and pose review. The candidate
below deals with the Giganotosaurus mouth material. Windows review
remains pending.

## Published validation

The 30 published species passed Asset Factory validation across their
90 exported LOD files. The registry passed on a Python interpreter with
site packages disabled. All 30 entries retain `visual_review: pending`.
The Creature Lab and gait test suites passed 18 tests.

```sh
mapfile -t expansion_ids < <(
  PYTHONPATH=tools/assets python3 -S -c 'from generators.creature_lab.family import ALL_KEYS; print("\n".join(ALL_KEYS))'
)
python3 -S tools/assets/cli.py validate "${expansion_ids[@]}"
python3 -S tools/assets/cli.py registry --check
(cd tools/assets && python3 -m unittest tests.test_creature_lab tests.test_gait)
```

## Giganotosaurus mouth

The [paired Blender plate](giganotosaurus-mouth-and-lods.jpg) and
[Linux Asset Lab close-ups](giganotosaurus-mouth-asset-lab.jpg) show
the original continuous ivory stripe on the closed jaw and the
candidate's darker outer muzzle. The baked mouth mask attenuates the
outer teeth and retains segmented tint where the seam turns inward.
The current jaw sculpt and UV atlas are preserved.

After importing both sets of GLBs, the mesh, rig and all animation and
vertex accessor values matched exactly. LOD0, LOD1 and LOD2 have 6,998,
3,000 and 1,100 triangles and all 13 clips. The [Blender deformation scan](giganotosaurus-deformation.json) sampled
798 frames per LOD with the same result before and after. It found zero
nonfinite positions and 34 / 10 / 1 existing edge occurrences below 10%
of bind length at the three LODs. The close-up of Heavy Bite shows the
existing jaw stretch, which needs a separate mesh and weighting pass.
Color and normal resolution remains 1,024 / 512 / 256 px, with ORM at half those dimensions. Each
published normal map had zero blue-channel samples below 135. Each ORM
had zero AO samples below 55. The three GLBs and their paint variants
together use 8,168 fewer bytes before world mip generation.

The Asset Factory published the candidate in 47 seconds after obtaining
both host locks. OptiX explicitly selects the local GPU for that one
invocation. Offline sculpt bakes use the existing CPU mode by default.
The Linux Asset Lab reported `Ready` on both sides. Idle motion, the
same fixed camera and the Mesa software renderer were used. This lab
capture ran from the embedded maps before world mips were rebuilt.

```sh
OPENBLAS_NUM_THREADS=2 OMP_NUM_THREADS=2 TBG_SCULPT_BAKE_DEVICE=OPTIX \
  flock -n /tmp/tbg-blender.lock flock -n /tmp/tbg-gpu-capture-1000.lock \
  timeout -k 10s 420s python3 tools/assets/cli.py build giganotosaurus --force
python3 -S tools/assets/cli.py validate giganotosaurus
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json LP_NUM_THREADS=3 \
  xvfb-run -a -s '-screen 0 1280x720x24' "$client" \
  --asset-lab --asset-root "$assets" --asset giganotosaurus --animation idle \
  --camera-distance 3.8 --camera-target 0,4.38,4.67 --camera-yaw 1.22 \
  --camera-pitch 0.10 --no-panel --capture-after 5 --capture "$output"
```
