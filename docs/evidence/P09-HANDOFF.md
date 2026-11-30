# P09 — Passage and restart evidence

P09 starts from the verified prerequisite repairs at `dbf4f5a7`.
The two original authored regions use fixed numeric identities from
the shared catalog. The PostgreSQL fixture is disposable and local.
[Local authority](../decisions/ADR-0010-local-region-handoff.md) ·
[Wire profile](../decisions/ADR-0019-passage-wire-profile.md)

## Wire and client checks

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo test --locked -p tbg-world-protocol \
      --test p06_wire_contract --test p09_wire_contract -- --test-threads=1
    cargo check --locked -p tbg-world-client
    cargo test --locked -p tbg-world-client --lib game::sync::tests -- --test-threads=1
  '
```

Ten inherited wire tests and three passage tests passed. The historical
v1.0 hex fixture remained byte-identical, with the v1.1 header applied
to its inherited bodies. The new tests compare exact notice bytes and
reject invalid directions, versions, IDs, phases and lengths.

The Linux client check and seven synchronization tests passed. A
current-epoch pending notice keeps the authoritative source membership
and stops local motion prediction and intention dispatch. A terminal
abort restores source input. The new reliable region barrier clears
that context before the next complete baseline. These are synchronization
checks. The P08 captures remain the Linux graphical reference, and P09
cross-target presentation still needs its own device evidence.

## Authoritative runtime and durable tests

The scoped core/server check, 12 core tests and 14 server unit tests
passed. The core test confirms the old portal source is fenced,
the destination reservation is charged, and the route switch
preserves the connection generation with exactly one living entity.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
    --test p09_handoff_contract -- --test-threads=1
```

Two tests passed in 4.41 s. The live test held an actual PostgreSQL
location-row lock while a player entered the capital passage. A competing
handshake received `ProtocolError::Unavailable` and the observer still
saw the source resident. Once the lock was released, the same WebSocket
received the forest baseline, rejected a stale source intention, and
returned to the capital under a fresh epoch. The observer removed the
original generation and saw the returned generation. A subsequent
authenticated replacement controlled the same durable character.
The first run found that the pending handshake used a queue-pressure
close instead of the typed temporary-unavailability response. The
admission mapping was corrected and the test was rerun with that exact
response required.

The storage test dropped its first successful completion unread, replayed
the exact receipt, rejected different fields with the same transfer ID,
and verified an abort receipt fences a later commit. It rejected stale
checkpoints from both the previous region and the same region after the
revision advanced. A fresh server loaded the same durable character in
the forest at the confirmed location. The fixture does not measure an
arbitrary crash's position-loss window. The approximately five-second
checkpoint interval remains a configured target for normal successful
writes. No distributed ownership or failover was exercised.
