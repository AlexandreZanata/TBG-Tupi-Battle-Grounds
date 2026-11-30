# Origins development

The root [workspace](../Cargo.toml) pins Rust in
[rust-toolchain.toml](../rust-toolchain.toml) and locks the independent
`tbg-world-core`, `tbg-world-protocol` and `tbg-world-client` packages. See the
[P06 evidence](evidence/P06-FOUNDATION.md), [phase status](phases/STATUS.md)
and [architecture](ARCHITECTURE.md). Classic has its own
[development guide](../legacy/tbg-classic/LEGACY-README.md).

## Current checks

Run these commands from the Origins workspace root.

```sh
git diff --check
cargo fmt --all -- --check
cargo metadata --locked --no-deps --format-version 1
cargo tree --locked -p tbg-world-core -p tbg-world-protocol
python3 scripts/refresh-content-catalog.py --check
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-core -p tbg-world-protocol --lib
```

Asset and client checks, from the same root:

```sh
python3 tools/assets/cli.py doctor
python3 tools/assets/cli.py registry --check
python3 -m unittest discover -s tools/assets/tests -t tools/assets
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-client --test af01_registry_contract
cargo run -p tbg-world-client -- --asset-lab
```

`doctor` and `build` need Blender 4.5 LTS through `TBG_BLENDER` or `PATH`.
The other asset commands do not. See the [asset roadmap](assets/ROADMAP.md).

Use the [validation policy](VALIDATION.md) for check selection and the
[P06 evidence](evidence/P06-FOUNDATION.md) for the named contract tests.
After editing a definition listed in `content/catalog.json`, run
`python3 scripts/refresh-content-catalog.py` and review the revision and
digest changes. See the [catalog decision](decisions/ADR-0012-foundation-catalog-format.md).

## Implementation handoff

- P07 introduces the server and its isolated Origins PostgreSQL setup.
  Preserve independent configuration, credentials and database state.
  Development sessions require the explicit mode defined by the session
  contract and loopback binding. Keep operator endpoints private.
- P08 adds synchronization to the Bevy client that AF01 created and
  permits the first connected desktop interaction checks. Use Linux as the reference and record Windows and
  browser evidence individually. A WASM compile does not verify rendering,
  input, session behavior or local prediction in a browser.
- P12 adds the real-protocol load generator. Record the workload, host,
  results and deferred acceptance limits. This work is independent of any
  Classic service.

Add actual build and run instructions with the corresponding implementation,
pin any additional build tool when it becomes part of the project, and keep
the commands scoped to the implemented target. Any Cargo or Trunk command
that compiles uses the shared nonblocking host lock and no more than two
Cargo build jobs. Keep Origins packages and assets outside the Classic
workspace.
