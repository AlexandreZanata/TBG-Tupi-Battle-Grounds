# Rider fit and motion audit

## Linux framebuffer review

A private Linux Vulkan client captured the local rider at the Explorer Outpost at 1920 × 1080. The original run produced 92 PNGs and 93 distinct telemetry records spanning server ticks 204–1624. The table records the frames actually present. The [replay driver](../../crates/tbg-world-client/src/game/tour/rider_audit.rs) runs with `TBG_TOUR_RIDER_AUDIT=1` and writes to `TBG_TOUR_VIDEO_OUT`. The raw files from the first run are in `/tmp/tbg-roster-qa/audit/`.

Each filename starts with the mount definition, appearance and weapon slot. The mount definitions are `starter-mount`, `carnotaurus-forest` and `ankylosaurus-moss`. The appearances are `human_base`, `frontier_soldier` and `relic_scout`. Slots `w0`, `w1` and `w2` correspond to Besta Tupi, Bacamarte de Sílex and Carabina de Explorador. The review covered every saved framebuffer in subject-centered contact sheets and examined six original-resolution crops.

| Case | Recorded / saved | Result from first run | Evidence |
| --- | ---: | --- | --- |
| Three bodies × three mounts × three weapons, seated | 27 / 27 | Distinct clothing, helmet, backpack and braid appeared on the expected bodies. Saddles stayed on the mounts. The solver reported two active leg chains and one hand chain in all 27 frames. Several rear views hid the weapon behind the rider. One unobstructed carbine view showed a gap at the support palm. | [Raptor](media/roster-motion/starter-mount-before.webp), [Carnotaurus](media/roster-motion/carnotaurus-forest-before.webp), [Ankylosaurus](media/roster-motion/ankylosaurus-moss-before.webp) |
| Same combinations, on foot beside the parked mount | 27 / 27 | All 27 records identify a parked mount and the expected selected weapon. The hunter stood independently beside its fitted saddle. Besta, flared Bacamarte muzzle and long Carabina barrel were distinguishable in the side views. All 27 recorded one active hand chain and zero seated leg chains. | `{mount}-{appearance}-w{0,1,2}-on-foot.png` on the three sheets above |
| Dismount, all nine body/family pairs with Carabina | 18 / 18 | Swing-out and touchdown produced distinct heights and leg poses. All 18 rows report action 5 and a landing coordinate. The held gun passed across the pommel during the hand reach. | `*-w2-swing-out.png`, `*-w2-touchdown.png`, particularly `carnotaurus-forest-frontier_soldier-w2-touchdown.png` |
| Mount, same nine pairs with Carabina | 18 / 18 | Stirrup and swing-over showed the rider moving between ground and saddle. All 18 rows identify action 4 and the parked mount. In the stirrup pose the barrel projected across the saddle beside the face. | `*-w2-stirrup.png`, `*-w2-swing-over.png`, particularly `starter-mount-relic_scout-w2-stirrup.png` |
| Restart, reverse and stop with Adventurer/Ankylosaurus/Carabina | 3 / 2 | The first two frames show movement with the rider attached. The last record is tick 1624 at (1090, −1000) cm, unchanged from tick 1614. The final PNG was absent. These isolated poses cannot measure planted-foot drift across a stride. | `ankylosaurus-moss-relic_scout-w2-{moving,reversal,planted}.png` and `rider-matrix.ndjson` |

### Findings and corrections

| Finding | Cause | Correction and review status |
| --- | --- | --- |
| Carbine crossed the climbing hands and the saddle | The weapon remained parented to the right palm while the transition animation moved that hand to the saddle. | All three weapons move to the existing back socket during authoritative mount/dismount, with extra clearance for the soldier's pack. The hand socket resumes at the endpoint. See [equipment binding](../../crates/tbg-world-client/src/game/riders/equip.rs). Original [close views](media/roster-motion/grip-and-entry-before.webp). |
| Support palm fell below the Carabina fore-end | The two-bone IK chain targeted the wrist origin, proximal to the modeled palm. The active-chain counter measured execution only. | The solver now uses the human `grip_left` socket as its end effector. The replay records the distance from the actual palm to the weapon target in millimetres for the local hunter. See [hand IK](../../crates/tbg-world-client/src/game/ik/hand_ik.rs). |
| Rear aiming views concealed grip and barrel | The camera followed the mount's facing while the upper body aimed at a different heading. | The replay uses a support-hand-side camera relative to the selected target for held-weapon inspection. Transition frames retain the original side view. |
| Final file missing despite an empty `missing_captures` array | The replay queued the GPU readback before exiting. | The tour waits for pending screenshot entities at completion in [the tour controller](../../crates/tbg-world-client/src/game/tour.rs). The pre-fix exit status alone overcounted the files saved. |

