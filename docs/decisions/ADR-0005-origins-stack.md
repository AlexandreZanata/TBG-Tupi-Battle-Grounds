# ADR-0005 — Origins runtime and transport stack

**Status** — Accepted for the Origins foundation. Core and protocol
resolution is recorded in [P06 evidence](../evidence/P06-FOUNDATION.md).
[P07 evidence](../evidence/P07-AUTHORITATIVE-SERVER.md) covers the local
native server, PostgreSQL and real WebSocket. P11 records native Linux
and desktop Chrome WebGL2 gameplay on wire 1.2. Windows execution and exact
desktop visual correspondence remain pending. [P11 desktop evidence](../evidence/P11-DESKTOP-PRESENTATION.md)

## Context

One Rust server process must host both initial regions, run without a game
engine, persist to an Origins-only database and communicate with clients on
Linux, Windows and desktop browsers. The browser and native clients need
the same versioned protocol and shared presentation. Choose explicit
foundation pins so the first workspace can record a reproducible
dependency resolution. Classic keeps its own workspace, lockfile and
runtime.

## Decision

Use Rust edition 2024 and Cargo resolver 3. Pin the Rust channel in the
Origins toolchain file when P06 creates it. Use exact direct requirements
for the selected third-party crates as they enter each phase and commit
the root lockfile. Add only the features exercised by that package. The
versions below are documented on 2026-11-30. They describe selected
inputs, with end-to-end compatibility to be demonstrated by the
implementation phases.

