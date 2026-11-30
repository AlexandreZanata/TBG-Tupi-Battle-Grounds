# ADR-0013 — Local server and database authority

**Status** — Accepted for P07 local development.

## Decision

Use distinct loopback TCP listeners for the gameplay WebSocket and the
operator HTTP routes. The former serves only `/ws`. Development admission
requires the explicit `--dev` flag and an actual loopback socket peer.
Require an exact configured browser Origin and allow native omission.
Use the C024 pending limit of 16 as the initial burst for the five-second
handshake window per loopback address family and per credential digest.
This local policy is provisional pending P12 measurements.

Provision a dedicated PostgreSQL database, pinned to 19.0 by
[ADR-0016](ADR-0016-postgresql-19.md), and separate migration and
runtime logins through the local Compose fixture. Require a literal loopback
database address, a fixed Origins database name and the intended role
before connecting. Verify a writable instance of the pinned major, WAL settings,
the application marker, migration checksum and authored catalog binding
before starting the owner. Store credential SHA-256 digests with explicit
domain separation and database-timed expiry.

Admission uses two database workers and a 16-slot queue. Location
checkpointing uses a single worker, a 48-slot queue and a reserved completion
per accepted write. Its PostgreSQL session advisory lock excludes another
authoritative writer on that database. Observing loss of its connection cuts
off new admissions and stops the service. A clean drain requires confirmation
that the writer released its lock. A rejected or uncertain write yields no
durable success and an uncertain location revision fences further writes
for that resident until controlled recovery.

The owner schedules 50 ms steps with at most two catch-up steps per poll
and 10-second disconnected residency. Checkpoints sample dirty locations
approximately every five seconds. During drain allow up to five seconds to
settle accepted ingress and up to five seconds for final checkpoint work.
The process supervisor bounds owner join at 12 seconds, listener join at
two seconds, and writer release observation at two seconds. Record an
unconfirmed result if the limits expire. These are initial local defaults.

## Consequences

The database can reject a client admission or a checkpoint without stopping
the fixed-step loop. A lost authority connection requires a fresh process
attachment rather than acquiring the lock again behind live sessions.
Persistent credential revocation blocks future use. External revocation
notification to existing transports, recovery after uncertain checkpoints
and inter-region transfer still require their scoped verification. See
[C010](../contracts/C010-accounts-and-sessions.md),
[C015](../contracts/C015-persistence-and-migrations.md),
[C018](../contracts/C018-world-recovery.md) and
[P07 evidence](../evidence/P07-AUTHORITATIVE-SERVER.md).
