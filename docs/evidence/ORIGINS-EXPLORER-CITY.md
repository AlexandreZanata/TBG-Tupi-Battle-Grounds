# Explorer City on native desktop

The local world upgrades the existing capital to the Cidade dos Exploradores. The old plaza, six arrivals, Mount Stable, hunting farm, workers, bank and east passage keep their established positions. The wider, protected city has sixteen service counters. The original capital's legal saved positions remain valid. The server and client derive counter positions, service availability and occupant identities from the same catalog. [Service documentation](../city/README.md) · [Capital data](../../content/regions/capital.json)

Open the map with **M**, select a service icon and follow the marked route. Hover over an icon in the full map for its localized name. At the counter press **G** or click the attendant. Each counter provides its own tabs and an explanation of the selected service. The private Outpost Vault, owned Mount Stable selection and the three farmers use the existing gameplay operations. Other tabs display their availability and catalog previews. The training targets are scenery and grant no competitive rewards. [Native desktop contract](../ui/DESKTOP-UI-CONTRACT.md)

## Third-person foliage

The screenshot supplied by the owner was taken near (28, 20) metres in the Ancient Highlands. The chase camera previously faded leaf cards around one narrow line. The woody limbs remained opaque and covered the player. The native Linux capture reproduces that location with the camera checking both foliage and woody limbs in a volume wide enough for a mounted player. When a limb leaves that volume, it returns to its regular material. The remote player's view and authoritative world collisions are independent of this local effect. [Original view](media/origins-explorer-city/canopy-before.jpg) · [Corrected view](media/origins-explorer-city/canopy-after.jpg)

## Buildings and services

The city has **16 establishments**: the bank, resource market, weaponsmith, forge, mount stable, mount artisan, explorer lodge, clan hall, expedition center, player market, resource farm, training ground, ancestral museum, tavern, event center and apothecary. The architecture library adds 16 registered models including plaza furnishings. Three established models also received an art pass. Each of these 19 models has three runtime LODs, for 57 GLBs. The editable Blender library includes the modular architecture and materials. [Blender source](../../asset_source/environment/explorer_city/explorer_city.blend) · [Building studies](../../asset_source/environment/explorer_city/buildings.jpg)

The region catalog connects each structure to its footprint, counter, map marker, attendant and capabilities. Bank transfers, stable selection and farmer barter validate their conditions on the authority. The other services have informational panels with their intended operations and availability. The per-service documents describe how to connect transactions, validate permissions and recover from retries. [Runtime integration status](../city/CURRENT-STATUS.md) · [Sixteen service contracts](../city/BUILDING-CATALOG.md) · [Implementation order](../city/IMPLEMENTATION-ORDER.md)

## Checks on the integrated city

- The focused `explorer_city` tests passed for mounted access from the plaza to all sixteen counters and for preservation of the previous capital's legal save positions at content revision 14.
- Both `adr0029_outpost_contract` tests, seven `p06_content_contract` tests, and three `game::world_layout::tests` passed. The chase-camera corridor regression also passed.
- The content catalog, asset registry at revision 368 and baked world texture check passed. The last check covered 134 GLBs in the project and 87 packed mip tails.
- The multiplayer visit exposed a crash when a remote face disappeared before its deferred eyelid animation binding ran. That binding now tolerates retired meshes.
- Native Windows visual acceptance is pending. The owner deferred browser game work until after desktop completion.

The private city session captured the main map and native counter interactions in Portuguese and English. The bank observer remained in the world after three visitors disconnected and could open private storage afterward. [Portuguese map](media/origins-explorer-city/city-map.jpg) · [English map](media/origins-explorer-city/city-map-en.jpg) · [Service fronts](media/origins-explorer-city/city-counters.jpg) · [Service panels](media/origins-explorer-city/city-service-panels.jpg) · [English panel](media/origins-explorer-city/city-service-en.jpg) · [Resource market](media/origins-explorer-city/resource-market.jpg) · [Forge](media/origins-explorer-city/frontier-forge.jpg)

One mounted explorer completed a continuous 181-second route to all sixteen counters through ordinary tactical-map clicks and opened each panel with G. A second native client attended the same local capital during the visit. The short film cuts between actual ride, arrival and service interactions. [Mounted city tour, 28 seconds](media/origins-explorer-city/city-tour.mp4)

Two navigation cases in the expanded area initially exhausted the pathfinding budget beside a fence. The planner now counts each expanded cell once. All ten unchanged cases in `adr0026_navigation_contract` passed, including the two destinations reported by CI.

The counter checks covered 16/16 Portuguese prompt names, openings and dismissals and 15/15 available second tabs. The English resource market also reopened from a mouse click on the attendant. The frontal gallery shows the individual buildings and signs at rider eye level. [Sixteen facades in the game](media/origins-explorer-city/city-frontages.jpg) · [Private bank panel](media/origins-explorer-city/explorer-bank.jpg)

A separate solo sample at the capital arrival plaza measured **29.64 mean FPS** and **39.54 ms p95** over 149 frames in 5.03 seconds at 1440 × 870, with VSync off and native Vulkan on an NVIDIA GeForce RTX 4060 Laptop GPU. The standing sample describes this location and hardware. A native Windows performance sample is pending.
