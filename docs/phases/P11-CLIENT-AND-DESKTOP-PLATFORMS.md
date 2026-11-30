# P11 — Client presentation and desktop platforms

## Entry gate

P07–P10 provide the connected and persistent vertical slice. Follow
[C009](../contracts/C009-client-synchronization.md),
[C014](../contracts/C014-content-and-assets.md),
[C022](../contracts/C022-rendering-and-presentation.md) and the
[asset pipeline](../ASSET-PIPELINE.md).

## Work order

1. Consolidate capital and forest, mounted avatar, creature, elevated
   camera and normalized desktop input. Deliver client-side placement and
   authoritative target, combat, reward, connection and region feedback.
   Keep feedback and animation separate from the server's outcome.
2. Use only independently licensed and approved Origins assets with
   provenance and attribution. Keep the initial pipeline small. Measure
   the proposed asset, memory, frame time and draw budgets on a declared
   route. Revisit optional formats or optimization only with evidence.
3. Keep one presentation across the Linux reference, native Windows and
   desktop web. Select and verify actual Bevy rendering and build tooling
   compatibility under ADR-0005. Deliver a reproducible loopback browser
   path with the same server and credential flow. Keep preview installation
   separate from the existing game.
4. Document the exact setup, client entry points, asset revisions,
   resolution, input settings and OS/browser/rendering observations.
   Record separately what each target demonstrably does.

## Scoped verification and exit gate

Use these checks only for affected targets that have not already supplied
valid evidence. A build tool introduced for serving browser assets must
be pinned and used under the shared lock. Windows checks belong on an
authorized available runner, with the target recorded.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-client --target wasm32-unknown-unknown
```

Run the visual route from login through movement, second player and AOI,
passage, PvE, confirmed reward and reconnect. Record the Linux and web
results and the exact Windows verification level. Capture the affected
desktop views and motion with commit and environment. Keep builds and
headless observations scoped to what they establish.
