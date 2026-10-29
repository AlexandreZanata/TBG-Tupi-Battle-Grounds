# P18 — All characters: final art, animation, effects, and performance

> Replaces the eight per-character phases P22–P29 (merged here on
> 2026-10-29) and adds the two P16-B units, Nester (with its Beetling
> summon) and Rampart. The number P18 previously named the archived
> cosmetic Stronghold styles (D-31); that plan stays in git history only.

**Depends on:** P16 (class animation sets) reviewed.
**Branch:** `phase/p18-characters`.
**Difficulty:** high (art and animation quality), repetitive by design:
the same procedure runs once per character.

## Goal

Bring every unit to final medieval quality in all five forms — base, A1,
A2, B1, B2 — with professional animation, effects, and sounds, readable on
a phone at arm's length, inside the budgets, and consistent as **one
family**. Characters are finished one at a time in the order below; the
Archer is the reference, so it goes first and its lineup is used by every
later character.

## Read first (only these)

- `AGENTS.md`
- `docs/ART-DIRECTION.md` §2–§5, §8 (the character refinement procedure),
  §9 (budgets)
- `docs/GAME-DESIGN.md` §5 (stats and Evolution trees; **read values from
  there, never from this file**) and D-28/D-30 (draw calls and triangles
  are measured, not capped)
- The reports of characters already finished in this phase (lineup and
  lessons)
- Client: `src/art/roster/` and its faction folders, `src/art/roster/large`
  (visual-only large body plan, D-32), `src/art/clips/`,
  `src/art/controller.rs`, `src/vfx/`, `src/audio.rs`, `src/gallery.rs`, the
  D-29 portrait tool

## Do NOT

- Change any simulation value, event, or timing; card text comes from
  `tbg-core` content.
- Work on two characters at once, or touch another character's files
  (except the shared lineup gallery list and the audio list).
- Add textures (vertex colors only, ART-DIRECTION §2) or a new asset
  pipeline.
- Rename forms here: P17-A proposes renaming three unit forms whose names
  collide with Stronghold names (Shieldbearer A2 "Fortress", Ogre Archer
  A2 "Artillery", Rampart A1 "Bastion"); apply only what the owner
  approves there (P17-A O-1).

## Procedure for every character (one sub-phase each)

Run ART-DIRECTION §8 exactly, in this order, and commit after each step
(`feat(p18): <unit> — <step>`):

1. **Brief and silhouette** (§8 steps 1–2): silhouette row at 64 px height.
2. **Model, five forms** (§8 step 3) from the form table below; team color
   on the tabard/banner/pennant slot; remove the unit's old 12-joint spec and
   its adapter entry once the new forms are in.
3. **Animation** (§8 step 4) with the character's archetype clip set from
   P16 and its signature below; timing table in the report (clip, duration,
   key times, event time). Event times must match ART-DIRECTION §4 and the
   simulation (controller tests stay green).
4. **Effects and sound** as listed below; reuse `vfx.rs` pools and the
   existing status visuals (P21 is archived — no new effects kit).
5. **Portrait and card:** re-render the Shop portrait with the D-29 tool;
   check the card at Shop size on desktop and phone.
6. **Lineup** (`?gallery=lineup`): the five forms next to every finished
   character; screenshot in the report.
7. **Performance** (§8 step 7): `?stress=30` of this unit on the Low tier,
   mid-range phone ≥ 30 FPS; triangles per form and draw calls recorded
   (D-28, D-30: measured, not capped; the old 1 500 / 3 000 triangles per
   form for normal / large units are reference targets).
8. **Validation and owner approval** (§8 step 8): contact sheet, lineup,
   and an in-match screenshot in `docs/media/units/<unit>/`; the owner
   approves before the next character starts.

## Characters (in order)

### 1. Archer (`Archer`) — Humans / Ranged / Humanoid body plan

The reference character (style lock from P15). A hooded longbowman: linen tunic, leather bracer and quiver, a longbow taller than he is, team-color tabard and fletching. Calm, precise, economical motion.

| Form | Adds |
|------|------|
| Base | style-lock model from P15 (re-check against the final kit) |
| A1 Longbow | longer yew bow with grip wrap; feathered cap |
| A2 Marksman | recurve longbow, half-cape, eye-glint on release; gold accent |
| B1 Volley | second quiver on the hip, shorter faster draw |
| B2 Arrow Rain | twin quivers, fire-arrow glow on the nocked arrow; gold accent |

