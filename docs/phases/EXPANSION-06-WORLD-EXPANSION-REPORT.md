# Relatório de Etapa — Expansão 06: Expansão do Mundo (13 Regiões, Cidade Quadrada, Iniciantes, 5 Florestas e Desertos)

**Data:** 2026-12-07  
**Branch:** `feat/origins-world-expansion` (empilhada sobre `feat/origins-map-discovery`, PR #189)  
**Decisão arquitetural:** [ADR-0065](../decisions/ADR-0065-world-expansion.md)  
**Protocolo / Catálogo:** Wire `1.32` (zero quebra de ordinais públicos `1..=44`), catálogo revisão `28`.

---

## 1. O que foi entregue

1. **Estrutura inspirada no conceito geral de *Dino Storm* (100% original em nomes, layouts, criaturas e arte):**
   - Hub central seguro irradiando para trilhas de progressão crescente e zonas extremas de fronteira.

2. **Cidade dos Exploradores (`capital`, ID 1) — Quadrada e >2,5× maior:**
   - Área expandida de `88,5 m × 145,5 m (12.877 m²)` para **`180 m × 180 m (32.400 m²)`** (`2,52×` a área anterior, formato estritamente quadrado `1:1`), mantendo 100% do interior histórico da Revisão 13 e todos os 21 serviços + Grande Criatório preservados para compatibilidade de saves (`C015`).
   - **100% Zona Segura (Verde)** (`C021-I05`).
   - **Distrito das Plantações** no quadrante Leste/Sudeste (`city_resource_farm_a`, canteiros, caixas de colheita, lagoa de irrigação fora do núcleo da Revisão 13) e **Jardins do Oeste**.
   - **Pequenos mobs pacíficos** na cidade (`gasparinisaura`, `bauruemys`, `jakapil` níveis 1–2).
   - **6 placas de distrito somente com desenhos 3D (ZERO texto)** criadas pela Asset Factory (`tools/assets/generators/explorer_city/signs.py`): `city_sign_market_a` (balança/moedas), `city_sign_ranch_a` (pegada de dinossauro), `city_sign_forge_a` (bigorna/martelo), `city_sign_farm_a` (broto/sol), `city_sign_plaza_a` (rosa dos ventos/cristal) e `city_sign_beginners_a` (arco de madeira/broto).
   - **Cercado de capivaras jovens (`capybara-juvenile`) removido da Cidade dos Exploradores** e movido integralmente para a Cidade dos Iniciantes.

3. **Nova Cidade dos Iniciantes (`beginners-city`, ID 5) — Sem portais:**
   - 100% Zona Segura (Verde), **zero portais** (`PassageKind::Road` exclusivamente), ligada diretamente por estrada aberta (`Estrada dos Iniciantes` / `Estrada para a Cidade`, com postes de madeira `outpost_gate_post_a` e zero quadrado azul/energia de portal) à borda oeste da Cidade dos Exploradores.
   - Abriga o **Cercado de Capivaras Jovens (`capybara-juvenile`)**, pátio de treinamento, anel de treino, fazenda inicial e abrigo.

4. **Cinco Florestas em Trilha de Nível Crescente (`trail-forest-1..5`, IDs 6–10):**
   - Encadeadas a partir da Floresta Exterior (`outer-forest` → `trail-forest-1` → `trail-forest-2` → `trail-forest-3` → `trail-forest-4` → `trail-forest-5` → `scorched-lands`):
     1. `trail-forest-1` — **Mata do Broto** (`Nv 3–6`, Área Mista)
     2. `trail-forest-2` — **Bosque da Neblina** (`Nv 6–9`, Área Mista)
     3. `trail-forest-3` — **Selva dos Cipós** (`Nv 9–13`, Mista + núcleo Vermelho)
     4. `trail-forest-4` — **Mata da Presa** (`Nv 13–17`, Mista + núcleo Vermelho)
     5. `trail-forest-5` — **Floresta Primordial** (`Nv 17–22`, Terra Sem Lei Vermelha)

5. **Terra Arrasada, Deserto de Areia e Deserto Congelado (`IDs 11–13`):**
   - `scorched-lands` (**Terra Arrasada**, ID 11, bioma `scorched`, `Nv 21–26`, Vermelha) no fim da trilha das 5 florestas, com portal vulcânico **`gateway_scorched_obsidian`**.
   - `sand-desert` (**Deserto de Areia**, ID 12, bioma `sand_desert`, `Nv 18–24`, Mista + Vermelha), acessível **exclusivamente por portal** a partir da Cidade dos Exploradores, com **`gateway_sand_sandstone`**.
   - `frozen-desert` (**Deserto Congelado**, ID 13, bioma `frozen_desert`, `Nv 22–28`, Vermelha), acessível **exclusivamente por portal** a partir da Cidade dos Exploradores, com **`gateway_frozen_glacier`**.
   - Shader de terreno (`assets/shaders/terrain.wesl` + `game/terrain.rs`) com variantes em cache por bioma (sem arrays extras de textura; bioma `Frontier` 100% inalterado), espalhamento procedural adaptado por bioma (removendo tufos verdes de gramado nos desertos e na Terra Arrasada) e mapa tático com relevo temático.
   - **Todos os 22 portais do mundo** cobertos por monumentos em `assets/presentation/gateways.json`; as 2 passagens de estrada direta (`capital` ↔ `beginners-city`) não possuem portal nem quadrado azul.

---

## 2. Evidência visual (Blender Asset Factory + Vulkan nativo em display privado)

![Renders Blender — 6 Placas de Distrito só com Desenhos (sem texto)](../evidence/media/origins-world-expansion/signs-blender-sheet.jpg)
![Renders Blender — 3 Novos Portais de Bioma (Obsidiana, Arenito, Glacial)](../evidence/media/origins-world-expansion/gateways-blender-sheet.jpg)
![Capturas Vulkan ao vivo — Cidade Quadrada, Iniciantes, Terra Arrasada, Deserto de Areia e Deserto Congelado](../evidence/media/origins-world-expansion/world-expansion-sheet.jpg)

| Cena (Vulkan privado, perfil `High`) | FPS médio | p50 / p95 / p99 | Quadros > 16,7 ms / > 33,3 ms |
|---|---:|---:|---:|
| `s6-city-signpost-farms` (Plantações + Placa de Ícone + Pequenos Mobs) | `202,6 FPS` | `4,71 / 6,13 / 9,23 ms` | `0 / 0` |
| `s6-city-square-map` (Mapa Tático da Cidade Quadrada 180×180 m) | `203,2 FPS` | `4,71 / 6,06 / 8,03 ms` | `0 / 0` |
| `s6-beginners-city` (Cidade dos Iniciantes + Capivaras Jovens, 0 portais) | `211,3 FPS` | `4,52 / 5,97 / 8,15 ms` | `0 / 0` |
| `s6-scorched-lands` (Terra Arrasada + Portal de Obsidiana) | `215,7 FPS` | `4,35 / 6,20 / 8,73 ms` | `0 / 0` |
| `s6-sand-desert` (Deserto de Areia + Portal de Arenito) | `221,1 FPS` | `4,28 / 5,92 / 7,81 ms` | `0 / 0` |
| `s6-frozen-desert` (Deserto Congelado + Portal Glacial) | `217,6 FPS` | `4,34 / 6,01 / 7,99 ms` | `0 / 0` |

*(Observação de inspeção: a captura inicial mostrou pequenos tufos verdes de margem de estrada nas cenas 4–6; corrigido em `world_layout/mod.rs` desativando `rims::dress` fora do bioma `Frontier`.)*

---

## 3. Validação e resultados medidos

- `python3 tools/assets/cli.py build` nos 9 novos assets + `python3 -S tools/assets/world_surfaces/bake.py` + `registry --check` + `bake.py --check` — **OK** (`522 GLBs`)
- `python3 scripts/refresh-content-catalog.py --check` (revisão `28`) + `python3 scripts/check-frame-rules.py` + `cargo fmt --all -- --check` — **OK**
- `cargo test --locked -j 2 -p tbg-world-core --test adr0065_world_expansion_contract --test adr0029_outpost_contract --test adr0030_motion_loadout_contract --test explorer_city --test online_sector_contract --test p06_content_contract --test p06_core_contract --test wildlife_response --test adr0063_justice_safe_zones_contract` — **OK** (todos passaram; 24 arestas verificadas com rota montada)
- `cargo test --locked -j 2 -p tbg-world-protocol` & `cargo test --locked -j 2 -p tbg-world-client --lib` (`333 passed`) & `cargo test --locked -j 2 -p tbg-world-server --lib` (`28 passed`) — **OK**
- `scripts/origins-db-fixture.sh cargo test --locked -j 2 -p tbg-world-server --test adr0064_map_discovery_pg -- --ignored --test-threads=1` — **OK** (`1 passed` sobre as 13 regiões em PostgreSQL 19)
- `cargo test --release --locked -j 2 -p tbg-world-server --lib capacity -- --ignored --nocapture` — **OK**
  - `[crowded, shared pass]` **832 jogadores em 13 regiões**, 600 ticks: `owner p50 = 7,010 ms`, `p95 = 7,485 ms`, **`p99 = 7,906 ms`** (abaixo da meta `<= 8,75 ms` mesmo com 3,25× mais jogadores!), `250.432` visões idênticas.

## 4. O que NÃO foi verificado

- Build/capturas nativas em Windows (host Linux; será gerado pelo workflow de release).
- Capturas individuais em todas as 5 florestas da trilha (geometria, níveis crescentes, rotas montadas e portais verificados por contrato em `adr0065_world_expansion_contract` e `online_sector_contract`).
