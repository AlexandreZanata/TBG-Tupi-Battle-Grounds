# ADR-0019 — Passage status in wire 1.1

**Status** — Accepted for P09.

## Decision

Advance the exact preview wire minor version to 1.1. Add one bounded
reliable server control for pending passage, pre-dispatch rejection,
and confirmed durable abort. Leave the existing opcodes and field
order intact. Keep the v1.0 byte fixtures and check inherited body
bytes and 1.1 envelope bytes separately. Cover the new notice with
exact byte fixtures and reject reserved phase values and wrong direction.

The client uses the current source epoch to accept a notice. It keeps
rendering the latest complete source view and stops sending gameplay
intentions while awaiting a transfer outcome. Use a destination
`RegionBegin` and a full snapshot as the successful completion barrier.
The sequence remains scoped to the live session. A committed placement
can survive loss of the connection or the presentation.

These changes expose no transfer credentials or database identifiers.
The committed transfer transaction remains [C017](../contracts/C017-region-handoff.md)
and application bounds remain [C007](../contracts/C007-wire-protocol.md).
