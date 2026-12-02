# Farm workers and first-time character selection

## Account creation

The bilingual account portal at `/account/?signup=1` shows the three published player portraits before registration. The selected character also appears in a larger portrait with its localized description. An installation with a configured mail transport offers email registration and personal-key registration. The personal-key flow opens directly on an installation without a mail transport. The personal key stays masked until revealed.

The server validates the selected catalog identifier. A pending email registration retains the choice until confirmation. Existing pending registrations default to the Explorer. Personal-key enrollment stores the choice in the same transaction that creates the first character.

A disposable PostgreSQL 19 instance, a local mail sink and a real authoritative server exercised one first WebSocket connection per appearance. The test observed Explorer, Soldier and Adventurer on the owners' replicated rows, including both registration modes. The session-rotation, recovery and observer checks in the same fixture passed. Under the shared validation lock, `scripts/origins-db-fixture.sh cargo test --locked --offline -p tbg-world-server --test preview_accounts -- --ignored` reported one passing test.

Headless Chromium selected each of the two pictured characters, registered the Soldier with a personal key and observed the same selection after signing out and signing back in. The check observed zero JavaScript errors. The captures show the actual HTML served by the disposable game server. [Portuguese at 1280 × 720](media/farmers/signup-pt-1280.webp) · [English at 1920 × 1080](media/farmers/signup-en-1920.webp)

## Farm workers

Three procedurally sculpted outfits share the project's human skeleton and sixteen animation states. Each GLB contains its skinned mesh and baked materials. The grower wears a broad-brimmed hat and a seed pouch. The storekeeper has a tied bun, a strapped apron and two pockets. The carter wears a work cap, shoulder yoke and cargo satchel. Locomotion uses the authoritative positions. A six-joint gesture follows replicated station work with a short fade at each transition.

| Content identifier | Presentation asset | LOD0 triangles | LOD1 triangles |
| --- | --- | ---: | ---: |
| farmer-grower | farmer_grower | 4,698 | 1,972 |
| farmer-storekeeper | farmer_storekeeper | 4,698 | 1,972 |
| farmer-carter | farmer_carter | 4,700 | 1,972 |

Blender 4.5.17 LTS produced both detail levels from each source recipe. The factory validated all three without findings. The Blender studio imports each published LOD0, plays its Idle clip and lights the group in one render. [Studio lineup](media/farmers/farmers-studio.webp)

```sh
python3 tools/assets/cli.py validate farmer_grower farmer_storekeeper farmer_carter
blender -b -t 4 --factory-startup -P tools/assets/previews/farmers.py -- /tmp/farmers-studio.png
```

The native game client passed `cargo check --locked --offline -p tbg-world-client --lib`. The studio photograph covers asset appearance. Live scene placement and station gestures require the integrated farm simulation. Windows and WebGL2 game visual correspondence remain pending.
