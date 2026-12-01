# TBG Origins — Single-VPS Deployment Guide (`BE020`, `C025`)

## 1. Runtime Layout on `tupibg-vps`

```text
/opt/tbg-origins/
  releases/origins-server-<commit>/   # immutable stripped binaries, content/, ops/, RELEASE, SHA256SUMS
  current -> releases/...             # active symlink
  backups/                            # timestamped pg_dump -Fc archives + .sha256
  content-staged/                     # live content candidate bundles prior to activation
/etc/tbg-origins/
  origins.env                         # 0600 secrets & runtime env (never in git)
/run/tbg-origins/
  worker-a.sock                       # Gateway <-> World Worker A UDS
  worker-b.sock                       # Gateway <-> World Worker B UDS
```

## 2. Services

- **Current production preview** (live on `6a70c604`):
  - `tbg-origins.service` (authoritative server)
  - `tbg-origins-bots.service` (6 preview resident bots)
  - `caddy.service` (TLS edge for `wss://api.tupibg.com/ws`)
  - `postgresql.service` (PostgreSQL 19)
- **Dual-slot backend foundation templates** (added under `ops/origins/systemd/`):
  - `tbg-gateway.service`
  - `tbg-world-worker@.service` (instantiated as `tbg-world-worker@a` and `tbg-world-worker@b`)
  - `tbg-deploy-controller.service`

## 3. TBG Classic Non-Interference Guarantee

`legacy/tbg-classic/` is preserved read-only. No Classic systemd unit or cron
job is active or enabled on `tupibg-vps`. Deploy scripts touch exclusively
`/opt/tbg-origins/` and `tbg_origins` PostgreSQL schema.

## 4. Expand-and-Contract Database Migration Procedure

1. Take a verified `pg_dump -Fc` backup (`ops/origins/backup-verify.sh`).
2. Apply additive `migrations/backend/0004–0005` using `tbg-backend-admin migrate`
   with `lock_timeout = '3s'` and `statement_timeout = '30s'`.
3. Verify schema checksums and runtime least-privilege role grants (`tbg_origins_runtime`).
4. Deploy new binaries only after additive schema is committed.
5. Never execute destructive `DROP`/`ALTER TYPE` contractions in the same
   release that still supports the prior binary.
