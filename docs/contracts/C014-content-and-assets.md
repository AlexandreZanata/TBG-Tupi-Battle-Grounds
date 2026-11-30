# C014 — Content and assets

**ID** — `C014`

**Version** — 0.1.0

**Status** — Partially implemented. The preview exercises validated gameplay admission and separately versioned presentation on Linux and Chrome. Historical key retirement and presentation across all targets remain open.

**Owner** — Origins content and asset maintainers, with gameplay maintainers responsible for authoritative definitions.

**Consumers** — The server content loader, simulation registry, client presentation loader, build tooling and validation.

## Scope

Defines versioned gameplay definitions and presentation assets for the two
foundation regions, mount, creature and targeted attack. See
[C001](C001-product-and-scope.md) for scope and [C005](C005-regions-and-navigation.md)
for navigation. Runtime authoring, live bundle swaps and player-uploaded content
are future work. The server reads gameplay definition bytes and supplies
them to the pure catalog loader. The simulation receives the checked
registry.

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

The schema-1 gameplay bundle uses strict JSON at `content/catalog.json`
and six definition paths. Stable keys match `[a-z][a-z0-9_-]{0,63}` in
ASCII. The parser allows up to 256 KiB for the manifest, 16 KiB per
definition and 128 bytes per relative path. Each region allows up to 64
obstacles, 16 spawn pads and 8 passages.

Entries are ordered by kind and key. The manifest carries the SHA-256 of
each definition's exact bytes. The SHA-256 of the exact manifest bytes is
the catalog digest. `scripts/refresh-content-catalog.py --check` checks the
canonical manifest. The file format and writer are recorded in
[ADR-0012](../decisions/ADR-0012-foundation-catalog-format.md).

Wire references are one-based 16-bit ordinals for public creature and
mount definitions in the admitted catalog. Public definitions are sorted
by kind and key under [C007](C007-wire-protocol.md). In the initial catalog,
`forest-creature` uses ordinal 1 and `starter-mount` uses ordinal 2.
Durable references retain their kind and stable key.

Rendering asset budgets live in
[C022](C022-rendering-and-presentation.md#limits-and-open-decisions).
Gameplay values live in their owning contracts and validated definitions.
Compressed or externally referenced formats require separate bounds, dependency
and platform review before adoption.

## States and errors

`Unloaded → Validating → Ready` makes the registry available to admission and
the simulation. A validation error produces `Rejected` and prevents world
startup with that catalog. A client with an unsupported gameplay identity
receives a compatibility error and returns to the connection view. A
required asset that fails to load keeps the affected scene unavailable
until a supported bundle is loaded. The authored preview uses ART-012 fallback
for optional visual meshes. The native Linux fixture verified visible
stand-ins when the presentation registry was rejected. [C022](C022-rendering-and-presentation.md) · [ART-012](../assets/contracts/ART-012-asset-validation.md)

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

The offline rebind command validates current durable references and geometry under exclusive schema and authority access. See [ADR-0018](../decisions/ADR-0018-offline-catalog-rebind.md).

P06 fixtures load all six definitions and resolve stable IDs, public ordinals and
the exact catalog digest. Rejection fixtures cover duplicates, unsafe paths,
missing files, bad hashes, unsupported versions, over-limit inputs, invalid
references, blocked geometry and invalid gameplay parameters. See
[P06 foundation evidence](../evidence/P06-FOUNDATION.md).

P07 exercises bounded filesystem reads and catalog digest rejection at
admission. Native Linux and Chrome WebGL2 completed the P11 route with
the shared gameplay catalog and its independent asset registry. The P11
native fallback fixture rejected the presentation registry while
retaining the gameplay session. The AF03 ledger and factory evidence
record original model provenance and their verification scope. [P07 server evidence](../evidence/P07-AUTHORITATIVE-SERVER.md) · [P11 desktop evidence](../evidence/P11-DESKTOP-PRESENTATION.md) · [AF03 model evidence](../assets/evidence/AF03-THEROPOD.md)

## Planned implementation and evolution

Historical key retirement across gameplay revisions, live version
transitions, external asset delivery and in-world authoring require
compatibility and migration evidence. See [asset pipeline](../ASSET-PIPELINE.md)
and [C026](C026-validation-and-agents.md) for validation.
