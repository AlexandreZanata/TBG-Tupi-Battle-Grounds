# Origins Phase C account verification

The monolithic game listener now accepts email/password and client-generated key accounts. Public registration and password recovery use an operator-configured local mail relay. The disposable verification ran on Linux on December 2, 2026. The hosted relay and production TLS path still need operational verification.

| Scoped check | Observed result |
| --- | --- |
| `scripts/origins-db-fixture.sh cargo test --offline -p tbg-world-server --test preview_accounts -- --ignored` | One test passed in 6.25 seconds. PostgreSQL used a new disposable volume. A local test relay captured messages without external delivery. |
| `cargo test --locked --offline -p tbg-world-server --lib account_budget_is_shared` | One test passed and eighteen unrelated tests were filtered out. |
| `rustfmt --edition 2024 --config skip_children=true` on the modified Rust sources, followed by `git diff --check` | Both completed successfully. |

Both Cargo commands used the shared nonblocking validation lock and two build jobs. The integration test migrated the real database, started the game server, submitted public HTTP requests, consumed emailed verification/reset proofs and exchanged binary game WebSocket messages. It checked password hashing, uniform denial for wrong and unknown accounts, expired and replayed proofs, session expiry, key rotation and retirement, disconnecting a live player after rotation, ownership checks and persistence of the selected catalog appearance.

## Integrated character selection

The integrated Linux server and client compiled with `cargo check --locked --offline -p tbg-world-client --bin tbg-world-client -p tbg-world-server --bin tbg-world-server` in 2.69 seconds with no warnings. The extended PostgreSQL contract passed in 6.28 seconds. Two active game sockets received the same new appearance after the authenticated player issued `SelectAppearance`. Logging back in returned the newly selected identifier. The server retains that appearance on the character resident during passage and respawn. The renderer selects the same catalog entry for on-foot characters, mounted riders and voices.

The ten affected wire contract targets passed under the project lock, covering appearance, rider poses, ADR-0024, ADR-0025, ADR-0027, ADR-0028, ADR-0030 and the P06, P09 and P10 fixtures. The negative fixtures now use reserved opcode and version values. Protocol v1.9 requires the matching client and server.

Browser, Windows and native launcher presentation, hosted mail delivery and installation require their respective consolidation evidence.
