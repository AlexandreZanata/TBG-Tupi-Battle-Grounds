# P08 — Prerequisite review evidence

The repair front starts from the tested P08 client at `851f8726`. It
covers findings 1, 2, 3, 4, 8 and 9 from the
[independent review](P05-P07-REVIEW.md).

## Focused commands

Rust 1.99.0, the existing Origins target and two Cargo jobs were used.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-core -p tbg-world-server
    cargo test --locked -p tbg-world-core --test p06_core_contract -- --test-threads=1
    cargo test --locked -p tbg-world-server --lib -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p08_predecessor_contract -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p07_server_contract --test p08_multiplayer_contract -- --test-threads=1
  '
```

The first database invocation must start empty because the fixture
installs an authentic historical v1 schema. The second invocation uses
a separate freshly provisioned database for the real socket regressions.

## Observations

- The scoped check and 11 core plus 14 server unit tests passed. These
  include stable connection sequencing across an epoch reset, exact
  entity-lifetime replacement, distinct ingress/storage drain windows
  and a degraded result when the remaining work cannot commit.
- The standalone PostgreSQL 19 upgrade test passed in 1.55 s. It checked
  the immutable 0001 checksum, exact history, rejection of a migration
  gap, least-privilege grants and preservation of a v1 resident.
- A real SQL update privilege rejection returned a typed operation
  failure. The same process then authenticated, restored the permission
  and wrote one new revision without reconnecting the storage worker.
- Offline rebind rejected a live authority, a stale expected digest and
  an invalid persisted location. The valid update changed only the
  catalog identity, with the resident pose and revision preserved.
  [ADR-0018](../decisions/ADR-0018-offline-catalog-rebind.md)
- Three server regressions passed in 10.81 s. A real conflicting
  checkpoint retired the old WebSocket lease and rehydrated the same
  durable character at the confirmed pose with a new entity lifetime.
  The restarted lease could control it. A denied final write remained
  unconfirmed, and physical loss of the writer still closed the service.
- The P08 real multiplayer regression passed in 11.55 s.
