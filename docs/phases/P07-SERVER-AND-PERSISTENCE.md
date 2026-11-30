# P07 — Authoritative server and initial persistence

## Entry gate

P06 has usable core/protocol and codec evidence. Inspect C003–C004,
C007–C008, C010, C015, C018 and C023–C025 in the [index](../contracts/INDEX.md).
Use isolated PostgreSQL on the reviewed version from ADR-0005. If the
database is unavailable, retain the missing integration requirement
explicitly.

## Work order

1. Add `crates/tbg-world-server` to the workspace as an independent
   headless Axum/Tokio process. Implement region ownership, explicit
   fixed-step scheduling, bounded requests/results and async database
   work outside the tick. The graph excludes client and renderer code.
2. Write checked PostgreSQL migrations in `migrations/` for the required
   C015 schema and C016 integrity constraints. Provide local database
   startup and a migration entry point with Origins-only configuration
   and an example containing no actual secrets. Record exact commands
   and setup prerequisites once the files exist.
3. Provide explicit opt-in loopback credential issuance and validation.
   Keep raw tokens out of arguments captured in logs, CI and fixtures.
   Load or initialize one durable character through the trusted tool and
   lease registry. Validate generation at input and application, and
   fence late callbacks after replacement.
4. Implement the real binary WebSocket upgrade, bounded v1.0 decoding,
   admission, authorized movement and initial snapshots. Keep rate
   budgets and read/write deadlines. Expose sanitized private health and
   runtime metrics. Development mode is disabled by default.
5. Implement revision-guarded basic position checkpoints and typed
   degradation on failed persistence. Provide local drain behavior,
   stop admissions at cutoff and settle or record outstanding work.
   Keep P09 handoff and P10 economy behavior scoped to their phases.

## Scoped verification and exit gate

Make `tests/p07_server_contract.rs` exercise a real server, real
WebSocket and isolated PostgreSQL. The fixture must reject a missing or
unsafe database configuration before opening a connection or applying
migrations. See [P07 evidence](../evidence/P07-AUTHORITATIVE-SERVER.md)
for the disposable database and guarded test URLs.

```sh
cargo tree --locked -p tbg-world-server
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo check --locked -p tbg-world-server --bin tbg-world-server
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo test --locked -p tbg-world-server --test p07_server_contract -- --test-threads=1
```

Require evidence for applied migrations, authenticated moving character,
valid snapshot, reload/reconnect to its existing identity, invalid
credential/version/frame rejection, session takeover with old payloads
and callbacks fenced, and a failed database write without false success.
Record unavailable PostgreSQL or network prerequisites as pending
integration, with their exact reproduction command.
