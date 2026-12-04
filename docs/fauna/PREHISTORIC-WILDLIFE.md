# Prehistoric Wildlife (WILDLIFE01–03)

Ten South American prehistoric species and one elite form roam the three wild
regions. The rules, numbers and economy are decided in
[ADR-0042](../decisions/ADR-0042-prehistoric-wildlife.md) and listed in the
[GAME-DESIGN](../GAME-DESIGN.md) section "Proposed — Prehistoric Wildlife".
This page covers the animals themselves: what is known of each, what was
invented for the game, and how the models, motion, sounds and icons are made.
[Evidence](../evidence/ORIGINS-PREHISTORIC-WILDLIFE.md) records the in-game
validation.

## The species

Lengths are snout to tail tip at the recipe default. Several animals are
slightly enlarged so their silhouettes read from the chase camera.

| Wave | Species | Region · habitat | Temperament | Levels | In game | Plan |
|---|---|---|---|---|---|---|
| 01 | Gasparinisaura | Outer Forest · Fern Grove | Passive, flees in a group | 1–4 | 1.7 m | Biped |
| 01 | Buitreraptor | Outer Forest · Dense Forest Corridor | Territorial pair | 4–8 | 1.8 m | Biped, feathered |
| 01 | Bauruemys | River Basin · Primordial Marsh | Passive, armored and slow | 4–7 | 1.1 m | Turtle |
| 02 | Jakapil | Outer Forest · Fern Grove | Defensive | 3–6 | 1.6 m | Biped, armored |
| 02 | Mussaurus | Outer Forest · Conifer Vale | Defensive group | 5–9 | 5.6 m | Biped sauropodomorph |
| 02 | Campinasuchus | River Basin · Dry Banks | Territorial, bite and short charge | 7–11 | 2.2 m | Erect-limbed crocodyliform |
| 02 | Stegouros | Ancient Highlands · Fossil Slopes | Defensive, telegraphed tail blow | 10–14 | 2.4 m | Quadruped, armored |
| 03 | Austroraptor | River Basin · Riparian Woods | Territorial, bite and lunge | 11–15 | 5.0 m | Biped, feathered |
| 03 | Secernosaurus | Ancient Highlands · Highland Vale | Defensive herd | 12–16 | 4.0 m | Quadruped hadrosaur |
| 03 | Aucasaurus | Ancient Highlands · Predator Clearing | Territorial, bite and charge | 16–20 | 6.0 m | Biped abelisaurid |
| 03 | Alpha Aucasaurus | Predator Clearing, every third spawn | Elite territorial | 20–23 | 6.6 m | Biped abelisaurid |

The Tyrannosaurus Rex remains the only apex titan. The Alpha Aucasaurus is a
stronger, darker, scarred elite of its species, not a second boss.

### Known anatomy and game choices

Feathers, colors, patterns and soft tissue are never preserved for these
animals, so every coat is an artistic choice consistent with relatives.

- **Gasparinisaura** — a small elasmarian ornithopod from the Late Cretaceous of
  Neuquén, Argentina, known from several individuals found together. Game: a
  light, long-tailed runner with a horny beak, countershaded olive skin and a
  dappled back. Its passivity and group flight follow the herd-living reading
  of the fossils.
- **Jakapil** — a small, probably bipedal thyreophoran described in 2022 from
  the Cenomanian of Río Negro, Argentina, with a short deep skull and
  osteoderms. Game: two rows of keeled osteoderms along the back and tail and a
  blunt beaked head. It defends itself with a short bite.
- **Buitreraptor** — an unenlagiine dromaeosaurid from the same rocks, with a
  very long, flat snout and many small teeth. Game: feathered body, folded wing
  vanes on the flank, a fan at the tail tip and a dark barred plumage. The pair
  shares one habitat.
- **Mussaurus** — a sauropodomorph from the Late Triassic–Early Jurassic of
  Santa Cruz, Argentina. Its name comes from the tiny hatchlings; adults reached
  several meters and lived in age-grouped herds. Game: an adult on two legs with
  a long neck, a small head and grasping hands, faintly striped.
- **Bauruemys** — a side-necked podocnemidid turtle from the Bauru Group of São
  Paulo, Brazil. Game: a domed carapace with painted scute sutures, a long
  sideways-folding neck, sprawling legs and a slow, armored walk. It never
  attacks. The ADR keeps swimming out of scope; it walks the marsh banks.
