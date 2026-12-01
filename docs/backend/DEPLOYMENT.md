# TBG Origins — Single-VPS Deployment Guide (`BE020`, `C025`)

What runs today is one `tbg-world-server serve --preview` process per host,
installed by `ops/origins/install-release.sh` as described in
[OPERATIONS](../OPERATIONS.md). Everything marked **Planned** is target
design: it has no deployable implementation yet.

## 1. Runtime Layout on `tupibg-vps`

Today:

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

**Live** (installed and enabled by `install-release.sh`, documented in
[OPERATIONS](../OPERATIONS.md)):

- `tbg-origins.service`: `serve --preview`, game on `127.0.0.1:8787`
  (Caddy upstream) and operations on `127.0.0.1:8788` (`GET /health`,
  `GET /metrics`).
- `tbg-origins-bots.service`: six companion bots against `127.0.0.1:8787`.
- `caddy.service`: TLS edge for `wss://api.tupibg.com/ws`.
- `postgresql@19-main.service`: PostgreSQL 19 on localhost.

**Planned templates — not deployable** (`ops/origins/systemd/`):

| Unit | Why it cannot run today | Fail-safe |
| --- | --- | --- |
| `tbg-gateway.service` | `tbg-world-server` accepts only `migrate`, `rebind-catalog`, `serve --dev/--preview` and `issue`; `--role gateway` and its flags do not exist | `AssertPathExists=/etc/tbg-origins/NOT-DEPLOYABLE-gateway-role-not-implemented` |
| `tbg-world-worker@.service` (`@a`, `@b`) | `--role worker` and its flags do not exist; no worker readiness endpoint exists | `AssertPathExists=/etc/tbg-origins/NOT-DEPLOYABLE-worker-role-not-implemented` |
| `tbg-deploy-controller.service` | `rolling-deploy.sh` only runs a preflight and refuses; the unit passes no slot arguments and its user cannot manage units without a polkit rule | `AssertPathExists=/etc/tbg-origins/NOT-DEPLOYABLE-deploy-controller-not-implemented` |

The marker files must never be created. With the marker absent,
`systemctl start` fails with "Assertion failed" and runs no process, so a
mistaken install cannot crash-loop or touch the live service.
`install-release.sh` installs only `tbg-origins.service` and
`tbg-origins-bots.service`; the templates ship in the release's `ops/` tree
and are never installed by it.

The templates already follow the live conventions: `server.env`,
`postgresql@19-main.service`, and no listener on the live ports (the gateway
plans `127.0.0.1:8797` for game traffic and `127.0.0.1:8789` for metrics;
workers bind no TCP port). The gateway and both worker slots share
`/run/tbg-origins` with `RuntimeDirectoryPreserve=yes`, so stopping one unit
does not delete the other units' sockets.

**Planned** before any template becomes deployable: implement the gateway and
worker roles and a worker readiness endpoint in a binary, persist the deploy
journal and fence region writes in PostgreSQL ([ROLLING-DEPLOY](ROLLING-DEPLOY.md)),
add a polkit rule that lets only `tbg-origins` start and stop
`tbg-world-worker@a.service` and `tbg-world-worker@b.service`, repoint Caddy
at the gateway, then remove each guard in the change that verifies its unit
on a test host.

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
