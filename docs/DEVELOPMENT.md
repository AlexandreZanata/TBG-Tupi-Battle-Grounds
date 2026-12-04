# Origins development

The root [workspace](../Cargo.toml) pins Rust in
[rust-toolchain.toml](../rust-toolchain.toml) and locks `tbg-world-core`,
`tbg-world-protocol`, the headless `tbg-world-server`,
`tbg-world-client` and `tbg-world-loadtest`. See the [phase status](phases/STATUS.md) and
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

Asset and client checks, from the same root.

```sh
python3 tools/assets/cli.py doctor
python3 tools/assets/cli.py registry --check
PYTHONPATH=tools/assets python3 -m unittest discover -s tools/assets/tests -p 'test_[grt]*.py'
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-client --test af01_registry_contract
```

Use the [model inspection guide](assets/BLENDER-DEVELOPMENT.md) to start
the Asset Lab with the same workspace and lock.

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
`TBG_ORIGINS_DB_NAME=tbg_origins` for normal development. Use distinct hex
passwords in the local fixture or URL-encode passwords before placing them
in a URI. Start from the repository root. If the host has an existing
absolute `CARGO_TARGET_DIR`, keep using it.

```sh
docker compose --env-file .env -f compose.origins.yaml -p tbg-origins-dev up -d --wait
set -a
. ./.env
set +a
export TBG_ORIGINS_MIGRATOR_URL="postgresql://tbg_origins_migrator:${TBG_ORIGINS_PG_MIGRATOR_PASSWORD}@127.0.0.1:${TBG_ORIGINS_PG_PORT}/tbg_origins"
export TBG_ORIGINS_DB_URL="postgresql://tbg_origins_runtime:${TBG_ORIGINS_PG_RUNTIME_PASSWORD}@127.0.0.1:${TBG_ORIGINS_PG_PORT}/tbg_origins"
origins_target="${CARGO_TARGET_DIR:-$PWD/target}"
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$origins_target" \
  cargo build --locked -p tbg-world-server --bin tbg-world-server
"$origins_target/debug/tbg-world-server" migrate
origins_credentials="$(mktemp -d)"
"$origins_target/debug/tbg-world-server" issue --dev "$origins_credentials/player-1.hex"
"$origins_target/debug/tbg-world-server" issue --dev "$origins_credentials/player-2.hex"
printf 'Private credential directory: %s\n' "$origins_credentials"
TBG_ORIGINS_BROWSER_ORIGIN=http://127.0.0.1:8786 \
  "$origins_target/debug/tbg-world-server" serve --dev
```

The issuer creates one durable character and writes the 32-byte credential
in hex to a new file (mode 0600 on Unix). Open it only for an intentional
local handoff. Keep it out of Git, chat, URLs, and captured terminal
output. The development endpoint is `ws://127.0.0.1:8787/ws`.
`serve` without `--dev` brings up local operations with development
admission disabled. Native peers can omit `Origin`. Browser peers must send
the explicitly configured, byte-exact `TBG_ORIGINS_BROWSER_ORIGIN`.
Living Skies with Lunar Frontier requires wire 1.21 and catalog revision 18. Upgrade an existing
Origins preview database offline by stopping the authority and invoking
`tbg-world-server rebind-catalog OLD_DIGEST_HEX` with the previous catalog
digest and the new `content/` directory. This applies any pending migrations and
preserves or provisions the climate record inside the catalog rebind transaction. `migrate`
is the entry point for a fresh database. See the [climate architecture](climate/ARCHITECTURE.md).

The isolated
[P07 fixture](evidence/P07-AUTHORITATIVE-SERVER.md) records the original
connection and movement scope.

The operator listener defaults to `127.0.0.1:8788`. Query `/health` or
`/metrics` there. Ctrl+C or SIGTERM closes admission, drains the accepted
world work and records whether the final checkpoints and database authority
release were confirmed. Stop the database with the same Compose project
and the `stop` command to retain local development data.

## Native game client

Issue a separate development credential for each client before starting
the server. Open another shell in the repository root and reuse the
private credential directory from the server setup. The desktop client
reads the file without logging the credential.

