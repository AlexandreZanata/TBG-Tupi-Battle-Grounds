# Origins desktop visual correspondence

Linux is the reference for the shared Origins gameplay viewport. Windows
and desktop web use the same scene, input, motion and HUD code. Record
functional and visual results separately per target. See
[C022](../contracts/C022-rendering-and-presentation.md).

| Case | Shared presentation | Reference evidence |
| --- | --- | --- |
| Connection and recovery | HUD shows connecting, region readiness, connection loss and reconnect action. Unknown transport errors use bounded text. | Linux connected HUD and recovery captured. Windows and web pending. |
| Region and camera | Catalog terrain and static obstacles in centimeters converted to meters. Elevated camera tracks the local actor. | Linux capital, local camera and obstacles captured. Windows and web pending. |
| Local mounted movement | Placeholder supplied by the asset registry. Shared centimeter prediction uses the core collision rule, with authoritative correction and facing. | Linux two-player keyboard movement captured. Matched timing and other targets pending. |
| Remote players and AOI | The same asset path and yaw. Interpolate verified lifetimes and remove absent entities when the accepted set changes. | Linux nearby remote avatar captured. AOI boundaries passed separately on real wire clients. |
| Recovery lifetime | Clear the retired avatar and load the recovered pose after the new lease and view. | Real WebSocket recovery verified. Graphical recovery and other targets pending. |
| P09 passage | A status line shows pending, rejected or aborted passage. Keep the source view while pending, and clear it on the reliable new epoch before destination rendering. | Linux client synchronization and real WebSocket round trip passed. P11 observed graphical passage on Linux and Chrome. |
| P10 combat and reward | Tab selects a visible creature, Space sends a targeted strike, and the selected lifetime has a shared ground marker. The HUD reads authoritative HP, cooldown and private wallet/receipt state. | Client synchronization tests passed. P11 observed combat and settlement on Linux and Chrome. |
| P11 route and controls | Capital and forest use shared terrain materials, cyan passage footprints and a compass label with distance. Click or Tab selects the creature. HUD panels consume pointer hits. Space strikes and R reconnects. The browser uses a local credential-file launcher. | Linux and Chrome observed movement, AOI removal, passage, combat, settlement and reconnect. Linux and Chrome rendered contingency actors after registry failure in separate fixtures. Windows, resized cases and exact cross-target comparison remain pending. |
| Local control | WASD or arrow keys move the mounted character. Focus loss sends neutral. R reconnects after closure. | Linux D and W on two focused windows verified. Arrow keys, reconnect and other targets pending. |

## Raptor Gameplay Prototype 01

| Case | Shared presentation and motion | Linux reference | Desktop Chrome | Windows |
| --- | --- | --- | --- | --- |
| Forest and framing | Checked seed 236117, ochre trail, loam clearing, shared props, teal totem and three elevated perspective presets. The camera follows with frame-independent easing and clips before terrain and prop obstructions. | A, B and C captured at 1280 × 720. Wheel zoom and the Camera B trail route exercised. | A, B and C captured at 1280 × 720. Wheel zoom and the longer trail route pending. | Pending. |
| Pilot locomotion | The registered forest raptor plays Idle and Walk with a 150 ms blend. Walk follows actual displacement and keeps root motion out of the scene. | Four Walk samples, continuous trail footage and return to Idle. | Three Walk samples at 1.40 m/s and return to Idle. | Pending. |
| Target and bite | Mouse or Tab selects the totem. Space uses local checked reach and cooldown. The accepted bite plays once and shows a contact ring and textual cue. | Click, range rejection, bite, cooldown rejection and recovery captured. | Same cases exercised with real canvas input. | Pending. |
| Diagnostics and attribution | The HUD shows current animation, speed, camera, reach, cooldown, entities and LOD. F4 toggles the panels and keeps attribution. | Visible and hidden panels captured. | Hide and restore captured. Chrome draws a native focus outline after keyboard input. Measured ECS entity counts differ by target. | Pending. |

Exact decoded colors and matched pose timing at the reference and resized
viewports remain pending. The prototype records scoped runtime results
separately for each target. [Raptor prototype evidence](../evidence/RAPTOR-PROTOTYPE-01.md)

## Stylized Realism SR00–SR05

These cases supersede the matching Prototype 01 rows above once Windows and
web are observed. [SR evidence](../sr/evidence/SR00-SR05.md)