- **Campinasuchus** — a baurusuchid crocodyliform from the Adamantina Formation
  of Minas Gerais, Brazil: a land predator with erect limbs and a deep, narrow
  skull. Game: banded hide, two rows of dorsal osteoderms, a gaping windup and a
  short charge.
- **Austroraptor** — a large unenlagiine from the latest Cretaceous of Río
  Negro, with a long low skull of conical teeth and short arms. Game: storm-grey
  plumage with a rufous accent, large folded wings and a wide tail fan, a fast
  bite and a lunge. The fish diet is presentation only.
- **Stegouros** — a small ankylosaur from the Magallanes region of Chile,
  described in 2021, whose tail ends in a flat weapon of paired osteoderms. Game:
  low armored body, rows of osteoderms and the frond-shaped tail blade. Its
  planted sweep is telegraphed by a long windup.
- **Secernosaurus** — a small hadrosaurid, the first described from South
  America. Game: a duck-billed grazer that moves on four legs and rears on
  its hind legs to strike, with reed stripes along the flank.
- **Aucasaurus** — an abelisaurid from the Anacleto Formation of Neuquén,
  Argentina, with very short arms and low bumps where its relative Carnotaurus
  has horns. Game: brow bosses, rows of enlarged feature scales along the flank,
  a heavy bite, a tail sweep and a charge. The Alpha is larger with scars and a
  near-black coat.

### Behavior, combat and rewards

The authority runs every species with the existing temperaments, `FaunaAttack`,
`FaunaCharge` and colossal contact (ADR-0042 §1). Defensive herds alert and
defend kin. Territorial animals chase intruders inside their habitat.
Stegouros and both Aucasaurus forms use planted contact attacks (`HeavyBite`,
`TailSweep`), so the client keeps their server clips (`effects/mod.rs`).
Wild residents give experience, never tokens or Tupi Coins. Their loot tables,
the five materials, the five alternative recipes and the market stock are in
ADR-0042 §5–7.

Genetics go through the shared Genetic Core: each species has a `wildlife`
profile with a level band and defense, and individuals roll the same genes as
every other creature. Visual variants are separate: two extra paint atlases per
species cycle with the spawn generation (`assets/creatures/titan_skins.json`),
the same for every observer and LOD. A variant never reveals genes or stats.

## Production pipeline

One generator package builds all eleven models:
`tools/assets/generators/paleo/` with the importable family table
`tools/assets/generators/paleo_family.py`.

| File | Responsibility |
|---|---|
| `species.py` | One anatomical spec per species: plan, trunk, limbs, neck, head, tail, girths, cover, pattern and features |
| `body.py` | Parametric skeleton: joint landmarks and Game Rig rest bones (sprawling limbs use `abduct`) |
| `flesh.py` | Signed-distance masses on the skeleton, plus features (osteoderms, shell, beak, duck bill, frond tail, feathers, brow bosses, feature scales) |
| `shading.py` | Cover weights painted on the sculpt and the procedural hide (countershading, pattern, scales, plumage, shell, eyes, mouth) |
| `uv.py` | Region-seamed UV islands on the shared unwrapper |
| `motion.py` | The 30 Hz clip library on the shared quadruped leg solver and gait |
| `variants.py` | The two paint-only variants per species, written for every LOD |
| `__init__.py` | The build: sculpt, runtime LODs, bake, rig, motion, variants and export |

Build one species without publishing to inspect it, then publish through the
factory (both commands take the factory lock):

```bash
python3 tools/assets/cli.py build gasparinisaura
python3 tools/assets/cli.py inspect gasparinisaura
```

### Budgets

| LOD | Triangles | Color and normal | Occlusion, roughness, metal |
|---|---:|---:|---:|
| 0 | 7,000 | 1024 px | 512 px |
| 1 | 3,000 | 512 px | 256 px |
| 2 | 1,100 | 256 px | 128 px |

