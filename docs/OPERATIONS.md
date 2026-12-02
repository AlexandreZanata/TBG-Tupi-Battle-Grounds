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

## Protected preview on tupibg.com

[ADR-0023](decisions/ADR-0023-protected-preview-and-classic-retirement.md)
records the decision. Host `tupibg-vps` (Debian 13, 4 vCPU, 15 GiB, no
GPU) runs only the server, PostgreSQL 19 and the shared Caddy.

| Piece | Where |
| --- | --- |
| Server | `tbg-origins-edge.service` owns loopback 8787 (game) and 8788 (operations). The selected `tbg-origins-authority@a` or `@b` unit holds the PostgreSQL lock. |
| Farmers | Three native capital residents simulated by the gameplay server. They consume no credentials, sessions or synthetic player records. The separate load tool remains available for isolated tests. |
| Database | PostgreSQL 19 (PGDG) on 127.0.0.1:5432, roles `tbg_origins_migrator` and `tbg_origins_runtime`; URLs in `/etc/tbg-origins/{migrator,server}.env` |
| Public route | `/etc/caddy/tbg-origins.caddy`: `wss://api.tupibg.com/ws` and the HTTPS account routes. The `app` and `admin` redirect to the landing page |
| Releases | `/opt/tbg-origins/releases/<commit>`; `current` points at the active one |

The GitHub release workflow publishes both official player archives and stages a separate dedicated Linux artifact. Use its authority, persistent edge and compatibility descriptor together with the tagged content and operations tree. Run the installer on this verified release directory. [Deployment and recovery procedure](backend/LIVE-ORIGINS.md)

```sh
sudo /opt/tbg-origins/releases/<release>/ops/install-release.sh /opt/tbg-origins/releases/<release>
```

Operator tasks on the host:

```sh
sudo /opt/tbg-origins/current/ops/issue-credential.sh   # print one 24-hour player credential
curl -s 127.0.0.1:8788/metrics                           # private metrics (sessions, ticks, queues)
sudo /opt/tbg-origins/current/ops/edge_ctl.py STATUS
journalctl -u tbg-origins-edge -u "tbg-origins-authority@*" -f
```

Linux beta client:

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo build --release --locked -p tbg-world-client --bin tbg-world-client
packaging/linux/package.sh target/release/tbg-world-client /tmp/tbg-beta
/tmp/tbg-beta/tbg-origins-linux-beta-<commit>/install.sh   # menu entry and ~/.local/bin/tbg-origins
```

The desktop launcher handles sign-in, enrollment and recovery and stores its session in the user profile. Test credentials issued by the operator remain available for scoped verification.

To return to a compatible earlier build, submit its verified release directory to the same installer. The installer transfers the current world forward into that build and preserves committed player data.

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
