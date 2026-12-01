# TBG Origins — Backup, Restore & Disaster Recovery (`BE020`, `C018`)

This page separates what exists today from **Planned** target design.
Live operating rules are in [OPERATIONS](../OPERATIONS.md).

## 1. Recovery Objectives (Single VPS)

Today:

- **Database intact**: PostgreSQL keeps every committed transaction (WAL).
- **Host or disk loss**: no recovery point exists. Backups stay on the same
  host's disk; nothing copies them off-host and nothing encrypts them.
- **RTO**: not measured.

**Planned** targets, not yet met: an encrypted off-host copy of each verified
dump with RPO `<= 24 h` (hourly if a timer is added) on host loss, and a
measured RTO of `<= 15 minutes` for a restore on a healthy PostgreSQL host.

## 2. Backups & Off-Host Pull (BE25 Decision 9)

- `ops/origins/install-release.sh` writes `pg_dump -Fc` of `tbg_origins` to
  `/var/backups/tbg-origins/<release>-<utc>.dump` before every install.
- `ops/origins/backup-verify.sh` dumps, SHA-256 checksums, test-restores into
  `tbg_origins_restore_check`, verifies schema/wallet invariants, and prunes
  its own dumps older than `7` days.
- `ops/origins/systemd/tbg-backup-verify.timer` + `tbg-backup-verify.service`
  schedule `backup-verify.sh` daily at `04:15 UTC` (`RandomizedDelaySec=15m`,
  `Persistent=true`) with `TBG_BACKUP_RETENTION_DAYS=7` (ready to install on
  `tupibg-vps` during the deploy window).
- `ops/origins/pull-backups-offhost.sh` runs **from the owner's local PC**
  (zero paid cloud service) to pull verified `.dump` + `.dump.sha256` files
  from `tupibg-vps:/var/backups/tbg-origins/` over SSH/rsync, verify every
  SHA-256 locally, and enforce 30-day local retention (`0600` permissions).

## 3. `ops/origins/backup-verify.sh`

What it does, in order:

1. Refuses to run unless it is root, the verify database name differs from the
   live one and ends in `_restore_check`, and the numeric settings are valid.
   A lock file prevents two concurrent runs.
2. Creates `/var/backups/tbg-origins/` as `root:root 0700` (`install -d`) and
   refuses when less than `TBG_MIN_FREE_GIB` (default `15`) GiB are free there.
3. Runs `sudo -u postgres pg_dump -Fc tbg_origins` with its output redirected
   by root's shell under `umask 077`, so postgres needs no access to the
   directory and the file is `0600`. The dump keeps owners and grants for a
   real recovery. It is written under a `.partial` name and renamed only after
   `pg_dump` succeeds.
4. Writes a `.dump.sha256` sidecar with a relative file name and checks it.
5. Refuses the restore check unless the PostgreSQL data directory keeps
   `TBG_MIN_FREE_GIB` plus the live database size free, because the throwaway
   copy is restored into the live cluster.
6. Recreates `tbg_origins_restore_check` and restores the dump into it with
   `pg_restore --exit-on-error --no-owner --no-privileges`, reading the file
   from standard input.
7. Checks the restored copy, and only this:
   - the `tbg_origins` schema exists and `schema_migrations` has rows;
   - `backend_schema_migrations` has rows when any backend table exists
     (wallet tables without it fail the check);
   - no `character_balances.balance < 0`, when that table exists;
   - no `wallet_accounts.available < 0` or `reserved < 0`, when that table
     exists;
   - the `wallet_entries` of every transaction sum to zero, when that table
     exists;
   - it prints the row count of every `tbg_origins` table (counts only).
8. Drops the throwaway database on every exit, then deletes only its own
   `tbg_origins_<utc>.dump` files (and their sidecars) older than
   `TBG_BACKUP_RETENTION_DAYS` (default `7`). `install-release.sh` dumps in the
   same directory are never pruned by it.

It prints database names, file paths, migration versions and row counts; it
never prints credentials or row contents. It does not compare the restored copy
with the live database, check foreign keys beyond what `pg_restore` enforces,
or measure restore time.

## 4. Restore Today

Never restore an older database over newer data. Restore a backup into a
separate isolated database, verify its contents and compatibility, and only
then make an owner-approved cutover ([OPERATIONS](../OPERATIONS.md)). Before a
restore, check the sidecar from the backup directory:
`cd /var/backups/tbg-origins && sha256sum -c <file>.dump.sha256`.

## 5. Incident Playbooks

Today:

- **Server crash**: systemd restarts `tbg-origins.service`
  (`Restart=on-failure`); on SIGTERM the server drains and confirms pending
  durable work (C018).
- **PostgreSQL outage**: the live operations endpoint
  `GET 127.0.0.1:8788/health` answers `503 degraded` while the database is
  unavailable.
- **Bad release or content**: point `current` at the previous release and
  restart the services ([OPERATIONS](../OPERATIONS.md)); a changed catalog
  follows the rebind rules of ADR-0024.

**Implemented & PG-verified in BE25 (pending VPS cutover)**:

- **Worker crash / restart**: systemd restarts the worker slot (`Restart=on-failure`) and `start_worker` hydrates accounts, characters, wallets, items, and watermarks from PostgreSQL 19 plus active `region_ownership` (`world_checkpoints` written on handoff).
- **`GET /health/ready`**: served on loopback `127.0.0.1:8790` (slot `a`), `127.0.0.1:8791` (slot `b`), and `127.0.0.1:8789` (gateway); returns `503` immediately when PostgreSQL is unavailable or the process is draining/shutting down.
- **Bad content revision**: `TBG_ORIGINS_MIGRATOR_URL=... tbg-backend-admin rollback-content --to-revision <N> --reason "<reason>" --worker-uds /run/tbg-origins/worker-a.sock` rolls back `content_revisions`, appends an immutable `admin_audit_logs` row, and notifies running workers over UDS.
- **Interrupted rolling deploy**: the controller reads `deployment_journal`,
  fences the stale slot with `owner_generation + 1` and restores single
  ownership per region. Today the journal and fencing exist only as an
  in-memory model ([ROLLING-DEPLOY](ROLLING-DEPLOY.md)).
- **Off-host copy**: an encrypted copy of each verified dump on another host.
