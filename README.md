# Tupi Battle Grounds

TBG Origins is an original multiplayer RPG built around mounted exploration
and targeted combat in one persistent world. The planned Technical Preview
connects a small capital and a forest, with one creature encounter, durable
rewards and a shared desktop client presentation.

The Origins workspace contains the deterministic world simulation, gameplay
catalog, v1.0 wire codec and a loopback development server that connects to
its own PostgreSQL instance. A client crate holds the asset registry and a
local Asset Lab. Client synchronization enters in P08.
TBG Classic remains the playable game. It is frozen, with its own
workspace, releases and recovery instructions.

- [Origins phase status](docs/phases/STATUS.md) and [roadmap](docs/ROADMAP.md)
- [Game design](docs/GAME-DESIGN.md), [world design](docs/WORLD-DESIGN.md), and [architecture](docs/ARCHITECTURE.md)
- [Contracts](docs/contracts/INDEX.md) and [development](docs/DEVELOPMENT.md)
- [Asset Factory roadmap](docs/assets/ROADMAP.md) and [asset contracts](docs/assets/CONTRACTS.md)
- [Play or recover TBG Classic](legacy/tbg-classic/LEGACY-README.md)
- [License](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.md)
