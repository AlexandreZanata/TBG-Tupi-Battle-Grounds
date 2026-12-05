# Character Creator

**Status** — Proposed with [ADR-0047](../decisions/ADR-0047-living-identity.md). Not deployed.

**Scope** — How a player shapes their explorer before first entering the world, how existing
explorers get one customization, and what the look does and does not change. Recipe bytes are in
ADR-0047. Published files are in
[ART-016](../assets/contracts/ART-016-parametric-human.md). The onboarding sequence is in
[ONBOARDING.md](ONBOARDING.md).

## When it appears

- **New explorer.** The creator is the first onboarding step, before the starter mount and weapon.
  The look is confirmed with the rest of onboarding in one authoritative request. The server stores
  the recipe once, with the starter kit, in the same transaction.
- **Existing explorer (legacy, one time).** A character created before the creator keeps its
  original human (`human_base`, `frontier_soldier` or `relic_scout`) until its owner customizes it
  once. That customization only stores a recipe:
  - no kit is granted again;
  - no genetics are rerolled;
  - inventory, XP, Tupi Coins, mounts and weapons are untouched.

  A second attempt is refused.
- **Later changes.** Body and face are permanent. Only the features listed under `groomable` in
  `content/appearance/catalog.json` (hair style and colour, beard, brows and paint) are meant to
  change later, at a future barber. No barber exists yet, and the server refuses every other change.

## Pages

| Page | Controls |
|---|---|
| Body | Frame (masculine/feminine), height 1.50–2.00 m, mass, body fat, muscle, shoulders, chest, belly, waist, hips, arms, legs, neck, leg proportion |
| Face | Face shape (12), then width, height, jaw, chin, cheekbones, nose length, width and projection, eye height, spacing and opening, brow height, lips, mouth width, ear size and shape, neutral expression, apparent age; eye colour (10) |
| Hair | Hair style (24: shaved to long, straight, wavy, curly, coily, braids, locs, buns, tails), hair colour (12), beard and moustache (12, first is none), brows (8). No style is limited by frame. |
| Skin | Skin tone (16), freckles, wrinkles, scar (12 plus none) |
| Identity | Starting presets (6), face and body paint (16 plus none), tattoos and adornments (12 plus none), Randomize, Restore |
| Confirm | Summary, permanence notice, continue to the starter mount |

**Slider rules:**

- Every slider runs 0–100 with 50 neutral.
- Face sliders are offsets from the chosen face shape.
- Mass, fat and muscle share one budget, and fat and belly another, so extremes combine into
  plausible bodies instead of caricatures.

## Preview

- The launcher stage shows the draft on the real game model under neutral studio light, playing
  its idle clip.
- Dragging turns the model. The wheel zooms. Front, side, back, face and full-body buttons frame it.
- Compare toggles between the draft and a saved snapshot. Restore returns to the chosen preset.
- Undo and redo arrows (and Ctrl+Z, Ctrl+Y) step back and forth through up to 64 earlier looks.
  A choice is one step; one slider's drag or run of presses is one step. Edits re-pose the model
  in place, so it keeps its idle pose while the look changes.
  Randomize draws a plausible look that clusters near neutral.
- Every value shown comes from the shipped catalog. The preview never writes anything to the
  server until the player confirms.

## Fairness

A look never changes gameplay (ADR-0047 §7). The following come from content and are identical
for every human, whatever their look:

- collider, hitbox and combat reach;
- speed, health and damage;
- mount fit.

**Presentation adapts to the body:**

- seat height in the saddle;
- weapon carry and clearance;
- camera eye height, which follows the head joint;
- stride length, so feet do not slide.

The server never reads a look for any rule.

## Starting presets

The six presets set every field of the recipe.

- **Explorer, Soldier and Adventurer** reproduce the three legacy humans' builds and colours. A
  legacy explorer who customizes starts from the preset of their current look.
- **River Elder, Hauler and Tracker** widen the starting range: an older face, a heavy build and a
  lean build.

All presets and motifs are original Origins designs. None reproduces a real people's sacred or
identifying pattern (ART-016-I05).
