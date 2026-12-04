# Evidence: Mount Artisan and mount gear (ECO05, ADR-0040)

Branch `phase/origins-mount-artisan`, stacked on the first-person fix and ECO04. Native Linux release client and server (`cargo build --release`), a disposable loopback world (`scripts/origins-mount-gear-demo.sh`) on the private sway display, NVIDIA RTX 4060 Laptop, Vulkan. Nothing is deployed.

[Recording (77 s, at 1.5× speed)](media/origins-mount-artisan/mount-gear-demo.mp4): the Mount Artisan crafts the raptor bone barding (10 TC) and the trail saddle (free), its Equipment tab lists them; at Casa da Montaria the gear panel compares the stats, refuses a change on the ridden dinosaur, and after a dismount installs both; the explorer remounts with 124/124 HP.

## Linux reference captures

| Case | Capture |
| --- | --- |
| Artisan, Fabricar: barding with slot, modifiers, durability and fit | ![craft](media/origins-mount-artisan/craft-barding.jpg) |
| Artisan, Equipamentos: both pieces, signed "Feita por #1" | ![gear](media/origins-mount-artisan/artisan-gear.jpg) |
| Stable: genes → now → with the barding (Vida 99 → 114, Defesa 4 → 16, 3,0 → 2,8 m/s) | ![compare](media/origins-mount-artisan/compare.jpg) |
| Stable: equip refused while riding | ![riding](media/origins-mount-artisan/riding-refused.jpg) |
| Stable: barding and saddle installed (Vida 99 → 124, Defesa 4 → 18) | ![equipped](media/origins-mount-artisan/equipped.jpg) |
| Mounted explorer (own view) and the same raptor seen by a second explorer | ![mounted](media/origins-mount-artisan/mounted.jpg) ![observer](media/origins-mount-artisan/observer.jpg) |
| Composition close-ups from the published assets (`mounted.py --armor`, Idle and Run) | ![idle](media/origins-mount-artisan/barding-idle.jpg) ![run](media/origins-mount-artisan/barding-run.jpg) |

The world's ledger after the run: both pieces `crafted` by `#1`, `Equipment` at `mount:1:body` and `mount:1:saddle`, gear receipts 1 and 2. The economy report is balanced: 5,000 TC merchant funding minted, the barding's 10 TC paid as a system fee, nothing else minted.

The first barding followed the saddle's legacy back ellipse and sat low under the blanket; it was refitted to the flank measured from `raptor_forest` (`tools/assets/previews/measure_flank.py`) before these captures. At the default third-person camera the young raptor's barding is a small detail (the blanket and the rider's leg cover its top); the close-ups show the whole piece.

## Validation (targeted, under the shared lock)

| Command | Result |
| --- | --- |
| `cargo test -p tbg-world-protocol` | all pass, including `eco05_mount_gear_wire_contract` (5) |
| `cargo test -p tbg-world-core` | 98 pass, including `eco05_mount_gear_contract` and the `mount_gear` unit test |
| `cargo test -p tbg-world-backend --test distributed_fixes content_pack` | 2 pass |
| `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test mount_artisan_pg -- --ignored` | 1 pass (9.4 s) |
| `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test preview_accounts --test weaponsmith_pg -- --ignored` | 2 + 1 pass |
| `cargo test -p tbg-world-server --lib` | 23 pass, 3 ignored |
| `cargo test -p tbg-world-client --lib` | 146 pass, including the gear sync, comparison and registry-fit tests |
| `python3 tools/assets/cli.py build raptor_bone_barding` | built, 600 triangles (budget 800) |

## Pending

- **Windows and desktop web** parity for the gear panel, the artisan tabs and the barding: not run (web phase deferred).
- **Full suite**, clippy and `backend_migrations_pg` (failing before this change, as on ECO04): not run.
- **Owner visual review** of the barding (`visual_review: pending`) and of the gear panel.
