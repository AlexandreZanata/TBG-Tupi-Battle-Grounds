# C014 — Content and assets

**ID** — `C014`

**Version** — 0.1.0

**Status** — Accepted for foundation design. Implementation and asset verification are pending.

**Owner** — Origins content and asset maintainers, with gameplay maintainers responsible for authoritative definitions.

**Consumers** — The server content loader, simulation registry, client presentation loader, build tooling and validation.

## Scope

Defines versioned gameplay definitions and presentation assets for the two
foundation regions, mount, creature and targeted attack. See
[C001](C001-product-and-scope.md) for scope and [C005](C005-regions-and-navigation.md)
for navigation. Runtime authoring, live bundle swaps and player-uploaded content
are future work. The server reads gameplay definitions through its content
loader. The core receives a checked registry with no filesystem dependency.

## Inputs and outputs

- `ContentId` identifies a definition by kind and stable key. Different kinds use separate namespaces. A region definition ID is distinct from a runtime `RegionId` under [C003](C003-identity-and-authority.md).
- A gameplay catalog manifest supplies a schema version, catalog revision and an ordered list of relative paths, kinds, IDs and byte hashes for authoritative definitions. `CatalogDigest` is the 32-byte SHA-256 of the exact validated manifest bytes. The manifest carries and the loader verifies a SHA-256 for each listed file.
- An independent presentation manifest maps asset IDs to relative paths, hashes, media types, definition references, and license and source records. It is consumed by client or package tooling. The server uses descriptor IDs and gameplay geometry without loading visual assets.
- Validation produces a complete immutable registry or a diagnostic with the affected ID, field and error class. Peer-facing failures expose the error class and version without paths, credentials or local environment details.

## Invariants

| ID | Required behavior |
| --- | --- |
| `C014-I01` | Definition IDs are unique within a kind and stable across revisions. Reserve retired keys and never assign a retired ID to another definition. Runtime indices are local lookups and never substitute for content IDs in saved state. |
| `C014-I02` | Validate manifest version and bounds, path safety and file integrity before parsing definitions. Then validate schemas, unique IDs, kinds, references and field values before publishing the registry in a single step. |
| `C014-I03` | Validate referenced regions, terrain constraints, spawn and passage geometry according to C005, and positive or otherwise valid gameplay parameters under their owning contracts. A missing or wrong-kind reference, duplicate ID, out-of-bounds value or unsupported schema prevents activation of that bundle. |
| `C014-I04` | Authoritative collision, attack and reward inputs come from the gameplay registry and their domain contracts. Client meshes, animation cues, materials and localization cannot alter those values or server outcomes. |
| `C014-I05` | Only Origins source locations and explicitly approved material may feed the asset pipeline. Each distributed asset has recorded source, hash, owner or author, rights and required notices. Third-party terms and project attribution travel with distributable artifacts. |
| `C014-I06` | Client gameplay and server registries agree on the gameplay catalog identity before admission. A presentation-only edit may update the presentation manifest without changing the gameplay catalog digest. |

## Limits and open decisions

A proposed initial key format is `[a-z][a-z0-9_-]{0,63}` in ASCII. A proposed
manifest ceiling of 256 KiB per bundle keeps the initial catalog and license
index bounded. Verify these bounds against the P06 fixtures before promoting
them to tested defaults. P06 must select the authoring format, a deterministic
manifest writer, file-count and per-definition parser bounds, and compact wire
representation for references where required. Content keys themselves can
be shared by server and client through the admitted catalog. No self-describing
content download is needed during play.

Rendering asset budgets live in
[C022](C022-rendering-and-presentation.md#limits-and-open-decisions).
Gameplay values live in their owning contracts and validated definitions.
Compressed or externally referenced formats require separate bounds, dependency
and platform review before adoption.

## States and errors

`Unloaded → Validating → Ready` makes the registry available to admission and
the simulation. A validation error produces `Rejected` and prevents world
startup with that catalog. A client with an unsupported gameplay identity
receives a compatibility error and returns to the connection view. A required
client asset that cannot load leaves the affected scene unavailable until a
supported bundle can be loaded and the client can synchronize again.

## Concurrency and security

Load and check content before starting gameplay. Region executors share an
immutable approved catalog. The foundation does not patch an active catalog
in place. A manifest entry is an in-bundle relative path with no parent
traversal, remote URI or symlink escape. Loaders enforce byte and field bounds
regardless of declared sizes. Network messages can select known references only
where authorized by server rules. Release and local tools keep Classic,
historical archives, secrets and operator paths outside Origins runtime reads.

## Persistence and compatibility

Persist stable content references and the catalog identity needed to interpret
them. A schema version or gameplay behavior change requires an explicit
compatibility decision, with a migration for affected saved references before
activation. Never silently substitute missing definitions. The foundation
treats a mismatched gameplay digest as incompatible. Reproducible simulation
or replay evidence records the gameplay digest and its associated revision.
The presentation manifest follows the client build and asset package revision.

## Acceptance and evidence

- A repeatable fixture opens one approved bundle for the two regions and
  resolves mount, creature and attack IDs in the planned server and client
  paths.
- Negative fixtures for C014-I01 to I03 cover duplicates, invalid references,
  path escape, malformed or oversized data, and unsupported versions. The
  registry stays unavailable when validation fails.
- A rendering-only asset change leaves `CatalogDigest` unchanged. An
  incompatible gameplay catalog fails admission. Compare data on both sides.
- Record the manifest hashes, validation commands and package identities.
  Review the asset ledger and the notices in the planned client artifacts.
  P03 supplies the specification. Runtime evidence is pending.

## Planned implementation and evolution

P06 defines and validates the initial versioned registry under the planned
Origins `content/` root. P11 prepares the client presentation manifest for the
same definitions and supplies asset and rendering evidence. Live version
transitions, external asset delivery and authoring tools require later
contracts and migration evidence. See [asset pipeline](../ASSET-PIPELINE.md)
and [C026](C026-validation-and-agents.md) for validation.
