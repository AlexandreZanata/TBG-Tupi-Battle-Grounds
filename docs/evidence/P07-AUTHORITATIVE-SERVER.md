# P07 — Local authoritative server evidence

## Database and runtime

PostgreSQL ran as `18.7 (Debian 18.7-1.pgdg13+5)` in an isolated
Docker Compose project. The Compose image digest was
`sha256:64c8b0d31e4ab6ea665e8426ea406a94bf52de3c05b3a4a8bf713704eefa9328`.
The disposable database was `tbg_origins_test`. Its published port
bound to `127.0.0.1` only. The migration SHA-256 is
`aa288d7630af9327b11f6aee5d747015fdb31e813d6bdb6f4aaf3b2c703ce39b`.
The guarded test configuration rejects other database names, remote
addresses and unsafe driver options before connecting.

`cargo tree --offline --locked -p tbg-world-server` resolved the three
Origins packages, Axum 0.8.9, Tokio 1.54.1 and tokio-postgres 0.7.18.
The dependency graph excludes Classic, the Origins client, Bevy and
graphics, audio and windowing backends.

## Reproduce the real fixture

From the repository root, use a unique disposable project. This fixture
uses Docker Compose, OpenSSL and a loopback-capable test runner.

```sh
(
  set -eu
  p07_fixture="$(mktemp -d)"
  p07_project="tbg-origins-p07-$(openssl rand -hex 6)"
  p07_admin="$(openssl rand -hex 24)"
  p07_migrator="$(openssl rand -hex 24)"
  p07_runtime="$(openssl rand -hex 24)"
  umask 077
  cat >"$p07_fixture/postgres.env" <<ENV
TBG_ORIGINS_DB_NAME=tbg_origins_test
TBG_ORIGINS_PG_PORT=0
TBG_ORIGINS_PG_ADMIN_PASSWORD=$p07_admin
TBG_ORIGINS_PG_MIGRATOR_PASSWORD=$p07_migrator
TBG_ORIGINS_PG_RUNTIME_PASSWORD=$p07_runtime
ENV
  compose_fixture() {
    docker compose --env-file "$p07_fixture/postgres.env" \
      -f compose.origins.yaml -p "$p07_project" "$@"
  }
  trap 'compose_fixture down --volumes; rm -f "$p07_fixture/postgres.env"; rmdir "$p07_fixture"' EXIT
  compose_fixture up -d --wait
  p07_endpoint="$(compose_fixture port postgres 5432)"
  export TBG_ORIGINS_TEST_MIGRATOR_URL="postgresql://tbg_origins_migrator:$p07_migrator@$p07_endpoint/tbg_origins_test"
  export TBG_ORIGINS_TEST_RUNTIME_URL="postgresql://tbg_origins_runtime:$p07_runtime@$p07_endpoint/tbg_origins_test"
  flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
    cargo test --locked -p tbg-world-server --test p07_server_contract -- --test-threads=1
)
```

## Focused results

The actual runs used populated registry caches with `--offline --locked`.
Each compile acquired the shared host lock and used two Cargo jobs.

| Check | Observed result |
| --- | --- |
| `cargo check --offline --locked -p tbg-world-server --bin tbg-world-server` | Passed on Rust 1.99.0. |
| `cargo test --offline --locked -p tbg-world-server --test p07_server_contract -- --test-threads=1` | Two passed, including the real test against the isolated database and localhost WebSocket. |
| `cargo test --offline --locked -p tbg-world-server --lib transport:: -- --test-threads=1` | Seven passed, covering exact Origin, handshake table and refill bounds, pacing, epoch ordering, coalescing, FIFO head deadline and flushed heartbeat behavior. |
| `cargo test --offline --locked -p tbg-world-core --test p06_core_contract --test p06_content_contract -- --test-threads=1` | Eight core and seven content tests passed, including the new revision compare-and-set regression. |

The [real fixture](../../crates/tbg-world-server/tests/p07_server_contract.rs)
applied the migration twice and read a single migration row (C015). It
exercised the CLI credential handoff, disabled mode, exact local Origin
and rejection of invalid, expired and revoked credentials (C010, C023).
It rejected a wrong catalog, an unsupported version, a malformed envelope,
an oversized frame and an oversized fragmented aggregate (C007, C008).
Two live connections to one character demonstrated takeover and fenced
close and input from the older lease. A real move and neutral stop produced
authoritative positions. Resync sent the intent result and reliable epoch
barrier before sending the new view (C003, C007, C008).

The controlled restart returned the same durable character at the confirmed
pose (C015, C018). The fixture then rejected a real SQL position update and
confirmed the previous stored pose and revision were unchanged and the
drain was unclean. It verified that a second authoritative writer could
not acquire the lock while the first held it. Terminating the exact
checkpoint backend forced the service to report a lost database authority
and close the active socket (C018, C025). Only aggregate health and metrics
were exposed on their separate loopback listener (C024).

## Pending evidence

Kernel-level stalled read/write acceptance and timed socket saturation
remain pending. The transport tests exercise deterministic scheduling and
queue behavior. External revocation denies the next authentication.
Notification to an already-open connection from an offline revocation tool
remains pending. P08 owns client and two-client validation. P09 owns
handoff and more complex recovery. P10 owns reward settlement, and P12
owns capacity measurements and hosted Origins CI. The local server evidence
does not establish any desktop presentation result.
