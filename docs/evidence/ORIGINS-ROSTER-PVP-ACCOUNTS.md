# Origins roster, frontier combat and account release

## Player-facing changes

The native Linux release includes three explorers, three mount families and three ranged weapons. J opens Characters, F mounts or dismounts and M opens the regional atlas. Clicking a landmark or open ground issues a movement order. The shield and hatching distinguish the protected Outpost from PvP territory. A regular click follows another explorer and Shift-click engages an eligible opponent. The server owns hit resolution, the mounted firing sector, the three-second combat tag and four-second respawn protection.

The main Linux menu entry opens a persistent, private world using Docker and PostgreSQL 19. Its launcher provides the account portal. A personal key can be used immediately. Save the key when the portal first displays it. Download the game session, then drop its file onto the local launcher. The separate local hunting entry starts a disposable session. The owner requested that the hosted public service stay on its previously installed version. The workstation has a separate shortcut using that public version.

## Observed coverage

| Case | Result | Evidence |
| --- | --- | --- |
| Body, mount and weapon fit | The complete sweep captured 93 Full HD frames, including 27 mounted combinations, the same 27 on foot and 36 timed transitions. A 13-frame follow-up confirmed the Adventurer remained in the saddle at rest. The carbine moved onto the back during climbs. The maximum measured on-foot support-palm error was 0.162 mm. Seated error peaked at 17.687 mm. | [Rider audit, contact sheets and measured exceptions](ROSTER-MOTION-AUDIT.md) |
| World, map and effects | Inspected 19 landscape and action shots. The alpha and common terror birds had distinct appearances. Firing produced distinct bolt, flintlock and carbine effects. The Outpost shield, four forest sites, trackway and a clicked route appeared in the running client. | [Hunting and effects](FRONTIER-HUNTING-VISUALS.md), [current map and scenery](ROSTER-MOTION-AUDIT.md#desktop-selector-atlas-and-field-landmarks) |
| Character selection and settings | The live Linux client rendered the PT/EN roster mounted and on foot at 1280 × 720 and 1920 × 1080. Clicks changed the appearance, locale and vegetation detail. | [Desktop contract](../ui/DESKTOP-UI-CONTRACT.md) |
| Six-player PvP | Nine checks passed in both the local fixture and a separate world on the VPS. They covered both sides of the safe-zone border, tag expiry, 1v1, two-team crossfire, turning from behind, firing at a fleeing player, delayed observation, reconnect, simultaneous death and protected respawn. | Independent clients compared action sequence, life, HP and weapon. See the raw `b-local/pvp-confirmed` and `b-vps/pvp` results. |
| Cooperative hunting | All 13 checks passed during the six-player expedition on the VPS. Ten hunts covered the farm, meadow, wallow, roost and den, including both birds and the ancestral toxodon. The server recorded 49,209 projections and zero failed views. The local long hunt cleared 11/13 and the two roost cases passed in a focused repeat with four shooters, including XP and respawn. | [Multiplayer expedition](ORIGINS-ISOLATED-MULTIPLAYER.md) |
| Remote rider motion | A second native viewpoint captured a remote explorer dismounting, mounting and reloading the carbine at server ticks 510, 554 and 616. | `c-vps/pair-motion/pair.json` maps each framebuffer to both entity generations, positions and the server action. |
| Portal and game identity | A headless browser completed key registration, save, session download, sign-out and login with the retained appearance. All 26 HTTP/WebSocket checks passed on the isolated VPS. Reset and verification mail reached its disposable receiver. Two authenticated observers saw the same skin. Rotation closed an active game socket. | [Local PostgreSQL and two-launch persistence tests](../phases/ORIGINS-ACCOUNTS-REPORT.md), [Portuguese sign-in](media/accounts/01-conta-1280.webp), [English signed-in view](media/accounts/02-account-1920.webp) |
| Asset factory | All 58 assets passed validation with zero findings. Registry revision 226 passed. | `validate-all.json`, `registry-check.json` and the [Blender asset table](ROSTER-MOTION-AUDIT.md) |

## Performance under multiplayer load

One native high-detail window at 1920 × 1080 and six independent protocol clients shared the area of interest. NVIDIA GeForce RTX 4060 Laptop GPU, Vulkan driver 595.104.02, release build, vsync disabled. The following matched runs used private Xvfb. Each walk or hunt sample lasted 15 seconds after warm-up. The slowest one percent here uses the ceiling of one percent of all raw frame samples. The profiler's pre-existing rounded-count summary can differ for short recordings.

| Build and location | Walk FPS avg / 1% low | Farm FPS avg / 1% low | Walk / farm median end-to-end ms | Walk / farm opaque GPU ms |
| --- | ---: | ---: | ---: | ---: |
| Before, loopback | 22.12 / 12.66 | 23.20 / 16.02 | 43.40 / 41.60 | 6.17 / 6.51 |
| Phase A, loopback | 21.49 / 12.23 | 23.67 / 17.83 | 44.53 / 41.33 | 6.02 / 6.45 |
| Phase B, isolated VPS | 21.94 / 13.30 | 23.26 / 13.13 | 43.97 / 41.60 | 6.23 / 6.58 |

In the Phase B run the six clients observed the additional native player in 278–366 snapshots each. Six distinct shoot or dual actions appeared. The walk/farm snapshots contained 3,332/2,708 ECS entities and 1,553/1,529 mesh entities. The GPU opaque pass reported mean clipper output of 35,930/51,819 primitives. The matched baseline reported 34,517/57,200. One witness-driver correction adjusted signed steering encoding after these samples. A separate Rust driver exercised negative steering in all 36 observer windows.

The Phase B profile produced 585,199 snapshot bytes over both samples. The Capital simulation measured p95/p99 100/250 microseconds and the Outer Forest 50/250. Delayed ticks, view failures and overload rejections stayed at zero. The Phase C account run produced 929 snapshot bytes, p95/p99 50/100 microseconds in both regions and zero in those three counters. The public game and bots both returned active and the private health endpoint returned ready.

## Installed Linux build

Release `3c83b15222f5a0d1ebd1456e17357e81b8effe87` uses wire 1.9 and catalog SHA-256 `6fe69d8afc20e154ff4927fdec5b81a542c6a25768f306843dfee529faad7742`. The Linux tarball SHA-256 is `aafb1ca87b052a7528458dbd89cb1714d75486fd5f95c6dc4b58482911da1766`. The installed file manifest passed, all four menu entries validated and the main entry opened a real private world under a disposable test profile. The first inspection uncovered outdated instructions to request a beta credential. The final [Portuguese launcher](media/accounts/launcher-pt.webp) points players to their personal account and the downloaded game session. Escape closed its window and the fixture volume was removed. The separately pinned, checksum-verified `3b02e0e3` launcher matches the current public release.

## High-refresh verification of the installed game

The installed client rendered into a mapped, windowed 1920 × 1080 Xwayland surface on a private Sway headless output configured for 144 Hz. Vulkan vsync was disabled. FPS measures frames rendered by the application. Each fresh world ran on the same VPS with six independent protocol observers in the same area as the seventh, graphical participant. Every benchmark ran in the background. A 60 Hz Weston control averaged 59.97 and 60.00 FPS on loopback. Presentation path materially affected these measurements.

| Isolated VPS, release, RTX 4060 Laptop | Walking FPS avg / 1% low | Farming FPS avg / 1% low |
| --- | ---: | ---: |
| Prior release, `098c5961` | 183.20 / 58.69 | 249.67 / 68.51 |
| Integrated `94c175b4`, High | 230.98 / 62.07 | 221.81 / 76.01 |
| Integrated `94c175b4`, Medium | 240.35 / 64.54 | 233.77 / 63.65 |
| Final installed `3c83b152`, High | **285.99 / 61.86** | **242.61 / 72.37** |

The last two builds share game presentation and combat code. The final launcher fixed its first-use directions. Samples lasted 15 seconds per scene and show run-to-run variability. On the final build the median frame lasted 2.92 ms walking and 3.63 ms farming. The 99th percentiles were 14.81 ms and 9.94 ms. Both averages exceeded 90 FPS. In both scenes the slowest one percent exceeded the 11.11 ms frame budget on average. Each of the six observers saw the seventh player in 412 snapshots and detected nine distinct shots or dual actions. [Machine-readable results](frontier-render-budget/hosted-144hz.json)

The final installed benchmark transmitted 682,076 snapshot bytes. World simulation p95/p99 was 500/1,000 microseconds. Delayed ticks, failed views and overload rejections stayed at zero. The staging directory and temporary credentials were removed. The [GPU budget](frontier-render-budget/README.md) includes paired before/after Vulkan draws, clipped primitives and texture layouts. Walking in the Outpost increased median draw commands from 41 to 44 and prepared texture storage from 128.94 to 144.37 MiB.

To reproduce, set `TBG_PROFILE_DISPLAY=sway-144` on the [private staging runner](../../scripts/origins-frontier-staging.sh) in `profile` mode with the release-matched binary, content, assets and wire minor. Sway, swaymsg, Xwayland and xrandr must be on the machine. The runner checks the private output and actual native game window geometry. The reference used the Intel render node for the headless compositor and the NVIDIA Vulkan ICD for the client. For an alternate quality level, set `TBG_PROFILE_SETTINGS` to a copy of the settings JSON containing that selection.

The raw captures, per-frame timings, observer reports, scoped test results and package integrity data are archived in `/data/tbg-origins-beta-builds/roster-verification-3c83b152/`. The installed game is at `~/.local/share/tbg-origins/current`.

## Validation and outstanding acceptance

The integrated narrow Cargo run passed 104 tests across navigation (10), player combat (3), content (7), core fixtures (12), mounted arc (2), identity wire (1), base wire (10), rider pose wire (2) and client library (57). Format, catalog consistency and diff whitespace passed. The native release built and the WebAssembly library checked with existing warnings. The real local database tests and remote gameplay evidence are recorded separately. Compilations used the shared nonblocking lock and two Cargo jobs. The full workspace suite was outside this validation scope.

The Windows and game WebGL2 visual matrices remain pending. The Linux account-portal browser screenshots cover HTML only. The public VPS continues serving wire 1.7. The private account candidate used wire 1.9 over an SSH tunnel to a loopback-only listener. Public email delivery and the public 1.9 TLS upgrade remain pending. Short contact sheets establish the sampled poses. The [case-by-case edge review](ROSTER-EDGE-COVERAGE.md) includes 24 authored gait samples and 24,570 LOD joint-pose comparisons. Continuous clipping, remote interpolation at every animation LOD, all stop/hit/evolution combinations and subjective artistic sign-off remain open.
