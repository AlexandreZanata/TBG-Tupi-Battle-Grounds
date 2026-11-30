# Tupi Battle Grounds

TBG Origins is an original multiplayer RPG built around mounted exploration
and targeted combat in one persistent world. The local Technical Preview
connects a small capital and a forest, with one mounted creature encounter
and a durable reward. Linux and Chrome exercised the full play route.

The Origins workspace includes the authoritative Rust server, the Bevy
client, the binary 1.2 protocol, and a loopback load client. A local preview
connects to an isolated PostgreSQL instance. The Asset Factory produces
original GLBs for offline inspection in the Asset Lab.

**TBG Origins is the active project.** A protected closed-beta preview runs
at `wss://api.tupibg.com/ws`; players need an operator-issued credential
and the Linux beta client. **TBG Classic is retired** from the VPS and kept
whole, with its backups and recovery steps, in `legacy/tbg-classic/` and
[ADR-0023](docs/decisions/ADR-0023-protected-preview-and-classic-retirement.md).

- [Install the Linux beta and operate the preview](docs/OPERATIONS.md#protected-preview-on-tupibgcom)
- [Run the local preview](docs/DEVELOPMENT.md) and [see the verification report](docs/evidence/ORIGINS-FOUNDATION-REPORT.md)
- [Origins phase status](docs/phases/STATUS.md) and [roadmap](docs/ROADMAP.md)
- [Game design](docs/GAME-DESIGN.md), [world design](docs/WORLD-DESIGN.md), and [architecture](docs/ARCHITECTURE.md)
- [Contracts](docs/contracts/INDEX.md) and [development](docs/DEVELOPMENT.md)
- [Asset Lab and model authoring](docs/assets/BLENDER-DEVELOPMENT.md) and [model catalog](docs/assets/ASSET-CATALOG.md)
- [Play or recover TBG Classic](legacy/tbg-classic/LEGACY-README.md)
- [License](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.md)
