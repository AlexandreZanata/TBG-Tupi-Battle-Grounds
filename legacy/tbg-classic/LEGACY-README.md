# TBG Classic

This directory preserves the real-time 1v1 Tupi Battle Grounds workspace from
`51daeee6b887759e6143a556703deed6939244b7`. The local annotated source tag is
`pre-origins-20261130-51daeee6`. An existing public tag preserves the exact
source. See [source and package recovery](../../docs/migration/RECOVERY.md).
For public entry points and the player guide, see the
[preserved README](README.md).

## Local play on Linux

Enter `legacy/tbg-classic/` from the Git root to apply the pinned Rust 1.99.0
toolchain. Review [development prerequisites](docs/DEVELOPMENT.md) and
[validation policy](docs/VALIDATION.md). The following build is for a local
session when the needed resources and validation scope are available.

```bash
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 cargo build --locked \
  -p tbg-server --bin tbg-server -p tbg-client --bin tbg-client
```

Choose a free loopback port. From the same Classic directory, run the server
with a fresh SQLite file. Keep this shell open so the second terminal can use
the running server.

```bash
classic_preview=$(mktemp -d -t tbg-classic-preview.XXXXXXXX)
env -i PATH="$PATH" TBG_ADDR=127.0.0.1:18081 \
  TBG_DB="$classic_preview/classic.sqlite3" \
  TBG_AUTH_ORIGINS=http://127.0.0.1:18081 target/debug/tbg-server
```

In another terminal from the Classic directory, give the client disposable
preferences and explicitly select the local server. Choose Practice for an
offline match or use guest identities and a second isolated client for an
online loopback match.

```bash
TBG_DATA_DIR="$(mktemp -d -t tbg-classic-client.XXXXXXXX)" \
  target/debug/tbg-client --server=ws://127.0.0.1:18081/ws
```

The desktop WebAssembly build uses `crates/tbg-client/Trunk.toml` and outputs
to `crates/tbg-client/dist/`. From that directory use
`flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 trunk build`.
Set `TBG_STATIC_DIR` to the dist directory when starting the loopback server
and open `http://127.0.0.1:18081/?server=ws://127.0.0.1:18081/ws` in a desktop
browser. Existing packaging entry points are under [scripts](scripts/) and
[deploy](deploy/), and their default staging paths belong to the Classic
workspace. Public binary artifacts remain in the releases linked by the
[recovery guide](../../docs/migration/RECOVERY.md).

## Maintenance

- Keep `moba/` alongside `crates/` for the TBG Arena 5v5 workspace's existing
  source and asset paths. Mono-repository placement does not add the MOBA
  packages to the Classic 1v1 Cargo member list. See [the MOBA guide](docs/moba/README.md).
- Keep licenses and notices with each preserved distribution. The pre-2.0
  project follows the root [historical archive's read-only rule](../../archive/ARCHIVE-MANIFEST.md).
- Use authorized local builds and disposable data. Follow the
  [Classic release boundary](../../docs/migration/RELEASE-RISK.md) for CI,
  packaging, and publication work. GitHub workflow files live at the repository
  root, and their build commands enter this Classic directory. See the
  [manifest](../../docs/migration/PRESERVATION-MANIFEST.tsv) for source recovery.

P01 verified the relocated Git contents, workspace discovery and static web
checks. [P02](../../docs/phases/P02-REPORT.md) records local CI and release-scope
evidence, the focused check blocker, and the pending Practice/online smoke.
