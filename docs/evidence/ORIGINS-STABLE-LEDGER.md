# Each mount's experience at the Mount Stable

The Mount Stable dialog now shows what every own mount has earned. The
values come from a private stable ledger on wire 1.12
([ADR-0032](../decisions/ADR-0032-stable-ledger-wire-1-12.md)).

![Mount Stable in pt-BR and en-US](media/stable-ledger/stable-ledger-pt-en.jpg)

## Live observation

Source `1741d076`, stacked on the open branches of PR #116 and PR #117 over
main `4fb660b1`. A release authority and a release Linux client were built
from that source. The client ran on native Vulkan (NVIDIA GeForce RTX 4060
Laptop GPU, driver 595.104.02) in a private Xvfb display at 1920 × 1080,
against a disposable PostgreSQL migrated to schema 8.

A headless wire 1.12 session drove two characters through the same route:

| Step | Authority reply |
|---|---|
| Defeat the pen capybara on the starter Raptor | `self_experience` 0 → 8 |
| `SelectMount` Forest Carnotaurus at Casa da Montaria | accepted, `self_experience` 0 |
| Defeat the next capybara | `self_experience` 0 → 8 |
| Return to the stable | mount ordinal 11, `self_experience` 8 |

The client then joined each character. The unit frame read the
Carnotaurus with `XP 8`. The dialog read `XP 8 · Jovem` (`Juvenile`) on the
Raptor card, `XP 8` on the Forest Carnotaurus card and `XP 0` on the other
five, in both locales, with every line inside its card.

## Checks

All compiles ran under the shared validation lock with two jobs, one
package per invocation.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo test --release -p tbg-world-protocol` | every test binary passed, four new ledger tests among them |
| `cargo build --release` for client, server and load client | finished, no warnings |
| `cargo test --release -p tbg-world-client --lib -- stable hunter_bag i18n` | 6 passed |
| `origins-db-fixture.sh cargo test --release -p tbg-world-server --lib adr0031 -- --include-ignored` | 4 passed |
| `... --test hot_runtime --test p08_multiplayer_contract --test p09_handoff_contract -- --test-threads=1` | 1, 1 and 2 passed |
| `... --test p10_combat_reward_contract -- --test-threads=1` | intermittent, see below |

`p10_combat_reward_contract` failed in two of four full runs on this
branch. Both failures were the same assertion,
`server.shutdown().await.unwrap().clean`, in
`c012_c013_c016_real_mounted_strikes_settle_one_private_defeat_reward`,
with the run taking about five seconds longer. The same assertion failed in
one of five runs on unmodified main `4fb660b1`. The samples are too small to
compare rates. The cause was not found in this round.

## Reproduce

```sh
coord=$(mktemp -d /tmp/tbg-staging.XXXXXXXX); mkdir "$coord/control"
TBG_STAGE_COORD="$coord/control" scripts/origins-frontier-fixture.sh \
    target/release/tbg-world-server content target/release/tbg-world-server /tmp/ledger-fixture tunnel &
Xvfb :198 -screen 0 1920x1080x24 -nolisten tcp &
scripts/origins-stable-ledger-prep.py "$coord/control" 0
DISPLAY=:198 scripts/origins-hud-shots.py /tmp/ledger-pt target/release/tbg-world-client assets \
    "$coord/control" PtBr 0 shot:default key:g shot:stable
touch "$coord/control/stop"
```

## Limits

- Wire 1.12 is not compatible with 1.11. The client and the authority have
  to be released together.
- Windows and desktop web were not captured, and the WASM target was not
  compiled.
- The ledger was observed after a reconnect into a resident character. A
  cold login after a restart, a hot handoff and a region passage were not
  observed in the client.
- A hunter receives one small reliable message per defeat. Its cost under
  load was not measured.
- `ops/origins/tests/hot_handoff.py` and `rehearse_admissions.py` use the
  1.12 prefix now and were not rerun.
