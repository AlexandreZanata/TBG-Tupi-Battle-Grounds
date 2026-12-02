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
