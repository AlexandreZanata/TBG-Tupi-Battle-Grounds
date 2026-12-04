# Environment overhaul ENV01–ENV16

[Camera behind trees](media/origins-environment/camera.mp4) · [Living-world route](media/origins-environment/living-world.mp4) · [Trunk bug before the fix](media/origins-environment/trunk-bug-before.mp4) · [Visual contract entry](../ui/DESKTOP-UI-CONTRACT.md#environment-overhaul-env01env16-sky-canopy-camera-vegetation-micro-habitats-ambient-life)

The vanishing-trunk bug is fixed. The canopy fades per plant, and only the part that blocks the rider. The sky dome, clouds and atmosphere now change per region. The vegetation was rebuilt, and ten Early Cretaceous plant families were added. Seven deterministic micro-habitats were added. Client-only birds, small animals and dragonflies now live in the world, with their own sounds. A Low graphics profile was added. Nothing touches the server: no wire, rule, collision, navigation or combat value changed.

| Measure | Value |
|---|---|
| New assets | 37: 30 flora variants in ten families, and 7 fauna species |
| Rebuilt assets | 12 existing plants |
| Fauna | 7 species in three groups: 3 birds, 3 small animals, 1 insect |
| Micro-habitat themes | 7 |
| Audio | 111 new cues and 4 improved region beds |
| Graphics profiles | 4: Low (new), Medium, High and Ultra |
| Outer Forest on High, best run | 99.8 FPS mean, 11.45 ms p95; PR #128 gave 132.2 FPS and 8.84 ms on the same loaded host ([measurements](#measurements)) |
| GPU memory, forest | 1.9 GB, up from 1.1 GB |

## Method

Source `8cb0785d` (PR #128, `codex/origins-cinematic-menu`) is the base, with its assets as published. Both builds ran against a local authority with a disposable PostgreSQL. They ran as release builds at 1920 × 1080 with Vulkan, on an NVIDIA GeForce RTX 4060 Laptop GPU, in a private GPU-presented sway output. A capture script parked the rider on the frontier tour, and every image and video below comes from that renderer. The only exceptions are the asset galleries, which come from the project's own Asset Lab renderer. Nothing was generated or retouched. The new build is commit `c142cc5c`; the census fix `ea3a602d` came after the captures.

## Camera behind trees (ENV01–ENV03)

**Cause.** The trunk vanished because PR #128 faded whole plants when they came between the camera and the rider. That commit was `e52a05ae`, and roots, trunk and crown went together.

**What changed.** Each model now labels its materials:

- `tbg_parts`: roots, main trunk, structural or secondary branches, twigs, foliage, fronds or flowers.
- `tbg_wind`: the wind class.
- `tbg_trunk_radius_m` and `tbg_trunk_height_m`: the trunk size.

The client groups each plant's canopy primitives across its LOD levels. A group fades only while it blocks the camera-to-rider corridor. The fade comes in fast and leaves smoothly, with hysteresis. A dithered hole opens only around the rider and only in front of the rider. The crown keeps its silhouette, and its shadow stays whole.

Roots, trunks and structural branches never fade. When a trunk hides the rider, the chase camera pulls in front of it and eases back out. Stems thinner than 8 cm, such as horsetails, never move the camera. First person is unchanged.

[The camera video](media/origins-environment/camera.mp4) runs 31 s at the forest edge (−19, −17) m, where three trees stand by the path:

- the rider rides past the trees and back;
- the mouse sweeps;
- the view switches to first person, looks up into the canopy, and switches back;
- the rider rides away.

The chase camera follows the rider's heading and has no free orbit, so rotation is shown by the ride along and back and by the first-person look. The camera trace logs every frame:

| Measure | Value |
|---|---|
| Samples | 343 |
| Samples with a faded group | 300 |
| First-person samples | 37 |
| Canopy groups faded at once | at most 3 (9 primitives across LODs) |

Trunks are never faded, because they belong to no group. In the PR #128 build, the same spot faded up to 12 whole plants at once, trunks included: [before](media/origins-environment/trunk-bug-before.mp4).

![Camera stills](media/origins-environment/camera-stills.jpg)

### Level-of-detail swap

Trees, shrubs, ferns, reeds and the ten families have three levels; grass, flowers, lily pads and Lycopodites have two. All levels of a plant share one material set. Neighbouring levels crossfade with a dither over the same interval, 28–35 m and 56–63 m. The last level fades out before the end of the decorative draw range, which is 134 m on High and scaled by the profile. Every level stays within the factory budget of 10 000 / 5 000 / 2 000 triangles; the first broadleaf tree, for example, has 8 478 / 3 708 / 1 048.

[The LOD clip](media/origins-environment/lod.mp4) backs the rider 24 m away from the forest edge in first person, so the trees in view cross both bands. No tree pops. The renderer has no debug tint for the level, so the swap itself is not marked on screen.

## Sky, clouds and regional atmosphere (ENV04–ENV06)

A camera-centred dome replaces the old baked cubemap. In that cubemap the sun was mirrored along z, so the visible sun disagreed with the shadows. The dome now reads the scene's directional light for the sun disk, the glow and the light on the clouds.

The clouds sample one small seamless noise texture baked at start-up. There is no ray marching:

- broken cumulus with sunlit tops and grey bases;
- a silver lining;
- thin cirrus.

Three ridgeline tiers and a low mist band, matched to the fog colour, form the horizon.

Each region has a profile, and the profile blends over 2.4 s across a passage:

| Region | Profile |
|---|---|
| Explorer City | Warm amber haze, gentle cumulus |
| Outer Forest | Humid green-teal air, closer fog |
| River Basin | Blue-green mist, fuller low cloud |
| Ancient Highlands | Clear cool air, long fog, wide low horizon, more cirrus |

Each profile sets the sky, the fog distance and colour, the sun colour and lux, the ambient light and the skylight.

Dawn, afternoon, sunset and night are prepared, and so are overcast and rain weather. They are reachable only through `TBG_TIME_OF_DAY` and `TBG_WEATHER` for captures, until a day cycle exists.

![Sky before and after](media/origins-environment/sky-before-after.jpg)

![Regions before and after](media/origins-environment/regions-before-after.jpg)

The prepared profiles, captured in the Outer Forest with the chase camera and then looking up in first person:

![Prepared times of day and weather](media/origins-environment/climate.jpg)

They change only the sun, sky, clouds, fog and light. Rain has no falling drops yet. In the chase view, dawn and sunset are too dark and night is black. That is why they stay behind the capture variables until they get art tuning and a day cycle.

## Vegetation (ENV07–ENV09)

The forest kit now grows the twelve existing plants with separate woody and canopy materials. They are the two broadleaf trees, Cecropia, Paraná pine, tree fern, shrub, fern, grass, flower, reed, lily pads and log.

- **Trees.** Roots are sunk up to 0.3 m, the trunk flares at the base, and every level carries the ENV03 labels and a wind map.
- **Wind.** Bend is exactly zero below 0.25 m on all wood, and flutter rises from zero to one at the leaf tips. Trunks and roots never move; crowns sway slowly; fronds, grass and reeds ripple faster; lily pads and Archaefructus barely move. The wind runs on High and Ultra only.
- **Ground cover.** It changed from vertex colours and single card sets to textured cutouts.
- **Textures and LODs.** Trees use 1024 px textures and ground cover 512 px, shared by every LOD. There are three LODs, two for grass, flowers and lily pads. Roughness is clamped to 0.55–0.80 and metallic is zero.

Ten Early Cretaceous families were added, with three variants each: Brachyphyllum, Ginkgoites, Nilssonia, Williamsonia, Tempskya, Weichselia, Equisetites, Cladophlebis, Lycopodites and Archaefructus. They have three LODs, two for Lycopodites. The sizes and habitats come from the flora catalogue. Each family's anatomy notes, and which parts are known from fossils, inferred or artistic, are listed in the asset report kept with the PR.

![Existing vegetation, Asset Lab before and after](media/origins-environment/vegetation-lab-before-after.jpg)

![Ten families, Asset Lab captures of lod0](media/origins-environment/flora-families-gallery.jpg)

In game, at the forest edge (−19, −17) m, before and after. The last row shows a trunk with its roots and lit leaves close up, and a tree at distance, both from the LOD clip:

![Trees before and after, in game](media/origins-environment/trees-before-after.jpg)

## Micro-habitats (ENV10)

Seven themed plant communities come from one declarative table. They draw on their own random stream, salted from the region key, which is separate from every authoritative stream. Every placement the base layout already made therefore keeps its position.

Plants with a trunk only replace an existing tree on the same spot: on a server obstacle, or on the rim outside the walkable bounds. Their scale is clamped to the family's 0.8–1.2 range. Everything added inside the walkable space is walk-through cover, kept off paths, arrival pads, the plaza, expansion plots and the centres of hunting clearings. The layout test checks this for every region.

The debug log lists each region's habitats:

| Region | Micro-habitats (centre in metres) |
|---|---|
| Explorer City | Fan-tree grove (21.8, 55.7), (29.8, −53.6) |
| Outer Forest | Primordial marsh (56, 52), (12.5, −36.1); dinosaur clearing (18, 10), (60.5, −45.8); giant fern grove (66.5, −21), (−22.5, −53), (80, 10.5); fan-tree grove (−49.3, 47.7); dense corridor (−6, 5) |
| River Basin | Primordial marsh (−9.9, 24.2), (33.9, 22.9), (−14, −22.2), (29.1, −22.7) |
| Ancient Highlands | Primordial marsh (−21.6, 21.2); dinosaur clearing (8, −15); ancestral conifer vale (−10.3, −50.9); fossil slopes (8.9, 23.3), (36.1, −35.2) |

Each pair is the same first-person spot, before and after:

- **Primordial marshes** gain horsetail stands and swamp trees.
- **Fossil slopes** gain cycads and ferns.
- **The ancestral conifer vale** turns to Brachyphyllum.
- **The city fan-tree grove** stands on the rim behind the training targets.

The giant fern grove and the dinosaur clearing change mostly in the understorey.

![Micro-habitats before and after](media/origins-environment/micro-habitats.jpg)

## Ambient wildlife and sound (ENV11–ENV15)

All seven species are client-only and appear in no other system:

- **Birds:** Confuciusornis, Ichthyornis and Eoenantiornis.
- **Small animals:** the mammaliaform Eomaia, the lizard Yabeinosaurus and the frog Callobatrachus.
- **Insect:** the dragonfly Sinaeschnidia.

They have no HP, loot, experience, coins, SQL rows, snapshots or wire messages, and the server pays nothing for them.

A population manager runs a census every 0.5 s and keeps each group under the profile's cap. It spawns only near the current region's micro-habitats and ponds, 14–58 m away and outside a cone wider than the view. It releases what falls 78 m behind into a hidden pool, and it clears everything on a region change.

Flocks follow shared loops, where every member holds a slot on the route; there is no boids comparison between birds. A flock glides down to a crown top or open ground, then idles, looks around and hops. It takes off on a timer, or with an alarm call when the rider comes close. Ground animals wander, rest and flee. Dragonflies dart and hover over ponds.

A run in the Outer Forest at High logged the following spawns:

| Group | Spawned | Cap on High |
|---|---|---|
| Birds | 3 + 3 + 4 + 2 | 12 |
| Ground animals | 2 + 2 + 2 + 1 + 1 | 8 |
| Dragonflies | 16, in ten spawns | 16 |

Above the cap the census stopped.

Calls and the micro-habitat spot ambience come from the Audio Factory: 111 new cues and 4 improved region beds, all CC0. They are queued with the animal's real position, and the spatial mixer plays them at low priority, so gameplay sounds keep precedence.

![Fauna, Asset Lab captures (4× crops)](media/origins-environment/fauna-lab-gallery.jpg)

Two passes on Medium held the camera still in first person: one at the Outer Forest clearing and one at a River Basin marsh. In both, the census filled every group exactly to the Medium cap:

| Pass | Birds (cap 8) | Ground animals (cap 5) | Dragonflies (cap 10) |
|---|---|---|---|
| Outer Forest clearing | Confuciusornis 3 + 3 + 2 | Eomaia 2 + 1 + 1, Yabeinosaurus 1 | 2 + 2 + 3 + 1 + 1 + 1 |
| River Basin marsh | Confuciusornis 3 + 3 + 2 | Callobatrachus 2 + 1 + 1 + 1 | 3 + 3 + 3 + 1 |

No frame of these passes, or of [the living-world route](media/origins-environment/living-world.mp4), shows an ambient animal clearly. The reasons:

- the animals are life-size, 7 cm to 70 cm;
- they spawn at least 14 m away and out of view;
- they stay at their micro-habitat.

The large animals in the route are the server's creatures. The Asset Lab captures above are the visual evidence for the models.

**Census fix after the captures.** Ichthyornis never spawned in these runs, and Eoenantiornis spawned once. The census rotated through all seven species at once and took the first bird it reached. Confuciusornis also always has a roaming fallback site, so it led about five censuses in seven. Now each group's species take turns leading. A unit test covers the fix; it was not captured again.

## Graphics profiles and cost (ENV16)

| | Low | Medium | High (default) | Ultra |
|---|---|---|---|---|
| Decorative draw range | × 0.55 | × 0.72 | × 1 | × 1.28 |
| Grass and flowers kept | half | three quarters | all | all |
| Texture anisotropy | 2 | 4 | 8 | 16 |
| Wind on plants | off | off | on | on |
| Clouds | static | drifting | drifting, sun-shaded | drifting, sun-shaded |
| Ambient birds / ground / insects | 4 / 3 / 6 | 8 / 5 / 10 | 12 / 8 / 16 | 16 / 10 / 20 |

In the settings panel, the "Gráficos" button cycles through Baixo, Médio, Alto and Ultra ([capture](media/origins-environment/settings.jpg), showing Alto). The profile changes only what the client draws. Server obstacles, navigation, collision, combat and every authoritative random stream are identical on every profile.

### Measurements

**Setup.** Each run is a 30 s scripted walk at 1920 × 1080 with VSync off, on High unless named, on the GPU-presented private display. The base runs used PR #128's client and assets, and the new runs this branch's.

**Order and load.** The runs were interleaved within eight minutes. Other work on the machine (Blender bakes) loaded the CPU throughout, and the load column is the one-minute load average at each run's start. No other process used the GPU.

**Draw calls.** There is no draw-call count, so the proxies are mesh entities, material instances and the triangles entering the opaque pass.

| Run | Load | Mean FPS | p50 ms | p95 ms | 1 % low FPS | Main-world update p50 ms | GPU passes ms | Mesh entities | Material instances | Opaque tris (k) | Texture MiB | GPU MiB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| city-base-3 | 7.9 | 126.2 | 7.73 | 9.60 | 77.6 | 3.67 | 2.57 | 3 607 | 440 | 170 | 871 | 1 368 |
| city-new-1 | 4.2 | 119.4 | 8.17 | 10.14 | 77.8 | 3.47 | 2.66 | 8 052 | 521 | 153 | 1 407 | 2 135 |
| city-new-2 | 7.3 | 59.5 | 10.52 | 32.78 | 22.0 | 5.61 | 2.82 | 8 052 | 520 | 152 | 1 407 | 2 135 |
| city-new-3 | 13.4 | 95.2 | 9.79 | 14.84 | 45.9 | 4.77 | 3.82 | 8 055 | 512 | 135 | 1 411 | 2 135 |
| forest-base-4 | 8.3 | 132.2 | 7.38 | 8.84 | 80.7 | 2.80 | 2.77 | 6 282 | 445 | 179 | 541 | 1 112 |
| forest-base-5 | 11.3 | 102.3 | 7.38 | 24.68 | 22.5 | 2.85 | 3.64 | 6 282 | 447 | 181 | 541 | 1 109 |
| forest-new-1 | 5.8 | 99.8 | 9.90 | 11.45 | 69.4 | 3.59 | 3.41 | 15 182 | 600 | 197 | 1 341 | 1 879 |
| forest-new-2 | 9.9 | 77.9 | 12.58 | 15.96 | 45.9 | 6.15 | 3.59 | 15 189 | 606 | 197 | 1 341 | 1 879 |
| forest-new-3 | 10.5 | 45.8 | 20.58 | 36.35 | 15.9 | 9.83 | 7.37 | 15 191 | 600 | 183 | 1 343 | 1 877 |
| forest-new Low | 10.0 | 92.6 | 10.54 | 14.05 | 57.9 | 5.48 | 3.02 | 11 252 | 362 | 136 | 1 338 | 1 879 |
| forest-new Ultra | 11.0 | 80.3 | 12.20 | 15.20 | 55.3 | 6.28 | 3.82 | 15 193 | 590 | 207 | 1 343 | 1 879 |

Earlier base runs on the same host gave 129–141 FPS in the city and 105–133 FPS in the forest.

**The overhaul is slower, and High does not hold 120 FPS in the Outer Forest.** Compare the best runs, forest-base-4 and forest-new-1:

- **Frame time.** The median frame grows from 7.4 to 9.9 ms.
- **GPU.** The GPU passes add only 0.6 ms, and the GPU is far from busy.
- **CPU.** The main-world update adds 0.8 ms. The remaining ~1 ms is render-world CPU work for 2.4 times as many mesh entities.
- **Under load.** The new build's update time climbs with CPU load, up to 9.8 ms, while the base stays at 2.8 ms. The per-entity work therefore runs on the CPU and scales with the entity count.
- **Where the entities come from.** Every plant level now has separate wood and canopy parts, there are three levels instead of one or two, and the micro-habitats add cover.
- **Memory.** Texture memory grows by about 800 MiB in the forest, mostly from the 1024 px tree textures and the per-variant flora textures. GPU memory peaks at 2.1 GB of 8 GB.
- **Load time.** The forest is ready after 2.0–4.8 s instead of 1.1–1.3 s. One city capture still showed the loading view 4 s after arrival.

An optimization pass is needed before release; see the limitations. Low cuts the entity count by a quarter but did not prove faster on this loaded host. These runs cannot separate the profiles from the noise.

## Limitations and pending work

- **Windows and web.** Every contract row is still pending a Windows capture on hardware. Web is deferred by the desktop milestone. Shared code and Linux captures do not prove parity.
- **Frame rate.** The overhaul costs about 2.5 ms per frame in the forest, mostly on the CPU, and High does not hold 120 FPS there. Ways to cut the entity count, the likely cause:
  - merge each level's wood and canopy into one mesh, with a per-vertex canopy flag for the fade;
  - skip shadow casting on the last level and on ground cover;
  - batch the static cover per cell.
- **Camera rotation.** The chase camera follows the rider's heading and has no free orbit, so the video shows rotation through the ride and the first-person look.
- **Draw calls.** The renderer draws through GPU-driven indirect batches, and the profiler exposes no draw-call count. The tables report proxies instead: mesh entities, material instances, opaque triangles and the GPU pass times.
- **Noisy host.** The measurements ran on a shared development machine while other work used the CPU and GPU. Each run records the host load. Runs of the same build differ by up to a fifth, so treat small differences as noise.
- **Budgets for the owner.** Audio totals 8.77 MB against the 8 MB budget of ADR-0033. The repository and release grow by about 220 MB, mostly because each flora variant bakes its own tinted textures. A material tint factor would save about two thirds of the flora bytes.
- **Not yet judged by ear or eye.** The new cues and beds were checked only by numbers and spectrograms. The look of the sky, the trees, the ten families and the animals needs the owner's sign-off.
- **Times of day.** Dawn and sunset need art tuning before a day cycle uses them. They are reachable only through the capture variables.
- **Fauna on screen.** The animals are life-size, so they are small in third person and read best in first person.
- **Assets.** Some lod2 ratios run above the 15 % target (Archaefructus about 18 %, Nilssonia 17.5 %, Equisetites up to 18 %). Tempskya fronds and Williamsonia flowers are the least certain reconstructions, and Weichselia c reads squat. Most animal colours are estimated.
