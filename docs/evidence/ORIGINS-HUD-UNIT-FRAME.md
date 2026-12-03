# Explorer unit frame and field panels

The gameplay HUD was rebuilt so that no label leaves its frame in Portuguese
or English. The mount's experience moved from the bottom ribbon into the
top-left unit frame, and the weapon bars moved to the bottom edge.

![Before and after at the plaza, pt-BR](media/hud-unit-frame/hud-before-after-pt.jpg)

## What changed on screen

- The crest is a unit frame. It shows the mount portrait and name, key caps
  J, H and O, health, the mount's experience with the next Evolution form,
  the weapon in hand with its reload bar, tokens, the passage compass and
  the nearby count. The region name stays on the minimap header.
- The bottom-centre experience ribbon is gone. Quick weapons, the item card,
  the satchel and the Auto-Farm chip sit at the bottom edge. The Mount
  Stable prompt is centred above them.
- Mount Stable, settings, roster, tactical map, controls card and Auto-Farm
  use the same stamped frame as the field HUD. Dialogs follow the HUD scale
  above their authored size.
- Satchel slots keep their art under a selection ring. Slot captions are one
  line with an ellipsis. The item card clips its description and leaves the
  corner to the equip button.
- A stable mount without Evolution forms shows its own total, also while its
  rider is on foot.

![Unit frame at native pixels: before, pt-BR, en-US on foot](media/hud-unit-frame/unit-frame-native.jpg)

## Cause of the overflow

Each field-kit skin was a fixed-ratio image drawn inside its panel. A
345 × 120 crest image stayed 116 px tall beside content that needed 135 px,
so the last row landed on the border. The minimap and the ribbon had the
same defect. The skins are now nine-sliced with a 30 px corner and follow
the node at any size. Single-line labels sit in clipped slots.

## Captures

![English captures](media/hud-unit-frame/hud-en-us.jpg)

![Satchel at native pixels: pt-BR crafting, en-US equipment](media/hud-unit-frame/satchel-native.jpg)

Source `a42454f2`, base `4fb660b1`. Linux release client on native Vulkan,
NVIDIA GeForce RTX 4060 Laptop GPU, driver 595.104.02. The window ran on a
private Xvfb display at 1920 × 1080 and 1280 × 720. A local authority from
the same sources and a disposable PostgreSQL supplied real sessions. The
"before" images use the client built from `601180c3`, whose Rust sources
equal `4fb660b1`.

Observed in pt-BR and en-US: plaza HUD, Mount Stable prompt and dialog,
satchel inventory, equipment, crafting with an inspected recipe and quests,
roster, settings, controls card, tactical map, on foot, and a swap to the
Forest Carnotaurus followed by a dismount. No label crossed a frame in these
views. At 1280 × 720 the dialogs kept their authored size and cleared the
unit frame and the bars.

## Checks

```sh
cargo fmt -p tbg-world-client -- --check
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
    cargo build --release --locked -p tbg-world-client
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
    cargo test --release --locked -p tbg-world-client --lib -- hunter_bag i18n hud
```

The release build finished without warnings. The filtered test run passed
five tests, including the two added here: fixed-width satchel buttons fit
their label in both locales, and captions are cut on character boundaries.

## Reproduce

Start a private authority and display, then drive the client. The script
parks the character through a headless session before the window opens.

```sh
coord=$(mktemp -d /tmp/tbg-staging.XXXXXXXX); mkdir "$coord/control"
TBG_STAGE_COORD="$coord/control" scripts/origins-frontier-fixture.sh \
    target/release/tbg-world-server content target/release/tbg-world-server /tmp/hud-fixture tunnel &
Xvfb :198 -screen 0 1920x1080x24 -nolisten tcp &
DISPLAY=:198 scripts/origins-hud-shots.py /tmp/hud-pt target/release/tbg-world-client assets \
    "$coord/control" PtBr 0 --park 1390,-1060 shot:default key:g shot:stable key:g key:b shot:satchel
touch "$coord/control/stop"
```

## Limits

- Windows and desktop web were not captured. The node tree and skins are
  shared, but parity is unverified on those targets.
- The WASM target was not compiled in this round.
- The target plate and world nameplates are unchanged.
- The key caps show the shortcut letter only. The controls card lists what
  each key opens.
- Experience is still one value per character on this branch. The gauge
  reads `self_experience`, so it follows the per-mount rule once the
  authority sends the active mount's value.
