# Lunar Frontier

[ADR-0054](../decisions/ADR-0054-lunar-frontier.md) · [C030](../contracts/C030-lunar-frontier.md) · [Living Skies baseline](STATUS.md)

## Audit and integration

The branch extends `6a14cc84` from Living Skies on Origins 0.8.1. The existing climate server, persisted climate seed, region barriers and client clock remain the authority path. The server now sends a quantized lunar phase offset. The client shares transmitted sunlight and moonlight among the sky dome, the directional light and the pond material. The minimap shows the hour and phase in Portuguese or English. It is part of the regular HUD hierarchy and follows F10 photo mode.

The city uses 11 anchors from existing lodge windows, workshop and player-market lamps, the tavern, the forge and the civic hearth. Shared procedural effects add flame and a capped light pool at authored locations. In this pass, existing static civic lights cover the tested sites. The Forest, Basin and Highlands retain their atmosphere and weather profiles. The water uses the existing pond shader and two shared shore materials, with the fixed glint replaced by the reflected solar and lunar directions.

The Audio Factory produced three 3.60-second hearth takes from moxobna's pinned CC0 recording `fs_62487`. The nearest audible lit hearth can play one low-priority positioned cue every 3.85–5.15 seconds. Its gain follows the existing light's intensity and the audio mixer. [Audio provenance](../../tools/audio/provenance/registry.json)

The equipment audit found the existing `item_instances`, `inventory_slots`, `equipment_slots`, crafting revisions, outbox receipts and forge. A belt lantern can exercise the full crafting, ownership and fuel path without occupying a hand. Existing equipment recipes serve weapons and mount pieces, and a light instance will need its own supported workshop output and bag view. Wood, plant fiber, fiber rope, treated leather and bone plates have established acquisition paths. Ore remains unavailable. Handheld fire needs authored sockets and an authoritative hand-occupancy rule for the starter bow and other two-handed weapons.

The Asset Factory now builds the Explorer Torch, Resin Torch, Clay Oil
Lamp, Frontier Belt Lantern, Saddle Lantern and Portable Campfire. Each
has a 256×256 inventory icon, two GLB LODs with the same attachment and
flame marker names, and a provenance record. The shader supplies flame
and light for future live equipment instances.

## Phase gates

| Phase | Scope and acceptance |
| --- | --- |
| LUN00 | Reuse audit, [contracts](../contracts/C030-lunar-frontier.md), and Living Skies visual and timing baseline. |
| LUN01 | Seed-derived offset on the existing clock, canonical wire limits, migration compatibility, two sockets, handoff, restart and clock rebind checks. |
| LUN02 | Inclined continuous orbit, eight phase references, disk and terrain-scale sky rendering. Capture phase changes through the renderer. |
| LUN03 | Terrain, water, fog and shadow response. Verify phase, altitude and cloud attenuation, and preserve night visibility. |
| LUN04 | Bounded flame and light budgets using the native renderer and real scene distances. Verify pooling, fades and allocation bounds. |
| LUN05 | Asset Factory models and icons for all six pieces, with attachment and flame markers across both LODs. First- and third-person fit review requires the item and hand contracts. |
| LUN06 | Live forge outputs, owned instances, fuel projection and durable settlement, including replay, full bags and reconnect. |
| LUN07 | Authored grip and transitions for handheld lights with server-side two-handed weapon interlocks. |
| LUN08 | Belt and saddle lights with per-rig attachments, handoff and nearby player visibility. |
| LUN09 | Durable, bounded, collision-checked campfires with AOI, downtime expiry and a two-player fixture. |
| LUN10 | City sources at authored sites, deterministic dusk timing, close and distant views, and bounded native point lights. Builds on LUN04 independently of portable equipment. |
| LUN11 | Cloud, rain and wind presentation. Audio Factory soundscape and authoritative weather effects on owned light instances once LUN06–LUN09 exist. |
| LUN12 | Native Linux and Windows coverage, all profiles and sustained performance including multiple handheld lights and campfires. |

## Validation

Use [Origins validation](../VALIDATION.md) and the [Living Skies test plan](TEST-PLAN.md) with the locked Rust version and the shared two-job compilation lock. The wire and catalog now require matching builds. Use an offline `rebind-catalog` with the predecessor digest for a disposable or preview database upgrade. Keep release and installation decisions outside this work front.

### Authority and protocol

- `cargo test --offline --locked -p tbg-world-core --lib climate::lunar` passed 2 tests. The seed domains and phase reference points remain stable around the cycle boundary.
- `cargo test --offline --locked -p tbg-world-core --test p06_content_contract` passed 9 tests, including catalog 17 compatibility and bounds on new tuning.
- `cargo test --offline --locked -p tbg-world-protocol` passed. The new canonical fixture has a 66-byte body and the largest permitted body is 114 bytes.
- `cargo test --offline --locked -p tbg-world-server --lib runtime::climate::tests` passed 2 scoped tests. `scripts/origins-db-fixture.sh cargo test --offline --locked -p tbg-world-server --test living_skies_pg` passed on PostgreSQL 19. The real fixture rebinds catalog 17 to 18 and observes the same offset across two sockets, handoff, restart, reconnect and a duration change.

### Native client and assets

