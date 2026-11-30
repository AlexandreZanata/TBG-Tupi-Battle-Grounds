# ADR-0021 — Offline raptor gameplay prototype

**Status** — Accepted for the owner-authorized local prototype.

## Decision

Add a separate client entry point for one raptor and a training totem.
Both desktop launch paths instantiate one shared presentation and checked
forest layout. The prototype uses the same fixed-step integer motion as
the online client with an offline collision sweep. It opens no WebSocket
or database. It records practice hits in memory and takes attack range and
cooldown from the checked contact-strike definition.

Use the existing forest raptor recipe and registry ID. Add the rig and
clips to the pilot while retaining its authored rest mesh and material.
The locomotion clip is in place. The prototype's initial walk speed is
1.4 m/s to match the authored stride. The collider uses the existing
40 cm half extent. The animator requests registry states and only
draws visual feedback for a practice hit that the rules already accepted.

Use one elevated follow camera with the three proposed presets. The
original forest uses an ochre approach, native-inspired forms, a bright
training clearing and framed vegetation. Dino Storm's elevated 3D
exploration and readable targets informed the composition.
[Official visual reference](https://dinostorm.com/en/media/)

## Scope

The mode validates input, locomotion, camera, scene readability and the
bite. It has no authority over the online character or economy. Keep the
preview contract's separate desktop evidence and record any target gaps.
