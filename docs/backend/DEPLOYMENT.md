# TBG Origins — Single-VPS Deployment Guide (`BE020`, `C025`)

For public desktop gameplay from the 0.5.0 bootstrap onward, follow the [Origins live deployment guide](LIVE-ORIGINS.md). The single-process layout below describes the 0.4.1 predecessor and the separate backend worker design.

The legacy preview uses one `tbg-world-server serve --preview` process per host,
installed by `ops/origins/install-release.sh` as described in
[OPERATIONS](../OPERATIONS.md). Everything marked **Planned** is target
design: it has no deployable implementation yet.

## 1. Runtime Layout on `tupibg-vps`

Legacy preview layout:

```text
/opt/tbg-origins/
  releases/origins-server-<commit>/   # binaries, content/, ops/, SHA256SUMS (checked by install-release.sh)
  current -> releases/...             # active release symlink
/etc/tbg-origins/
  server.env                          # runtime database URL, listeners, content directory (never in git)
  migrator.env                        # migrator-role database URL for install-release.sh (never in git)
/var/lib/tbg-origins/                 # service working directory and bot credentials
/var/backups/tbg-origins/             # root-only (0700) pg_dump -Fc files from install-release.sh and backup-verify.sh
```

**Planned** additions, absent today:

```text
/opt/tbg-origins/content-staged/      # staged live-content bundles before activation
/run/tbg-origins/worker-{a,b}.sock    # gateway <-> world worker sockets
```

## 2. Services

**Legacy preview** (installed and enabled by `install-release.sh`, documented in
[OPERATIONS](../OPERATIONS.md)):

- `tbg-origins.service`: `serve --preview`, game on `127.0.0.1:8787`
  (Caddy upstream) and operations on `127.0.0.1:8788` (`GET /health`,
  `GET /metrics`).
- `tbg-origins-bots.service`: six companion bots against `127.0.0.1:8787`.
- `caddy.service`: TLS edge for `wss://api.tupibg.com/ws`.
- `postgresql@19-main.service`: PostgreSQL 19 on localhost.

**Deployable persistent backend units (BE25 F7 — verified in PG 19 fixture + `systemd-analyze verify`, pending owner VPS deploy window)** (`ops/origins/systemd/`):

| Unit | Command / Ports (Decision 8) | Notes |
| --- | --- | --- |
| `tbg-gateway.service` | `tbg-world-server --role gateway --listen 127.0.0.1:8797 --metrics-listen 127.0.0.1:8789 --uds-dir /run/tbg-origins` | Does not collide with live `8787`/`8788`; Caddy cutover is a separate owner-approved step |
| `tbg-world-worker@.service` (`@a`, `@b`) | `tbg-world-server --role worker --slot %i --uds /run/tbg-origins/worker-%i.sock --content /opt/tbg-origins/current/content/backend` | Slot `a` admin/metrics on `127.0.0.1:8790`, slot `b` on `127.0.0.1:8791`; operator tokens loaded from `0640` `TBG_ORIGINS_ADMIN_TOKENS_FILE` |
| `tbg-deploy-controller.service` | `ops/origins/rolling-deploy.sh` (`User=tbg-origins`) | Uses narrow polkit rule `ops/origins/polkit/50-tbg-origins-workers.rules` allowing start/stop/restart ONLY for `tbg-world-worker@{a,b}.service` |
| `tbg-backup-verify.{service,timer}` | Daily `04:15 UTC` (`RandomizedDelaySec=15m`) running `ops/origins/backup-verify.sh` with 7-day retention | Off-host copy pulled from owner's PC via `ops/origins/pull-backups-offhost.sh` (SSH/rsync + SHA-256) |

`install-release.sh` continues to install only `tbg-origins.service` and `tbg-origins-bots.service` until the owner-approved VPS cutover window. All `NOT-DEPLOYABLE` `AssertPathExists=` guards have been removed now that the roles, `/health/ready`, polkit rule, and disposable PG 19 rolling deploy suite pass.

## 3. TBG Classic Non-Interference Guarantee

`legacy/tbg-classic/` is preserved read-only. No Classic systemd unit or cron
job is active or enabled on `tupibg-vps` (ADR-0023). Origins scripts touch only
Origins paths (`/opt/tbg-origins/`, `/etc/tbg-origins/`, `/var/lib/tbg-origins/`,
`/var/backups/tbg-origins/`), the two live Origins units, the `tbg_origins`
database, and the throwaway `tbg_origins_restore_check` database of
`backup-verify.sh`.

## 4. Expand-and-Contract Database Migration Procedure

Today `install-release.sh` stops both services, writes an unverified
`pg_dump -Fc` to `/var/backups/tbg-origins/`, rebinds a changed catalog, and
runs `tbg-world-server migrate` with the migrator role. That command applies
only the foundation migrations `migrations/0001–0003`.

The backend migrations `migrations/backend/1004–1005` are applied only by
`tbg-backend-admin migrate`, which takes no arguments and connects with
`TBG_ORIGINS_MIGRATOR_URL` (never argv, never printed). It refuses to run
unless server versions `1..3` are installed unchanged, records each version
with its checksum in `backend_schema_migrations`, and runs each migration in
its own transaction with `SET LOCAL lock_timeout = '3s'` and
`statement_timeout = '30s'`. `tests/backend_migrations_pg.rs` exercises this
on a throwaway PostgreSQL 19. No release script ships or runs
`tbg-backend-admin`, so these tables do not appear on a host until an operator
applies them deliberately.

Rules for every schema change:

1. Take and verify a backup first (`sudo ops/backup-verify.sh`, see
   [RECOVERY](RECOVERY.md)).
2. Apply only additive migrations with the migrator role, never the runtime
   role (`tbg_origins_runtime`).
3. Verify schema checksums and the runtime role's grants.
4. Deploy new binaries only after the additive schema is committed.
5. Never run destructive `DROP`/`ALTER TYPE` contractions in a release that
   still supports the prior binary.
