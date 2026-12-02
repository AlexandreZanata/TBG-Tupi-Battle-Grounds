# Frontier arsenal evidence

The three authored GLBs and 256 px icons from `411a17b5` were integrated over
`9f57a92b`. The added weapon slots are 3–5, in pistol, bow and musket order.
The gameplay catalog is revision 10 and the economy catalog is revision 2. Wire
1.10 already accepts the six slot identifiers. The authoritative catalog digest
must match between peers.

## Linux framebuffer

Native release builds rendered on an NVIDIA GeForce RTX 4060 Laptop GPU under
Vulkan, driver 595.104.02. The ordinary WebSocket game client used isolated
PostgreSQL accounts and a private X11 display. Under
`/tmp/tbg-ranged-qa/presentation-final/`, the `720p` and `1080p` folders each
contain fourteen PNGs. These include the bag in two languages, a second real
player's inspection plate for each new slot in both languages, and each weapon's
shot and reload. The `on-foot` folder contains another six full-HD shot and
reload captures. All 34 final images have the requested framebuffer dimensions.
The final camera follows the moving rider throughout the reload. Local temporary
profiles muted audio during capture.

`/tmp/tbg-ranged-qa/visual/roster/rider-matrix.ndjson` contains 93
server-timestamped observations, including
27 equipped mounted, 27 on foot and 36 transition frames. All 3 appearances and
all Raptor, Carnotaurus and Ankylosaurus saddle families were present. The off-hand
residual measured at the published socket ranged from 0.00 to 5.59 mm mounted and
0.00 to 1.31 mm on foot. Each case has a full-HD PNG with the same filename.

The final mounted readback tours recorded 43.05 FPS average / 25.55 FPS 1% low
at 720p and 19.85 / 10.24 at 1080p, with the second player present. The on-foot
1080p tour recorded 22.80 / 15.73. The full rider matrix recorded 16.91 / 8.64.
The tours write screenshots as the game runs, and other CPU jobs were active.
A matched before/after gameplay profile is tracked separately.
Windows and desktop web visual parity remain pending.

## Live authoritative combat

`/tmp/tbg-ranged-qa/network-final/scenarios.json` recorded all seven cases
passing. Six independent clients authenticated and agreed on their initial AOI.
Two clients independently resolved the same target from their own snapshot
row indices, checked the equipped slot, shot and reload ticks, and observed
the expected target HP. Mounted PvP HP was 100→93, 93→83 and 83→62.
On-foot PvE tested juvenile capybaras at 12→5, 12→2 and 2→0. All six
immediate repeat shots were rejected by the server.

The final moving pass at `/tmp/tbg-ranged-qa/moving-final/scenarios.json` also
passed every case. The two viewers independently measured 60 cm, 60 cm and
75 cm of mounted travel at the respective shot ticks. The paired HP and reload
checks still passed. The starting separation keeps the moving mount outside its
automatic melee reach.

From the repository root, the fixture invocations are:

```sh
scripts/origins-frontier-fixture.sh SERVER content LIVE_EXAMPLE REPORT_DIR arsenal
scripts/origins-frontier-fixture.sh SERVER content LIVE_EXAMPLE REPORT_DIR arsenal-visuals CLIENT assets
TBG_ARSENAL_PASSES=roster scripts/origins-frontier-fixture.sh SERVER content LIVE_EXAMPLE REPORT_DIR arsenal-visuals CLIENT assets
```

## Targeted checks

The host lock and two build jobs were used for Rust compilation. Results are in
`/tmp/tbg-ranged-qa/`.

- `python3 tools/assets/cli.py validate --all` and `... registry --check`: 64 assets, no findings.
- `cargo test -p tbg-world-core --test adr0030_motion_loadout_contract --test frontier_pvp_contract`: 11 passed.
- `cargo test -p tbg-world-protocol --test adr0030_wire_contract`: 4 passed.
- `cargo test -p tbg-world-backend --test distributed_fixes content_pack`: 1 passed. All six weapons matched world statistics, backend items and registry.
- `cargo test -p tbg-world-client --lib`: 59 passed, including decoding all six distinct mono 48 kHz cues, the class-specific draw stroke and the spatial mixer.
- `cargo test -p tbg-world-core --test p06_content_contract`: 7 passed.
- `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test p10_combat_reward_contract -- --test-threads=1`: 3 passed. The fixture shares a persistent database between cases and the serial invocation avoids competing leases.
- `scripts/origins-db-fixture.sh cargo test -p tbg-world-backend --test be25_content_extensibility_pg -- --test-threads=1`: 2 passed. The complete shipped catalog resolves the juvenile outpost pelt used by crafting and rejects mismatched weapon statistics.
