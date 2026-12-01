# ADR-0027 — Dismounting, walking on foot and mounting again

**Status** — Accepted (owner request of 2026-12-01). Numeric values are
**Proposed** and live in the catalog; balance evidence is pending.

The owner asked for a base human who rides the raptor with a saddle, climbs
onto it like a horse, walks on the ground and climbs down again, and chose
real gameplay over animation only (C011 had kept the preview character
always mounted, with dismounting planned beyond the foundation).

## Decision

1. **States.** A character is mounted, dismounting, on foot or mounting.
   The server owns the state; clients request a change with the new
   `Dismount` and `Mount` intents, which ride the movement queue in client
   order.
2. **Dismount.** Allowed while mounted and alive, outside a passage
   transfer, when the region has room for one more entity and the rider
   fits to the mount's left (else right, else behind). The character stays
   still for `dismount_ticks`; then the mount stays where it stood as a
   **parked mount** (its own entity, form and facing; never a target) and
   the rider lands `dismount_offset_cm` to the side, on foot.
3. **On foot.** The entity's public content is the **rider** definition,
   with its own step and footprint. A rider on foot cannot strike and does
   not use passages; animals may still attack it, and it keeps the
   character's HP and experience. Its Evolution form waits on the parked
   mount.
4. **Mount.** Allowed on foot within `mount_range_cm` (center to center) of
   the character's own parked mount. The character stays still for
   `mount_ticks`; then it rides again where the mount stood, with the
   mount's form, and the parked entity goes away.
5. **Endings.** A respawn always ends mounted, with the form its
   experience reaches, and removes a parked mount; a character that leaves
   the region takes its parked mount with it. The riding state is not
   persisted: a character restored from storage is mounted.
6. **Content** (catalog revision 4). The mount definition carries a `rider`
   block, which is public definition 9 (after every earlier ordinal):
   step 11 cm per tick (2.2 m/s), footprint half extent 22 cm, mount range
   300 cm, mount 28 ticks (1.4 s), dismount 22 ticks (1.1 s), landing
   85 cm to the side. The offset must clear the largest form plus the
   rider; the range must reach the landing point.
7. **Wire 1.5** (C007). Intent kinds `Dismount` and `Mount` (no payload);
   row `action` 4 (mounting) and 5 (dismounting); row `life` 4 (parked).
8. **Presentation** (C022, AF06/AF07). The human base rides on a saddle at
   the raptor's `socket_saddle`/`socket_rider`; the climbs play the
   `mount` and `dismount` clips in seat space; on foot it plays idle, walk
   and run like any body. Pressing F dismounts, or walks back to the parked
   mount and mounts.

## Consequences

- Wire 1.4 clients cannot join; client, bots and server ship together, and
  the catalog change needs the operator rebind (the install script handles
  it).
- Contract tests changed with this decision: `p06_content_contract`
  (revision 4, ninth public ordinal `rider`), the 1.5 wire fixtures and
  version probes. New: `adr0027_riding_contract` and
  `adr0027_wire_contract`.
