# Living Skies status

Base source `29b15c76` (Origins 0.8.1). The work uses an isolated Origins checkout. Validation commands are run from that checkout on Linux with Rust 1.99.0, the existing nonblocking host lock and two Cargo build jobs. Historical Classic, browser and production environments were left outside the work.

## Authority and protocol

CLM00–03 add the clock, private seed, regional forecasts, protocol 1.26 (written as 1.20 on the earlier base) and client sample projection. The proposed catalog is revision 22 and the Origins schema is 13. The server publishes only after the established region epoch, and the client uses a single monotonic clock while replacing the regional sample on passage.

- `cargo test --offline --locked -p tbg-world-protocol` passed all fixtures. The canonical climate body was 63 bytes and the maximal validated body was 111 bytes.
- `cargo test --offline --locked -p tbg-world-server --lib c029_` passed the three scoped tests for zero-player time, monotonic hot restore, send-time clock projection and region eligibility.
- `scripts/origins-db-fixture.sh cargo test --offline --locked -p tbg-world-server --test living_skies_pg` passed with disposable PostgreSQL 19. Two real sockets observed matching forecasts in Explorer City. The traveller received the Outer Forest forecast after `RegionBegin`, resumed there after restart with a fresh epoch and a later virtual time, and observed the reanchored clock after an offline rate change. The region transfer and restart used the existing authoritative flow.
- `cargo check --offline --locked -p tbg-world-server -p tbg-world-loadtest -p tbg-world-client --bins` passed for the integrated authority and renderer on Linux.
- `cargo test --offline --locked -p tbg-world-core --lib climate::tests` passed 7 tests, and `cargo test --offline --locked -p tbg-world-core --test p06_content_contract` passed 8 tests.
- `cargo test --offline --locked -p tbg-world-server --lib c029_measure_regional_evaluation -- --ignored --nocapture` measured **18.465 µs p95** for 512 evaluations of the four-region cache, excluding network and SQL. This is an isolated unoptimized-build measurement on the Intel Core i7-13620H.
- `python3 scripts/refresh-content-catalog.py --check`, release descriptor tests and `git diff --check` passed.

## Desktop presentation

CLM04–06 integrate continuous sun direction and time-of-day lighting, lunar phases, procedural stars and server-driven cloud and fog parameters. The regional transition remains 2.4 s. The sky uses one material, a shared noise texture with independent layer offsets, and one directional light.

- `cargo build --release --offline --locked -p tbg-world-client --bin tbg-world-client` passed for the adjusted nighttime lighting.
- `cargo test --offline --locked -p tbg-world-client --lib game::sync::climate` passed 5 tests.
- `cargo test --offline --locked -p tbg-world-client --lib game::scene::atmosphere` passed 8 tests.

The 0.8.0 baseline (`ab54ef94`) used the existing `TBG_TIME_OF_DAY=night`
preset at the default Explorer City spawn `(0, 0)`. The current build
ran with a disposable PostgreSQL authority whose clock was anchored to
each requested virtual hour before launch. The client used server samples
with the preview override disabled. Both native runs captured 1920×1080 on
a private X display. The current client logs Vulkan on the RTX 4060 Laptop
GPU with driver `595.104.02`. Both camera modes and F10 worked in each case.
The first observed City climate update used a 53-byte body.

| Region and scenario | Native evidence |
| --- | --- |
| Explorer City, morning | Clear conditions at virtual 10:32. [First-person capture](evidence/explorer-city-morning.jpg) |
| Explorer City, new moon | Clear conditions at virtual 00:02. The adjusted night shows the path, buildings, rider and mount. The same near-ground crop in third person went from 1.90 to 18.48 mean 8-bit pixel luma. [Previous first person](evidence/explorer-city-night-baseline.jpg) · [Current first person](evidence/explorer-city-new-moon.jpg) · [Previous third person](evidence/explorer-city-night-baseline-chase.jpg) · [Current third person](evidence/explorer-city-new-moon-chase.jpg) |
| Outer Forest, golden hour | Virtual 17:03, with long shadows and a warm sky. [First-person capture](evidence/outer-forest-golden-hour.jpg) |
| River Basin, first light | Virtual 05:17, with full cloud cover and fog intensity 912 per mille. [First-person capture](evidence/river-basin-first-light.jpg) |
| Ancient Highlands, full-moon conditions | Virtual day 4 at 00:02 shows stars and lunar illumination. A westward approach at virtual 04:45 captured the nearly full disk above the horizon. [Lunar illumination](evidence/ancient-highlands-full-moon.jpg) · [Moon disk](evidence/ancient-highlands-moon-disc.jpg) |

The development preview accepts `TBG_CLIMATE_PREVIEW=1` with a literal
loopback WebSocket endpoint. `TBG_TIME_OF_DAY` accepts named presets or
`HH:MM`, and `TBG_WEATHER` accepts `overcast`, `mist`, `rain` and `storm`.
`TBG_CLIMATE_PREVIEW_DAY` accepts a virtual day number, including day 0 for
new moon and day 4 for full moon at midnight with the default catalog.
Use a disposable server for controlled renderer comparisons. With
`TBG_CAMERA_TRACE` enabled, the existing 10 Hz trace includes the sampled
virtual time and regional weather from the authority.

## Native performance sample

The packaged 0.8.0 Linux client (`d52af55`) and the Living Skies release
build each ran the built-in `--profile 15 --profile-report` at 1920×1080,
High, VSync off, in the same stationary third-person City scene at night.
Both runs used the RTX 4060 Laptop GPU on Xvfb. These are single-run
comparisons with software presentation and independent disposable worlds.

| Measurement | 0.8.0 night | Living Skies new moon |
| --- | ---: | ---: |
| Mean FPS / 1% low FPS | 23.41 / 14.25 | 21.75 / 12.01 |
| End-to-end frame time p50 / p95 / p99 | 41.04 / 52.69 / 55.67 ms | 46.91 / 58.42 / 66.32 ms |
| Main-world CPU update p50 / p95 / p99 | 4.30 / 6.88 / 7.84 ms | 4.34 / 6.66 / 8.34 ms |
| Main opaque GPU pass mean | 6.491 ms | 7.373 ms |
| Shadow GPU pass mean | 0.788 ms | 0.001 ms |
| ECS entities / mesh entities | 8,303 / 5,225 | 8,303 / 5,225 |
| GPU image descriptor footprint | 1,484.32 MiB | 1,484.32 MiB |

The recorded end-to-end frame time regressed. A follow-up experiment
skipping extra sky work below the horizon and outside the celestial
disks recorded 20.10 FPS and 60.99 ms p95, so that change was reverted.
A display-presented, repeated comparison is needed to establish how
much of the difference comes from Living Skies. The 120 FPS target remains
unverified. Draw calls, process RAM and driver VRAM need dedicated measurements.

## Outstanding acceptance

CLM07–10 remain open for rain particles, shelter, wet materials, wind response in vegetation and water, lightning and accessibility, ambient sound, city lights and client fauna behavior. CLM11 still requires Windows, a full set of visual conditions and graphics tiers, and sustained multiplayer and performance checks. See the [roadmap](ROADMAP.md) and [native test plan](TEST-PLAN.md).

Cold restarts use host UTC to account for downtime. A backward UTC correction during downtime can reduce the projected time relative to an earlier session because the last observed time is only carried in the hot restore image. Hot restore preserves the active monotonic UTC floor.
