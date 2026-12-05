# ADR-0051: Grand Frontier Ranch district and exhibit contract

- **Status:** Proposed. Requested by the owner on 2026-12-05 (Living Economy, stage 2 of 3). Targeted core and client checks; nothing is deployed.
- **Date:** 2026-12-05
- **Extends:** ADR-0029 (settlement structures), ADR-0030 (Casa da Montaria stable mounts), ADR-0050 (productive establishments). Content revision 18 → 19. No wire, migration or server change.
- **Guides:** [`CITY-LAYOUT.md`](../city/CITY-LAYOUT.md), [`BUILDING-CATALOG.md`](../city/BUILDING-CATALOG.md), [`GAME-DESIGN.md`](../GAME-DESIGN.md#proposed--grand-frontier-ranch-adr-0051)

## Context

The owner asked for a physical expansion of Explorer City with a mount district and a large establishment, the *Grande Criatório da Fronteira*. It needed:

- pens per species, individual display slots, workers, living animals and map presence;
- every existing building, coordinate, spawn and saved position preserved;
- no fictitious shop: trade and breeding open in stage 3, and slots stay unbound from genetics and prices;
- no wild species without mount support offered as stock;
- no visual work on the server.

## Decision

1. **District.** The capital's bounds grow north from Z −5,150 to −9,350 cm and the new ground is one more safe zone. The avenue leaves the north street between the forge and the weaponsmith and passes a monumental gate (two 3 × 3 m towers, a 10 m passage) in a palisade line at Z −5,450.
   - Inside, a promenade (X −800..800) runs to a cross avenue (Z −7,850..−7,000) in front of the ranch hall, whose counter is Tainá's settlement service `grand_ranch`.
   - Its capabilities are all `coming_soon`: Exemplares, Comércio de montarias, Criação. A plot at the west edge is reserved for growth.
   - Every new solid lies north of the old boundary, where no character could stand, so old saves stay legal. No existing structure moved.
2. **Enclosures.** A new structure kind, `enclosure`, is a fenced yard whose footprint must be one of the region's authoritative obstacles. Players walk around pens, never into them.
   - Eight ship: raptor, carnotaurus and ankylosaurus exhibits (open); parasaurolophus and triceratops exhibits (prepared); a raptor training ring and recovery yard; a breeding reserve.
3. **Exhibit contract** (`RegionSource.ranch`, `content/ranch.rs`). Geometry and identity only.
   - A pen names its enclosure, family, purpose (exhibit, training, recovery, breeding) and status (open, prepared).
   - A slot has a stable id, a position and yaw, a wander area (roam), an inspection point and a plaque position and yaw.
   - A worker has a role (keeper, tamer, caretaker, veterinarian, breeder), a model and a closed route of stops with a task and a dwell time.
   - Slots carry no individual, genes or price. `ExhibitState` names the four commercial states (Occupied, Available, Sold, Awaiting restock); before commerce an open pen reports Occupied and a prepared one Awaiting restock.
4. **Validation rules** (catalog load refuses violations):
   - **RANCH-A1:** an open pen's family must have real mount support. The raptor is the starter family; others need a Casa da Montaria stable mount with the family prefix. Parasaurolophus and triceratops therefore stay prepared.
   - **RANCH-A2:** predator and herbivore pens keep at least 8 m between fences.
   - **RANCH-A3:** a slot sits ≥ 1.2 m and its roam ≥ 0.8 m inside the fence; slots of one pen keep the family's spacing (3–5 m); pens meet the family's minimum side (10–12 m).
   - **RANCH-A4:** every inspection point is outside the pen, walkable (45 cm), protected, within 8 m of its slot with a clear line of sight. Its plaque sits on the fence line within 3 m.
   - Workers stop in safe zones and every leg of the route is walkable at 25 cm.
5. **Presentation is client-only.**
   - The representative animals are Asset Factory mounts of the open families. The nearest 3/5/7/9 (Low/Medium/High/Ultra) within 60 m are drawn, with LODs by distance.
   - They wander deterministically inside their slot area, kept shrunk so head and tail clear the fence, and take the residents' breathing and gestures (`Living::on_display`). They watch a visitor at the fence and call through the ambient queue.
   - They have no server entity, so they cannot be attacked, pushed, captured, targeted or looted.
   - Workers follow their rounds on the server-tick clock, so clients agree on where they are. They borrow the farm workers' station gestures and carry their craft's gear, capped 2/3/5/5.
   - Inspection uses a 2.2 m viewing volume at each inspection point, apart from combat targeting. G opens a read-only card (species, pen, diet, slot id, state, note) with no purchase control.
   - Plaques are static props. The map draws pens as fenced yards with a dot per slot and a new `grand_ranch` glyph. Procedural ranch work sounds (hay fork, bucket, mallet) play near the hall.

## Consequences

- Content revision 19 must ship to server and client together (catalog digest). It collides with any other open change that also claims revision 19; whichever merges second renumbers.
- **Deploy pre-check.** `rebind-catalog` refuses a catalog that places a saved character inside a new obstacle. Every new obstacle lies north of the old Z −5,150 boundary, where no saved character can stand, so the usual check should find nothing.
- `MAX_STRUCTURES` rises from 64 to 96 (the capital now has 79).
- Stage 3 binds slots to real stock through `grand_ranch`'s capabilities, replacing `before_commerce`. Nothing in this contract needs to change for that.

## Reopen if

- Stage 3 needs per-slot stock that the slot id cannot key, or more than six slots per pen.
- A new mount family gains stable support: open its prepared pen (RANCH-A1 then allows it).
- Players report exhibits clipping through fences or workers walking through visitors often enough to matter.
