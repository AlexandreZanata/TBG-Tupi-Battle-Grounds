# TBG Origins

**[Play TBG Origins](https://tupibg.com/) · [Create your character](https://api.tupibg.com/account/?signup=1) · [Get the Linux or Windows client](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/latest)**

Ride out from the Explorer Outpost into a forest of capybaras, toxodons and terror birds. Other players share the same trails and hunting grounds. In town, three farmers tend their workstations and trade the materials you collect.

[![Overhead view of two riders on green raptors at a dirt crossroads in the Explorer Outpost.](web/landing/media/frontier/outpost-raptors.webp)](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/download/origins-v0.5.0/tbg-origins-0.5.0-mounted-motion.mp4)

[Watch the multiplayer mounted movement demo (MP4)](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/download/origins-v0.5.0/tbg-origins-0.5.0-mounted-motion.mp4)

Open TBG Origins on Linux or Windows to sign in or create an account. Choose the Explorer, Soldier or Adventurer during registration. The app accepts the verification link or code from your email and also handles password recovery. A personal key and the web account portal are available as alternatives.

![The three playable characters and the Outpost farmers in the game](docs/evidence/media/frontier-arsenal/final-roster.webp)

The Bevy client connects to the authoritative Rust server at `wss://api.tupibg.com/ws` over the Origins 1.10 protocol. PostgreSQL stores accounts, character appearance, inventory and trade stock. The Asset Factory produces the original Blender models used in the game.

In the Outpost, approach Iara, Bento or Rosa and press **E** to talk. Help Iara gather two fibers, then visit Bento to exchange them for a herb. [See the in-game trade panel](docs/evidence/media/homesteads/barter.webp)

The Survival Frontier release adds the twin flintlock, ipê longbow and Alpha Hunter musket. Open the Hunter's Bag with **B** and use **1–6** to select a weapon. [Release notes](docs/releases/origins-v0.4.0.md)

Open **Settings** during play or use **Update** in the launcher to download a new desktop release. The server can carry active sessions across compatible releases. [Live deployment guide](docs/backend/LIVE-ORIGINS.md) · [0.5.0 release notes](docs/releases/origins-v0.5.0.md)

## Project guides

- [Survival Frontier performance and visual comparisons](docs/evidence/FRONTIER-RIVER-BASIN-LOOKDEV.md)
- [Frontier Homesteads performance and visual comparisons](docs/evidence/FRONTIER-HOMESTEADS-RELEASE.md)
- [Run the local preview](docs/DEVELOPMENT.md) and [see the verification report](docs/evidence/ORIGINS-FOUNDATION-REPORT.md)
- [Origins phase status](docs/phases/STATUS.md) and [roadmap](docs/ROADMAP.md)
- [Game design](docs/GAME-DESIGN.md), [world design](docs/WORLD-DESIGN.md), and [architecture](docs/ARCHITECTURE.md)
- [Contracts](docs/contracts/INDEX.md) and [development](docs/DEVELOPMENT.md)
- [Asset Lab and model authoring](docs/assets/BLENDER-DEVELOPMENT.md) and [model catalog](docs/assets/ASSET-CATALOG.md)
- [Play or recover TBG Classic](legacy/tbg-classic/LEGACY-README.md)
- [License](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.md)
