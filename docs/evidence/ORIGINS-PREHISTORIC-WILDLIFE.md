# Evidence: Prehistoric Wildlife (WILDLIFE01–03, ADR-0042)

[ADR-0042](../decisions/ADR-0042-prehistoric-wildlife.md) · [Species guide](../fauna/PREHISTORIC-WILDLIFE.md) · [Desktop contract](../ui/DESKTOP-UI-CONTRACT.md#prehistoric-wildlife-wildlife0103-adr-0042)

Branch `phase/origins-prehistoric-wildlife`, stacked on the environment overhaul
(ENV07–ENV12, `c142cc5c`) and the Life and Justice core. Native Linux release
client and server from this branch (`cargo build --release`, client and server
in separate calls), the published `assets/`, 1920 × 1080, High detail, Vulkan on
the NVIDIA RTX 4060 Laptop. Every client ran on a private GPU-presented Sway
output (`scripts/origins-private-display.py`), never on Xvfb. Nothing is
deployed.

The world is a disposable loopback authority on a fixture PostgreSQL
(`scripts/origins-wildlife-demo.sh`). It issues two development explorers, A and
B, places them 6 m south of a habitat centre (B 2.5 m east of A), and restarts
with both moved to the next habitat. A uses the chase camera and B the
first-person camera, both connected at the same time, so every habitat below is
seen by two clients at once.

[Recording (30 s)](media/origins-prehistoric-wildlife/wildlife-two-clients.mp4): three habitats,
explorer A's chase camera on the left and explorer B's first person on the
right, recorded at the same time: Gasparinisaura and Jakapil in the Fern Grove,
the Austroraptor pair in the Riparian Woods and the Aucasaurus in the Predator
Clearing.

## Habitats, wave by wave

Each row pairs explorer A (chase camera, left) and explorer B (first person,
right) at the same moment. All eleven models were published for these
captures, so no substitute model is active.

### WILDLIFE01 — Gasparinisaura, Buitreraptor, Bauruemys

![Wave 1](media/origins-prehistoric-wildlife/wave-01.jpg)

| Habitat | What the captures show |
| --- | --- |
| Fern Grove (Outer Forest) | The Gasparinisaura group grazes beside the two Jakapil and walks past both explorers without attacking. |
| Dense Forest Corridor (Outer Forest) | The Buitreraptor pair crosses the path. In an earlier pass in the same world, the pair attacked B's mount until it fell. |
| Primordial Marsh (River Basin) | Three Bauruemys walk the bank in a line at the slow armored walk. |

### WILDLIFE02 — Jakapil, Mussaurus, Campinasuchus, Stegouros

![Wave 2](media/origins-prehistoric-wildlife/wave-02.jpg)

| Habitat | What the captures show |
| --- | --- |
| Fern Grove (Outer Forest) | A Jakapil with its two osteoderm rows walks in front of B, and Gasparinisaura graze behind it. |
| Conifer Vale (Outer Forest) | The Mussaurus herd walks around both explorers, with long necks and small heads. |
| Dry Banks (River Basin) | Two Campinasuchus walk near the explorers on erect limbs, with the banded hide and dorsal osteoderms. |
| Fossil Slopes (Ancient Highlands) | Two Stegouros walk beside the explorers, with the frond-shaped tail blade and osteoderm rows. |

### WILDLIFE03 — Austroraptor, Secernosaurus, Aucasaurus

![Wave 3](media/origins-prehistoric-wildlife/wave-03.jpg)

| Habitat | What the captures show |
| --- | --- |
| Riparian Woods (River Basin), 20 m outside | The Austroraptor pair walks among the trees, with folded wings and the storm-grey plumage. |
| Riparian Woods, inside the territory | Both level-1 explorers were placed 6 m from the centre. The pair attacked at once: B was at 46 / 120 HP by the first still, then both were defeated ("Você caiu (vida 0) — derrotado pela natureza") and respawned nearby on foot. This is the territorial behavior of an 11–15 predator against a new explorer. |
| Highland Vale (Ancient Highlands) | The Secernosaurus herd stands on four legs around B, with the duck bill and reed stripes. |
| Predator Clearing (Ancient Highlands) | The Aucasaurus walks beside both explorers, with brow bosses and rows of flank feature scales. The orange label in B's view is a Megatherium Alpha's name plate further back. |

## Species portraits

The Auto-Farm radar and target plate portraits, rendered from each published
LOD0 (`tools/assets/previews/render_icons.py`):

![Portraits](media/origins-prehistoric-wildlife/portraits.jpg)

## Two clients

Every capture above ran two clients on one authority at the same time. Each
HUD counts "1 online por perto", A's chase camera shows B's explorer with its
name plate, and B's first-person view shows the same animals that A sees.
Animals, attacks, mount falls, defeats and respawns are decided by the
authority and reach both clients.

## Before and after

The same scene and procedure, with the release client, server, content and
assets of `c142cc5c` (before: the environment overhaul tip) and of this branch
with all eleven models published (after). Explorer A stands at (−1,200, 1,950) cm
in the Outer Forest, 8.5 m south of the Fern Grove centre, in the chase camera,
and about 30 s of frames (3,500 samples) are profiled after the world is
ready. Runs alternated after/before on a host with no other Blender or Cargo
job (GPU 0–36 % before each run, from the other desktop apps).

| Run | Frame p50 ms | p95 | p99 | FPS | 1 % low | Frames > 16.7 ms | World update p50 ms | Mesh entities | GPU images MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| after-7 | 11.38 | 15.30 | 18.50 | 87 | 49 | 58 | 5.40 | 15,228 | 1,366 |
| before-7 | 13.15 | 16.75 | 19.46 | 77 | 48 | 120 | 5.06 | 15,167 | 1,319 |
| after-8 | 11.24 | 15.25 | 18.20 | 89 | 49 | 55 | 5.21 | 15,226 | 1,350 |
| before-8 | 12.78 | 16.47 | 19.07 | 80 | 48 | 107 | 4.98 | 15,169 | 1,328 |
| after-9 | 11.54 | 15.05 | 17.72 | 87 | 49 | 41 | 5.60 | 15,226 | 1,350 |
| before-9 | 13.00 | 16.46 | 19.17 | 78 | 49 | 96 | 5.01 | 15,170 | 1,328 |

**No frame-time regression.** In all three pairs the after build was faster
(87–89 against 77–80 FPS, about half the frames over 16.7 ms). The before
build lacks the ECO02–ECO06 economy chain that this branch also carries (86
commits), so the comparison is not of the wildlife alone. The costs that
clearly belong to the new animals are small: about 60 more mesh entities, 22–38
MiB more GPU images, and 0.2–0.6 ms more world update per frame (CPU).

An earlier set of six pairs ran while another session rendered Blender
galleries and seven species still used substitute models. Its uncontended runs
showed the same picture (after 117–118 FPS, before 105–111 FPS). The
contended runs ranged from 46 to 97 FPS, with the after build lower in four of
the six; they depend on the other job's load and are not used here.

## Models

All eleven pass the factory validation (closed manifold, budgets, rig, clip
contact frames) and are published with provenance (`generator 0.1.0`,
`third_party_inputs: []`). Counts are read from the published GLBs; each LOD0
also has two paint variants at 1024 px.

| Species | LOD0 tris | LOD1 tris | LOD2 tris | Joints | Clips | LOD0 MiB |
| --- | ---:|---:|---:|---:|---:|---:|
| gasparinisaura | 6,998 | 2,998 | 1,100 | 28 | 8 | 3.4 |
| jakapil | 6,998 | 3,000 | 1,098 | 28 | 9 | 3.4 |
| buitreraptor | 7,000 | 3,000 | 1,100 | 28 | 10 | 3.4 |
| mussaurus | 7,000 | 3,000 | 1,098 | 28 | 9 | 3.7 |
| bauruemys | 7,000 | 3,000 | 1,098 | 26 | 8 | 3.1 |
| campinasuchus | 6,996 | 3,000 | 1,098 | 30 | 11 | 2.7 |
| austroraptor | 6,994 | 3,000 | 1,100 | 28 | 12 | 3.3 |
| stegouros | 6,994 | 3,000 | 1,098 | 30 | 10 | 3.2 |
| secernosaurus | 7,000 | 2,998 | 1,098 | 30 | 9 | 3.8 |
| aucasaurus | 6,996 | 2,998 | 1,098 | 28 | 12 | 3.4 |
| aucasaurus_alpha | 7,000 | 3,000 | 1,100 | 28 | 12 | 3.6 |

## Validation

| Check | Result |
| --- | --- |
| `cargo build --release -p tbg-world-server` and `-p tbg-world-client` (separate calls, under the shared lock) | built; these binaries ran every capture above |
| Authority startup with the branch content (`serve --dev`) | loads; the workshop validator accepts the five alternative recipes (ECO03-A2) |
| `python3 tools/assets/cli.py build <eleven ids>` | eleven built, validated and published |
| Two clients on one authority, nine habitats | captures above |
| After the captures: merge of the latest `phase/origins-env-overhaul` (ENV evidence, census fix) and `phase/origins-life-justice` (Botica icons, lives counted from one), release rebuild | client rebuilt (server unchanged); `serve --dev` reaches ready with the merged content manifest |
| `packaging/linux/package.sh` and `install.sh` | `e9a78130` installed locally; 11 creature folders and the species portraits present |

## Pending (deferred, not run on this front)

Queued for consolidation, under the shared lock:

```bash
cargo test -p tbg-world-core
cargo test -p tbg-world-backend --test distributed_fixes content_pack
cargo test -p tbg-world-client --lib titan_skins autofarm living roster::mesh_lod
scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test frontier_forge_pg --test weaponsmith_pg -- --ignored
```

- **Windows and desktop web:** no captures. Windows is pending; the web phase is deferred by owner rule.
- **Full suite, clippy, balance gate:** not run.
- **Owner sign-off** on the look of the eleven creatures and their sounds.
- **Not captured in game:** each lifetime paint variant side by side, the five
  materials in the Hunter's Bag and the Resource Market, the five alternative
  recipes at the Forge, and the Alpha Aucasaurus.

## Limitations

- **Procedural anatomy.** The eleven models are signed-distance sculpts with
  a procedural baked hide, inside the 7,000-triangle creature budget. They read
  well from the chase and first-person cameras. Close up they have less surface
  detail than the hand-tuned titans (Tyrannosaurus Rex, Carnotaurus).
- **Sounds are relatives.** Each voice is a pitch-shifted profile of the
  nearest existing family, built from already-pinned CC0 and CC BY recordings.
  No species has its own recording yet.
- **No water behavior.** Bauruemys walks the marsh bank and does not swim. The
  Austroraptor's fish diet is presentation only (ADR-0042, *Not done*).
- **The Alpha Aucasaurus** is every third spawn of the Predator Clearing. The
  captures show the regular Aucasaurus. The Alpha appears in the portraits and
  in the factory build, but it was not staged in the world, because that needs
  two Aucasaurus kills first.
- **No capture, taming, ownership or sale** of the new animals, and no
  bestiary screen. Its data is in the species guide.
- **Capture tooling.** The older route scripts (`origins-frontier-tour.py`,
  `origins-farmer-contract.py`) still pin wire 1.13 and cannot drive this
  branch's 1.19 world. The captures place the explorers through the database
  instead (`scripts/origins-wildlife-demo.sh`).
