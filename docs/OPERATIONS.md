# Origins operations

Use [C025](contracts/C025-delivery-and-operations.md) for readiness, release
identity, compatibility, shutdown and recovery.
[C024](contracts/C024-observability-and-capacity.md) defines the private
measurement boundary. The [Classic release audit](migration/RELEASE-RISK.md)
records the existing independent controls.

## Local preview lifecycle

1. Check the Origins-only local configuration, isolated PostgreSQL,
   locked catalog, expected schema and private listeners before readiness.
   Keep development access explicit and loopback-only.
2. On planned shutdown, mark the world draining and stop new admissions
   and transfers. Process accepted work to an authoritative boundary.
3. Schedule required checkpoints, drain or explicitly fail pending durable
   operations, and keep unconfirmed results visible in the recovery record.
   Declare the final stopped or degraded outcome. See
   [C015](contracts/C015-persistence-and-migrations.md) and
   [C018](contracts/C018-world-recovery.md) for the procedures.

Plan a maintenance interruption for this single-process preview.
The [local startup guide](DEVELOPMENT.md#local-origins-server) gives the
commands. The [foundation report](evidence/ORIGINS-FOUNDATION-REPORT.md)
records the local drain and restart outcomes.

## Private P12 measurements

The private loopback `/metrics` listener exposes fixed counters for world
and region processing time, scheduling delay, AOI, queues, transport and
database work. Cumulative timing buckets yield interval distributions
when the starting counters are subtracted from the ending counters. World
timing includes routing and complete-view preparation. Region timing
covers the serial authority slice. Database queue wait, operation time
and outcomes have separate families.

Build the server and load harness with the shared local validation lock.
On Linux with Docker and cgroup v2, the fixture below issues mode-0600
credentials, samples loopback
and aggregate disposable PostgreSQL measurements, shuts down the server
and destroys the temporary database.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo build --locked -p tbg-world-server --bin tbg-world-server \
    -p tbg-world-loadtest --bin tbg-world-loadtest
scripts/origins-db-fixture.sh python3 scripts/origins-load-smoke.py \
  --bin-dir "${CARGO_TARGET_DIR:-$PWD/target}/debug" \
  --report /tmp/origins-load-report.json --clients 8 --seconds 45 --seed 12
```

The JSON report contains aggregate observations. The interface totals
include all host loopback traffic during the sample. The harness reports
application envelope bytes separately. The command starts one local
scenario. Review and authorize any further capacity workload separately.

## Release and recovery

Keep independently named Origins artifacts, configuration, PostgreSQL
credentials, and endpoints. Bind each artifact to its source and
compatibility metadata. Require explicit owner approval and verified
public security before any production activation.

Before returning to an older build, verify its schema and content
compatibility with existing data. If incompatible, keep admissions
blocked and use a reviewed forward fix. Restore a backup into a separate
isolated database and verify its contents and compatibility before a
possible approved cutover. A routine code rollback must retain newer
confirmed player data. Evidence for backup cadence, restore duration and
recovery loss objectives awaits implementation.
