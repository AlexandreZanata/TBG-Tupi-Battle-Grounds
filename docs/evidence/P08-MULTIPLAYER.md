# P08 — Authoritative multiplayer evidence

## Server and wire clients

The P08 server delta is commit `04ac0994`. Compilations used Rust 1.99.0,
the nonblocking host lock, two jobs and the shared Origins target. Real
tests used the repository's disposable PostgreSQL 19 fixture.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-server --bin tbg-world-server
    cargo test --locked -p tbg-world-core --test p06_core_contract -- --test-threads=1
    cargo test --locked -p tbg-world-server --lib -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p07_server_contract --test p08_multiplayer_contract -- --test-threads=1
  '
```

The server check passed. Ten core tests and eleven bounded server unit
tests passed. Both P07 regression tests and the P08 integration test
passed against PostgreSQL 19. The P08 test took 11.85 s.

The wire fixture observed two authenticated moving peers and a third
brief co-located observer. It covered exact 48 m entry, retained
membership up to the 56 m exit distance, removal, inward hysteresis
and re-entry. One peer temporarily paused reading while the other
received updated authoritative positions. The test also exercised
disconnect retention, lifetime change, the takeover close code, stale
input fencing and private aggregate metrics. This was a bounded
multiplayer scenario. Socket-buffer saturation and capacity remain
separate checks.

Focused core tests exercised forced relevance beyond the geometric
band, immediate removal of a despawned threat, and capacity shared
by live occupants and reservations. Combat supplies effective threats
when P10 enables them. The fixed-step owner processes overload `Busy`
results in sequence. Transport unit tests exercise snapshot pacing
independent of flush latency, snapshot coalescing and typed closure.

## Native client

`cargo check --locked -p tbg-world-client` passed on Linux x86-64
under the same host lock and cache. Device and graphical results are
recorded separately from this compiler check.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo test --locked -p tbg-world-client --lib game:: -- --test-threads=1
    cargo test --locked -p tbg-world-client --test af01_registry_contract -- --test-threads=1
  '
```

Seven game synchronization and transport tests and five AF01 registry
regressions passed. The game tests verify replacement by generation,
delayed interpolation and hold, reconciliation, bounded receipts,
resync, loopback endpoint validation and bounded control delivery.
The registry still resolves the gameplay content to the authored assets.

The first Xvfb attempts exposed a late first frame and a synchronization
ordering bug when rendering paused. The client now consumes an already
queued fresh view before checking active-view staleness, and keeps the
two-second readiness deadline through a new begin. The focused
`cargo test --locked -p tbg-world-client --lib game::sync::tests -- --test-threads=1`
rerun passed all six tests, including the two regressions. A locked debug
build of the client binary then passed.

## Linux graphical observation

On Linux x86-64 with Xvfb, two actual Bevy windows ran together on Vulkan
and an NVIDIA GeForce RTX 4060 Laptop GPU with driver 595.104.02. Both
1280×720 views connected to the same capital and used disposable
PostgreSQL 19. The normal client entry points read separate temporary
credential files. XTest held D on the first window and W on the second.

```sh
RUST_LOG=info scripts/origins-db-fixture.sh xvfb-run -a -s '-screen 0 2560x720x24' \
  python3 /tmp/tbg-origins-p08-visual.py
```

Both windows showed the connected HUD and one nearby peer. The after
captures show visibly separate mounted placeholders and the local
marker in each view. The server recorded two sessions before and after.
The aggregate tick counter advanced from 270 to 424 and ingress from
89 to 204 messages between the recorded samples. The server shut down
with no unconfirmed checkpoints. The raw PNGs and the local fixture
report are in `/tmp/tbg-origins-p08-visual-752ksoe5`.

| Capture | SHA-256 |
| --- | --- |
| Player A after movement | `4a8a0fb9802d28706375dde77aeb5e8779c788f89ad8e8a8374010c42aca075a` |
| Player B after movement | `a0c0e073aaa378e6ed9e3e7b8b9cd769b411c5f84de4a397bb67243b1ff1158c` |

Windows, desktop browser execution, and matched motion parity remain
pending. This is a two-window functional reference, with the exact
AOI threshold behaviors demonstrated separately by the wire fixture.
