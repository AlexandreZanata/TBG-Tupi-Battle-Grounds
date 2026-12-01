# TBG Origins — Backend Security Baseline (`BE024`, `C023`)

## 1. Threat Model & Controls

| Surface | Control |
| --- | --- |
| Credentials & Secrets | Zero secrets in git, logs, metrics, or snapshots. `/etc/tbg-origins/origins.env` is `0600`. |
| Password Storage | `argon2` (`Argon2id v19`), salted PHC strings, constant-time verification (`subtle`), bounded concurrent hash slots (prevents CPU DoS on 4-vCPU host). |
| Session Hijacking / Stale Commands | Random 256-bit session tokens stored only as SHA-256 hashes (`account_sessions.token_hash`). Monotonic `session_generation` invalidates replaced sessions immediately. |
| Brute-Force / Spam | Per-IP and per-account rate limiting on login, chat, trade requests, marketplace searches, and inbound domain commands. |
| Deserialization & Wire Abuse | Hard `16 KiB` inbound frame cap enforced before Postcard decode; trailing bytes rejected; zero `unwrap()`/`expect()` on untrusted data; `#![forbid(unsafe_code)]`. |
| Economy Exploitation | Authoritative server calculations only; double-entry zero-sum ledger; `CHECK (>= 0)` constraints; single-occupancy unique item instances; `OperationId` + SHA-256 payload fingerprint idempotency; deterministic lock ordering. |
| Admin Abuse | Admin HTTP API bound strictly to loopback (`127.0.0.1`), authenticated with separate admin role/token, requiring an explicit non-empty `reason` and recording immutable `admin_audit_logs` (before/after state + actor + `operation_id`). |
| Database Least Privilege | Runtime service connects as `tbg_origins_runtime` (`SELECT/INSERT/UPDATE/DELETE` on `tbg_origins.*` tables only; no `DDL`/`SUPERUSER`). Migrations run explicitly under migration role. |
| Transport Security | Public WebSockets terminated over TLS (`wss://api.tupibg.com/ws` via Cloudflare + Caddy); internal Gateway <-> Worker traffic restricted to root/service-owned Unix Domain Sockets (`0660`). |
