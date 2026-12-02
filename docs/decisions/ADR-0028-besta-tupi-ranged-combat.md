# ADR-0028 — Starter Ranged Weapon (Besta Tupi) and Authoritative Ranged Combat

**Status** — Accepted (owner request of 2026-12-01). Numeric values are
**Proposed** and live in the catalog; balance evidence is pending.

The owner asked for TBG Origins' first starter weapon: the **Besta Tupi**, a
light reinforced wooden carbine-crossbow with Tupi geometric stock carvings,
stitched leather wraps, carved bone buttplate and bow tips, forged iron
receiver/broadhead and braided plant-fiber cordage, usable both mounted and on
foot with full aim, shoot and reload animations, dynamic target tracking, and
visible bolt flight.

## Decision

1. **Authoritative ranged shots.** A new `ShootTarget { entity_id, entity_generation }`
   client intent resolves on the server in the same FIFO combat order as
   `AttackTarget` (melee). Unlike melee (mounted contact strike only, ADR-0027),
   the **Besta Tupi** fires while **both mounted and on foot**, and is rejected
   while climbing (`Mounting`/`Dismounting`), defeated, passage-fenced or on
   cooldown.
2. **Range and line of sight.** Ranged reach is measured edge-to-edge
   (`weapon.range_cm + actor_extent + target_extent`) with `clear_attack_line`:
   solid obstacles (trees, boulders) block bolts, while water does not
   (C012-I01). Against the single-encounter creature, the shooter must still
   stand inside the encounter habitat so the creature can pursue.
3. **Recoil and reload broadcast.** An accepted shot deals `weapon.damage_hp`
   (8 HP), advances `next_attack` by `weapon.cooldown_ticks` (28 ticks = 1.40 s),
   and broadcasts two consecutive visible row actions:
   - `EntityAction::Shoot` (wire code `6`) for `cooldown_ticks - reload_ticks`
     (10 ticks = 0.50 s) during bolt release and recoil;
   - `EntityAction::Reload` (wire code `7`) for the remaining `reload_ticks`
     (18 ticks = 0.90 s) until the weapon is ready again.
4. **Content (catalog revision 5).** `content/mounts/starter-mount.json` adds a
   validated `weapon` block (`id: "besta-tupi"`, `range_cm: 1200`,
   `damage_hp: 8`, `cooldown_ticks: 28`, `reload_ticks: 18`). Existing public
   ordinals 1..=9 remain unchanged.
5. **Wire 1.6 (C007).** Adds intent kind `0x06 ShootTarget` (`entity_id`,
   `entity_generation`, nonzero) and entity row actions `6` (shoot) and `7`
   (reload); `8` and above are `InvalidAction`. Minor version advances to `6`.
6. **Presentation and controls (C022, ART-006/007/008).**
   - `besta_tupi` (`equipment_crossbow_v1`, 512 tris, 362 KiB) attaches to
     `socket_weapon_right` on every `human_base` (both seated on mounts and on
     foot).
   - `humanoid_v1` gains six clips: `Aim`, `Shoot`, `Reload` (on foot, upper-body
     layered over walk/run/idle via `HUMAN_LEGS` mask) and `RideAim`,
     `RideShoot`, `RideReload` (mounted in seat space).
   - Post-animation upper-body spine tracking (`aim_upper_body`) smoothly points
     the hunter's torso, arms, head and Besta Tupi toward the live target's
     world position (yaw and pitch) while keeping legs/saddle grounded.
   - Every local or remote shot spawns a shared-mesh flying bolt projectile at
     26 m/s with an impact burst on arrival.
   - Left-click / `Tab` targets and engages at Besta Tupi range; `Space` shoots
     Besta Tupi (mounted or on foot); `E` performs the mounted raptor bite.

## Consequences

- Wire 1.5 clients cannot join; client, bots and server ship together, and the
  catalog revision 5 digest requires matching content on both peers.
- Contract tests updated with this decision: `p06_content_contract` (revision 5),
  protocol `v1_6.hex` fixtures and version/unknown-code probes (`p06`, `p09`,
  `p10`, `adr0024`, `adr0025`, `adr0027`). New: `adr0028_ranged_contract` and
  `adr0028_wire_contract`.

### Projectile contact and defeat presentation

The snapshot points to the accepted ranged action's original target and weapon while Shoot or DualAttack is visible. Target selection and loadout input can advance while the snapshot presents that action. An encounter defeat briefly projects the defeated lifetime inside the existing AOI budget. The simulation still removes it at the established tick.

The client reads the accepted shot from the newest snapshot before running avatar presentation. Projectile launch uses the interpolated muzzle pose when it becomes available. Hit and Death animation wait for the visual contact deadline for that lifetime. Eligibility, health, collision, rewards and respawn still use the authoritative view.