| Case | Shared presentation and motion | Linux reference | Desktop Chrome | Windows |
| --- | --- | --- | --- | --- |
| Pilot model and paint | `raptor_forest` uses template v2: one material with 1024 px color and normal maps and a 512 px ORM map, tangents in the GLB. F5 cycles the three proposals A, B and C with the same rig and clips. | See the SR evidence. | Pending. | Pending. |
| Pilot motion | Idle, Walk and Attack keep 72, 30 and 24 frames at 30 Hz, the 1.40 m/s walk reference, the 150 ms blend and the bite contact at frame 7. | See the SR evidence. | Pending. | Pending. |
| Camera | Presets A 38°/10.5 m, B 55°/17 m, C 28°/7 m. Q/E or right drag orbits, pitch 24–64°, zoom 6–20 m, look-ahead 1.1 m, instant cut-in at occluders and 2.5/s ease-out. Far plane 150 m; linear haze 38–125 m. Movement keys follow the camera, snapped to eight facings. | See the SR evidence. | Pending. | Pending. |
| Forest | Layout version 2 with seed 236117: 24 m smooth ground chunks with painted trail, clearing, litter and slopes; trees, rocks, logs, shrubs, ferns and grass from the registry; one shadow cascade to 46 m; grass hidden beyond 42 m and ferns beyond 60 m. | See the SR evidence. | Pending. | Pending. |

| Launcher (ADR-0023) | A no-argument start shows TBG ORIGINS, "Closed beta - Ancestral Forest", Play online (disabled without a credential), Offline raptor training, Quit, the server address and the credential state. Enter, T and Esc are shortcuts. | Captured under Xvfb. | Not applicable (native start screen). | Pending. |
| Online scene (ADR-0023) | Same light, haze, shadow cascade and palette as the prototype; 40-degree follow camera; raptor mounts and creatures play Idle and Walk from their rendered speed. No author or repository panel. | Connected to the preview and captured with bots visible. | Pending. | Pending. |

| Fullscreen and static props (PERF02) | F11 toggles borderless fullscreen in the prototype and the online client; `--fullscreen` starts either one in it. Forest props draw as shared mesh instances with the same image as before. | Captured; pixel comparison unchanged apart from the HUD and idle phase. | Pending. | Pending. |

