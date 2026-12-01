# TBG Origins — Technical & Operational Baseline Evidence (`BE00` / `BE23`)

Captured directly from repository state and live `tupibg-vps` (`srv1387060`)
before and during `phase/origins-be-foundation`.

## 1. Repository & Production Release Baseline (`2026-12-01`)

- **Live production commit on `tupibg-vps`**: `6a70c604` (`phase/origins-beta`,
  wire `1.5`, catalog rev `4`, `ADR-0027`)
- **Deployed package**: `/opt/tbg-origins/releases/origins-server-6a70c604`
  (all `17` files verified with `sha256sum -c`)
- **Catalog migration rebind**: confirmed `rev 3 -> rev 4` cleanly during
  `install-release.sh` with automatic PostgreSQL backup
- **Live VPS metrics (`curl http://127.0.0.1:8788/metrics`)**:
  - `tbg_origins_sessions`: `6`
  - `tbg_origins_residents`: `6`
  - `tbg_origins_delayed_ticks_total`: `0`
  - `tbg_origins_world_step_micros_max`: `609` (`0.61 ms`)
  - `tbg_origins_transfers_committed_total`: `3`
  - `tbg_origins_protocol_errors_total`: `0`
  - `tbg_origins_db_available`: `1`
  - `tbg-origins.service` RSS: `~2.5 MB`
- **Public TLS WebSocket**: `wss://api.tupibg.com/ws` confirmed `HTTP/1.1 101 Switching Protocols`
- **Installed desktop client check**: `~/.local/share/tbg-origins/current/bin/tbg-world-client`
  connected for 15 s (`--profile 15`), `exit 0`, `4066` entities, `1.5–1.8 ms`
  ECS update, zero protocol errors.

## 2. Production Host Audit (`tupibg-vps` / `srv1387060`)

- **Kernel / OS**: Linux `6.12.113+deb13-amd64` (Debian 13)
- **CPU**: `4` vCPUs (`AMD EPYC 9354P 32-Core Processor`, KVM)
- **RAM**: `15 GiB` total (`2.7 GiB` used, `12 GiB` available, `0` swap)
- **Disk**: `197 GiB` root (`138 GiB` used, `51 GiB` free / `74%` used)
- **Database**: PostgreSQL 19 active locally
- **TBG Classic status**: Zero Classic systemd services running or enabled;
  historical artifacts preserved read-only in `legacy/tbg-classic/`.

## 3. Local Verification Evidence (`phase/origins-be-foundation`)

*Populated after running `integrity_and_concurrency`, `capacity_benchmark`, and
`tbg-backend-admin validate-content` under `/tmp/tbg-validation-$(id -u).lock`.*
