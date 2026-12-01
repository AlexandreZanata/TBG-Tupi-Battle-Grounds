# TBG Origins — Backup, Restore & Disaster Recovery (`BE020`, `C018`)

## 1. Recovery Objectives (Single VPS)

- **RPO (economic & character state)**: `0` committed transactions once WAL/DB
  is intact; `<= 24 h` (or hourly cron if enabled) on full host disk loss via
  off-host encrypted copy of `pg_dump -Fc`.
- **RTO**: `<= 15 minutes` for automated restore on healthy PostgreSQL host.

## 2. Automated Backup & Restore Verification (`ops/origins/backup-verify.sh`)

1. Creates a consistent custom-format dump (`pg_dump -Fc`) of `tbg_origins`
   into `/opt/tbg-origins/backups/tbg_origins_<utc>.dump`.
2. Writes SHA-256 digest sidecar `.dump.sha256` and verifies integrity.
3. Restores into an isolated ephemeral verification database
   (`tbg_origins_restore_check`) with `pg_restore --clean --if-exists` and
   checks table counts, schema migrations, and zero negative wallet balances,
   then drops the ephemeral DB.
4. Prunes local backups older than `N` days (default `7`, bounded to protect
   the `51 GiB` free disk headroom on `srv1387060`).

## 3. Incident Playbooks

- **Worker crash**: Systemd restarts worker; region reloads latest fenced
  `world_checkpoints` row + authoritative PostgreSQL state; economy is intact.
- **PostgreSQL transient outage**: Economic writes fail closed (`DatabaseUnavailable`),
  `GET /health/ready` flips to `503`, zero phantom balances/items created;
  normal operation resumes automatically when DB reconnects.
- **Bad content revision**: Operator runs
  `tbg-backend-admin rollback-content --to-revision <prev> --reason "..."`,
  audited in `admin_audit_logs`, switching new spawns/recipes back at a safe
  boundary while in-flight operations complete against their pinned revision.
- **Corrupted/interrupted rolling deploy**: Controller inspects
  `deployment_journal`, fences stale slot via `owner_generation + 1`, and
  restores single ownership per region.
