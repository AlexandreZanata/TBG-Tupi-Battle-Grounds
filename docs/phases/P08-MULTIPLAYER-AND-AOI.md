# P08 — Multiplayer, AOI and client synchronization

## Entry gate

P07 passed real PostgreSQL, session and wire checks. P06 provided the
spatial index and movement rules. Follow C006–C010, C022 and C024 in the
[contract index](../contracts/INDEX.md).

## Work order

1. P07 already maintains the spatial grid on movement, spawn and
   despawn, applies hysteresis and produces complete sorted AOI sets.
   Add what is missing: effective-threat relevance, accounting for
   retained and reserved occupants before admitting more, and bounded
   size checks. See the [review](../evidence/P05-P07-REVIEW.md).
2. P07 already gives snapshots a replaceable unsent mailbox under C008
   with reliable control order, the epoch barrier, pacing and bounded
   queues. Correct the pacing drift, distinguish close reasons, keep an
   overload from closing attached connections, and add private
   frame/byte, lag, replacement, row-count and rejection counters.
3. Extend `crates/tbg-world-client`, which AF01 created with the asset
   registry and Asset Lab, with the shared Bevy scene, input and
   synchronization. Enable a Linux reference view with provisional
   mounted visuals and a simple camera. Provide target-specific native
   and WASM adapters for the same protocol.
4. Reconcile local movement with authoritative baselines, keep the
   bounded history and interpolate remote poses. On stale or incomplete
   views inhibit interactions, request bounded resync and respect the
   readiness deadline. Include connection and error feedback. Keep
   scene and prediction separate from gameplay decisions.

## Scoped verification and exit gate

Create `p08_multiplayer_contract` for two authenticated wire clients
with isolated persistence. Use the wire client to vary reading speed and
test a small concentrated scene, without treating it as a capacity run.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-server --test p08_multiplayer_contract -- --test-threads=1
```

Require authoritative mutual movement, AOI entry/removal/re-entry,
generation fencing, client reconciliation and bounded slow-reader
behavior while the other connection progresses. Separately observe
two graphical clients when available and record the platform and
fixture. Preserve a pending visual result when only the wire harness
runs. Region passage remains P09.
