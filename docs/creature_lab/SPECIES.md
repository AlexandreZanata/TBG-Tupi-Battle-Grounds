# Creature Lab — species references (Expansion 01)

Experimental only. Thirty species in six lots of five. For each species the
**documented** column lists what fossils actually show and drives the skeleton
spec (`tools/assets/generators/creature_lab/specs/`); the **inferred /
artistic** column lists what was reconstructed from relatives or chosen for
readability (color, soft tissue, integument, proportions where no bone is
known). Lengths are adopted targets inside the cited range, measured the way
the pipeline measures them (snout tip to tail tip along the ground, standing
pose), not specimen measurements.

The 2026-12-09 review rewrote the first twenty entries after a fact check:
several first-pass builds contradicted the literature (a quadrupedal
*Talenkauen*, a beaked predatory *Chilesaurus*, a rabbit-shaped
*Protypotherium*, horned *Skorpiovenator*, a clubless-looking *Doedicurus*, a
12 m *Purussaurus*). Those are corrected here and in the specs.

None of the thirty exists in the production catalogue
(`assets/registry.json`). Species already shipped by production were excluded
when the ten new ones were selected (*Irritator*, *Megatherium*, *Toxodon*,
terror bird, *Carnotaurus*, capybara, the paleo family).

## Lote 1 — small theropods and ornithischians

| Species | Documented | Inferred / artistic | Adopted length |
| --- | --- | --- | --- |
| *Unenlagia* | Unenlagiine paravian known from partial skeletons without a skull; bird-like shoulder girdle with a sideways-facing glenoid (Novas & Puerta 1997). Length contested between 2 m and 3.5 m. | Long narrow snout after *Buitreraptor* and *Austroraptor*; plumage; sickle claw; barred pattern. | 2.5 m |
| *Noasaurus* | Fragmentary: maxilla, quadrate, neck and back vertebrae, hand bones, a metatarsal. The famous large claw belongs to the **hand**, not the foot (Agnolin & Chiarelli 2010). Gracile noasaurid, 1.5–2 m. | Skull and long neck after *Masiakasaurus*; whole body outline; speckle pattern. | 1.85 m |
| *Herrerasaurus* | Near-complete Triassic theropod: long narrow 56 cm skull, serrated teeth, three clawed fingers plus two stubs, forelimb under half the hindlimb, stiffened tail (Sereno & Novas 1993). 4.5–6 m. | Scale pattern and banding. | 4.5 m |
| *Chilesaurus* | Small skull with leaf-shaped teeth, two clawed fingers with a reduced third, robust arms, backward-turned pubis, broad foot with four functional toes (Novas et al. 2015). Adults about 3.2 m. | Large gut inferred from the pubis. No beak is documented, so none is built. | 3.3 m |
| *Talenkauen* | **Bipedal** elasmarian ornithopod, *Dryosaurus*-like with a proportionally long neck and a small head; thin mineralised plates lying flat on the ribs, not armour (Novas et al. 2004; Rozadilla et al. 2019). Up to 4–4.7 m. | Saddle pattern; small predentary beak outline. | 4.0 m |

## Lote 2 — large theropods and sauropods

| Species | Documented | Inferred / artistic | Adopted length |
| --- | --- | --- | --- |
| *Skorpiovenator* | Abelisaurid with a short, deep, blunt 54 cm skull, heavily rugose with an inflated ornamented brow and **no horns**; stout hindlimbs (Canale et al. 2009). 6–6.2 m. | Vestigial arms; flank feature scales after *Carnotaurus* skin. | 6.0 m |
| *Maip* | Megaraptoran known from vertebrae, ribs and girdle pieces; very large rib cage (Aranciaga Rolando et al. 2022). No skull or arm is known. 9–10 m. | Long light snout, robust arms and large hand claws after other megaraptorans; scaly skin; banding. | 9.5 m |
| *Amargasaurus* | Dicraeosaurid with paired, round, tapering neck spines from the third vertebra, tallest about 60 cm at mid-neck and bowed backward; short 2.4 m neck (Salgado & Bonaparte 1991). 9–13 m. | Spines built as separate sheathed spikes. The alternative reading, a skin sail (Cerda et al. 2022), is not built. | 9.8 m |
| *Saltasaurus* | Small titanosaur with keeled oval osteoderms 10–12 cm across and a pavement of small ossicles; short neck, stubby limbs, very wide barrel (Bonaparte & Powell 1980). 6–12.8 m contested; 8.5 m in Paul 2010. | Arrangement of the osteoderms on the body is unknown: scattered rows are a choice. | 8.0 m |
| *Brachytrachelopan* | Dicraeosaurid with the shortest neck of any known sauropod, about three quarters of the trunk length, with forward-inclined neck spines (Rauhut et al. 2005). About 10 m. | Low browsing posture; dapple pattern. Skull, limbs and tail are not preserved. | 9.9 m |