One material and one primitive per LOD, 26 to 30 joints, inside the creature
budget (10,000 / 5,000 / 2,000 triangles, 40 bones, 16 MiB per asset). LOD1 and
LOD2 decimate LOD0, so they keep its UV islands and bake. The client selects
the level from the projected size (`roster/mesh_lod.rs`): the standing height,
or half the length when larger, so a long low animal such as Bauruemys keeps its
detail as long as a tall one with the same screen footprint.

### Rig

Every species shares the joint names that the client's `AnimalChain`, Living
World and ground contact expect: `pelvis/spine_01/spine_02`, `neck_01/neck_02`,
`head/jaw`, `tail_01…`, hind limbs `thigh/shin/foot/toe`, and either biped arms
`arm/forearm/hand` or planted forelimbs `upperarm/forearm/hand/finger`. Weights
come from mass ownership with a split mouth for the jaw. The shared blend widths
were tuned on 2 m bodies, so they widen in proportion for longer species; a 6 m
hip then bends through the charge without tearing.

### Clips

All species: `Idle`, `Walk`, `Run`, `LookAround`, `Alert`, `Feed`, `Hit` and
`Death`. Offensive clips by species (contact frame at 30 Hz, authority ticks × 1.5):

| Species | Clips |
|---|---|
| Jakapil | `Attack` (8) |
| Buitreraptor | `Attack` (7), `AttackLow` (9) |
| Mussaurus, Secernosaurus | `Attack` rear strike (11, 12) |
| Campinasuchus | `Attack` (8), `Windup`, `Charge` |
| Austroraptor | `Attack` (8), `AttackLow` (10), `Windup`, `Charge` |
| Stegouros | `HeavyBite` (15), `TailSweep` (24) |
| Aucasaurus / Alpha | `HeavyBite` (15 / 17), `TailSweep` (14 / 15), `Windup`, `Charge` |

Walk, Run and Charge strides match the authoritative step sizes at 20 ticks per
second, so stance feet do not slide. Turning is the client's heading rotation.
Fleeing plays `Run`. Breathing is the Living World overlay on `Idle`, and idle
gestures pick `Feed`, `LookAround` and `Alert` from each profile
(`assets/presentation/living.json`).

### Sounds

Each species is voiced as a sized relative of the closest existing family in
the Audio Factory (`profiles` in `tools/audio/recipes/creatures/*.json`). The
profile reuses already-pinned CC0 and CC BY recordings, pitch-shifted, with the
same mastering. No film or game audio is used.

| Family recipe | New voices (semitones) |
|---|---|
| raptor | Buitreraptor (+4), Austroraptor (−2) |
| carnotaurus | Aucasaurus (+2), Alpha Aucasaurus (−1) |
| ankylosaurus | Stegouros (+3), Jakapil (+7), Bauruemys (+5, no attack) |
| terror-bird | Gasparinisaura (+6, no attack) |
| ancestral-brontosaurus | Mussaurus (+10), Secernosaurus (+6) |
| irritator | Campinasuchus (+4) |

### Icons

- Species portraits for the Auto-Farm radar: `tools/assets/previews/render_icons.py`
  renders them from the published LOD0.
- Material icons: `tools/ui/wildlife_icons.py` models them from primitives in the
  forge-icon studio.

## Adding a species

1. Add the authoritative form, habitat and residents to the region catalog and
   the genetics, loot and items (append-only ordinals, as in ADR-0042).
2. Add a plan, speeds and clips to `paleo_family.py`, a palette, a length and an
   anatomical spec to `species.py`, two paint variants to `variants.py`, and a
   recipe in `asset_source/creatures/`.
3. Build and inspect, then add its skins to `titan_skins.json`, a living rig
   entry, names, radar portrait, a height for mesh LOD and an audio profile.

## Future capture

Mussaurus, Secernosaurus, Stegouros, Austroraptor and Aucasaurus are the
documented capture candidates (ADR-0042 §9). A capture would turn the wild
individual into an owned mount instance and keep its rolled genes. The rig
already shares the mount joint names, but no saddle socket, rider pose or
ownership exists yet. Nothing in this stage tames, owns or sells an animal.

## Limitations

- No eyelid blink and no modeled teeth: eyes, gums and teeth are painted.
- No turn-in-place clip; the body rotates with the heading.
- Bauruemys and Austroraptor do not swim or fish; the authority has no water
  behavior.
- The bestiary screen is future work. The table above and the region catalog
  are its data.