### Coverage limits

The first run used the pre-vegetation renderer with the published character models. All 93 `action_seq` values were zero. Shooting, reload recoil, `DualAttack`, remote interpolation, death, evolution, foot lock under repeated stops, Windows, WebGL2, and transitioning with Besta/Bacamarte require separate evidence. An angle can conceal a joint on the far side of a mount. The original local review cannot establish zero clipping throughout a clip.

The capture metrics report 1,646 frames, 46.78 ms mean frame time and 13.75 FPS at the first percentile during recording. Readback of up to 93 Full HD PNGs and short pose holds were active. Gameplay performance belongs to the dedicated profiling run.

## Studio and asset checks

The [headless Blender fit script](../../tools/assets/previews/roster_fit.py) rendered 27 distinct seated combinations using the published assets. The three studio sheets at `/tmp/tbg-roster-fit/{raptor_forest,carnotaurus_forest,ankylosaurus_moss}.jpg` show all three carried weapons in profile. The native game supplies procedural hand, leg and aim corrections used by the runtime section above.

| Appearance | LOD0 triangles | LOD1 triangles | Combined GLB bytes | Rig |
| --- | ---: | ---: | ---: | --- |
| Explorer | 4,698 | 1,972 | 4,086,508 | 16 clips, 9 sockets |
| Soldier | 4,700 | 1,972 | 3,961,584 | 16 clips, 9 sockets |
| Adventurer | 4,700 | 1,972 | 3,925,632 | 16 clips, 9 sockets |

`python3 tools/assets/cli.py validate --all` passed all 58 recipes with zero findings. `python3 tools/assets/cli.py registry --check` passed registry revision 226, covering 58 entries. The saved command results are `/tmp/tbg-roster-qa/validate-all.json` and `/tmp/tbg-roster-qa/registry-check.json`. These results check file structure, rig, clips, sockets and budgets. Registry visual approval remains pending.

## Desktop selector, atlas and field landmarks

A separate Phase A Linux client used XTEST input on a private Xvfb display and a disposable loopback server. Both window geometries were measured using `xwininfo`. The 23 original window PNGs are in `/tmp/tbg-roster-qa/ui/`. Keyboard J opened the roster. Mouse presses on a portrait, pose tab and confirmation changed the displayed model and equipped the chosen appearance. The private preferences file subsequently contained `relic_scout`, `EnUs` and `Medium`.

| Case | Inspected result | Evidence |
| --- | --- | --- |
| Portuguese, 1920 × 1080 | Explorer on foot, Soldier on a raptor and Adventurer on foot. Portraits, name, description and pose controls fit inside the panel. | [Explorer](media/roster-motion/pt-1080-explorer-foot.webp), `pt-1080-soldier-mounted.png`, `pt-1080-adventurer-foot.png` |
| Portuguese, 1280 × 720 | Adventurer on foot, then mounted after a mouse press. The confirmation closed the panel and the selected Adventurer appeared on the live mount. | [Mounted preview](media/roster-motion/pt-720-adventurer-mounted.webp), `pt-720-adventurer-foot.png`, `pt-720-equipped.png` |
| English, 1280 × 720 | Changed language by clicking English in Settings. Mounted Adventurer and Explorer on foot displayed English names, descriptions and buttons. | `en-720-adventurer-mounted.png`, `en-720-explorer-foot.png` |
| English, 1920 × 1080 | Resized the native game window with the panel open. The centered panel kept the Explorer preview and subsequently showed Soldier mounted. | [Soldier](media/roster-motion/en-1080-soldier-mounted.webp), `en-1080-explorer-foot.png` |
| Vegetation setting, 1280 × 720 | Mouse clicks cycled the setting through Alta, Ultra and Medium. The selected locale and value survived subsequent overlay changes. | [English Medium](media/roster-motion/en-720-settings-medium.webp), `pt-720-settings-high.png`, `pt-720-settings-ultra.png`, `en-720-settings-ultra.png` |
| Atlas, 1920 × 1080 | Outpost shield and mint safe area appeared. Clicking Forest Gate drew a world route and the live character reached Outer Forest. Its atlas showed the contrasting hatched PvP field, four habitat labels and Outpost Passage. | [World route](media/roster-motion/en-1080-hud-route.webp), [forest](media/roster-motion/en-1080-forest-atlas.webp), [selected roost](media/roster-motion/en-1080-roost-route.webp), `en-1080-atlas.png` |
| Dressed regions, 1920 × 1080 | The Adventurer passed fossil ribs, weathered rocks, exposed roots and ground cover in Outer Forest. Upon returning to Outpost, the stone hearth and lashed trail post stood together beside the plaza. | [Forest floor and fossil](media/roster-motion/en-1080-gate.webp), [hearth](media/roster-motion/en-1080-plaza-hearth.webp) |