| Component | Selected version | Evidence and application |
| --- | --- | --- |
| Rust stable | `1.99.0` | The installed compiler reported `rustc 1.99.0 (b940084d7 2026-09-28)`. It meets the declared Rust floors cited below. P06 pins it independently in the root workspace. |
| Bevy | `0.20.1` | The upstream patch manifest declares Rust `1.97.1` and a `webgl2` feature. The preview selects only the client features needed for its shared presentation. P11 exercises native Linux and Chrome WebGL2. Classic's `0.20.0` is a separately preserved patch. [Bevy 0.20.1 manifest](https://raw.githubusercontent.com/bevyengine/bevy/v0.20.1/Cargo.toml) |
| Axum and Tokio | `0.8.9` and `1.54.1` | Axum declares Rust `1.80`, accepts Tokio `1.44` semver-compatible releases, and provides native WebSocket support with its `ws` feature. Tokio declares Rust `1.85`. P07 enables the runtime, networking, timer and bounded-channel features actually needed. [Axum manifest](https://raw.githubusercontent.com/tokio-rs/axum/axum-v0.8.9/axum/Cargo.toml) · [Axum Rust floor](https://raw.githubusercontent.com/tokio-rs/axum/axum-v0.8.9/Cargo.toml) · [Tokio manifest](https://raw.githubusercontent.com/tokio-rs/tokio/tokio-1.54.1/tokio/Cargo.toml) |
| Serde and Postcard | `1.0.229` and `1.1.3` | Serde provides derive support and declares Rust `1.56`. Postcard `1.1.3` accepts Serde `1.0.100` semver-compatible releases. The protocol defines versioned DTOs, bounds, rejection behavior and its own fixtures. Postcard's encoding format supplies neither application bounds nor compatibility by itself. [Serde manifest](https://raw.githubusercontent.com/serde-rs/serde/v1.0.229/serde/Cargo.toml) · [Postcard release metadata](https://docs.rs/crate/postcard/1.1.3) |
| PostgreSQL and Rust adapter | PostgreSQL `19.0`, `tokio-postgres` `0.7.18` | The owner selected the current stable major on 2026-11-30 under [ADR-0016](ADR-0016-postgresql-19.md), replacing the earlier `18.7` choice. The adapter declares Rust `1.85` and accepts Tokio `1.27` semver-compatible releases. Each phase records the image digest it tested. [Versioning policy](https://www.postgresql.org/support/versioning/) · [Adapter manifest](https://raw.githubusercontent.com/rust-postgres/rust-postgres/tokio-postgres-v0.7.18/tokio-postgres/Cargo.toml) |
| Native client and load-test transport | `tokio-tungstenite` `0.29.0` | Same WebSocket implementation family as Axum's `ws` dependency. It declares Rust `1.63` and accepts compatible Tokio `1.0.0` releases. The native client and load executable use the selected WebSocket features. [Native adapter manifest](https://raw.githubusercontent.com/snapview/tokio-tungstenite/v0.29.0/Cargo.toml) |
| Browser transport | `web-sys` `0.3.107`, `wasm-bindgen` `0.2.130` and Trunk `0.22.1` | The browser binding declares Rust `1.81` and requires this exact wasm-bindgen pair. Select the browser WebSocket and related event features for the WASM target. The pinned Trunk configuration selects the wasm-bindgen CLI version matching the crate. P11 records a complete local route through one committed reward and reconnect in Chrome WebGL2. [Browser binding manifest](https://raw.githubusercontent.com/wasm-bindgen/wasm-bindgen/0.2.130/crates/web-sys/Cargo.toml) · [Trunk asset configuration](https://raw.githubusercontent.com/trunk-rs/trunk/v0.22.1/guide/src/assets/index.md) |

The Classic manifests and lockfile provide nearby version evidence for
Rust, Axum, Tokio, Serde, Postcard, the WebSocket adapter and the browser
bindings. No Classic package enters the Origins dependency graph. The
selected direct Rust floors and compatible version ranges do not establish
the resolved graph's minimum version or renderer availability. Review the
resolved transitive graph and target feature sets when each package lands.

Use a direct binary WebSocket protocol for the foundation. Axum owns
upgrades, Tokio owns native asynchronous I/O, and the protocol crate owns
message types and encoding independently. Native and browser adapters
present the same message semantics. Local development uses loopback and
the explicit session policy. TLS and public admission require the
security and delivery contracts.

P13 reconciles the dependency boundary with the existing P12 implementation.
The load executable imports the pure core catalog and position types to
validate route inputs. It uses the protocol crate to exercise gameplay over
real WebSocket sessions. The server edge in its manifest is a development
dependency for the disposable integration fixture. [C002](../contracts/C002-architecture-and-dependencies.md) · [P12 load evidence](../evidence/P12-LOCAL-LOAD.md)

## Lightyear review

The upstream compatibility table lists Lightyear `0.31` for Bevy `0.20`.
Its documentation describes WebSocket through Aeronet and provides
replication, input and prediction abstractions. Origins needs two
headless region owners, bounded message-level queues, and durable
authority independent of rendering and ECS. Taking Lightyear as the
foundation would require a second design decision about how those
abstractions map to the existing region, durability and AOI contracts.
Direct WebSocket already fits the foundation and provides a bounded target
for interoperability tests. [Lightyear upstream compatibility and features](https://github.com/cBournhonesque/lightyear#supported-bevy-version)

## Consequences and verification

- Keep a single WebSocket application protocol. A transport replacement
  requires a future ADR and evidence. The first server graph has no
  Bevy, Bevy ECS, audio, windowing or renderer.
- A direct protocol leaves limits, backpressure, epochs, prediction and
  snapshot policy under explicit Origins ownership. See the
  [contract index](../contracts/INDEX.md).
- P06 resolves the core and protocol graph with the selected Rust and
  verifies pinned dependencies and wire fixtures. P07 checks the server
  graph, native WebSocket and PostgreSQL transactions. P08 checks
  real-protocol client interaction. P11 records a native Linux build and
  graphical route, plus a desktop WebAssembly build and Chrome WebGL2
  route. Native Windows awaits its own build and observed route. P12
  exercises the declared eight-client loopback workload.
- Future dependency updates need a documented reason, an updated
  lockfile, and relevant target and contract validation. Apply current
  PostgreSQL minor/security updates through the delivery policy.
