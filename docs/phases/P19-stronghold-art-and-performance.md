# P19 — Strategic Strongholds: final art, effects, and performance

> New phase (2026-10-29). The number P19 previously named the archived UI
> kit (D-31); that plan stays in git history only.

**Depends on:** P17-A merged (the four Stronghold kinds, their
`StrongholdEvolution` trees, and the first modular 3D kits). At the time of
writing P17-A is a plan on branch `phase/p17a-strategic-strongholds`.
P18 (characters) may run before or after this phase, never at the same
time on the same files (`src/vfx/`, `src/audio.rs`, `src/gallery.rs` are
shared: coordinate).
**Branch:** `phase/p19-stronghold-art`.
**Difficulty:** medium–high (art quality and frame time on phones).

## Goal

Bring the twenty Stronghold forms — Treasury, Bastion, **Artillery**, and
Command, each with its base and its A1, A2, B1, B2 evolution forms — from
P17-A's readable kits to final medieval quality, with firing animations,
evolution transitions, damage states, ability feedback, and sounds, while
**reducing** their rendering cost. A player must tell kind, branch, and tier
at a glance on a phone, in a busy match, without reading text.

Artillery goes first and is the **reference tower**: its finished forms set
detail density, proportions, and motion for the other three kinds, as the
Archer does for units.

## Read first (only these)

- `AGENTS.md`
- `docs/phases/P17A-strategic-strongholds.md` §5 (visual language, per-form
  table, construction, budgets, legibility tests) and its phase report
- `docs/GAME-DESIGN.md` — the P17-A Strategic Strongholds section (kinds,
  trees, BR-SK rules); read values there, never from this file
- `docs/ART-DIRECTION.md` §2, §3, §6, §9 and D-24, D-28, D-30
- Client: `src/arena/strongholds/` (from P17-A), `src/arena/mod.rs`
  (`painted`), `src/art/mesh.rs`, `src/art/palette.rs`, `src/vfx/`,
  `src/audio.rs`, `src/gallery.rs`, `src/sync/events.rs`

## Do NOT

- Change any gameplay value, event, timing, protocol field, or the
  simulation; visuals react to `StrongholdEvolved`, `AttackStart`, `Hit`,
  and view HP only.
- Break P17-A's readability rules (branch A widens, branch B raises or
  extends; tier bands and crown; kind silhouettes) or hide a
  kind-defining part.
- Add textures, a new asset pipeline, a dependency, or cosmetic styles.
- Make the Command aura band, tier bands, or team colors depend on the
  quality tier (D-24: tiers remove cost, never information).

## Steps (in order; commit after each)

### 1. Baseline
Measure on the P17-A HEAD: triangles per form (all 20), draw calls per
tower, mesh build time at match start, the frame time of an evolution
swap, FPS at 30 units with both towers at tier 2 (desktop 1920×1080,
phone 390×844, Low tier). Save `docs/media/p19/baseline.txt`.

### 2. Artillery — reference tower (five forms)
Refine the base and Heavy Cannon / Rapid Fire forms: barrel proportions
readable at phone size, turntable aiming at the current target, recoil
and muzzle flash on `AttackStart`, cannonball projectile, Grand Cannon
splash ring (exact radius), Rapid Fire drum/barrel spin synchronized with
the 17/14-tick intervals. Evolution transition: burst + scale pop + the
new parts assembling within 0.3 s. Sounds: cannon boom (Heavy: deeper),
ratchet (Rapid). Owner approves the reference before step 3.

### 3. Bastion (five forms)
Fortress walls and buttresses, Sentinel spire and mounted scorpion
(recoil per shot, range ring flash on a push). Heavier hit shake for
Fortress. Sounds: stone impact, scorpion twang.

### 4. Treasury (five forms)
Gilded dome, Armored Vault plates and annex, Royal Mint gears (continuous
slow turn), chimney glow, coin glint per Tithe Energy. Sounds: soft coin
chime (throttled), vault clank on evolution.

### 5. Command (five forms)
Great standard and banner cloth wave, War Banner braziers and crown,
Forward Banner masts and outward flags. Final aura band: team-colored,
readable on both lane colors, length exactly the aura radius, updated
only on `StrongholdEvolved`. Sounds: horn call on evolution.

### 6. Damage states and collapse
Keep the three hide-by-HP-ratio pieces of every form and add smoke and
falling stones at each threshold using pooled `vfx.rs` effects; a short
collapse (≤ 1.5 s) when a Stronghold is destroyed, before the result
screen. No extra meshes per state beyond the existing three pieces.

### 7. Performance pass
- One mesh cache per (kind, tier, branch, side) built lazily; both sides
  share meshes when they use the same kind (team color via a separate
  small part, not a second full mesh).
- Merge every static part of a form into its three pieces; animated parts
  ≤ 2 per tower; no per-frame allocation; animations frozen on Low.
- An evolution swap must not exceed one frame of work (no hitch > 16 ms on
  desktop, > 33 ms on the reference phone).
- Report before/after: triangles per form, draw calls per tower, memory
  for cached meshes, swap time, FPS (desktop and phone, 30 units, both
  towers at tier 2).

### 8. Legibility and portraits
Silhouette sheet of the 20 forms (flat dark) and game-camera captures at
1920×1080 and 390×844 for both sides; re-render the four kind portraits
used by the lobby selection dialog (P17-A step 9). Blind test (≥ 5 people,
phone at arm's length): kind ≥ 90 %, branch ≥ 80 %, tier ≥ 80 %.

### 9. Validation and owner approval
All verification commands; a two-browser match where both players
evolve different kinds to tier 2; owner approves the twenty forms.

## Acceptance checklist

- [ ] All verification commands from `AGENTS.md` pass; `trunk build --release` passes
- [ ] Twenty forms at final quality; Artillery approved as the reference first
- [ ] Firing, evolution, damage, and collapse visuals match simulation events
- [ ] Cost after ≤ baseline (draw calls per tower, swap time) with FPS ≥ 30
      on a mid-range phone on Low (30 units, both towers at tier 2)
- [ ] Blind legibility targets met; silhouette sheet and captures in
      `docs/media/p19/`
- [ ] Owner approval recorded

## Reviewer checklist

- The aura band, tier bands, and team colors survive the Low tier.
- No gameplay or protocol diff; only `src/arena/strongholds/`, shared
  `vfx`/`audio`/`gallery` lists, portraits, and docs changed.
- Kind and branch still distinguishable as silhouettes.

## Phase report

_Executor fills in: baseline and after tables, per-kind notes, timing of
animations against shot intervals, blind-test results, owner approval,
deviations._
