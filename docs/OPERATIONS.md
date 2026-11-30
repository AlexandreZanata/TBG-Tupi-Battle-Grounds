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
Operator action, commands and deadlines will be recorded with the first
executable setup. P04 carries design evidence.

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