| Mouse orders (ADR-0024) | Right click walks to the ground point (a mint ring shrinks there for 0.5 s); left click on a creature targets, approaches and strikes when ready; left click on a player follows; WASD cancels; Esc stops. | Exercised with the scripted farm mode. | Pending. | Pending. |
| Click-to-move pilot (ADR-0026) | Orders follow planned legs by pursuit, plan around animal bodies and keep the plan instead of re-choosing a side each tick; a click on water, rock or past the edge ends at the nearest reachable point on the near side; the character never trembles or presses against a blocker (C005-N1–N8). Shared core code; the same steering on every target. | Contract replay in core; client exercise pending (scripted farm mode). | Pending. | Pending. |
| Avatar motion (ADR-0024) | The local body glides between 20 Hz predicted steps; every body turns toward its travel direction with a critically damped spring (180° in about 0.3 s), banks up to 9° into turns and faces an engaged target at rest. Remote bodies interpolate 200 ms behind a jitter-averaged clock. | Captured locally with bots. | Pending. | Pending. |
| Locomotion and actions (ADR-0024) | Idle, Walk and Run blend on one stride phase (speed over the clip's authored speed times its duration times body scale); grazers lower their heads after 1–1.8 s at rest; Attack and Hit play once over the gait (80 ms in, 150 ms out); Death holds its last frame, or the body lies on its side without a Death clip. | Captured locally with bots. | Pending. | Pending. |
| Feedback and HUD (ADR-0024) | Warm impact puff on every authoritative hp drop; a golden ring when a form grows; bottom-center panel with the form name, experience and the bar to the next form; target names from the definition key. | Captured locally. | Pending. | Pending. |
| Online world dressing (ADR-0024) | 24 m painted ground chunks with rising banks outside the bounds, worn trails, the meadow and the capital plaza; obstacles filled with rocks, trees, shrubs and a log; reeds, ferns and stones around the pond's water; a forest wall outside the bounds with gaps at passages; grass and ferns where characters walk. | Captured locally. | Pending. | Pending. |

| Chase and layered strikes (ADR-0025) | The chase leads moving prey, keeps pace beside fleeing prey and stops where the mouth meets the target's skin (read from the bones). Strike clips are masked off the leg bones and play over Walk/Run; the pair table picks `attack_low` for low prey. Strikes start on the 1.4 row action. | Captured locally with the farm script. | Pending. | Pending. |
| Charge telegraph (ADR-0025) | During a windup a red outline as long as the charge and as wide as the body lies in front of the animal; a brighter fill grows to its end over 0.8 s. | Covered by core tests; visual pending the toxodon model. | Pending. | Pending. |
| Minimap (ADR-0025) | 208 px panel at the top right: the region sketch (ground, trails, meadow, groves, water, passages) as a 64 m window around the player, north toward the camera's far side; dots white (you), blue (players), green (farm), orange (mini-boss), red (forest creature). | Captured locally. | Pending. | Pending. |
| Terrain layers (ADR-0025) | Four 512 px PBR layers per proposal in texture arrays with CPU mipmaps and 8x anisotropy, height-blended by per-vertex weights in one shared material; macro tint in world space; proposal A is the owner-approved ground (2026-12-01); F6 / `--terrain` select A, B or C for comparison. | Captured locally (proposal A). | Pending (WebGL2 array textures to confirm). | Pending. |
| AAA environment, lighting & ponds (2026-12-01) | Shared LUT-free `Tonemapping::AcesFitted`, warm golden directional key light (`10_200 lux`) with cool sky ambient fill (`620`) and one shared `2048 px` shadow cascade (`42 m` max distance); 3-octave macro meadow & dappled canopy variation in `terrain.wesl`; organic pond meshes with analytical Fresnel sky-reflection & ripple shader (`water.wesl`); instanced non-shadow grass, wildflowers (`forest_flower_a`), shoreline reeds (`forest_reed_a`), lily pads (`forest_lilypad_a`) and 512 px mossy boulders (`forest_rock_a/b`). | Blender terrain/asset previews and Linux build checks recorded; live Bevy viewport parity pending consolidation. | Pending. | Pending. |
| Creature & human AAA visual polish (2026-12-01) | Taubin-smoothed OpenVDB sculpts, AO floor clamping and backface-normal healing eliminate the Toxodon mouth dark smudge and voxel stair-stepping across `toxodon`, `toxodon_ancestral`, `raptor_forest`, `capybara`, `capybara_elder` and `human_base`. Raptor gains sculpted nape protofeathers and dual-layer pelage/hair transitioning into scales; capybara gains directional golden guard hairs; human gains non-plastic calibrated PBR roughness, leather bandolier and swept warrior hair. | Offline texture pixel checks (0 backface/low-AO defects) and Blender closeup renders inspected. | Pending. | Pending. |
| Besta Tupi weapon, animations & target aiming (ADR-0028) | `besta_tupi` attaches to `socket_weapon_right` on every mounted and on-foot human; `Aim`/`Shoot`/`Reload` layer over on-foot walk/run/idle via biped leg masking; `RideAim`/`RideShoot`/`RideReload` play in seat space; post-animation `aim_upper_body` smoothly points torso, arms, head and crossbow at the live target (yaw + pitch); shared-mesh bolts fly at 26 m/s with impact puffs; HUD shows Besta Tupi ready/reloading and controls (`Space` shoots, `E` bites, `F` rides/dismounts). | Blender weapon turnaround, mounted/on-foot aim/shoot/reload renders and core/wire contract tests verified; live Bevy viewport check pending consolidation. | Pending. | Pending. |
| Carnotaurus mount family, 3 palettes & fitted saddle (2026-12-01) | `carnotaurus_heavy_v1` ships 3 base color variants (`carnotaurus_crimson`, `carnotaurus_forest`, `carnotaurus_obsidian`) at `height_m = 2.25 m` (horn tips to ground, 25% taller than `raptor_forest` `1.80 m`) with 7,244 tris, 1024 px color/normal + 512 px ORM maps, fluted twin brow horns, vestigial arms, 7 baked clips (`Idle`, `Walk` 1.30 m/s, `Run` 2.75 m/s, horn-ram `Attack`, `AttackLow`, `Hit`, `Death`), unit-scale `socket_saddle`/`socket_rider` and fitted `carnotaurus_saddle` (648 tris) seating `human_base` + `besta_tupi` with zero leg/girth clipping. | Factory `cli.py validate --all` passed (0 findings) and Blender OptiX studio, scale-lineup, mounted rider and elevated-camera renders inspected. | Pending. | Pending. |
| Terror Bird forest predator mob (`Phorusrhacos` normal & Alpha, 2026-12-01) | `terror_bird_v1` ships the clearing hunter `terror_bird` (`height_m = 2.00 m`, tawny-ochre feathered coat, 6,704 tris, 3.93 MB) and elite `terror_bird_alpha` (`height_m = 2.25 m`, obsidian-slate coat with scarlet erectile crest, 6,702 tris, 3.81 MB) with 1024 px color/normal + 512 px ORM maps, hooked raptorial beak, naked face patch, barred flightless wings, tail fan, scaly cursorial legs, 23 deform bones and 8 baked clips (`Idle`, `Walk` 1.60 m/s, `Run` 3.80 m/s, telegraph `Windup`, beak-dive `Attack`, `AttackLow`, `Hit`, `Death`). Designed for pair-patrol ambush encounters and crafting drops (`Pena de Ave do Terror`, `Bico/Garra Afiada`). | Factory `cli.py validate --all` passed (0 findings) and Blender OptiX studio pair, scale-lineup and mounted forest-encounter renders inspected. | Pending. | Pending. |

The single shadow cascade is a parity choice: WebGL2 supports one cascade,
so all three targets use one (tightened to 42 m for crisp contact shadows).

The viewport uses the same presentation code on Linux, Windows and web.
Platform-specific WebSocket bindings and startup adapters are outside
the viewport. Record matched motion and error cases together with the
viewport, seed or fixture, tick and renderer when validating parity.

See the [P08 captures](../evidence/P08-MULTIPLAYER.md),
[P09 passage evidence](../evidence/P09-HANDOFF.md) and
[P10 combat evidence](../evidence/P10-COMBAT-REWARD.md).

[P11 platform observations](../evidence/P11-DESKTOP-PRESENTATION.md) · [P13 integrated desktop observations](../evidence/ORIGINS-FOUNDATION-REPORT.md#graphical-observations-by-target)
