# C023 — Security and administration

**ID** — `C023`

**Version** — 0.1.0

**Status** — Partially implemented. P07 delivers loopback development admission and private operator endpoints. Public ingress and production security evidence remain pending.

**Owner** — Origins server and security maintainers.

**Consumers** — Protocol, session, simulation, operation, client and validation maintainers.

## Scope

Define trust boundaries for authentication, gameplay and private operations.
The first server is an explicit loopback development environment. Public
registration, administration, moderation and internet operation require
dedicated design and verification.

## Inputs and outputs

Untrusted origin and upgrade data, bounded binary messages, and development
credentials enter the transport/session boundary. The server emits a verified
connection binding, committed authoritative results or stable errors. Operator
health and metrics are separate from public data. The client receives no
credential material, database paths, environment configuration or private
inventory through replication.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C023-I01` | Server code derives the acting identity and current authority from the active bound session. It checks ownership, epoch, mode and current state when a command is applied. A client cannot set authoritative position, combat, rewards, or durable state. |
| `C023-I02` | Enforce wire and queue bounds at the earliest applicable layer and validate both structure and semantics. Enforce rate, concurrency and deadline policies before admitting expensive work. Invalid, stale or excessive input yields bounded errors or connection closure. |
| `C023-I03` | Development credential issuance and acceptance are disabled by default. Enable them only on loopback listeners and loopback peers. Reject an unapproved browser Origin at upgrade. Never trust forwarded headers to declare a local peer. |
| `C023-I04` | Logs, metrics, persistence diagnostics and peer errors must exclude tokens, player secrets, raw payloads and internal topology details. Keep secrets outside version control and limit access to credential stores. |
| `C023-I05` | Operational inspection is private and cannot grant an ordinary gameplay session admin privileges. Any future public player endpoint requires authenticated ingress, TLS and abuse controls before activation. |
| `C023-I06` | Origins credentials, data, release identity and runtime permissions are isolated from Classic. Database loss cannot produce a false economic success or fall back to an in-memory balance. |

## Limits and open decisions

[C007](C007-wire-protocol.md) owns message limits and compatible versions,
[C008](C008-transport-and-backpressure.md) owns connection queue, rate and
timeout bounds, [C010](C010-accounts-and-sessions.md) owns credentials, and
[C024](C024-observability-and-capacity.md) owns capacity admission. The local
browser Origin allowlist uses explicitly configured exact scheme, host and
port. Empty, wildcard or opaque browser origins are ineligible. A native
client may omit Origin only through the local listener subject to
C010. Public rate policies, operator roles, moderation and retention rules
require later review and evidence under [C028](C028-privacy-and-monetization.md).

## States and errors

Startup rejects incompatible listener and development-mode configuration.
An upgrade is rejected before session creation if mode, peer or browser
Origin fails. A valid upgrade remains unauthenticated until C010 succeeds.
An invalid credential returns a generic result without exposing which
characters exist. Unauthorized, stale and malformed work is rejected under
the respective contract. Persistent saturating or invalid connections close
without leaving active control.

## Concurrency and security

Ingress limits protect decoding and authorization work. The session
registry serializes lease replacement, and region owners fence obsolete
commands. Use C008 bounded queues so rejected or paused clients cannot stall
the world. Future operator features require distinct authorization and audit
permissions, with player intention routes excluded from that privilege path.

## Persistence and compatibility

Use Origins-only database credentials with the narrow privileges needed by
their process. C010 owns credential lifecycle, while C015 will specify
durable schema and transaction recovery. Keep service secrets out of
dumps, fixtures, notes, errors and public package manifests. Keep logs
bounded and select retention under the privacy policy before public use.

## Acceptance and evidence

P07 rejected invalid browser Origins, invalid credentials, incompatible
handshakes and malformed or oversized frames. The integration fixture
exercised session takeover and checked private metrics routing. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).

Planned checks reject incorrect mode/bind/origin, forged actor selection,
malformed or oversized input, session replacement races and expired
credentials. Inspect logs/metrics with synthetic sensitive inputs to prove
they are not exposed, and verify private endpoint reachability from its
intended scope. P04 specifies requirements. See [security](../SECURITY.md)
and the [phase report](../phases/P04-REPORT.md) for evidence boundaries.

## Planned implementation and evolution

P06 verifies decoder and input bounds. P07 owns the local session and
operator boundaries. P12 measures load and invalid-client isolation.
Public deployment, TLS operation, moderation, administration and privacy
go through separate reviewed gates.
