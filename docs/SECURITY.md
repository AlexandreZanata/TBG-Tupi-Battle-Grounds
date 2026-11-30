# Origins security boundaries

The Origins server derives player authority from an authenticated
connection, accepts bounded intentions and verifies current ownership
again at execution. Start with [C023](contracts/C023-security-and-administration.md),
[C003](contracts/C003-identity-and-authority.md) and
[C010](contracts/C010-accounts-and-sessions.md) for ownership, operating
mode and session replacement.

The server starts with development admission disabled. Credential issuance uses the explicit `issue --dev` command.
Explicit enablement requires loopback binding and a loopback peer.
Browser upgrades require the configured exact Origin and any native
client must still prove possession of a valid development credential.
Keep tokens out of URLs, shell histories, logs, Git and release artifacts.
Never use the Classic account store, SQLite files or credentials.

[C007](contracts/C007-wire-protocol.md) and
[C008](contracts/C008-transport-and-backpressure.md) define limits applied
before decoding, rate and queue policy, rejection and disconnect behavior.
Expose stable public error classes. Keep detailed, sanitized diagnostics
and low-cardinality operational metrics within the operator boundary.
[C006](contracts/C006-aoi-and-replication.md) defines the replicated public
view.

Public access requires TLS, a reviewed public authentication and abuse
policy, and operator controls separate from client intents. Public account
creation, moderation and administration are beyond the Technical Preview.
The [foundation report](evidence/ORIGINS-FOUNDATION-REPORT.md) records local rejection, session replacement and durable-write fixtures. It also tracks the open public security and live revocation gates.
