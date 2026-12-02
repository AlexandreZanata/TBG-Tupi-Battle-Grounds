# TBG Origins

**[Play TBG Origins](https://tupibg.com/) · [Create your character](https://api.tupibg.com/account/?signup=1) · [Get the Linux or Windows client](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/latest)**

Ride out from the Explorer Outpost into a forest of capybaras, toxodons and terror birds. Other players share the same trails and hunting grounds. In town, three farmers tend their workstations and trade the materials you collect.

![The forest lagoon in TBG Origins v0.4.0](web/landing/media/frontier/lagoon.webp)

Choose the Explorer, Soldier or Adventurer when creating your account. Save your personal key, download the game session from the account page and drop the session file onto the game launcher. Press Enter to connect to the public world.

![The three playable characters and the Outpost farmers in the game](docs/evidence/media/frontier-arsenal/final-roster.webp)

The Bevy client connects to the authoritative Rust server at `wss://api.tupibg.com/ws` over the Origins 1.10 protocol. PostgreSQL stores accounts, character appearance, inventory and trade stock. The Asset Factory produces the original Blender models used in the game.

In the Outpost, approach Iara, Bento or Rosa and press **E** to talk. Help Iara gather two fibers, then visit Bento to exchange them for a herb. [See the in-game trade panel](docs/evidence/media/homesteads/barter.webp)

The Survival Frontier release adds the twin flintlock, ipê longbow and Alpha Hunter musket. Open the Hunter's Bag with **B** and use **1–6** to select a weapon. [Release notes](docs/releases/origins-v0.4.0.md)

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