## Lote 3 — Pleistocene and Neogene mammals

| Species | Documented | Inferred / artistic | Adopted length |
| --- | --- | --- | --- |
| *Smilodon populator* | Largest sabre-toothed cat: about 1.2 m at the shoulder, 220–400 kg, bobtail, high shoulders with a sloping back, very robust forelimbs, upper canines about 28 cm whole (Christiansen & Harris 2005). | Coat color and faint dapple; fur. | 2.0 m |
| *Thylacosmilus* | Sparassodont (a marsupial relative, not a cat): slender ever-growing sabres resting against long bony flanges of the lower jaw, small eyes, plantigrade feet, short shin (Goin & Pascual 1987; Argot 2004). About 0.6 m at the shoulder. | Tail not preserved; brindled rump and coat are artistic. | 1.55 m |
| *Macrauchenia* | Litoptern with a long erect llama-like neck, three hoofed toes on each foot and the nasal opening on top of the skull; about 1.8 m at the shoulder, around 1 t. | The nose is debated: a short fleshy muzzle is built, not a long trunk. Coat and tail tuft. | 2.55 m (neck erect) |
| *Glyptodon* | Glyptodont with a domed carapace of rosette osteoderms about 60 % as tall as long, a ring of conical osteoderms on the margin, a head shield, and a tail of 8–9 bony rings ending in a short tube, **no club** (Zurita et al. 2013). 3.3–3.5 m, about 2 t. | Hair on the limbs and belly; color. | 3.3 m |
| *Doedicurus* | Glyptodont with a huge dome carrying a front hump and a tail that ends in a rigid club tube about 1 m long with pits on its widened tip. About 3.6 m, 1.4 t. | The spikes that sat in the pits are not preserved: their shape is inferred. | 3.2 m (about 3.5 m over the club) |

## Lote 4 — Amazonian giants and small mammals

| Species | Documented | Inferred / artistic | Adopted length |
| --- | --- | --- | --- |
| *Purussaurus* | Giant caiman with a 1.40–1.45 m skull, a short and very broad snout and an enormous nasal opening. Total length is contested and has been falling: 12.5 m (Aureliano et al. 2015) down to 7.6–10 m (Paiva et al. 2022). | Body after living caimans; osteoderm rows; banding. | 10.0 m (upper end of the recent range) |
| *Stupendemys* | Largest side-necked turtle: low-arched carapace 2.4 m long with a deep front notch flanked by forward-pointing horns **on the shell**, about 1.1 t (Cadena et al. 2020). | Horns are thought to be male-only; limbs and tail after living podocnemidids. | 3.3 m total |
| *Tupandactylus* | Tapejarid pterosaur with a toothless beak and a huge sail crest stretched between a front bony spine and a rear prong; long neck, long legs, very short tail; filament covering preserved. Wingspan about 3–4 m; older 5–6 m figures are unsupported. | Quadrupedal standing pose with folded wings. **Flight is not built**: the wings are folded fingers, not a flying rig. | 0.95 m standing body |
| *Protypotherium* | Small notoungulate, rodent-like, 5–10 kg, with a **long tail** of at least 18 vertebrae, slender digitigrade limbs and clawed feet. | Fur and speckle pattern; ears. | 0.80 m |
| *Borhyaena* | Sparassodont predator with a large head, a long powerful neck and legs shorter and heavier than a runner's; 23–36 kg, about 0.5 m at the shoulder (Argot 2003). | Foot posture is contested; coat and saddle pattern. | 1.65 m |

## Lote 5 — megafauna and a giant theropod

