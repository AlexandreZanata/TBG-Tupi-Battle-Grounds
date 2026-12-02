# TBG Origins — AI-First Modular Architecture & File Naming Policy

This policy defines how Rust source modules in TBG Origins — starting with
`crates/tbg-world-backend` and applying to all new or refactored crates — are
structured, named, and decomposed so both human engineers and AI coding agents
can navigate, reason about, and modify the codebase safely with minimal context
waste and zero regressions.

It operationalizes the *Code standards* in [AGENTS.md](../AGENTS.md) ("one
responsibility per module and per function; never build a god file").

---

## 1. Core Principles

1. **No "King / God Files"**:
   - A single source file must own **one cohesive domain responsibility** and
     **one primary reason to change**.
   - **Cohesion audit threshold**: any non-table `.rs` file exceeding **~350–400
     lines**, or combining two or more independent domain concerns (for example:
     authentication + session rotation + password recovery, or trade + market +
     crafting + admin inside one orchestrator), MUST be decomposed into a domain
     directory (`<domain>/mod.rs` + focused submodules).
   - Declarative data tables and JSON content bundles are exempt from line
     heuristics; logic files are not.
2. **Single-Read AI Context Fit**:
   - Every logic file should fit comfortably inside one focused file read
     (target **100–350 lines**). An agent editing direct trade logic should
     open `engine/trade.rs` without loading marketplace, mail, or admin code
     into context.
3. **Stable Façade, Swappable Internals**:
   - Refactoring a single-file module `foo.rs` into a directory `foo/mod.rs`
     with private/internal submodules (`foo/types.rs`, `foo/validation.rs`, …)
     MUST preserve the crate's public module path (`crate::foo::*`) via clean
     `pub use` re-exports in `foo/mod.rs`.
   - Callers depend on the domain façade, never on internal file boundaries.
4. **Strict Downward Dependency Direction**:
   - Modules are layered strictly downward with zero cycles:
     - **Layer 0 (Primitives)**: `ids`, `error`, `protocol`
     - **Layer 1 (Catalog & Schemas)**: `content/`, `live_content`
     - **Layer 2 (Pure Domain Stores)**: `accounts/`, `progression`, `items`,
       `inventory/`, `storage`, `equipment`, `ledger/`, `transactions`, `loot`,
       `combat_rules`, `npc_shop`, `trade`, `marketplace`, `crafting`, `quests`,
       `world_events`, `social/`, `territories`
     - **Layer 3 (Authoritative Orchestration & Verification)**: `engine/`,
       `maintenance`, `reconciliation/`
     - **Layer 4 (Edge, Operations & Lab)**: `auth_pool`, `gateway`,
       `snapshots`, `rolling_deploy/`, `persistence`, `observability`, `admin`,
       `capacity/`, `bin/*`
5. **Shallow Control Flow & Narrow Visibility**:
   - Keep function cyclomatic complexity `<= 10`; extract focused named helpers
     instead of deep nesting.
   - Default to private visibility; widen to `pub(super)` for sibling submodules
     inside a domain folder, `pub(crate)` for cross-module internal wiring, and
     `pub` strictly for the documented crate API.

---

## 2. AI-First File & Directory Naming Conventions

File names are the primary index an AI agent reads before opening a single line
of code. Every path must tell the reader **domain + role** unambiguously.

### 2.1 Directory Names

- Use concise `snake_case` domain nouns matching the glossary in
  [GAME-DESIGN.md](GAME-DESIGN.md) and [BE001–BE026](backend/contracts/BE001-BE026.md):
  `engine/`, `accounts/`, `content/`, `inventory/`, `ledger/`, `reconciliation/`,
  `rolling_deploy/`, `social/`, `capacity/`.
- Keep folder depth shallow: at most **one** submodule folder level under
  `src/` (`src/<domain>/<concern>.rs`). Avoid deep Java-style nesting.

### 2.2 Canonical Submodule Role Names

Inside a domain directory `src/<domain>/`, name files by their exact structural
or feature role:

| Role | Standard filename(s) | Owns |
| --- | --- | --- |
| Domain façade & root state | `mod.rs` | Root struct, constructors, `mod` declarations, `pub use` façade, minimal shared wiring |
| Pure data types & configs | `types.rs` | Structs, enums, constants, config/DTO definitions, `Debug` redaction (zero business side effects) |
| Schema & input validation | `validation.rs` | Pure validation functions returning `BackendResult<()>` |
| Disk / bundle loading | `loader.rs` | Filesystem, manifest, and digest loading |
| Core write/posting operations | `postings.rs`, `stacks.rs`, `instances.rs`, `reservations.rs` | Mutating domain primitives grouped by entity lifecycle |
| Checkpoints & compaction | `checkpoints.rs`, `recovery.rs` | Bounded history folding, snapshot/crash recovery, forward rollback |
| Read-only invariant checks | `currency.rs`, `containers.rs`, `instances.rs` | Pure verification slices composed by a coordinator |
| Orchestrator feature slices | `characters.rs`, `combat_loot.rs`, `npc_shop.rs`, `trade.rs`, `trade_settlement.rs`, `marketplace.rs`, `crafting.rs`, `quests_events.rs`, `mail_social.rs`, `admin.rs`, `metrics.rs` | Thin `impl BackendEngine` blocks — one file per gameplay/economic domain |
| Shared domain primitives | `support.rs` | Small domain-local helper functions (`char_actor`, `held_by`, constants) strictly scoped to one folder |

### 2.3 Forbidden Ambiguous Names

Never name a Rust module any of the following grab-bag identifiers:

- `utils.rs`, `util.rs`, `misc.rs`, `common.rs`, `helpers2.rs`, `shared.rs`
- `manager.rs`, `handler.rs`, `processor.rs`, `service.rs`, `core.rs` (when
  redundant with the parent domain folder)
- Numbered split files (`engine_part1.rs`, `engine_2.rs`)

If a helper does not fit an explicit concern name, its responsibility is not yet
clearly defined.

### 2.4 Integration Test Suites (`tests/<suite>/main.rs`)

The same no-god-file and AI-first naming policy applies to integration tests:

- When a test file exceeds **~350 lines** or covers multiple distinct domain
  concerns, convert `tests/<suite>.rs` into `tests/<suite>/main.rs` plus
  semantic concern submodules (`support.rs` for fixture builders and one file
  per domain slice, e.g. `commerce.rs`, `gateway.rs`, `argon2_pool.rs`).
- Using `tests/<suite>/main.rs` preserves the exact Cargo `--test <suite>`
  binary name and all test function names without spawning redundant test
  crates or slowing compilation.
- Every test submodule MUST begin on line 1 with a `//!` responsibility header
  naming the covered domain and contract IDs.

---

## 3. Mandatory File Header & Documentation Standard

Every `.rs` file MUST begin on line 1 with a single-sentence `//!` module doc
comment stating:
1. **What exact responsibility the file owns**, and
2. **Which contract ID(s)** (`C0xx` / `BE0xx`) govern it (when applicable).

Example:

```rust
//! Direct player-to-player trade offer lifecycle and cancellation (`BE008`, `BE012`).
```

Inline comments explain *why* an invariant or ordering exists (never restating
obvious syntax). Deliberate MVP shortcuts carry a `ponytail:` comment stating
the limit and upgrade path.

---

## 4. Safe Decomposition Checklist (Zero Behavior Change)

When breaking down an oversized file into a domain directory:

1. **Inventory concerns first**: map every struct, constant, `impl` block, and
   helper to its target submodule before moving code.
2. **Preserve public API 100%**: keep all public types, fields, methods, and
   module paths identical via `mod.rs` re-exports (`pub use`).
3. **Move one domain at a time**: commit each decomposed domain independently
   with explicit `git add` paths and clear English commit messages
   (`refactor(backend-<domain>): split <file> into cohesive domain modules`).
4. **Never change rules silently**: a structural refactor commit must NOT alter
   gameplay numbers, protocol wire formats, error variants, or test assertions.
5. **Verify invariants**: run `cargo fmt --check`, `cargo check --all-targets`
   (0 warnings), and all affected regression/contract tests under the shared
   validation lock ([VALIDATION.md](VALIDATION.md)).
