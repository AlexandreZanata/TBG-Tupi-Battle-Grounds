# Last-hit projectile contact

The official Linux 0.4.0 artifact from `d446eb1d` reproduced the issue with the Tupi crossbow. The same private PostgreSQL fixture recorded a young capybara going from 12 HP to 4 HP and then to 0 HP. The lethal update arrived at tick 422 mounted and at tick 1032 on foot. Both captures used the public release executable on a private Vulkan display. The target's death animation began while the projectile was still in flight.

The authoritative row still changes at the combat tick. The visual reaction now uses the deadline from the actual muzzle-to-target flight. The accepted shot retains its original target generation and weapon in the snapshot even when the player immediately changes selection. Each volley has a center projectile that reaches that target. The encounter's corpse is visible briefly through the existing AOI rules while the simulation retires the entity immediately.

The focused checks exercise immediate damage and rewards, visible death and hit timing, target generation, and an encounter defeat followed by a new aim and weapon selection. Windows and Desktop Web visual verification are pending. [Desktop presentation contract](../ui/DESKTOP-UI-CONTRACT.md#projectile-contact-and-defeat)
