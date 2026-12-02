# Frontier hunting grounds

Release `098c5961` was built from `origin/main` at `974f7149`.
The Linux installer verified its files and the desktop entries. The main launcher opens the
online preview. **Local Hunt** starts a loopback authoritative server with a disposable
PostgreSQL world and releases it on exit. Public play requires a matching catalog.
The package SHA-256 is `5d44595754ffcec3350d744b32ee83f277d3870c24afb05c8b8435bc902b2448`.

| Case | Linux observation | Evidence file |
| --- | --- | --- |
| Outpost and loadout | Plaza crest, weapon, wallet, minimap and XP are readable. Opening the bag moves the radar beside the drawer. | frames 01–03 |
| Riding and settings | Three mounted families, farm shot and physical diagnostics are visible. Settings change between Portuguese and English in place. | frames 04–09 |
| Muzzle origin | Crossbow release leaves the barrel clear. The blunderbuss shows a broad, short flash and side sparks. The carbine has a narrow flash and streak. The final close-ups keep both flashes attached to the current muzzle. | frames 10–12 |
| Regional maps | The atlas shows the Outpost and all four Outer Forest territories with names. In the real XTEST session, left and right clicks sent movement orders, the character moved 9.22 m and 7.30 m toward the chosen points. The minimap button opened the atlas and Escape closed it. | frames 13–14 and input/result.json |
| Habitats | Juveniles at the farm, animals beside two reflective pools, a striped predator in its clearing and common and alpha birds beside a nest and fossil ribs. The radar can engage birds. | frames 06, 15–19 |
| Motion | Blender reimport measured zero human planted-toe displacement in Idle, Walk, Run and Hit. Residual lowest toe geometry was up to 3.7 mm below ground. Neither terror bird showed measured stance slip. Maximum animal drift was 13.6 mm on the elder capybara Run. | human-motion and creature-motion JSON |
| Linux performance | The 19-framebuffer tour completed in the Outer Forest, 5,305 frames at 1280 × 720, 39.06 FPS average and 21.66 FPS 1% low. A separate 25 s walk on the installed release in an isolated 1920 × 1080 X11 window measured 22.91 / 13.13 FPS, 2,618 entities, 1,529 mesh entities and 6.39 ms for the opaque GPU pass. The 90 FPS threshold remains open. | frames/motion-tour-metrics.json and background-profile.json |
| Windows and desktop WebGL2 | Visual verification pending on both targets. The WASM client library compiled. | Linux reference only |

The fixture used Vulkan on an NVIDIA GeForce RTX 4060 Laptop GPU, driver 595.104.02.
All 19 final PNGs were inspected. Performance includes the Xvfb presentation path.
The 1% low is the reciprocal of the mean of the slowest one percent of frames.

Six reusable Blender props carry packed 512 px PBR maps. LOD0 triangle counts were 3,744
for the nest, 2,232 for fossil ribs, 528 for sedimentary strata, 4,136 for the tree fern,
5,860 for the cecropia and 4,182 for the Paraná pine. The renderer shares six ground
layers, pond edges and biome silhouettes. The deterministic obstacle geometry stays
authoritative. Public ordinals 1–16 retain their definitions and the birds use 17–18.
The catalog has 69 audio cues.

## Consolidated commands

- `cargo fmt --all -- --check`, `python3 scripts/refresh-content-catalog.py --check`, `python3 tools/assets/cli.py validate --all` and `python3 tools/assets/cli.py registry --check` passed. All 54 assets validated.
- `cargo test --locked -p tbg-world-core --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract` passed 12 + 7 + 10 tests.
- `cargo test --locked -p tbg-world-protocol --test p06_wire_contract` passed 10. `cargo test --locked -p tbg-world-client --lib` passed 51.
- Native client and server checks and release builds passed. `cargo check --locked --target wasm32-unknown-unknown -p tbg-world-client --lib` completed with existing desktop/audio/storage warnings.
- Compilations used `flock -n -E 75 /tmp/tbg-validation-1000.lock`, two jobs and the isolated shared cache. The user archive is `/data/tbg-origins-beta-builds/frontier-evidence-098c5961/`.

Joint clipping through every frame, every creature's foot contact in every runtime pose,
and the target frame rate with multiple players remain open for the roster phase.