The shipped UI font rendered the return-arrow symbol as a missing-glyph square on the confirmation button. Commit `34c58655` spells out `[Enter]` in both languages and shortens the old audio-only Settings heading. The images in this section record the earlier labels. The roost route screenshot shows the selected destination and route. A close runtime view of the footprint marks, continuous wind motion, PvP combat and the unobserved Windows/Web targets require separate captures.

## Integrated C replay after the grip and stow corrections

The integrated C client and server repeated the matrix in a private 1920 × 1080 Linux Vulkan session. The replay produced 93 distinct Full HD PNGs and 93 matching telemetry rows between ticks 204 and 1638. The files and `rider-matrix.ndjson` are in `/tmp/tbg-roster-qa/final/`. All 93 images were inspected again. [Raptor sheet](media/roster-motion/starter-mount-corrected.webp), [Carnotaurus sheet](media/roster-motion/carnotaurus-forest-corrected.webp), [Ankylosaurus sheet](media/roster-motion/ankylosaurus-moss-corrected.webp).

| Case | Count | Observed result |
| --- | ---: | --- |
| Seated weapon fit | 27 | The support palm reached the foregrip with a median socket-center error of 0.203 mm and maximum 17.687 mm. The two largest residuals were Explorer/Carabina on Raptor and Carnotaurus. Front views show the weapon between the hands. Far-side geometry remains partially occluded in some poses. |
| On-foot weapon fit | 27 | All three weapons appeared on all three characters beside each parked mount. Median palm error was 0.001 mm and maximum 0.162 mm. The parked Carnotaurus occludes portions of the body in the new support-hand view. The earlier reverse angle supplements these frames. |
| Climbing and dismounting with Carabina | 36 | In all nine body/family combinations, the Carabina lay diagonally on the rider's back through both recorded samples of each transition. The shoulder and saddle grips remained visually separate from the weapon. All 36 recorded one active hand and one active leg. No weapon grip error applies while the hand follows the saddle. |
| Restart and reverse | 2 | The rider stayed seated with the weapon attached. These two stills show positions at selected times. Continuous foot slip and multiplayer interpolation require motion evidence. |
| Final stop | 1 | The file was successfully written. Inspection revealed an empty saddle in this final image although the preceding telemetry had a rider. The harness restored the prior appearance in the frame it queued readback. Commit `ffc24d62` defers restoration until the readback is complete and adds a final-family replay via `TBG_TOUR_RIDER_AUDIT=tail`. |

The separate full Outpost/Forest tour also wrote all 19 requested frames. In frames 15–19, the capybara lagoon, wet toxodon pasture, predator fossil clearing, stratified rock nest, clutch of eggs and a staggered three-toed trackway were identifiable. [Habitat views](media/roster-motion/habitats-d3.webp), [trackway crop](media/roster-motion/roost-trackway.webp). Originals are in `/tmp/tbg-roster-qa/scenery/`. These stills confirm foliage placement and the new props. They do not measure wind period or temporal continuity.

### Final-frame and UI retest

The final executable containing `ffc24d62` repeated the Adventurer/Ankylosaurus sequence at 1920 × 1080. All 13 requested frames have a matching PNG and telemetry row in `/tmp/tbg-roster-qa/tail/`. Inspection shows the Adventurer still seated in the last stopped frame, with the Carabina equipped and both feet at the saddle. The final pose reported two active leg chains, one active hand chain and a 5.40 mm palm residual. [Corrected final stop](media/roster-motion/ankylosaurus-final-stop.webp).

The same disposable fixture also opened both Portuguese panels at 1280 × 720. The confirmation now displays `Escolher [Enter]` with all characters visible, and `CONFIGURAÇÕES` heads the panel containing the vegetation setting. [Confirmation](media/roster-motion/pt-720-final-enter.webp), [settings](media/roster-motion/pt-720-final-settings.webp).
