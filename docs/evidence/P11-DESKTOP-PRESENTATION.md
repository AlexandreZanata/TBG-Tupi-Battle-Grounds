# P11 — Desktop presentation and startup paths

P11 extends P10 on `phase/origins-game-base`. The two terrain materials,
passage footprints, compass HUD and pointer targeting share one Bevy
presentation. The browser bootstrap accepts a local file and supplies
an in-memory credential to the existing browser adapter.

## Scoped commands

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo build --locked -p tbg-world-client --bin tbg-world-client

# Run from crates/tbg-world-client.
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  trunk build --locked --dist /tmp/tbg-p11-web-dist
```

Local fixture commands use `scripts/origins-db-fixture.sh` and two
credentials created by `issue --dev`. Captures use a private Xvfb display
with 1280×720 game viewports, a 1× display scale and English UI. The test
starts two CLI-issued characters near the Capital passage to scope the
route to passage, pursuit, combat and a durable reward. The initial
fixture placement is applied before starting the server. All subsequent
movement, transfer, strikes and settlement use ordinary client intent
and the real authority path. The game server and static browser host
use numeric loopback and an exact configured origin.

## Linux reference

The debug build ran under Xvfb on Linux x86-64 with kernel
7.2.15-76070215-generic, Intel i7-13620H, NVIDIA GeForce RTX 4060 Laptop
GPU, driver 595.104.02 and Vulkan. It used Rust 1.99.0, Bevy 0.20.1,
PostgreSQL 19 and asset registry revision 16. The isolated live capture
used the P11 working files on commit `9290c3a4` and registry SHA-256
`a10d4453525679624c642c49cca6c637d6115bdb69ca67526041b9fb4dec962b`.

```sh
RUST_LOG=info scripts/origins-db-fixture.sh \
  xvfb-run -a -s '-screen 0 2560x720x24' python3 /tmp/tbg-p11/route.py linux
```

The first window reported a nearby actor. Holding A on the second actor
passed the 56 m AOI exit distance and removed it from the first window.
The first actor entered the cyan Capital passage using D. The next
scene showed the Outer Forest and the reverse passage. The server
counted one committed transfer. The mounted player moved to the
encounter, selected the creature with Tab and sent strike intentions
with Space. The visible HUD showed `Strike landed`, a cooldown of seven
ticks, and `Reward tokens 1 | Confirmed +1`. The server recorded one
settlement with zero pending. After a controlled server shutdown and
restart, R reconnected the same window in the forest. The wallet was
still 1 at PostgreSQL economy revision 2. The restarted server exited
cleanly and the fixture cleaned up its database and credentials.

Native proof artifacts are local to `/tmp/tbg-p11-linux-darenv6t/`.

| Capture | SHA-256 |
| --- | --- |
| Capital, AOI removal | `186efd31eb40f922e7e4b45f4f9368c6ac6b428663543a97f915c5419fc3f6a2` |
| Forest entry | `0c09776429e1a112cb99a2a83c39f640ac0bda5876671019fb2667b5c3913da5` |
| Selected living creature | `e05debd0fe69b40c1fdfa7acb147674d88cb69afe9e50066bc30975506bf1a61` |
| Committed reward | `bbda76e8e108a47c22261cda1fc1c0f268dd2769d44c7f4194866f5332cb0c38` |
| Server closed | `a6f15c2a625fae4ef7177b04940c1c0abdf5dbb22489196b02c00763b6f7eacc` |
| Reconnected with saved wallet | `d0388f064df4f9494d6be89290a4a0edb81bbcbb13b227345819119b6cbdceb9` |

The first capture shows HUD before the graphics pipelines settle. The
remaining captures were inspected after visible scene rendering. They
also exposed a missing separator glyph in the default Bevy font. The
shared HUD now uses an ASCII vertical bar.

The final native build completed in 55.94 s. A short follow-up on that
binary supplied a malformed registry only to the first client. Both
real actors remained visible as magenta fallback meshes. The checked
capture shows `Connected`, the fixed compass separator, the active
passage and `Presentation registry unavailable`. Its SHA-256 is
`7f3396ed643be81ab13c87f4c173b042cd8d7cdb5e7dadfd758efb2741349904`.
The raw capture and report are in `/tmp/tbg-p11-linux-93qf82nx/`.

```sh
P11_LAUNCH_ONLY=1 P11_FORCE_FALLBACK=1 RUST_LOG=info \
  scripts/origins-db-fixture.sh xvfb-run -a -s '-screen 0 2560x720x24' \
  python3 /tmp/tbg-p11/route.py linux
