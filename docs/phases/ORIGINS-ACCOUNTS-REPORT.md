# Origins Phase C account verification

The monolithic game listener now accepts email/password and client-generated key accounts. Public registration and password recovery use an operator-configured local mail relay. The disposable verification ran on Linux on December 2, 2026. The hosted relay and production TLS path still need operational verification.

| Scoped check | Observed result |
| --- | --- |
| `scripts/origins-db-fixture.sh cargo test --offline -p tbg-world-server --test preview_accounts -- --ignored` | One test passed in 6.25 seconds. PostgreSQL used a new disposable volume. A local test relay captured messages without external delivery. |
| `cargo test --locked --offline -p tbg-world-server --lib account_budget_is_shared` | One test passed and eighteen unrelated tests were filtered out. |
| `rustfmt --edition 2024 --config skip_children=true` on the modified Rust sources, followed by `git diff --check` | Both completed successfully. |

Both Cargo commands used the shared nonblocking validation lock and two build jobs. The integration test migrated the real database, started the game server, submitted public HTTP requests, consumed emailed verification/reset proofs and exchanged binary game WebSocket messages. It checked password hashing, uniform denial for wrong and unknown accounts, expired and replayed proofs, session expiry, key rotation and retirement, disconnecting a live player after rotation, ownership checks and persistence of the selected catalog appearance.

Browser, Windows and native launcher presentation, visible appearance replication, hosted mail delivery and installation require their respective consolidation evidence.
