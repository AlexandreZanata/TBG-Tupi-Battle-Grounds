# TBG Origins — Backend Security Baseline (`BE014`, `C023`)

## 0. Scope

`crates/tbg-world-backend` is a library that no binary serves to players yet
([API-AND-PROTOCOL](API-AND-PROTOCOL.md)). The controls below are what its
code enforces in memory when a caller uses it; **Planned** marks controls that
need a network dispatcher, durable storage or operations work. The live
preview's own controls are in [OPERATIONS](../OPERATIONS.md) and `C023`.

## 1. Controls Implemented in Code

| Surface | Control | Where / test |
| --- | --- | --- |
| Secrets in config | Database URLs live outside git in `/etc/tbg-origins/server.env` (runtime) and `migrator.env` (migrator). `tbg-backend-admin migrate` reads `TBG_ORIGINS_MIGRATOR_URL` from the environment, never from argv, and never prints it or its parse errors. | `bin/tbg-backend-admin.rs` |
| Password storage | Argon2id v19 (`m = 19456 KiB, t = 2, p = 1` in `AuthConfig::production()`), salted PHC strings; verification through argon2's `verify_password`. Prepare/commit split with `Argon2Pool` (`tokio::task::spawn_blocking` + bounded `Semaphore`, default 4) keeps Argon2id off the engine mutex. | `accounts.rs`, `auth_pool.rs`; `account_security::argon2_pool_runs_outside_engine_lock_and_bounds_concurrency`, `argon2_pool_preserves_security_invariants_and_toctou_race_safety` |
| Login oracles | An unknown username is verified against a dummy Argon2id hash, so a miss costs the same work. A suspension is reported only after the password verifies, with the generic message "account suspended", never the moderator's note. | `account_security::suspension_and_unknown_users_reveal_nothing_before_the_password` |
| Session tokens | Access and refresh tokens are 32 random bytes from the OS CSPRNG (hex), stored only as SHA-256 digests; lookups compare digests with `subtle`. Login advances `session_generation` and revokes every earlier session of the account. | `accounts.rs`; `integrity_and_concurrency::scenario_10` |
| Refresh rotation | Refresh removes the old session record and issues a new pair. A chain ends `refresh_ttl_ms` (30 days) after its login however often it rotates. Presenting a rotated refresh token again revokes all of the account's sessions. | `account_security::refreshing_rotates_without_growing_and_reuse_ends_the_chain`, `a_refresh_chain_ends_after_its_absolute_lifetime` |
| Bounded account state | At most 5 session records per account (revoked first, then oldest, are dropped); expired sessions, retired refresh hashes, used or expired recovery tokens and stale rate windows are pruned at most once per minute; every rate map and the retired-refresh map hold at most 65,536 keys and refuse new keys past that. | `account_security::sessions_per_account_stay_bounded_across_logins` |
| Login rate limits | Per client key: 10 attempts per 60 s. Per account: 10 failed logins per 60 s from any client lock the account for the window, even with the right password. | `account_security::failed_logins_lock_the_account_whatever_the_client` |
| Registration and recovery | Registration: 5 per client key per 60 s; usernames and emails unique ignoring case; emails validated. Recovery: 3 per account per 60 s; one live token per account (15 min); an unknown username returns `None` so the caller can answer both cases alike. | `account_security::registrations_are_throttled_per_client`, `recovery_hides_unknown_users_and_keeps_one_token_per_account`, `emails_are_validated_and_unique_ignoring_case` |
| Debug redaction | `Debug` of `Account`, `IssuedSession`, `AccountService` and `protocol::Secret` omits hashes, emails, moderator notes, passwords and tokens. | `account_security::debug_output_never_carries_secrets`, `security_fixes::passwords_and_tokens_never_print` |
| Wire abuse | `16_384`-byte frame cap checked before Postcard decoding, trailing bytes and wrong versions rejected, `#![forbid(unsafe_code)]`. No `unwrap`/`expect` decodes untrusted bytes; `src/` still has 24 `unwrap()` calls on in-memory map lookups that rely on internal invariants (for example, every character has an inventory). | `protocol.rs`, `integrity_and_concurrency::scenario_14` |
| Server authority | `UseAbility` names a target and the server decides PvP; `TerritoryContest` carries no points; `CraftRecipe` carries no `station_id` and the server derives stations from region + proximity; kill rewards require same region and `<= 2_000` cm range; guild chat needs membership and the speaker must belong to the account. | `security_fixes::the_server_decides_pvp_from_the_target`, `guild_chat_needs_membership_and_an_owned_speaker`, `crafting_station_is_derived_from_region_and_proximity`, `kill_reward_requires_same_region_and_max_distance` |
| Commerce abuse | 3 open trades per character, 50 open listings per seller, listing lifetime at most 7 days, mail lifetime at most 30 days and 100 unsettled mails per recipient; chat 5 messages per 10 s per account; market search pages at most 50. A periodic sweep expires overdue trades (returning escrow) and listings and drops settled records after 24 h. | `maintenance.rs`, `social.rs`; `security_fixes::open_trades_and_listing_lifetimes_are_capped`, `the_sweep_expires_open_escrow_and_drops_old_settled_records` |
| Economy exploitation | Server-side prices, fees and rewards; double-entry zero-sum ledger (bounded in memory with balance checkpoints); single-location unique items with `BindPolicy` (`BindOnPickup`/`BindOnEquip`) enforced across trade, market and mail; `OperationId` + SHA-256 payload fingerprint idempotency (including trade sub-ops & market cancel) with 24 h per-actor expiry watermark; preconditions checked (trade settlement and rewards rehearsed on copies) before any mutation. All in memory — see [ECONOMY-INVARIANTS](ECONOMY-INVARIANTS.md). | `engine.rs`, `reconciliation.rs`; `economy_fixes.rs` |
| Admin identity | Per-operator tokens (32 bytes minimum) mapped server-side to actor id and role; bodies never name either; server clock; 4 KiB body limit; JSON errors; poisoned engine fails closed. Mutations need a 3..=500-byte reason and an `OperationId`, write an in-memory audit entry and a receipt; grants and content changes are Admin-only. | `admin.rs`; `economy_fixes::admin_replays_and_content_rights` |
| Database privileges | Migrations `1004`–`1005` grant `tbg_origins_runtime` only table- or column-scoped `SELECT/INSERT/UPDATE/DELETE` (no DDL, no role or catalog writes), nothing to `PUBLIC`; `admin_audit_logs` rejects `UPDATE`, `DELETE` and `TRUNCATE` by trigger. They run only through `tbg-backend-admin migrate` with the migrator role. | `migrations/backend/1004-*.sql`, `1005-*.sql` |

