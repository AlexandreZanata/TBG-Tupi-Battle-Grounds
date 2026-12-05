# TBG Origins

**[Play TBG Origins](https://tupibg.com/) · [Download for Linux or Windows](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/latest) · [Release notes](docs/releases/origins-v0.9.0.md)**

A prehistoric frontier MMORPG. Ride out from Explorer City into living forests, raise dinosaurs with genes of their own, craft your gear and make your name on a frontier where every choice leaves a mark.

[![A first-person view of the Fern Grove: ancestral conifers, misty ridges and a Gasparinisaura under a cloudy sky.](web/landing/media/v2/forest.webp)](https://tupibg.com/)

## The world

- **A living ecosystem.** A layered sky with drifting clouds, regional atmosphere and seven micro-habitats across the Outer Forest and the River Basin: the Fern Grove, the Ancestral Conifer Vale, the Primordial Marsh and more. Birds, small mammals, lizards, frogs and dragonflies live around you, and the canopy fades only where it blocks your view.
- **Prehistoric wildlife.** Ten Cretaceous species from Gasparinisaura to Austroraptor, and the Alpha Aucasaurus. Every animal is an individual with a level, genes and armor.
- **Your dinosaurs.** Casa da Montaria keeps every dinosaur you own with its own genes, level, Evolution and health. Saddles and armor from the Mount Artisan are fitted to each anatomy.
- **Life on the frontier.** You and your mount have separate health. A fallen mount returns to the stable, and the Botica sells and prepares remedies. Outside the city an unprovoked attack makes you an Outsider and an unlawful kill a Bandit. Bandits land on the wanted board and lose access to city services.
- **Crafts and trade.** Tupi Coins, the Resource Market, the Frontier Forge and the Weaponsmith. Every weapon and piece of gear is an individual item with wear, upgrades and its maker's mark.
- **Your explorer.** The character creator shapes height, build and proportions and sets skin tone, face, 22 hair styles and 9 beards. Other players see your look on foot and mounted, and saddles, carried weapons and the stride fit your body.
- **Bodies with weight.** Explorers, mounts and wild animals push one another instead of passing through, and heavier bodies resist and push further.
- **Hands and weapons.** Seven articulated ranged weapons held, aimed, fired and reloaded by anatomical hands, wrists and elbows, with a rest pose for each weapon in the saddle.

![A first-person view of the Primordial Marsh with Bauruemys turtles among cattails and reeds.](web/landing/media/v2/frontier.webp)

## Getting started

Download the client for your system, open it and create your account in the game. Click the confirmation link in your email and sign in right away. Open **Settings** during play, or **Update** in the launcher, to install new releases.

Controls: **WASD** or right click to move, **Space** or left click to shoot, **Tab** to hunt the nearest animal, **F** to mount, **V** for first person, **B** for the bag, **G** at a counter, **C** to collect loot, **F10** for photo mode and **F11** for fullscreen.

The Bevy client connects to the authoritative Rust server at `wss://api.tupibg.com/ws`. PostgreSQL keeps accounts, characters, dinosaurs, items, coins and records. The Asset Factory and the Audio Factory produce the original Blender models and sounds used in the game.

## Project guides

- [Release notes 0.9.0](docs/releases/origins-v0.9.0.md) and [earlier releases](docs/releases/)
- [Life and death](docs/gameplay/LIFE-AND-DEATH.md), [criminality and justice](docs/gameplay/CRIMINALITY-AND-JUSTICE.md) and [genetics and mount identity](docs/gameplay/GENETICS-AND-MOUNT-IDENTITY.md)
- [Equipment and crafting](docs/economy/EQUIPMENT.md), [Tupi Coins](docs/economy/TUPI-COINS.md) and [the city services](docs/city/CURRENT-STATUS.md)
- [Environment overhaul evidence](docs/evidence/ORIGINS-ENVIRONMENT-OVERHAUL.md) and [visual contract](docs/ui/DESKTOP-UI-CONTRACT.md)
- [Run the local preview](docs/DEVELOPMENT.md) and [live deployment](docs/backend/LIVE-ORIGINS.md)
- [Game design](docs/GAME-DESIGN.md), [architecture](docs/ARCHITECTURE.md), [decisions](docs/decisions/) and [roadmap](docs/ROADMAP.md)
- [Asset Lab and model authoring](docs/assets/BLENDER-DEVELOPMENT.md)
- [Play or recover TBG Classic](legacy/tbg-classic/LEGACY-README.md)
- [License](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.md)
