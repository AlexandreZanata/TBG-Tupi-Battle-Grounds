# Origins closed beta preview — 2026-11-30

Decision: [ADR-0023](../decisions/ADR-0023-protected-preview-and-classic-retirement.md).
Runbook: [operations](../OPERATIONS.md#protected-preview-on-tupibgcom).

## Host before and after

| | Before | After |
| --- | --- | --- |
| Host | Debian 13, 4 vCPU, 15 GiB RAM, 197 GB disk (55 GB free), no GPU | unchanged |
| TBG services | Classic `tbg-server@b` (SQLite, slot generation `51daeee6b887`), timers `tbg-auto-deploy`, `tbg-web-deploy`, `tbg-static-deploy`, `tbg-native-catalog`, nightly cron backup | `tbg-origins.service` (serve --preview), `tbg-origins-bots.service`, PostgreSQL 19 (PGDG, localhost) |
| Routes | api/app: Classic slots, updates and browser game; admin placeholder | `wss://api.tupibg.com/ws` → 127.0.0.1:8787; `app` and `admin` redirect to `tupibg.com` |
| Memory used | 2.8 GiB | 2.6 GiB |

Other projects on the host (abastevo, alexandrezanata, procurali,
comerc, qrcardapio, k3s workloads) were not touched. Their public HTTP
status codes were identical before and after the Caddy reload.

## Classic backup

`/var/backups/tbg-classic-20261130/` on the host, copied to
`/data/tbg-classic-backup-20261130/` on the owner's machine:

| File | SHA-256 | Check |
| --- | --- | --- |
| `tbg-live.sqlite3` (online `.backup` while serving) | `da04fbc7…8d68` | `PRAGMA integrity_check` ok |
| `tbg-final.sqlite3` (after stop) | `0588ed60…48e9` | `PRAGMA integrity_check` ok |
| `classic-files.tar.zst` (490 MB: /etc/tbg, /opt/tbg, /var/lib/tbg, /var/lib/tbg-deploy, /srv/tbg, /etc/caddy, units) | `d0cab4d1…5970` | `zstd -t` ok, copy verified |
| `var-lib-tbg/` (the original data directory, moved) | — | kept |

## Verified results

| Check | Result |
| --- | --- |
| Migrations with the migrator role | "Origins migrations and catalog mapping confirmed" |
| Service start | `mode=Preview`, loopback 8787 and 8788 only |
| Companion bots | 6 credentials issued, 6 sessions and 6 active connections in private metrics |
| Public handshake | `HTTP/1.1 101 Switching Protocols` from `https://api.tupibg.com/ws` through Cloudflare |
| Linux client (debug, then installed release `e430db79`) | Connected to the Capital, server ticks advancing, bot raptors visible and walking, local movement accepted; rejected upgrades 0 |
| Installed launcher | Credential detected; Enter starts the online client and closes the launcher |

Unit tests run for this front: `tbg-world-server` transport (11 ok),
`tbg-world-loadtest` config (1 ok), `tbg-world-client` game transport
(4 ok). Factory and registry checks passed.

## Pending

- Windows and desktop-web clients; browser play is not deployed.
- Account sign-in (C010): credentials are operator-issued for 24 hours and
  each one is a new character.
- The landing page still lists Classic downloads until it is republished.
- No load test was run against the public host.

## Update 2026-12-01 (ADR-0024)

Release `ce6011de`: wire 1.3, catalog revision 2 (capybara farm and
Evolution forms), migration 3 (durable experience). The install script
now dumps the database, migrates under the previous catalog, rebinds and
restarts. See the [ADR-0024 evidence](ADR-0024-FARM.md).