```sh
read -r -p 'Private credential directory: ' origins_credentials
origins_target="${CARGO_TARGET_DIR:-$PWD/target}"
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$origins_target" \
  cargo build --locked -p tbg-world-client --bin tbg-world-client
"$origins_target/debug/tbg-world-client" --token-file "$origins_credentials/player-1.hex"
```

WASD or arrow keys move. Click a visible creature or press Tab to select
it. Space requests a strike and R reconnects after closure. The HUD shows
HP, the current target, cooldown, the confirmed wallet and direction to
the cyan passage. The same executable accepts `--asset-lab`.

Start the reference native build from the repository root so it can use the
packaged `assets/` directory. `--asset-root` also accepts an explicit path
to that directory. A Windows build uses `tbg-world-client.exe` with the same
arguments and asset directory when an appropriate native runner is available.
`.cargo/config.toml` links the MSVC C runtime into that executable, because a
fresh Windows installation has no `VCRUNTIME140.dll`. The release job runs
`scripts/origins-windows-imports.py` on it and fails if it imports a Visual C++
redistributable.

## Desktop browser preview

Use the pinned Rust toolchain with `wasm32-unknown-unknown` and Trunk 0.22.1.
Reuse the exact browser origin and port from the server setup.
The Trunk configuration selects the wasm-bindgen 0.2.130 CLI for the version
in Cargo.lock. The build copies the published asset directory and produces a
static local host under `crates/tbg-world-client/dist/`.

```sh
origins_target="${CARGO_TARGET_DIR:-$PWD/target}"
(
  cd crates/tbg-world-client
  flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
    env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$origins_target" \
    trunk build --locked
)
python3 -m http.server 8786 --bind 127.0.0.1 --directory crates/tbg-world-client/dist
```

Open `http://127.0.0.1:8786` in a desktop browser with WebGL2 and select
`player-2.hex` from the private directory when the native client uses
`player-1.hex`. Keep the gameplay port at 8787 unless the
local game listener uses another port. The page reads the credential in
memory and clears the file input when launching. The Bevy canvas uses a
1280×720 default viewport and the native controls. See the
[desktop correspondence](ui/DESKTOP-UI-CONTRACT.md) for target observations.

## Raptor Gameplay Prototype 01

Start the same native executable from the repository root. The forest,
pilot and training totem run locally without a credential or a world server.

```sh
origins_target="${CARGO_TARGET_DIR:-$PWD/target}"
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$origins_target" \
  cargo build --locked -p tbg-world-client --bin tbg-world-client
"$origins_target/debug/tbg-world-client" --raptor-prototype
```

For desktop web, serve the Trunk build as above and choose **Play the
offline raptor prototype**. Focus the canvas before using the controls.

| Input | Action |
| --- | --- |
| WASD or arrow keys | Walk, relative to the camera (eight facings) |
| Left click or Tab | Select the training totem |
| Space | Bite the selected totem within reach |
| Q and E, or right-button drag | Orbit the camera; drag up and down to tilt |
| Scroll | Zoom (6 to 20 m) |
| F1, F2, F3 | Trail, Overlook and Close cameras |
| F4 | Toggle diagnostics |
| F5 | Cycle the raptor art proposals A, B and C |

The HUD shows the model, live clip, speed, camera, orbit, reach, cooldown
and practice hits. The forest props are registry models from
`asset_source/environment/`; the layout is
[`content/prototype/ancestral_forest.json`](../content/prototype/ancestral_forest.json).
[SR track](sr/ROADMAP.md) Use the [pilot recipe](../asset_source/creatures/raptor_forest.json)
and [Blender workflow](assets/BLENDER-DEVELOPMENT.md) to rebuild the
raptor. See the [prototype report](phases/RAPTOR-PROTOTYPE-01-REPORT.md)
for the checked scope.

## Reproduce focused evidence

Use the [P13 report](evidence/ORIGINS-FOUNDATION-REPORT.md) to select the
smallest relevant fixture and compare exact target coverage. The
[operations guide](OPERATIONS.md#private-p12-measurements) explains the
loopback load client and its isolated database. Shared app code and
runtime observations have separate verification levels.
