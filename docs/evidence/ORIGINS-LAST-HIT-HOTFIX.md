# Last-hit projectile contact

The official Linux 0.4.0 artifact from `d446eb1d` reproduced the issue with the Tupi crossbow. The same private PostgreSQL fixture recorded a young capybara going from 12 HP to 4 HP and then to 0 HP. The lethal update arrived at tick 422 mounted and at tick 1032 on foot. Both captures used the public release executable on a private Vulkan display. The target's death animation began while the projectile was still in flight.

The authoritative row still changes at the combat tick. The visual reaction now uses the deadline from the actual muzzle-to-target flight. The accepted shot retains its original target generation and weapon in the snapshot even when the player immediately changes selection. Each volley has a center projectile that reaches that target. The encounter's corpse is visible briefly through the existing AOI rules while the simulation retires the entity immediately.

The focused checks exercise immediate damage and rewards, visible death and hit timing, target generation, and an encounter defeat followed by a new aim and weapon selection. Windows and Desktop Web visual verification are pending. [Desktop presentation contract](../ui/DESKTOP-UI-CONTRACT.md#projectile-contact-and-defeat)

## Linux regression

The native client and server ran on the RTX 4060 via Vulkan with a private X display and disposable PostgreSQL accounts. In each case the fixture captured the authoritative health changes for a single generation, then checked that the client logged the same generation at projectile arrival and at visible death. Both events carried the same Bevy frame time in each passing case.

| Slot | Weapon | Mounted HP | On-foot HP | Frame difference |
| --- | --- | --- | --- | --- |
| 0 | Tupi crossbow | 12 → 4 → 0 | 12 → 4 → 0 | 0 |
| 1 | Flintlock blunderbuss | 12 → 0 | 12 → 0 | 0 |
| 2 | Explorer carbine | 12 → 1 → 0 | 12 → 1 → 0 | 0 |
| 3 | Twin flintlock | 12 → 5 → 0 | 12 → 5 → 0 | 0 |
| 4 | Ipê longbow | 12 → 2 → 0 | 12 → 2 → 0 | 0 |
| 5 | Alpha Hunter musket | 12 → 0 | 12 → 0 | 0 |

A second player's native client observed the crossbow hit and the subsequent defeat. The final build also passed the two bow repetitions and a mounted `DualAttack` seen by a second player. The server marked that capybara defeated in a single combined action. The shooter moved between the preceding snapshot and the hit snapshot, from (−1451, 2121) to (−1479, 2115) cm. The observer started the death on the projectile's contact frame.

The final native client passed 64 library tests. The scoped core suites passed 3 ranged, 7 mount/loadout, and 2 combat scenarios. The ranged suite confirms that the forest encounter's corpse is visible while the real entity is already gone, that it ages out, and that an aim clear and weapon switch preserve the confirmed shot.

The final client also compiled for `wasm32-unknown-unknown`.

The complete 12-case matrix was repeated on the final source. The separately packaged GitHub Linux artifact reproduced the verified bow result on foot and mounted. In both official-package runs the target went 12 → 2 → 0 HP and the visual death started on the same frame as the arrow reached that target.
