# AF01 — Asset registry in the Bevy client

## Dependencies

AF00. A client crate, created here ahead of P08 under [ADR-0013](../../decisions/ADR-0013-asset-factory.md). At least two published assets from AF02.

## Objective

Let the client load any registered asset by stable ID, with shared model data and per-entity state, and with no Rust change for a new compatible asset.

## Contracts

ART-011 for the schema and paths, ART-012 for missing assets, ART-006, ART-007 and ART-008 for clips, sockets and attachment, and C014 and C022.

## Affected files

`crates/tbg-world-client/`, the root `Cargo.toml` and `Cargo.lock`, and `tools/assets/tests/vectors/registry.json`.

## Work order

1. Read the pinned Bevy 0.20.1 sources and examples before coding. Do not rely on memory of older versions.
2. Parse the registry strictly: bounds, ASCII, duplicate keys, version, fields, IDs, paths and bindings.
3. Load the registry and models asynchronously through the asset server. Never list directories.
4. Share model and animation-graph handles per asset and LOD. Keep transforms, poses and playback per entity.
5. Bind clips by registry state and resolve sockets by name after the scene is instanced.
6. Show the built-in placeholder for an unknown ID, a missing LOD, a failed load or a rejected registry.
7. Drop shared handles that no instance uses.
8. Expose `spawn_asset`, `play_animation`, `attach_equipment` and `request_lod`.

## Tests and scoped verification

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-client --test af01_registry_contract
```

Both validators must classify the shared vectors alike. The orientation fixture must report the positions in ART-011 from the running client.

## Acceptance

Adding a compatible model and a registry entry loads it with no Rust change or rebuild, shown with at least two assets.

## Evidence

[Client evidence](../evidence/AF01-AF09-CLIENT.md).

## Limitations

Native Linux only. No runtime file hashing. Attachment does not yet call the equipment compatibility check. Memory is not measured. Only fixtures exist.

## Next phase

AF09 base, then AF03.