**Animation.** Archetype set **Ranged**. Signature: a nock-and-check idle every 4–6 s; Volley/Arrow Rain use a snappier draw (anchor shortened to 20 ms); Marksman holds the anchor longer (release still at 180 ms by compressing the draw).
**Effects and sound.** Arrow projectile with team fletching; Arrow Rain arrows arc high and land as a splash ring; Marksman arrows leave a faint trail. Sounds: bow twang variants; Marksman: heavier twang.
**Files.** `src/art/roster/humans/` (create the unit's file if missing); media in `docs/media/units/archer/`.

### 2. Shieldbearer (`Shieldbearer`) — Humans / Tank / Humanoid body plan

A knight-at-arms behind a tall kite shield with the team's heraldry, flanged mace, open-faced helm, mail and a surcoat. Steady, grounded, protective.

| Form | Adds |
|------|------|
| Base | kite shield (team heraldry), flanged mace, mail, open helm |
| A1 Bulwark | tower shield with iron rim, plate pauldrons |
| A2 Fortress | full plate, great helm with crest, shield spikes; gold accent |
| B1 Vanguard | spear instead of mace, lighter round shield, faster stance |
| B2 Champion | long spear, pauldrons, back banner on the `Back` spring; gold accent |

**Animation.** Archetype set **Tank**. Signature: shield-raise block flinch when hit from the front; Fortress hits stamp a small ground crack (slow on hit); Champion's attack B is a wide spear sweep matching its splash 1.0.
**Effects and sound.** Metal sparks on mace hits; Fortress slow shows the spectral chains (existing status visuals; P21 is archived); Champion sweep shows the exact splash ring. Sounds: shield bash, mace hit variants, armor clank on footsteps (quiet).
**Files.** `src/art/roster/humans/` (create the unit's file if missing); media in `docs/media/units/shieldbearer/`.

### 3. Ogre Archer (`SiegeWalker`) — Machines / Ranged / Large body plan

A hulking ogre (tusks, green-grey skin, leather straps, iron and brass plates) carrying a geared great-bow — an arbalest with a crank, brass gears, and iron limbs — bigger than a man. The Ironworks hired muscle: slow, heavy, devastating.

| Form | Adds |
|------|------|
| Base | ogre, geared great-bow, bolt rack on the back, team-color loincloth and back banner |
| A1 Longshot | longer bow limbs, a brass sighting ring |
| A2 Artillery | double-limb arbalest, iron helm with plume; forge-glow accent |
| B1 Shrapnel | barbed bolts in the rack, spiked shoulder plate |
| B2 Concussion | hammer-head bolts, stone ammunition bag, heavier crank; forge-glow accent |

**Animation.** Archetype set **Ranged** on the **Large** plan. Signature: between shots (2.5 s interval) it plays a whole-body crank-reload loop, so on `AttackStart` only the final heave-draw plays and the release lands at 180 ms; then a recoil half-step back. Ground thud on footsteps.
**Effects and sound.** Heavy bolt projectile with spin and dust trail, arcing; impact = splash ring of radius 1.5 (exact, from content), dust and splinters; Concussion root shows roots/chains with the existing root visual (P21 is archived). Sounds: heavy bolt release, crank ratchet, ogre grunt (low volume), Large footstep thud.
**Files.** `src/art/roster/machines/` (create the unit's file if missing); media in `docs/media/units/siegewalker/`.

### 4. Bone Brute (`BoneBrute`) — Undead / Tank / Large body plan

A hunched giant skeleton in rusted armor plates, ribcage open, soul-fire in the eyes, dragging a huge cleaver. Menacing but readable, never gory.

| Form | Adds |
|------|------|
| Base | giant skeleton, rusted cleaver, shoulder plate, tattered violet cloth |
| A1 Ossified | bone plates grown over the ribs |
| A2 Bone Wall | shield of fused skulls, crown of horns; soul-fire accent |
| B1 Butcher | bigger cleaver, chains on the arm |
| B2 Reaper | scythe replacing the cleaver, hood; soul-fire accent |

**Animation.** Archetype set **Tank** on the **Large** plan. Signature: overhead cleaver slam with ground impact; Reaper attack B is a scythe arc matching splash 1.2; death = collapses into a bone pile that sinks into the ground over 1 s.
**Effects and sound.** Bone chips and dust on hits; Bone Wall slow chains; Reaper splash ring (exact). Sounds: bone crack, heavy cleaver hit, Large footstep thud.
**Files.** `src/art/roster/undead/` (create the unit's file if missing); media in `docs/media/units/bonebrute/`.

### 5. Hexer (`Hexer`) — Undead / Control / Humanoid body plan

A gaunt hooded necromancer with a skull-topped staff and floating soul-fire motes; violet robes, bone charms. Slow, deliberate, eerie gestures.

| Form | Adds |
|------|------|
| Base | hood, violet robe, skull staff, two soul-fire motes |
| A1 Withering | longer crooked staff, bone necklace |
| A2 Doom | horned crown, staff skull glowing; soul-fire accent |
| B1 Plague | censer hanging from the staff, green mist |
| B2 Pestilence | bigger censer, mist cloak, three motes; soul-fire accent |

**Animation.** Archetype set **Control**. Signature: motes orbit the staff while idle and gather on cast; release at 220 ms.
**Effects and sound.** Hex orb projectile (curving, soul-fire glow); slow = spectral chains at the target's feet for the status duration; Plague/Pestilence splash = green mist ring (exact radius). Sounds: hex whisper on cast, soft impact hiss.
**Files.** `src/art/roster/undead/` (create the unit's file if missing); media in `docs/media/units/hexer/`.

### 6. Sawknight (`Sawbot`) — Machines / DPS / Humanoid body plan

A clockwork knight: riveted iron shell, brass gears at the joints, a furnace glow in the chest grille, one arm ending in a circular saw blade that spins. Fast and twitchy.

| Form | Adds |
|------|------|
| Base | iron shell, saw-blade arm, chest grille glow, team-color pennant on the back |
| A1 Overclock | exhaust vents on the back puffing steam |
| A2 Shredder | second saw on the other arm, bigger furnace glow; forge accent |
| B1 Plating | riveted extra plates, shoulder guard |
| B2 Juggernaut | tower helm, plate skirt, larger blade; forge accent |

**Animation.** Archetype set **DPS**. Signature: the saw joint spins continuously (idle slow, attack fast, ramp 0.2 s); dash-in on attack A; Juggernaut attack B is a spinning sweep matching splash 0.8.
**Effects and sound.** Sparks on every saw hit; steam puffs from vents (Overclock+); Juggernaut splash ring (exact). Sounds: saw whir loop (attack speeds it up), saw hit, gear clicks on footsteps.
**Files.** `src/art/roster/machines/` (create the unit's file if missing); media in `docs/media/units/sawbot/`.

### 7. Bloomkeeper (`Bloomkeeper`) — Plants / Support / Humanoid body plan

A druid in a leaf cloak with a flowering staff and a crown of small blossoms; bark-skinned hands. Gentle, flowing motion.

| Form | Adds |
|------|------|
| Base | leaf cloak (Back spring), flowering staff, blossom crown |
| A1 Blossom | larger blooms on the staff, petal shoulder |
| A2 Grove | blooming antler-crown, petal aura; bloom accent |
| B1 Bramble | thorn armor pieces, gains a briar whip (attacks) |
| B2 Thornwarden | full thorn armor, briar whip with roots; amber accent |

**Animation.** Archetype set **Support** (heal) and, for Bramble/Thornwarden, an added short whip attack (Control-style release at 220 ms). Signature: petals drift off the cloak while walking.
**Effects and sound.** Petal stream to the healed ally + heal glow; Grove heal splash = flower ring (exact radius); Thornwarden root = roots wrapping (existing status visuals; P21 is archived). Sounds: bloom chime on heal, whip crack for Bramble line.
**Files.** `src/art/roster/plants/` (create the unit's file if missing); media in `docs/media/units/bloomkeeper/`.

### 8. Rootcaller (`Rootcaller`) — Plants / Control / Humanoid body plan

A small treant shaman: bark body, moss beard, glowing amber eyes, long root-claw hands. Knobbly, rooted, deliberate.

| Form | Adds |
|------|------|
| Base | bark body, moss beard, root-claw hands |
| A1 Deep Roots | longer claws, roots trailing from the feet |
| A2 Strangle | vine coils around the arms, amber eyes brighter; amber accent |
| B1 Spores | mushroom cap on the head |
| B2 Overgrowth | bigger cap with spore sacs, moss cloak; amber accent |

**Animation.** Archetype set **Control**. Signature: casts by plunging the claws into the ground (release at 220 ms) instead of thrusting a staff.
**Effects and sound.** Ground ripple projectile to the target, roots erupt and wrap (root status duration); Spores/Overgrowth splash = spore puff ring (exact radius). Sounds: roots rumble on cast, wood creak on footsteps.
**Files.** `src/art/roster/plants/` (create the unit's file if missing); media in `docs/media/units/rootcaller/`.
### 9. Nester (`Nester`) and its Beetling (`Beetling`) — Plants / Support / Humanoid body plan

A hive-druid in bark robes carrying a seed-pod nest on the back and a
staff of woven roots; Beetlings hatch from the nest (Hatch, BR-U08). The
Beetling is a small armored beetle with a team-colored shell; it takes its
Nester's tier and branch, so its looks follow the Nester's form.

| Form | Nester adds | Beetling adds |
|------|-------------|---------------|
| Base | bark robe, seed-pod nest (Back spring), root staff | team-color shell, short mandibles |
| A1 Brood | larger nest with more pods | — (more Beetlings, same look) |
| A2 Hive | honeycomb hive crown, amber glow; amber accent | faster wing flutter |
| B1 Venom | green venom sacs on the nest, thorned staff | green-tipped mandibles (slow on hit) |
| B2 Blight | darkened blighted bark, sickly glow; bloom accent | larger spiked shell (Blight +HP/+damage) |

**Animation.** Archetype set **Support** for the Nester (casts at 220 ms;
its small attack uses the Control-style release); signature: a pod splits
open on the nest when a Beetling hatches (on the simulation `Spawn` event
of the summon). Beetlings use a skittering six-leg walk and a quick bite.
**Effects and sound.** Hatch puff of pollen at the nest; Venom slow on
Beetling bites uses the existing slow visual; Beetlings vanish in a leaf
puff when their lifetime ends. Sounds: pod pop on hatch, chitter (low
volume, throttled for swarms).
**Readability.** Ten or more Beetlings must not hide the Nester or enemy
units: keep them small (≈ 0.45 of a humanoid's height) and low-detail.
**Files.** `src/art/roster/plants/`; media in `docs/media/units/nester/`.

### 10. Rampart (`Rampart`) — Machines / Tank / Large body plan

A clockwork wall-walker: a squat iron frame on heavy legs behind a riveted
tower shield bearing the team's heraldry, a short war hammer, brass gears
and a furnace glow. It forces nearby enemies to attack it (Guard, BR-U09),
so it must read as "the wall" at a glance.

| Form | Adds |
|------|------|
| Base | riveted tower shield (team heraldry), iron frame, war hammer, chest furnace |
| A1 Bastion | thicker shield with an iron frame and studs |
| A2 Citadel | shield grows into a crenellated mini-wall, slow chains on hit; forge accent |
| B1 Spiked | spikes across the shield face |
| B2 Siegebreaker | battering-ram head on the shield, wider sweep; forge accent |

**Animation.** Archetype set **Tank** on the **Large** plan. Signature:
plants the shield with a ground thud when it stops to fight; Siegebreaker's
attack B is a shield-ram sweep matching its splash 1.0.
**Effects and sound.** Guard readability: a faint team-colored shield
ring at its feet while at least one enemy in range is forced onto it;
sparks on hammer hits; Citadel slow uses the existing chains; Siegebreaker
shows the exact splash ring. Sounds: heavy clank, gear grind, shield thud.
**Files.** `src/art/roster/machines/` and `src/art/roster/large`; media in
`docs/media/units/rampart/`.

## Acceptance checklist (whole phase)

- [ ] All verification commands from `AGENTS.md` pass; `trunk build --release` passes
- [ ] Ten characters × five forms finished (plus the Beetling's forms), each
      owner-approved before the next started
- [ ] Event times match ART-DIRECTION §4 for every clip (controller tests green)
- [ ] Final lineup of all ten characters side by side, desktop and phone
- [ ] ≥ 30 FPS on a mid-range phone on Low with 30 mixed units
- [ ] Triangles and draw calls per form recorded in the report

## Reviewer checklist

- Readable at phone size in a busy match: side, unit, form, health.
- One family: same detail density, palette rules, and proportions as the
  Archer reference.
- No change outside the current character's files, the lineup list, the
  audio list, and portraits.

## Phase report

_One subsection per character: brief, timing table, triangle counts, FPS,
screenshots, owner approval, deviations._
