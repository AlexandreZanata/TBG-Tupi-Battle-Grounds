# Origins development

The root [workspace](../Cargo.toml) pins Rust in
[rust-toolchain.toml](../rust-toolchain.toml) and locks `tbg-world-core`,
`tbg-world-protocol`, the headless `tbg-world-server` and
`tbg-world-client`. See the [phase status](phases/STATUS.md) and
[architecture](ARCHITECTURE.md). Classic has its own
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

## Local Origins server

Use [compose.origins.yaml](../compose.origins.yaml) and
[.env.example](../.env.example) at the repository root. Copy the example
to the ignored `.env` file, set three distinct local passwords, and keep
`TBG_ORIGINS_DB_NAME=tbg_origins` for normal development. Hex passwords
can be inserted into the example URLs directly.

```sh
docker compose --env-file .env -f compose.origins.yaml -p tbg-origins-dev up -d --wait
set -a
. ./.env
set +a
export TBG_ORIGINS_MIGRATOR_URL="postgresql://tbg_origins_migrator:${TBG_ORIGINS_PG_MIGRATOR_PASSWORD}@127.0.0.1:${TBG_ORIGINS_PG_PORT}/tbg_origins"
export TBG_ORIGINS_DB_URL="postgresql://tbg_origins_runtime:${TBG_ORIGINS_PG_RUNTIME_PASSWORD}@127.0.0.1:${TBG_ORIGINS_PG_PORT}/tbg_origins"
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo build --locked -p tbg-world-server --bin tbg-world-server
target/debug/tbg-world-server migrate
p07_token_dir="$(mktemp -d)"
target/debug/tbg-world-server issue --dev "$p07_token_dir/credential.hex"
target/debug/tbg-world-server serve --dev
```

The issuer creates one durable character and writes the 32-byte credential
in hex to a new file (mode 0600 on Unix). Open it only for an intentional
local handoff. Keep it out of Git, chat, URLs, and captured terminal
output. The development endpoint is `ws://127.0.0.1:8787/ws`.
`serve` without `--dev` brings up local operations with development
admission disabled. Native peers can omit `Origin`. Browser peers must send
the explicitly configured, byte-exact `TBG_ORIGINS_BROWSER_ORIGIN`.
The current preview clients and server use wire 1.2. The isolated
[P07 fixture](evidence/P07-AUTHORITATIVE-SERVER.md) records the original
connection and movement scope.

The operator listener defaults to `127.0.0.1:8788`. Query `/health` or
`/metrics` there. Ctrl+C or SIGTERM closes admission, drains the accepted
world work and records whether the final checkpoints and database authority
release were confirmed. Stop the database with the same Compose project
and the `stop` command to retain local development data.

## Native game client

With the local server running, issue a separate development credential
file for each client. The desktop client accepts the file path and reads
the credential without logging it.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  cargo build --locked -p tbg-world-client --bin tbg-world-client
/data/tbg-origins-af-target/debug/tbg-world-client --token-file "$p07_token_dir/credential.hex"
```

WASD or arrow keys move. Click a visible creature or press Tab to select
it. Space requests a strike and R reconnects after closure. The HUD shows
HP, the current target, cooldown, the confirmed wallet and direction to
the cyan passage. The same executable accepts `--asset-lab`.

Start the reference native build from the repository root so it can use the
packaged `assets/` directory. `--asset-root` also accepts an explicit path
to that directory. A Windows build uses `tbg-world-client.exe` with the same
arguments and asset directory when an appropriate native runner is available.

## Desktop browser preview

Use the pinned Rust toolchain with `wasm32-unknown-unknown` and Trunk 0.22.1.
The Trunk configuration selects the wasm-bindgen 0.2.130 CLI for the version
in Cargo.lock. The build copies the published asset directory and produces a
static local host under `crates/tbg-world-client/dist/`.

```sh
(
  cd crates/tbg-world-client
  flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
    env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
    trunk build --locked
)
python3 -m http.server 8786 --bind 127.0.0.1 --directory crates/tbg-world-client/dist
```

Start the game server with the exact preview origin after issuing development
credentials as above. Use a separate credential file for each active client.

```sh
TBG_ORIGINS_BROWSER_ORIGIN=http://127.0.0.1:8786 \
  target/debug/tbg-world-server serve --dev
```

Open `http://127.0.0.1:8786` in a desktop browser with WebGL2 and select the
credential file through the page. Keep the gameplay port at 8787 unless the
local game listener uses another port. The page reads the credential in
memory and clears the file input when launching. The Bevy canvas uses a
1280×720 default viewport and the native controls. See the
[desktop correspondence](ui/DESKTOP-UI-CONTRACT.md) for target observations.

## Implementation handoff

- P08 adds synchronization to the Bevy client that AF01 created and
  permits the first connected desktop interaction checks. Use Linux as the
  reference and record Windows and
  browser evidence individually. Browser build, network and graphical
  observations are recorded at their respective verification levels.
- P12 adds the real-protocol load generator. Record the workload, host,
  results and deferred acceptance limits. This work is independent of any
  Classic service.

Add actual build and run instructions with the corresponding implementation,
pin any additional build tool when it becomes part of the project, and keep
the commands scoped to the implemented target. Any Cargo or Trunk command
that compiles uses the shared nonblocking host lock and no more than two
Cargo build jobs. Keep Origins packages and assets outside the Classic
workspace.