## 2. Known Limitations

- `AccountService::register`/`login`/`complete_password_recovery` sync helpers
  remain for single-threaded tests; any networked caller MUST use
  `auth_pool::Argon2Pool` (`prepare_*` / `commit_*`) so Argon2id runs outside
  the engine lock under a bounded semaphore.
- `authenticate` would return the stored suspension reason for a session of a
  suspended account; suspension revokes every session first, so no caller
  reaches that path today.
- The in-memory audit log keeps only the newest 10,000 entries (ids come
  from a counter and are never reused); nothing writes the durable
  `admin_audit_logs` table yet.
- The gateway module limits frames per IP only; it authenticates nothing.

## 3. Planned ([BE24-WIRING](phases/BE24-WIRING.md))

- A dispatcher that authenticates every `DomainEnvelope` through
  `authorize_character_command` (session generation and character ownership)
  before calling an engine method, routing auth commands through `Argon2Pool`.
- Mounting the admin router on `127.0.0.1` / `::1` only (hard refusal on
  non-loopback addresses), with operator tokens loaded from a root-owned
  `0640` file outside git, and authentication on `/metrics` if it ever leaves
  loopback.
- Durable session, account, watermark, audit and receipt rows in the
  `1004`–`1005` tables.
- Public TLS for the domain plane through the existing Caddy edge
  (`wss://api.tupibg.com/ws` serves only the preview protocol today), and
  gateway-to-worker Unix sockets in a service-owned runtime directory
  ([ROLLING-DEPLOY](ROLLING-DEPLOY.md)).

## Hosted gameplay accounts

The monolithic world server serves the bilingual `/account/` portal and `POST /account/api` next to its existing binary `/ws` listener. Caddy terminates TLS on the public game origin. Operators set `TBG_ORIGINS_ACCOUNT_ORIGIN` to that exact HTTPS origin. Local development can use its loopback HTTP origin. The portal uses same-origin JSON requests, a strict content security policy, no cookies and no cache. Its game credential fits the existing 32-byte hello field.

Passwords require 12 Unicode characters and at most 128 UTF-8 bytes. The shared production Argon2id implementation uses version 19, 19,456 KiB, two iterations, parallelism one and independent salts. Two blocking workers serve at most eight concurrent account requests. An unknown account costs a dummy password verification. The public accepts at most 2,048 body bytes, 30 attempts per client address and 10 per canonical identity in each minute. Both tables are bounded to 4,096 live keys. The preview charges the IP supplied by its trusted loopback proxy.

Set `TBG_ORIGINS_SENDMAIL` to the absolute path of a sendmail-compatible executable with an authorized delivery relay. The service supplies its message over stdin with `-i -t`. Verify that the daemon's systemd sandbox can reach the relay. The verification and password-reset links carry a random 256-bit, 15-minute single-use proof in a URL fragment. Verification requires the registration password too. Registration and forgotten-password requests return the same response for existing and unknown addresses. Without a relay the two mail-request endpoints return 503. Key enrollment remains available. Relay failures emit a generic diagnostic. An operator can test delivery with a local sink and a disposable mailbox before enabling the public path.

A key account is created with 32 random bytes from the client's operating system or Web Crypto. Durable storage holds domain-separated key and mail-proof digests. Session tokens use the existing wire credential digest. A successful login replaces the prior session. Password reset, key rotation, revocation and logout fence old sessions and active game sockets. Key rotation requires the current session and a new client-generated key. Revoking the only key is permanent. Development credentials continue to use the operator's existing issuance flow.

The disposable contract starts the real server binary, captures mail locally, calls the public HTTP routes and exchanges a binary hello on a real WebSocket. To run it on an isolated PostgreSQL instance use `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test preview_accounts -- --ignored` under the project validation lock. Its generated credentials and email proofs stay inside a mode-0700 temporary directory local to the test host.
