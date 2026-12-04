# Living Skies status

Base source `29b15c76` (Origins 0.8.1). The work uses an isolated Origins checkout. Validation commands are run from that checkout on Linux with Rust 1.99.0, the existing nonblocking host lock and two Cargo build jobs. Historical Classic, browser and production environments were left outside the work.

## Authority and protocol

CLM00–03 add the clock, private seed, regional forecasts, protocol 1.20 and client sample projection. The proposed catalog is revision 17 and the Origins schema is 11. The server publishes only after the established region epoch, and the client uses a single monotonic clock while replacing the regional sample on passage.

- `cargo test --offline --locked -p tbg-world-protocol` passed all fixtures. The canonical climate body was 63 bytes and the maximal validated body was 111 bytes.
- `cargo test --offline --locked -p tbg-world-server --lib c029_` passed the three scoped tests for zero-player time, monotonic hot restore, send-time clock projection and region eligibility.
- `scripts/origins-db-fixture.sh cargo test --offline --locked -p tbg-world-server --test living_skies_pg` passed with disposable PostgreSQL 19. Two real sockets observed matching forecasts in Explorer City. The traveller received the Outer Forest forecast after `RegionBegin`, resumed there after restart with a fresh epoch and a later virtual time, and observed the reanchored clock after an offline rate change. The region transfer and restart used the existing authoritative flow.
- `cargo check --offline --locked -p tbg-world-server -p tbg-world-loadtest -p tbg-world-client --bins` passed for the integrated authority and renderer on Linux.
- `cargo test --offline --locked -p tbg-world-core --lib climate::tests` passed 7 tests, and `cargo test --offline --locked -p tbg-world-core --test p06_content_contract` passed 8 tests.
- `cargo test --offline --locked -p tbg-world-server --lib c029_measure_regional_evaluation -- --ignored --nocapture` measured **18.465 µs p95** for 512 evaluations of the four-region cache, excluding network and SQL. This is an isolated unoptimized-build measurement on the Intel Core i7-13620H.
- `python3 scripts/refresh-content-catalog.py --check`, release descriptor tests and `git diff --check` passed.

## Desktop presentation

The 0.8.0 baseline (`ab54ef94`) was captured on Linux in Explorer City at the default spawn `(0, 0)`. A disposable authority and matching native binaries ran at 1920×1080 on an isolated X display, using the existing `TBG_TIME_OF_DAY=night` preset. F10 and the first-person view switch were exercised. The third-person capture confirmed the darkness reported in [ENV04–ENV06](../evidence/ORIGINS-ENVIRONMENT-OVERHAUL.md#sky-clouds-and-regional-atmosphere-env04env06).

The development preview accepts `TBG_CLIMATE_PREVIEW=1` with a literal
loopback WebSocket endpoint. `TBG_TIME_OF_DAY` accepts named presets or
`HH:MM`, and `TBG_WEATHER` accepts `overcast`, `mist`, `rain` and `storm`.
`TBG_CLIMATE_PREVIEW_DAY` accepts a virtual day number, including day 0 for
new moon and day 4 for full moon at midnight with the default catalog.
Use a disposable server for controlled renderer comparisons. With
`TBG_CAMERA_TRACE` enabled, the existing 10 Hz trace includes the sampled
virtual time and regional weather from the authority.

## Outstanding acceptance

Follow the [roadmap](ROADMAP.md) and [native test plan](TEST-PLAN.md) for the remaining renderer, Windows, sustained multiplayer and matched performance cases. The hardware goal is pending measured evidence. Cold restarts use host UTC to account for downtime. A UTC correction backward during downtime can reduce the projected time relative to an earlier session because the last observed time is not written periodically. Hot restore carries the active monotonic UTC floor.
