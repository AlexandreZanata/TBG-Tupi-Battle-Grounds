# Ancestral Frontier native UI evidence

The changes derive from GitHub `main` at `0e9c667d924e6bcfb65e95bccded6e20f6707c8f`.
The Linux reference is the native development client on a private Xvfb
display using the host NVIDIA Vulkan adapter. The city scenarios used the
repository's disposable PostgreSQL fixture and loopback server. The fixture
server, catalog, protocol and patched Bevy dependency were matched to the
base before reusing the build cache.

## Screen captures

| Case | Observation | Evidence |
| --- | --- | --- |
| Native home and sign-in | Home, pointer navigation to sign-in, visible field focus and the connection error from an unavailable local account endpoint at 1280 × 720. | [Home](media/ancestral-frontier-ui/home-720p.jpg) · [Sign-in](media/ancestral-frontier-ui/account-720p.jpg) |
| Configuration | Graphics at 1280 × 720 and 1920 × 1080. Audio and camera navigation at 720p. Clicking Low selected the card and the saved value read back as `Low`. Esc returned to the world. | [Graphics 720p](media/ancestral-frontier-ui/graphics-720p.jpg) · [Graphics 1080p](media/ancestral-frontier-ui/graphics-1080p.jpg) · [Audio](media/ancestral-frontier-ui/audio-720p.jpg) |
| Field panels | Explorer and mount vitals, equipped weapons, minimap and atlas at both sizes. Satchel at 720p. The charts used the capital geometry and real fixture data. | [HUD](media/ancestral-frontier-ui/hud-720p.jpg) · [Satchel](media/ancestral-frontier-ui/satchel-720p.jpg) · [Atlas 720p](media/ancestral-frontier-ui/atlas-720p.jpg) · [Atlas 1080p](media/ancestral-frontier-ui/atlas-1080p.jpg) |
| Trade images | Purchase and barter in the Resource Market and refinement in the Frontier Forge at 1280 × 720. White tiles show the selected item, offerings and ingredients alongside their prices or quantities. Visible pagination accommodates the enlarged rows. | [Market](media/ancestral-frontier-ui/market-720p.jpg) · [Barter](media/ancestral-frontier-ui/barter-720p.jpg) · [Forge](media/ancestral-frontier-ui/forge-720p.jpg) |

## Validation commands

- `git diff --check` and `rustfmt --edition 2024 --config skip_children=true --check`
  on the changed Rust files passed.
- A focused `cargo check --locked --offline -p tbg-world-client --bin tbg-world-client`
  passed on the integrated redesign. The final native development executable
  linked under the same nonblocking validation lock with two build jobs.
- `scripts/origins-profile-window.py` confirmed window dimensions of 1280 × 720
  and 1920 × 1080. The settled viewport was resized for the 1080p capture after
  an initial cold 1080p run lost its local game session.
  `scripts/origins-market-demo.sh` positioned the isolated explorer at the
  selected city counter. The capture harness used the X11 input and screenshot
  steps from `scripts/origins-hud-shots.py` against that fixture.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-forge-target TMPDIR=/dev/shm \
  cargo rustc --locked --offline \
  --config 'patch.crates-io.bevy_pbr.path="/data/tbg-origins-forge/third_party/bevy_pbr"' \
  --config 'profile.dev.package.tbg-world-client.debug=0' \
  --config 'profile.dev.package.tbg-world-client.incremental=false' \
  -p tbg-world-client --bin tbg-world-client -- -C strip=debuginfo
```

## Pending checks

Windows presentation and its comparison to Linux, authenticated registration
and first-explorer setup, the remaining service dialogs and region maps,
and frame-rate measurements need separate evidence. The focused settings
serialization test for consolidation is `cargo test --locked -p tbg-world-client
--lib game::settings::tests::settings_json_roundtrip_preserves_preferences_and_resets_transient_flags
-- --exact`.
