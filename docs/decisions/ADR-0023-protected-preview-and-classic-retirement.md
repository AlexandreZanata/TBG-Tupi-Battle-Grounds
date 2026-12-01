# ADR-0023 — Protected preview on tupibg.com and the Classic retirement

**Status** — Accepted. Owner request of 2026-11-30: build the Linux beta,
deploy the backend to the VPS, take TBG Classic down and use the domains
for Origins, keep only the landing page, create bots for testing, push the
work to GitHub, and remove the author and repository attribution from the
game screen.

## Decision

1. **Classic retired, preserved.** On the VPS the Classic server
   (`tbg-server@b`, SQLite), its four auto-deploy timers, release slots,
   browser app, update repository and admin placeholder are stopped and
   removed. A consistent live backup, a final post-stop backup (both
   `PRAGMA integrity_check` ok), the data directory and a 490 MB archive
   of every removed file are kept in `/var/backups/tbg-classic-20261130/`
   with SHA-256 sums, and copied off-host. The code stays in
   `legacy/tbg-classic/`. Nothing restarts Classic automatically.
2. **Protected preview, not development access.** `tbg-world-server serve
   --preview` admits players that the host's Caddy forwards over loopback
   from `wss://api.tupibg.com/ws`. Every player still needs a 256-bit
   credential the operator issues on the host (`issue --preview`, 24 hours,
   the schema maximum). Each forwarded client address pays its own
   handshake budget; forged or listed `X-Forwarded-For` values are refused;
   development mode now refuses any proxied request. Operations and metrics
   stay on loopback. PostgreSQL 19 (PGDG) listens on localhost only.
3. **Client.** The native client connects over TLS (rustls with the ring
   provider). A credential is sent only to a loopback `ws://` server or
   over `wss://` to a named host's `/ws`. A no-argument start opens a basic
   Origins launcher.
4. **Companion bots.** Six real-protocol bots run continuously as their
   own unit (scenario `companions`, at most 8 bots, runs of up to 6 hours,
   fresh credentials per run) so the owner always meets other players.
   Load scenarios keep the 25-client, 60-second limit; larger workloads
   still need explicit authorization and never target the public host.
5. **Attribution.** The owner is the author; the on-screen author and
   repository panel is removed. This supersedes the attribution part of
   C022-I05 for the owner's own builds. The license text and notices are
   unchanged and still govern anyone else's redistribution.
6. **Landing page.** `tupibg.com` stays as published; `app.tupibg.com`
   and `admin.tupibg.com` redirect to it.

## Consequences

- Credentials expire after 24 hours; the owner renews with
  `tbg-origins-credential` (SSH) and each new credential is a new
  character until account sign-in exists (C010).
- The landing page still lists the old Classic downloads until it is
  republished for Origins.
- Browser play is not deployed; the server sets no browser origin.

## Restore Classic (owner decision only)

Restore the archive to a separate host or after stopping Origins:
`tar --zstd -xf classic-files.tar.zst -C /`, put `tbg-final.sqlite3` back
as `/var/lib/tbg/tbg.sqlite3` (owner `tbg`), `systemctl daemon-reload`,
restore `/etc/caddy/Caddyfile.before-origins-20261130`, validate and reload
Caddy, then start `tbg-server@b`. Never restore an older database over
newer data.
