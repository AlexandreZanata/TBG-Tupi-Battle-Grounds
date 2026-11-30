# P12 verification and local workload

## Correctness before measurement

The two headless binaries passed the locked compilation check.
`metrics::tests` passed two pure tests for the bounded percentile
buckets and the separation of execution time and scheduling delay.
The isolated PostgreSQL 19 metrics case passed in 2.83 seconds. It
forced a lock timeout, verified that authoritative tick observations
continued, then admitted the same credential after recovery. The
load contract passed both cases in 10.99 seconds, covering the local
configuration gate, two real clients, movement and reconnect.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-server --bin tbg-world-server \
      -p tbg-world-loadtest --bin tbg-world-loadtest
    cargo test --locked -p tbg-world-server --lib metrics::tests -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p07_server_contract c024_i01_i03_i04_private_metrics_record_timeout_while_world_progresses -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-loadtest \
      --test p12_load_contract -- --test-threads=1
  '
```

The hosted workflow retained `quality`, `core`, `server` and the
fail-closed aggregate `check`. The only compiled packages added to
the hosted gate belong to the headless load client. Local `actionlint`
accepted the workflow. The existing registry and fixture commands
remain available.

## One local workload

Source `9290c3a4dc35bc0068a842c92c84c55bd19f5806`, Rust 1.99.0
dev profile, x86_64 Intel Core i7-13620H with 16 logical CPUs,
Linux 7.2.15 and one disposable PostgreSQL 19.0 container. The server
and bots used loopback on the same host. The sample started at
2026-11-30 18:23:42 UTC and lasted 45.55 seconds.

```sh
scripts/origins-db-fixture.sh python3 scripts/origins-load-smoke.py \
  --bin-dir /data/tbg-origins-af-target/debug \
  --report /tmp/tbg-af03/p12-one-load-run.json --clients 8 --seconds 45 --seed 12
```

| Artifact | SHA-256 |
| --- | --- |
| `tbg-world-server` | `e979219aebd0def562a76b3261b9377f2fec19f06c856d82d5235b79347ff1b8` |
| `tbg-world-loadtest` | `05481a279f2df5f331a173f9c9d4a08f69d7dc60a11663296bbd3861c7d7e95f` |

Seed 12 assigned four clients to stay in the capital and four to the
forest route. All eight entered and peak active connections reached
eight. Four transfers and one durable reward committed through the
ordinary wire. The clients received 3,436 snapshots and a maximum of
eight rows per view. The server projected 3,509 views and replaced
65 unsent snapshots. The input and reliable high-water marks were six
and two. Three intentions returned rejection results during the ordinary
route. The harness observed zero admission, protocol, transport and
timeout failures. Shutdown confirmed zero uncommitted checkpoints,
transfers and rewards.

| Distribution | Samples | p50 upper bound | p95 upper bound | p99 upper bound |
| --- | ---: | ---: | ---: | ---: |
| World processing | 913 | 0.50 ms | 3 ms | 5 ms |
| World scheduling lag | 913 | 1.50 ms | 5 ms | 10 ms |
| Capital processing | 913 | 0.05 ms | 0.10 ms | 0.25 ms |
| Capital scheduling lag | 913 | 2 ms | 5 ms | 10 ms |
| Outer Forest processing | 913 | 0.025 ms | 0.05 ms | 0.10 ms |
| Outer Forest scheduling lag | 913 | 2 ms | 5 ms | 10 ms |

Processing and lag use separate before/after cumulative bucket counts.
The observed world margins against the p95 and p99 targets were at
least 17 ms and 30 ms. The fresh-process maximum world step during the
capture was 32.141 ms. No delayed ticks were recorded.

Application payload totaled 243,566 downstream bytes and 24,397 upstream
bytes. p95 downstream was 1,010 bytes per client-second over 345 complete
windows, compared with the proposed 32 KiB/s target. The host loopback
interface recorded 9,370,528 bytes in each direction, including database
and metrics traffic. RTT p95 was 3 ms over 32 samples. The server used
2.85 CPU seconds and a sampled peak of 10.75 MiB RSS. The disposable
database cgroup used 2.56 CPU seconds and peaked at 122.27 MiB of sampled
memory. Container memory includes its page cache.

PostgreSQL recorded 8 authentications, 65 checkpoints, 4 transfers and
one reward operation. Checkpoint wait p95 was 0.5 ms and run p95 was 15 ms.
Transfer run p95 was 27.742 ms across four operations. The writer and
identity queues were empty at the final scrape. No queue pressure,
checkpoint failure or application DB deadline was recorded.

This is one short dev-profile run on a shared host. It covers eight
headless clients on the split route. Peak concentrated admission,
slow-reader behavior, 50/200-client profiles, production service
capacity and rendered-client performance require their own evidence.
