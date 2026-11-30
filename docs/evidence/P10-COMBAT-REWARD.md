# P10 — Mounted combat and settlement evidence

The entry commit `805e6ee1` verified local P09 passage and durable
recovery. P10 uses the reviewed starter mount, forest creature,
contact strike and one-token reward from the existing gameplay
catalog. No catalog tuning changed in this front.
[Combat wire profile](../decisions/ADR-0020-combat-wire-profile.md)

## Core, wire and client

The locked Rust 1.99.0 check of the core and client passed in the
shared Origins target. The 12 core regression tests, 17 exact wire
and codec tests, and 12 focused client synchronization and adapter
tests passed. Cargo used the nonblocking host lock and two build jobs.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-core -p tbg-world-client
    cargo test --locked -p tbg-world-core --test p06_core_contract -- --test-threads=1
    cargo test --locked -p tbg-world-protocol \
      --test p06_wire_contract --test p09_wire_contract --test p10_wire_contract -- --test-threads=1
    cargo test --locked -p tbg-world-client --lib game:: -- --test-threads=1
  '
```

Historical 1.0 and 1.1 fixtures stayed byte-identical. The nine 1.2
combat fixtures include a 5,062-byte complete snapshot and a
79-byte committed-reward control. A local test confirmed that
sending a strike leaves HP unchanged until an authoritative
snapshot arrives. It then verified target cleanup on a complete
view replacement. Another local test showed that pending and
unavailable results leave the wallet unchanged and repeated
committed notices do not add the grant again.

## Encounter rules and asset regression

The isolated P10 core target passed two cases. It checked the inclusive
contact boundary, cooldown, lethal capacity denial with unchanged HP and
readiness, one entitlement for the winning strike, a fresh creature
ordinal and restored HP after respawn. The second case checked a closed
obstacle edge, retained aggression during detach and neutral behavior
after expiry. Seven P06 content cases and five AF01 registry cases passed.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo test --locked -p tbg-world-core \
      --test p06_content_contract --test p10_combat_contract -- --test-threads=1
    cargo test --locked -p tbg-world-client --test af01_registry_contract -- --test-threads=1
  '
```

## Real WebSocket and PostgreSQL

The server check and 15 server library tests passed, including a
145-byte canonical C016 request with an exact SHA-256 fixture. The first
successful database and WebSocket run passed three P10 cases in 20.17 s.

1. The authority validated range, region, cooldown and the target's current
   lifetime. Two clients competed for the final strike. One claimant
   received a private committed notice. The nearby observers saw removal
   without receiving a receipt. The winner's wallet survived restart.
2. A settlement committed while the response receiver was dropped. Two
   concurrent replays after reopening the writer returned the same receipt.
   Changed beneficiary and amount produced conflicts. A stale location
   write left the wallet unchanged. Revoking `UPDATE` on the balance
   column caused the reward transaction to roll back its receipt insert.
   The restored writer accepted the same request. Replaying an older
   receipt also preserved the new wallet state.
3. The encounter defeated a mounted character. The character rejected a
   move at zero HP and returned at the authored safe pad under a new
   epoch and runtime lifetime after PostgreSQL confirmed the location.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-server --bin tbg-world-server
    cargo test --locked -p tbg-world-server --lib -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p10_combat_reward_contract -- --test-threads=1
  '
```

## Encounter operations

The private metrics expose fixed reason counters for stalled return reset,
invalid home, ordinal or handle exhaustion, and spawn deferral. A separate
age gauge measures the oldest due spawn. The single configured encounter
fits within the C024 AI work budget. Saturation and fault-injection
measurements remain with later scoped checks.

## Verification deferred

The fixture verifies one process, the mounted profile and the authored
forest encounter. The subsequent P11 graphical routes on Linux and Chrome covered passage,
combat and confirmed reward. Windows and synthetic AI saturation need separate proof.
[P11 graphical evidence](P11-DESKTOP-PRESENTATION.md)
[P12 scoped workload](P12-LOCAL-LOAD.md) The desktop and P12 contracts own those measurements.
[Desktop matrix](../ui/DESKTOP-UI-CONTRACT.md)

## Integrated regression

The integrated server binary check, two pure combat cases and ten cases in the
disposable PostgreSQL fixtures passed. The predecessor test used a fresh fixture to
install the original schema. The other fixture shared one disposable
PostgreSQL 19 instance across the four ordered test targets. Both fixtures
removed the database container and volume after the run.

- `p08_predecessor_contract` — 1 passed in 2.58 s.
- `p07_server_contract` — 3 passed in 10.87 s.
- `p08_multiplayer_contract` — 1 passed in 11.96 s.
- `p09_handoff_contract` — 2 passed in 5.06 s.
- `p10_combat_reward_contract` — 3 passed in 18.75 s.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-server --bin tbg-world-server
    cargo test --locked -p tbg-world-core --test p10_combat_contract -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p08_predecessor_contract -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p07_server_contract --test p08_multiplayer_contract \
      --test p09_handoff_contract --test p10_combat_reward_contract -- --test-threads=1
  '
```

Formatting, diff whitespace, catalog, asset registry, Cargo metadata and
workflow syntax also passed. The Classic paths and license stayed byte
identical to the integration branch baseline `772b5e73`.
