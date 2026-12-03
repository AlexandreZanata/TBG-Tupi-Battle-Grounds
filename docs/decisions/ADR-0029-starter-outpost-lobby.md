# ADR-0029: Explorer Outpost Starter Lobby & Declarative Settlement Architecture

- **Status:** Accepted (MVP)
- **Date:** 2026-12-01
- **Catalog revision:** 5 → 6

## Context

TBG Origins needed its first physical multiplayer settlement (`Explorer Outpost`)
in the `capital` region without rebuilding the backend or introducing separate
menus, loading screens, or instanced zones. Players needed a compact, lively
landing area with a recognizable landmark, a safe multi-point spawn plaza, a
beginner-friendly fenced hunting farm, and an immediate seamless exit into
`outer-forest`, while staying strictly lightweight and declarative so future
buildings, NPCs, shops, and stables can be added through content JSON alone.

## Decision

1. **Compact 70 × 70 m frontier settlement (`content/regions/capital.json`).**
   - Region bounds `[-3500..3500, -3500..3500]` cm (`70 × 70 m`).
   - Central safe spawn plaza centered at `(0, 0)` with `820 cm` radius and six
     server-validated `arrival` spawn pads (`capital-arrival` plus five ring
     pads). Newly created characters distribute deterministically across these
     six pads (`spawn_position_for(character_id)`), while returning characters
     always preserve their persistent PostgreSQL coordinates.
   - Two reserved `expansion_plots` in the NE and SE quadrants remain clear of
     dense clutter for future stables, shops, and NPC stations.
   - Seamless east passage (`forest-gate` at `x=[3050..3350], z=[-180..180]`)
     connects directly to `outer-forest` (`forest-arrival`).

2. **Declarative settlement schema in `tbg-world-core`.**
   - Optional float-free `plaza`, `structures` (up to 64 entries of
     `building | fence | gate | prop` in integer cm/deg/%), and
     `expansion_plots` (up to 8 rectangles) added to `RegionSource`.
   - Catalog validation guarantees every structure anchor sits inside an
     authoritative obstacle or outside region bounds, ensuring 1:1 collision
     correspondence and zero walkable solid props.
   - `world_layout.rs` places declarative assets via shared-mesh `StaticProps`
     instancing and omits procedural boulder/tree fills on structure-owned
     obstacles.

3. **Modular Blender 4.5 outpost kit (`tools/assets/generators/outpost_kit/`).**
   - Five validated single-material, single-primitive, MikkTSpace-tangent GLBs:
     `outpost_lodge_a` (Explorer Lodge, 8,200 tris, 1024 px color / 512 px normal
     & ORM), `outpost_fence_a` (980 tris), `outpost_gate_post_a` (776 tris),
     `outpost_crates_a` (932 tris), and `outpost_signpost_a` (496 tris).
   - Zero per-prop lights; reuses the single 2048 px shadow cascade and ACES
     lighting calibrated across Linux, Windows, and desktop WebGL2.

4. **Fenced starter hunting farm & juvenile capybaras.**
   - Southwest fenced paddock (`x=[-2740..-340], z=[840..2980]` cm) built from
     modular wooden fence obstacles with a `5.6 m` open north player entrance
     framed by paired gateposts.
   - Species `capybara-juvenile` (public ordinal `10`, appended after `rider` at
     `9` so existing ordinals `1..=9` never shift) reuses the existing `capybara`
     GLB, rig, materials, and animations at `0.70` presentation scale (`28 cm` vs
     wild `40 cm` footprint, `44 × 18 cm` body).
   - Experimental starter tuning (**Proposed** in `docs/GAME-DESIGN.md`): 6
     passive juvenile capybaras, `12 HP`, `8 XP`, `240`-tick respawn, `40`-tick
     spawn interval, zero mini-bosses (`elite` omitted), PvE allowed, PvP
     rejected, wild `outer-forest` capybaras untouched.
   - Territory `outpost-capybara-pen` (`habitat_half_extent_cm: 820`) keeps
     animals strictly ≥ 1.0 m inside the fence perimeter so startled capybaras
     never escape through the open player entrance.

5. **Minimap & HUD clarity.**
   - `MapSketch` paints buildings (warm thatch + dark timber border), fences,
     central plaza, dirt paths, farm meadow, passages, and green juvenile fauna
     dots. HUD displays `"Explorer Outpost"` and `"Young Capybara"`.

## Consequences

- Adding future outpost buildings, stalls, or NPC landmarks requires only new
  modular GLBs and declarative JSON entries in `content/regions/capital.json`
  plus `scripts/refresh-content-catalog.py`.
- Rebinding an existing PostgreSQL database from catalog revision 5 to 6 runs
  through the standard ADR-0018/0024 `rebind-catalog` flow; any pre-existing
  character standing inside a newly introduced obstacle must be moved to a safe
  plaza pad prior to rebinding.

## Explorer City amendment · 2026-12-03

Revision 14 expands the existing `capital` region to 88.5 × 103.5 m, extending its north, west and south edges. The six arrival pads, original Forest Gate, farm residents, stable apron, existing vault and legacy legal saves retain their positions. The city adds sixteen localized outdoor counters on authored streets. Static buildings, interaction circles and decorative hosts are shared catalog data. Informational panels need no additional network messages. The bank, mount selection and worker barter retain their authoritative command paths. [City contract and district plan](../city/README.md)
