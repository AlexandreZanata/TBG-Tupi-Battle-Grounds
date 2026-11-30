# ADR-0012 — Foundation catalog format and digest

**Status** — Accepted for P06.

## Context

[C014](../contracts/C014-content-and-assets.md) requires one bounded,
versioned gameplay catalog with stable definition keys and an exact
identity before admission. The initial content is small and changes
through source review. Region owners and clients must interpret the
same immutable definitions.

## Decision

Use strict JSON for the gameplay manifest and definitions. The manifest
lists normalized in-bundle paths, definition kinds and IDs, and the
SHA-256 of each exact definition file. Require deterministic kind-and-ID
ordering. Hash the exact manifest bytes for the protocol's 32-byte
catalog identity. Bind each validated reference to a typed definition.
A trusted runtime supplies bytes to core without giving it a filesystem,
network or rendering interface. Public wire ordinals include creature and
mount definitions in kind-and-key order under [C007](../contracts/C007-wire-protocol.md).

The maintainer runs `python3 scripts/refresh-content-catalog.py` after
authored changes, reviewing the revision and generated digest diff.
The `--check` mode verifies the canonical encoding without writing.
The writer orders entries by kind and key and refreshes hashes without
inventing or selecting gameplay values. Runtime code still validates
received bytes and references at its own boundary. Digests establish
content identity and integrity within the catalog. Artifact trust and
peer admission remain under C007, C023 and C025.

Pin Serde `1.0.229` for definitions, serde_json `1.0.154` for bounded
in-memory parsing, and sha2 `0.10.9` for content digests. The crates.io
release metadata matched the checksum of each existing pinned
dependency reviewed in Classic's separate lockfile. Origins resolves
and locks its own dependency graph. [serde_json release](https://crates.io/crates/serde_json/1.0.154) ·
[sha2 release](https://crates.io/crates/sha2/0.10.9)

## Consequences

JSON remains human-readable and bounded for the initial two regions,
mount, creature, attack and reward definition. The exact manifest hash
changes when authoring bytes change. A future compact packaging format,
live content reload or externally sourced file requires a reviewed
format and compatibility decision.
