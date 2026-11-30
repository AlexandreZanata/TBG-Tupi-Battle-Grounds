# ADR-0018 — Offline catalog rebinding

**Status** — Accepted for the Origins local development database.

## Decision

Migrations preserve each published SQL file and its exact checksum.
Validate the ordered migration prefix before applying any later SQL.
Runtime admission requires the full history and the current catalog
digest. Migrate with the currently bound content first whenever both
the schema and the catalog change.

A separate `tbg-world-server rebind-catalog OLD_DIGEST_HEX` command
takes the Origins migrator role and a replacement bundle from the
normal content directory. It requires exclusive schema and authority
access, verifies the explicitly supplied previous digest, validates
stable authored references and current durable placement geometry,
and changes the world catalog digest by compare-and-set. The operation
preserves stored revisions and historical receipts. Every runtime
process must release its database sessions before the command runs.

## Consequences

A schema or catalog mismatch remains a startup error. A content edit
incompatible with stored placement needs a reviewed data migration
before rebind. Existing credential records, confirmed locations and
historical receipts keep their identities. See
[C014](../contracts/C014-content-and-assets.md),
[C015](../contracts/C015-persistence-and-migrations.md) and
[the independent findings](../evidence/P05-P07-REVIEW.md).