| Species | Documented | Inferred / artistic | Adopted length |
| --- | --- | --- | --- |
| *Notiomastodon platensis* | The South American gomphothere, common in Brazil (Águas de Araxá, MG, and many others). Adult male 2.5 m at the shoulder and 4.4 t (Larramendi 2016). Short, tall, domed skull held upright; one pair of upper tusks, nearly straight to gently upturned, up to about 1.3 m; no lower tusks; stockier than living elephants. | Trunk, ears, skin and hair are all inferred from living elephants; built bare-skinned. | 3.5 m |
| *Arctotherium angustidens* | Giant short-faced bear. The record individual is estimated at 983–2,042 kg, most likely around 1.6 t (Soibelzon & Schubert 2011), from forelimb bones only; deep broad face, extremely robust forelimbs. **Not recorded in Brazil** (Argentina and Bolivia); Brazilian fossil bears are the much smaller *A. wingei*. | Whole-body proportions, plantigrade stance and short tail after living bears; coat. | 2.6 m |
| *Hippidion principale* | Stocky South American horse, 250–470 kg, type material from the Lagoa Santa caves (MG). Large skull with the nasal notch retracted far back; one toe; short robust cannon bones. | A flexible upper lip is inferred from the nasal region and is contested; it is built as a swollen nose, not a trunk. Mane, coat, tail hair. | 2.3 m |
| *Protocyon troglodytes* | Hypercarnivorous canid related to the bush dog, not a wolf; 25–37 kg from tooth size; skulls and jaws from many Brazilian localities. | Body, ears, tail and coat after living canids; saddle pattern. | 1.3 m |
| *Giganotosaurus* | Carcharodontosaurid, holotype about 70 % complete, 12–13 m; most mass estimates 6–8.5 t. Long, low, narrow skull about 1.6 m with rugose nasals and a low ridge over the eye; femur 1.43 m. Not Brazilian (Neuquén, Argentina). | Arms, hands and feet are not preserved: three small fingers after relatives. Scaly skin and banding. | 12.4 m |

## Lote 6 — Brazilian Triassic and Permian, and a feathered oddity

| Species | Documented | Inferred / artistic | Adopted length |
| --- | --- | --- | --- |
| "Ubirajara jubatus" | **Informal name.** The 2020 description was withdrawn in 2021 and the name is unavailable under the zoological code. The specimen (SMNK PAL 29241), from the Crato Formation, was returned to Brazil in June 2023 and is at the Museu de Paleontologia Plácido Cidade Nuvens, Santana do Cariri (CE). Preserved: neck, back, shoulder girdle, an arm, and integument: a mane of monofilaments lengthening over the back and stiff ribbon-like structures projecting from the shoulders. | No skull, hindlimb or tail is preserved: all three follow *Compsognathus*-type relatives. Ribbon count is ambiguous; two per side are built. The filaments reuse the production feather cover, which is coarser than real monofilaments. | 1.0 m (juvenile) |
| *Prestosuchus chiniquensis* | Large loricatan from Rio Grande do Sul, near-complete skeletons; typically about 5 m, up to about 7 m, with an 88 cm deep narrow skull; limbs held under the body, shoulders lower than hips; paired osteoderm rows on neck and back, a single row on the tail. | Hand and tail tip. The build carries one dorsal osteoderm row, a simplification of the paired rows. | 6.0 m |
| *Dinodontosaurus tener* | Dicynodont from Rio Grande do Sul known from whole skeletons: toothless beak, one pair of tusks, short neck, barrel body, short tail; sprawling forelimbs and upright hindlimbs. Up to 1.8 m and about 250 kg (Morato et al. 2008); the popular 2.4 m is unverified. | Skin: built bare and leathery. | 1.8 m |
| *Prionosuchus plummeri* | Giant temnospondyl of the Pedra de Fogo Formation (PI/MA), known from fragments: very long slender snout with a spatulate tip, very small limbs. The original authors only say it exceeded the largest gharial (5.5 m); the often-quoted 9 m is a later extrapolation. | Body outline, tail, hands and feet after other archegosaurs; smooth skin without crocodile scutes. | 5.6 m |
| *Pampaphoneus biccai* | Anteosaurid dinocephalian from São Gabriel (RS), two skulls (32–36 cm) and sparse postcrania: robust snout, strongly recurved canines, a boss over each eye, slight skull thickening. | The whole body follows *Titanophoneus*; "about 3 m, 400 kg" is a 2023 press estimate for a larger individual. Bare skin. | 3.1 m |

## Pipeline note on quality

The lab reuses the production paleo pipeline (SDF masses → OpenVDB sculpt →
1024 px Cycles bake → 7000/3000/1100-triangle LODs → shared Game Rig naming →
planted-foot 30 Hz clips). It does **not** reuse the hand-authored raptor
canonical cage sculpt, which has no recipe parameterization for new families,
so its surface detail stays below the production raptor.

Lab-only additions sit in `creature_lab/body/` (muzzles, ears, sabres, tusks,
trunks, carapaces, tail clubs, spines, crests, wing fingers, free masses) and
`creature_lab/hide.py` (fur, bare leathery skin, rosette armour, lab
patterns). `paleo/flesh.py` and `paleo/motion.py` are unchanged from `HEAD`,
and `paleo/shading.py` only calls the lab layer for a spec that carries a
`hide`, which no production spec does.

Known approximations: fur and filaments are painted and normal-mapped on the
closed mesh, not cards or strands; mammal gaits use the shared quadruped
plan, so a bear walks like a generic quadruped rather than plantigrade with
its own rhythm; the pterosaur does not fly; sprawling limbs are limited to
the abduction the shared motion plan allows.
