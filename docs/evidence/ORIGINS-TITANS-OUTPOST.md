# Titans and the Outpost Vault

The integration includes the cinematic entry and explorer faces from PR #128, the terrain and route edges from PR #127, and the two wild dinosaurs, Mount Stable, field weapons and Outpost Vault. The native client and server use wire profile 1.13 and content catalog revision 13.

## Where to play

Open the tactical map with **M**. The Titan Clearing in the Outer Forest is home to the defensive Ancestral Brontosaurus. The Fossil Escarpment in the Ancient Highlands is home to the territorial Tyrannosaurus Rex. Both encounters have an authoritative body, attack timing, leash, ordinary Ground Loot and a respawn. Their map icons identify the habitats even while the residents are respawning.

In the capital, approach the counter marked **Outpost Vault** and press **G**. The three tabs move weapons, items or coins between the explorer and personal storage. To change a full loadout, deposit one weapon first, then withdraw its replacement. Keys **1** and **2** select the carried weapons. The six weapon profiles are side views rendered from the actual game equipment. At the **Mount Stable**, each owned species occupies a single card and keeps its own coat. A new explorer starts with a Raptor. The two wild titans are encounter animals.

[Linux vault counter](media/origins-titans-outpost/vault-world.jpg) · [Weapons before transfer](media/origins-titans-outpost/vault-menu.jpg) · [Weapons after transfer](media/origins-titans-outpost/vault-transfer.jpg) · [Owned mounts](media/origins-titans-outpost/stable-menu.jpg) · [Six equipment models](media/origins-titans-outpost/arsenal.jpg)

## Creature art

Both Blender masters, editable sculpts, close-range and distance meshes, baked animation curves, surface maps and original sound recipes ship with the project. Each wild species has three persistent spawn appearances. The scale plate compares the production explorer, forest Raptor and both titans. The studies show the profile, front, three-quarter view, head, skin and joints. [Masters and anatomical references](../../asset_source/creature_realism/TITANS.md) · [Scale](media/origins-titans-outpost/titan-scale.jpg) · [Brontosaurus study](media/origins-titans-outpost/brontosaurus-study.jpg) · [Tyrannosaurus study](media/origins-titans-outpost/tyrannosaurus-study.jpg)

The Brontosaurus measures 29.83 m in its rest pose and has 18 clips. Tyrannosaurus measures 13.04 m and has 20 clips. Both use 1024, 512, 256 and 128 px atlases across their four mesh levels. The editable master notes list triangle counts, file sizes and material counts for each LOD. The 21-second Blender reel samples locomotion, feeding, attacks and death. The forest recording below uses the live game client. [Animation reel with audio](media/origins-titans-outpost/titan-motion.mp4) · [Skin variants](media/origins-titans-outpost/titan-skins.jpg) · [Ground contact studies](media/origins-titans-outpost/brontosaurus-contacts.jpg)

## Linux gameplay

[Brontosaurus in the Outer Forest](media/origins-titans-outpost/bronto-world.jpg) · [Forest gameplay recording](media/origins-titans-outpost/bronto-world.mp4) · [Rider beside the Brontosaurus](media/origins-titans-outpost/bronto-close.jpg) · [Rex on the Fossil Escarpment](media/origins-titans-outpost/rex-world.jpg)

The release client recorded **32.84 FPS average and 38.02 ms p95** over 166 frames in 5.06 seconds beside the Brontosaurus. The run used Vulkan on an RTX 4060 Laptop GPU at 1440 × 870 in Xvfb with VSync disabled. The measurement preceded the first-person visibility correction. The final seven-second forest recording shows the full animal grazing and both hands clear of the face. Capacity at 1,000 distributed players remains unmeasured in this pass. [Recorded measurements](media/origins-titans-outpost/bronto-profile.json)

## Gameplay and persistence checks

A local PostgreSQL 19 world served the actual native client. A disposable explorer owned a starter Raptor, two historical Carnotaurus coats with 47 and 18 XP, and an Ankylosaurus with zero XP. The stable showed three species. Carnotaurus kept its crimson coat and showed 65 XP. Separate checks exercised privilege, range and the two-weapon limit. In the live UI the explorer deposited the Flint Blunderbuss and withdrew the Musket. The server retained the crossbow and musket at revision 7. Both the open vault and quick slots reflected the acknowledged transfer. The vault transaction test covered deposit, withdrawal, reconnect, isolation and replay. The migration test filled all 120 regular storage slots and verified item identity, durability, upgrade level and binding after conversion.

The targeted Rust checks covered mount ownership and experience, catalog stability, private wire frames including full storage, invalid quantities, stomp timing against two players, opposite bite and tail arcs, and the four mesh levels with hysteresis. All compilation used the shared two-job host lock. The migration scenario can be rerun with `scripts/origins-vault-migration-test.sh`. [Persistence and protocol contract](../contracts/C016-outpost-vault.md) · [Stable and equipment decision](../decisions/ADR-0034-owned-stable-and-vault.md)

## Event integration

The playable wild residents use regional rewards. The cooperative Awakening of the Titans event has a pair of EXP-compatible boss definitions with separate encounter health, contributions, minimum participation, proportional reward and scatter settings. The independent EXP implementation owns event scheduling and the shared reward ledger. A live cooperative payout and five-player event recording await its integration. [Proposed rules](../GAME-DESIGN.md) · [Boss definitions](../../content/backend/world_bosses)
