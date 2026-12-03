# City layout

The capital spans 88.5 × 103.5 m. In world centimeters its southwest and northeast coordinate extremes are X −5,350 to 3,500 and Z −5,150 to 5,200. The Forest Gate remains at the original eastern boundary. The public plaza, its six arrivals, the lodge, stable apron, vault counter, farming grounds and alternate farm entrances retain their positions. The western and southern fences now have explicit blockers just beyond the previous world boundary. [Region layout](../../content/regions/capital.json)

| District | Route from the plaza | Destinations |
| --- | --- | --- |
| Plaza | Arrive at one of six pads around the origin | Ancestral beacon, lodge, gate sign |
| Commerce | Follow the open western expansion plot. The southeast reserved plot houses the bank | Resource market, player market, bank |
| Crafts | Follow the north street past the lodge | Apothecary, forge, weaponsmith |
| Mounts | Take the northeast apron, then continue to the north street | Stable, mount artisan |
| Social | Follow the western boulevard or the southern assembly street | Clan hall, expedition center, museum, tavern |
| Agriculture | Enter the original fenced paddock from the north or east. Reach the farm annex around the east fence | Iara, Bento, Rosa, farm steward and future crop beds |
| Training | Follow the southeast road to the marked lanes | Training ground |
| Events | Enter the southern yard beside the benches and campfire | World event center |

The beacon occupies the old plaza hearth's solid area. Additional buildings and obstacles sit strictly outside the old 70 × 70 m domain. Any formerly legal character footprint therefore still fits at the same saved coordinates. All 16 service centers lie on protected walkable ground. The existing sanctuary and the combat rules at the eastern gate retain their boundaries. [Geometry regression](../../crates/tbg-world-core/tests/explorer_city.rs)

Building pivots, rotations and solid footprints belong to `structures`. A service's `marker_id` references the center and radius of the external counter. Its resident stands beside that center. New ground-floor service fronts face local +Z before the structure yaw is applied. The routes target these counters, leaving the interior solid. Gathering interactions at the farm continue to use the three moving workers’ authoritative positions. [Settlement definition](../../crates/tbg-world-core/src/content/settlement.rs)