- `cargo check --offline --locked -p tbg-world-server -p tbg-world-loadtest -p tbg-world-client --bins` and `cargo build --release --offline --locked -p tbg-world-client --bin tbg-world-client` passed on Linux.
- Focused `tbg-world-client --lib` filters `game::sync::climate`, `game::scene::atmosphere`, `game::lighting` and `game::hud::lunar` passed 5, 11, 5 and 1 tests respectively.
- The Audio Factory registry validated 965 entries. The three hearth takes total 97 KiB. Audible in-game listening and mix sign-off are pending.
- `python3 tools/assets/cli.py validate explorer_torch resin_torch clay_oil_lamp frontier_belt_lantern saddle_lantern portable_campfire` passed. The 12 GLBs total 1,259,944 bytes and the six icons total 248,842 bytes. The Linux Asset Lab reported `Ready`, one material, 730 triangles and both named markers on the Explorer Torch. It also loaded the Frontier Belt Lantern on the base explorer's `hip` socket during idle. [Torch](lunar-evidence/assetlab-explorer-torch.jpg) · [Belt socket](lunar-evidence/assetlab-belt-lantern.jpg)

### Linux render captures

The native release client rendered these views at 1920×1080 on the RTX 4060
Laptop GPU. Each client connected to a local server backed by a fresh
PostgreSQL 19 database. The fixture set its initial virtual hour and seed.
The resulting phases and weather came through the live binary protocol.

| Scene | Observed |
| --- | --- |
| Explorer City around 20:32 | The minimap displayed the new moon in Portuguese. Photo mode hid the HUD. A nearby photo-mode view shows the civic hearth lit. [HUD on](lunar-evidence/city-new-moon-hud.jpg) · [Hearth close-up](lunar-evidence/city-assembly-hearth.jpg) |
| Explorer City around 20:33 during rain | The authority sent 963‰ precipitation. The civic hearth remained lit with a smaller visible flame. [Hearth during rain](lunar-evidence/city-assembly-hearth-rain.jpg) |
| Ancient Highlands around 05:00 | The full disk showed surface detail and a halo near the western horizon. [Full moon](lunar-evidence/highlands-full-moon.jpg) |
| Outer Forest around 22:48 | The tree line obscured part of the waxing quarter. The client received 460‰ regional cloud cover. [Forest at first quarter](lunar-evidence/forest-first-quarter.jpg) |
| Ancient Highlands around 04:08 | The minimap showed the waning phase while the disk was obscured by the storm. The client received 1,000‰ regional cloud cover and precipitation. [Storm scene](lunar-evidence/highlands-storm.jpg) · [HUD on](lunar-evidence/highlands-waning-hud.jpg) |
| Ancient Highlands around 04:08 with clear sky | The waning crescent was visible with 70‰ regional cloud cover and 208‰ fog. [Waning moon](lunar-evidence/highlands-waning-moon.jpg) |
| River Basin around 19:33 | The full moon and a directional highlight were visible from the western shore. A new-moon run from the same shore had the same heading, 72‰ cloud cover, zero fog and zero rain. Wind and the exact camera position varied slightly. [Full moon](lunar-evidence/basin-full-moon.jpg) · [New moon](lunar-evidence/basin-new-moon.jpg) |
| River Basin around 22:48 | The eastern shore view shows the first-quarter disk and its angled terminator through 72‰ regional cloud cover. [First quarter](lunar-evidence/basin-first-quarter.jpg) |

### Performance sample

One 15-second native `--profile` run at 1920×1080, High and VSync off used
the RTX 4060 Laptop GPU (`595.104.02`, Vulkan) and private Xvfb presentation.
The player was stationary in Explorer City near the assembly hearth during
the new moon. The profile observed one point-light shadow caster and zero
celestial shadow casters at that time. A matched Living Skies baseline at
this location remains pending.

| Observation | Result |
| --- | ---: |
| Mean FPS / 1% low FPS | 21.02 / 16.24 |
| End-to-end frame time p50 / p95 / p99 | 48.48 / 53.66 / 56.00 ms |
| Main-world CPU update p50 / p95 / p99 | 3.98 / 5.46 / 6.72 ms |
| Main opaque GPU pass mean | 5.541 ms |
| ECS entities / mesh entities | 8,131 / 5,228 |
| GPU image descriptor footprint | 1,481.68 MiB |

Three live climate frames had a maximum observed body of 56 bytes in
the City run. The High 120 FPS target requires an on-screen comparison.
Driver VRAM, process RAM, draw calls, other graphics tiers and multiple
light sources in combat also remain open.

## Remaining work

LUN05–LUN09 still require playable attachments and rig review, combat
occupancy, owned light instances, authoritative fuel and forge integration,
and player-placed campfires with persistence and AOI. Further civic sites,
portable rain and audio effects, Windows and the full visual and performance
matrix remain open.

An equipped Frontier Lantern can reuse `item_instances` and its existing
inventory or equipment slot. A fuel record keyed by the item instance
would hold the anchor, burn rate, lit state and revision. The forge can
extend `workshop/{plan,craft,receipts}` to mint through `armory::mint` in
the same savepoint as ingredients, costs, fuel initialization and the
receipt. Owner and revision checks belong under the bag and item locks.
Fuel uses real elapsed UTC time. Refilling debits a sourced item in the
same transaction, and explicit on/off requests can replay against their
original receipt. At vault transfer or stow, settle and extinguish the
item in the transaction that moves it.

A disconnected session still burns fuel during its existing grace window.
Retirement settles and extinguishes the equipment before despawning.
Takeover or a successful region handoff publishes the equipped item after
fencing concurrent fuel changes. A cold recovery settles abandoned portable
lights once and leaves them off. Campfires expire by real UTC time through
downtime. The owner's inventory can show fuel and revision, while the nearby
actor projection carries the equipped and lit state.

Character models already expose palms, weapon grips, back and hip anchors.
Validate the belt asset on `hip` before choosing its final fit. The
existing palm pose pipeline can drive handheld lights after IK. The
authority needs hand occupancy checks at both `SelectWeapon` and
`ArmWeapon`. Saddle lanterns need a dedicated socket on each fitted saddle
variant, evaluated against the relevant mount rigs.