```

## Desktop browser

Trunk 0.22.1 packaged the client with wasm-bindgen 0.2.130. The first
Chrome runtime exposed a cold-start timeout. A capture showed
`Connection timed out`. DevTools recorded HTTP 101 and the private
server counted one closed handshake timeout. Pressing R then opened
an admitted session, produced a welcome and delivered 101 real views.
The next client revision starts initial connection after registry
resolution. This leaves the C008 deadline unchanged.

The fixed Trunk build succeeded. Its focused Rust rebuild took 1 min 07 s
before wasm-bindgen packaged it. Chrome 158.0.8127.36 rendered two mounted
actors and the Capital passage through WebGL2 on ANGLE over Intel Raptor
Lake graphics with Mesa 26.1.6. The fixed build admitted the browser on
its first HTTP 101 and delivered a welcome with zero handshake timeouts.
One earlier capture of the fixed build showed brief view recovery during
first scene rendering. The observed browser package used the valid
registry. The final malformed-registry test above used the native build.

```sh
P11_WEB_REPEAT=1 RUST_LOG=info scripts/origins-db-fixture.sh \
  xvfb-run -a -s '-screen 0 2600x860x24' python3 /tmp/tbg-p11/route.py web
```

The browser actor held A until the native peer left its AOI, then held D
to enter the Outer Forest. A real pointer click selected the living
creature near the mounted character. Space sent the strikes. The HUD
showed `Strike landed` and `Reward tokens 1 | Confirmed +1`. After a
controlled server restart, R returned the same browser to the Outer
Forest with one token. PostgreSQL confirmed balance 1 and economy
revision 2. DevTools observed 738 snapshots, two welcomes, one transfer
notice and two reward notices across the original and restored sessions.
Both server processes stopped cleanly. The build in the test had the
shared delayed startup and corrected ASCII separator. The final native
fallback change affects the unavailable-registry branch only.

The successful raw observations are in `/tmp/tbg-p11-web-1lrvq3hn/`.

| Capture | SHA-256 |
| --- | --- |
| Capital, two mounted actors | `7aea6fd06b35d8194d4992d256d5b72f8bb88cdcadef0b40cd687fa8dc183aff` |
| Capital, AOI removal | `2551411bde421c76b87c836f42c5f7dafe84574ec27680177f11ba14d98b52da` |
| Outer Forest entry | `9000885f3115430cc4e4925879aa9fafde5ad78da97b82790f077f3b875af940` |
| Pointer-selected creature | `88cd1e767b2bdbcf35456fdacc0de57b7674cb17fdfaf4bdad3373620bd53cff` |
| Committed reward | `902a03fbca90492561b8fb5cb5f35b236fa0be9bf0489bda863d51bb62aaa67e` |
| Server closed | `063930dcfe1e41aa72d6aa06c35a190301d9f99dd8b3beaddd162836410ea657` |
| Reconnected with saved wallet | `d5fbce20e68294d486b3e02e34618e5a44b6b19b5b1977bb49504e0144a155ef` |

In an exploratory comparison, a fixed portal interior crop and a terrain
interior crop had identical centre RGB values in an earlier Chrome
Capital frame and the Linux Capital frame. Other sampled pixels in those
crops differed by up to one channel unit. The Chrome keyboard-focus
outline is visible at the capture edge. C022 matched frame and motion
review remains pending.

## Windows

The Linux host has neither a Windows toolchain target nor an authorized
Windows execution runner in this scope. At this point Windows has
shared implementation and launch instructions only.

## Asset and renderer budgets

The route binds the original starter mount and forest creature
placeholders from the published asset registry. The two GLBs are
7,080 and 5,412 bytes. Chromium reported 19,762 bytes of transfer across
the registry and GLB requests, with 18,562 bytes across unique response
bodies. The browser's debug Wasm module after the startup fix is
415,012,121 bytes. The earlier debug module contained 306,187,306 bytes
of function name metadata. C022 counts the WebAssembly engine separately
from the content asset transfer budget.

The native player's process RSS after settlement was 754,237,440 bytes
in the development profile with one connected peer. This figure includes
the engine and other process memory. A 90-sample Chrome Capital trace
with two actors measured a p95 requestAnimationFrame interval of 97 ms
and a median of nine observed WebGL draw calls per interval. The interval
exceeded the proposed 16.7 ms budget in this debug trace. Direct GPU frame
time, renderer-wide submissions, decoded asset memory and the resized
case remain pending.

The proposed limits remain in [C022](../contracts/C022-rendering-and-presentation.md).
Exact matched motion, colour and timing remain open across desktop targets.
