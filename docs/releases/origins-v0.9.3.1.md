# TBG Origins 0.9.3.1 — Frontier Expansion

Grande expansão consolidada do TBG Origins: mundo ampliado para 14 regiões com biomas inéditos, portais ancestrais temáticos com efeito de desintegração por partículas, corrida com fôlego autoritativo, sistema completo de justiça e zona segura, bandidos NPC montados em três organizações com Cidade dos Bandidos, descoberta de mapa com cartas topográficas, correção definitiva de transparência do cabelo em todos os perfis, realismo de criaturas com montarias colossais e grandes otimizações de fluidez.

## Highlights

- **Expanded 14-region world (ADR-0065, catalog revision 29):**
  - Square expanded **Explorer City** (`180×180 m`, `2.52×` larger, 100% Green Safe sanctuary) with plantations, peaceful small mobs (`gasparinisaura`, `bauruemys`, `jakapil`), and 6 Blender-authored icon-only district signposts (zero text).
  - New portal-free **Beginners' City** (`beginners-city`) linked by direct road (`PassageKind::Road`) to Explorer City and hosting the relocated young capybara pen.
  - Five progressive **Trail Forests** (`trail-forest-1..5`), **Scorched Badlands** (`scorched-lands`), portal-only **Sand Desert** (`sand-desert`), portal-only **Frozen Desert** (`frozen-desert`), and the lawless **Bandit City** (`bandit-city`).
- **Biome portals & Ancestral Materialization (ADR-0061):**
  - All 26 portal passages across the 14 regions are dressed with 7 biome-themed Asset Factory gateway monuments (`city`, `forest`, `basin`, `highlands`, `scorched`, `sand`, `frozen`) with live particle disintegration/materialization shaders and spatial portal audio on departure and arrival for local explorers, mounts, and bystanders.
- **Authoritative running & stamina (ADR-0062, wire 1.30):**
  - Hold Left/Right `Ctrl` to sprint on foot or mounted with deterministic integer stamina simulation (`crates/tbg-world-core/src/stamina.rs`), independent explorer and mount reserves, client prediction replay, and a change-gated HUD stamina gauge.
- **Safe zones, mixed areas, and 5-tier justice system (ADR-0057, ADR-0063, wire 1.31, migrations 1018–1019):**
  - Entire Explorer City and Beginners' City enforced as 100% Green Safe zones; mixed-area rules; complete 5 justice statuses (Citizen, Vigilante, Outsider, Fugitive, Bandit) with authoritative server-driven nameplate colors; Lawless Frontier risk tiers, clan/party social foundation, and world events.
- **Mounted aggressive Bandit NPCs & Bandit City (ADR-0066):**
  - Three mounted bandit organizations (**AshClaw** on Raptors, **IronFang** on crimson Carnotaurus, **FrostCrown** on armored obsidian Carnotaurus) with progressive levels, Alpha leaders (`♦`), crimson organization nameplates, backend loot tables, and a fortified outlaw stronghold in `bandit-city`.
- **Map discovery & purchasable survey charts (ADR-0064, wire 1.32, migration 1020):**
  - Server-authoritative per-character visited-cell fog of war; players can buy regional survey charts in Explorer City using TC or resources to reveal unvisited terrain, roads, and landmarks while live detail remains tied to visited cells.
- **Hair prepass fix, creature realism & colossal mounts:**
  - Fixed transparent hair across all graphics profiles by applying vertex color alpha in the PBR depth/shadow prepass (`third_party/bevy_pbr/src/render/pbr_prepass_functions.wesl`).
  - Integrated sculpted multi-LOD dinosaur models (`ankylosaurus`, `carnotaurus`, `parasaurolophus`, `triceratops`, `ancestral_brontosaurus`, `tyrannosaurus_rex`, `human_base`, `identity_human`) and rideable colossal mounts (`tyrannosaurus-mount`, `brontosaurus-mount`) with saddles and crafting recipes.
- **Performance & fluidity (ADR-0058, ADR-0059, ADR-0060, PERF15–17):**
  - Frame-rule enforcement (`docs/perf/RULES.md`), spawn-on-open Settings modal and Map atlas (zero closed-UI layout cost), Auto-Farm retarget fix, and shared-pass server projection caching (`2.6 ms` median projection for 896 simultaneous crowded players across 14 regions).
- **Landing page & updater:**
  - Updated `web/landing/` gameplay showcase to native Full HD (1920×1080 @ 60fps) Vulkan recordings and added 4-part version support (`0.9.3.1`) to `tbg-origins-updater` and release tooling.

This release advances world protocol to **1.32**, catalog revision to **29** (14 regions, 52 public wire ordinals), backend migrations through **1020**, and asset registry revision to **883** (244 assets, 554 GLBs). The Linux client is the visual reference; Windows binaries are built and verified by CI with hardware visual verification pending.

[Game and downloads](https://tupibg.com/)
