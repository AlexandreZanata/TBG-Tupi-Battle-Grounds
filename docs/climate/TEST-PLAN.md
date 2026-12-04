# Living Skies test plan

Apply the nonblocking compilation lock and up to two Cargo build jobs from [VALIDATION.md](../VALIDATION.md). Keep database and renderer fixtures local and isolated.

## Authority and protocol

- Run the focused climate tests in `tbg-world-core` and client synchronization tests under `game::sync::climate`. Cover deterministic access, midnight, rate changes, bounds, weather continuity, shortest-arc bearings and client replacement of stale generations.
- Run `cargo test --offline --locked -p tbg-world-protocol` for the changed exact wire profile and inherited golden bodies. The reference packet has a 63-byte body. The absolute bound is 111 payload bytes and an eight-byte envelope.
- Run `scripts/origins-db-fixture.sh cargo test --offline --locked -p tbg-world-server --test living_skies_pg` under the lock. Exercise real SQL, concurrent online climate agreement, authoritative passage and restart recovery. Run relevant runtime unit tests separately by filter.
- Compare regional generation p95 against 0.1 ms for all four forecasts, excluding transport and persistence. Verify that geography or player count changes only the expected stage. Use the existing real-socket load client when measuring bytes and transport behavior.

## Native presentation and performance

Use matching Linux and Windows client builds, disposable local server state and fixed camera positions. Use the in-game capture output and preserve assets, camera mode, time, weather, GPU, profile and source SHA. Compare against the [environment baseline](../evidence/ORIGINS-ENVIRONMENT-OVERHAUL.md) and collect a matched raw frame baseline for performance.

Capture dawn, morning, noon, afternoon, golden hour, sunset, blue hour, midnight, full and new moon, clear, cloudy, fog, light and heavy rain, storm and post-rain across all four regions. Review terrain, paths, vegetation, water, buildings, NPCs, animals and the explorer in first and third person. Check F10, accessibility and comparable gameplay visibility across Low, Medium, High and Ultra.

At 1920×1080 record FPS, 1% low, frame-time percentiles, CPU/GPU frame times, draw calls, entity/material counts, VRAM, RAM, shadow and rain cost and application traffic. Record hardware availability explicitly. The High goal is 120 FPS on RTX 4060 Laptop GPU. Record results per target and include prolonged sessions and bounded particle and light counts.
