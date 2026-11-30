# AF09 — Asset Lab

## Dependencies

AF01.

## Objective

Provide a local, offline mode of the client that shows every registry asset without a screen per asset.

## Contracts

ART-011, ART-012, ART-006, ART-007 and ART-010.

## Affected files

`crates/tbg-world-client/src/asset_lab/` and `crates/tbg-world-client/src/main.rs`.

## Work order

1. List the registry, select an asset, orbit and zoom the camera.
2. Select, pause, restart and scale animations.
3. Show skeleton and socket overlays, select a LOD and attach an asset to a socket.
4. Multiply instances. Counts above 50 need an explicit launch flag.
5. Show observed statistics beside registry estimates.
6. Write a capture and an observation report for evidence.
7. Later: mount riders, wireframe, renderer counters, memory and load time.

## Tests and scoped verification

```sh
cargo run -p tbg-world-client -- --asset-lab
cargo run -p tbg-world-client -- --asset-lab --asset <id> \
  --capture out.png --report out.json
```

Compilation uses the shared Cargo lock and two jobs. Larger scenarios run only with authorization.

## Acceptance

Generated assets appear in the lab automatically and can be inspected with no asset-specific screen.

## Evidence

[Client evidence](../evidence/AF01-AF09-CLIENT.md).

## Limitations

Native Linux only. Lighting is provisional. Draw calls, memory, materials and load time are not exposed. The lab changes no gameplay, inventory or online state.

## Next phase

AF03, whose models the lab then shows.
