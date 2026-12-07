# Relatório de Etapa — Expansão 05: Descoberta de Mapa e Cartas Regionais

**Data:** 2026-12-06  
**Branch:** `feat/origins-map-discovery` (empilhada sobre `feat/origins-justice-safe-zones`, PR #188)  
**Decisão arquitetural:** [ADR-0064](../decisions/ADR-0064-map-discovery.md)  
**Protocolo / Catálogo / Migração:** Wire `1.32` ([C007](../contracts/C007-wire-protocol.md)), catálogo revisão `27`, migração `1020-map-discovery.sql`.

---

## 1. O que foi entregue

1. **Névoa de guerra autoritativa por personagem (`tbg-world-core`, `tbg-world-server`, `migrations/backend/1020-map-discovery.sql`):**
   - Grade determinística em inteiros (`DiscoveryGrid` em `crates/tbg-world-core/src/discovery.rs`): células de **8 m × 8 m** (`DISCOVERY_CELL_CM = 800`, proposto), revelando um círculo de **20 m de raio** (`DISCOVERY_RADIUS_CM = 2000`, proposto) ao redor da posição real do explorador no servidor a cada passo (custo O(1) por tick sem I/O).
   - Limites rígidos de fronteira de confiança: máximo `512` bytes por região (`MAX_DISCOVERY_BYTES`, cobrindo até `512 m × 512 m`) e `32` regiões por quadro (`MAX_DISCOVERY_REGIONS`).
   - Persistência durável em PostgreSQL (`tbg_origins.map_discovery`, `tbg_origins.map_chart_revisions`, `tbg_origins.map_chart_receipts`): descarga em lote a cada 5 s e descarga imediata no desligamento limpo ou saída do jogador (`C015`).

2. **Compra de cartas regionais na Cidade dos Exploradores (recursos ou Tupi Coins):**
   - Adicionada a capacidade `"charts"` (`Cartas` / `Charts`) no balcão já existente da cartógrafa Joana (`explorer_lodge` em `content/regions/capital.json`, revisão de catálogo `27`).
   - O servidor valida que o explorador está fisicamente no balcão `explorer_lodge` antes de aceitar `IntentKind::Discovery { action: BuyChart { region_id, payment } }`.
   - Pagamento em **Recursos** (`wood` + `plant_fiber` via `goods::apply`) ou **Tupi Coins** (`ChartPayment::Coins` via `monetary::fee`, preservando a contabilidade de partidas dobradas do livro-razão).
   - Recibos imutáveis e idempotentes por `(world_id, character_id, revision)` (`C016-I01`, `C016-I02`): repetição na mesma revisão devolve o estado já aplicado; conflito devolve `Conflict`; compra duplicada devolve `AlreadyOwned`; falta de saldo/insumos devolve `InsufficientFunds` / `InsufficientItems` sem alterar estado.
   - Preços propostos (`chart_cost_for` em `crates/tbg-world-core/src/discovery.rs`): Cidade dos Exploradores (`25 TC` ou `10 mad. / 10 fib.`), Floresta Exterior (`40 TC` ou `15 mad. / 10 fib.`), Bacia do Rio (`65 TC` ou `25 mad. / 20 fib.`), Terras Altas Ancestrais (`95 TC` ou `35 mad. / 25 fib.`).

3. **Leitura proposta para a ambiguidade do pedido original (decisão proposta em ADR-0064):**
   > **Decisão proposta — alcance da carta comprada:** A carta regional comprada na Cidade dos Exploradores revela **terreno, estradas, construções e marcos estáticos** da região inteira em tom sépia/pergaminho, enquanto o **detalhe ao vivo** (outros jogadores, criaturas, elites, montarias paradas, eventos mundiais e saques físicos de PvP) aparece **somente dentro das células em que o jogador realmente caminhou** (raio de 20 m). Caso o dono prefira que a carta revele também entidades ao vivo ou outro raio/preço, os valores estão isolados em `crates/tbg-world-core/src/discovery.rs` e `crates/tbg-world-client/src/game/map/fog.rs`.

4. **Cliente Bevy 0.20 (minimapa, mapa tático e painel da Cartógrafa):**
   - `crates/tbg-world-client/src/game/map/fog.rs`: composição suave (bilinear) de névoa escura gradeada, pergaminho sépia (região com carta) e cor plena (células caminhadas), recompondo a textura GPU **apenas quando a assinatura de descoberta muda** (regras `F2`, `F3`, `F6`).
   - Marcos filtrados por `is_surveyed` (`walked || charted`); marcadores ao vivo filtrados estritamente por `is_walked`.
   - Barra de setor no Mapa Tático (`M`) mostra `Explorado X%` e, quando aplicável, `· Carta`.
   - `crates/tbg-world-client/src/game/discovery_ui.rs`: painel do balcão da Cartógrafa criado apenas ao abrir e removido ao fechar (`F8`).

---

## 2. Evidência visual (Vulkan nativo em display privado, perfil `High`)

![Evidência Etapa 5 — Descoberta de Mapa e Cartas Regionais](../evidence/media/origins-map-discovery/map-discovery-sheet.jpg)

Capturas reais executadas contra servidor autoritativo + PostgreSQL 19 descartável em GPU NVIDIA (Vulkan, Sway privado sob `/tmp/tbg-gpu-capture-$(id -u).lock`), inspecionadas visualmente:

| Cena | O que foi verificado visualmente | FPS médio | p50 / p95 / p99 | Quadros > 16,7 ms / > 33,3 ms |
|---|---|---:|---:|---:|
| `s5-fog-minimap` | Minimapa em `Cidade dos Exploradores` mostra círculo caminhado de 20 m nítido sobre névoa escura gradeada | `135,1 FPS` | `6,54 / 12,43 / 13,96 ms` | `0 / 0` |
| `s5-city-tactical` | Mapa Tático (`M`) da Cidade: `Zona Segura · Explorado 9%`, apenas marcos dentro do raio caminhado visíveis | `153,8 FPS` | `5,85 / 10,15 / 13,04 ms` | `0 / 0` |
| `s5-fog-tactical` | Mapa Tático (`M`) da Floresta Exterior sem visita nem carta: `Explorado 0%`, 100% névoa, sem vazamento de terreno/marcos/criaturas | `158,3 FPS` | `5,66 / 10,12 / 13,58 ms` | `0 / 0` |
| `s5-charted-tactical` | Mapa Tático (`M`) da Floresta Exterior com carta + chegada: `Explorado 5% · Carta`, relevo/estradas/marcos em sépia + círculo em cor plena na chegada, sem criaturas fora do raio caminhado | `147,0 FPS` | `6,13 / 10,52 / 13,32 ms` | `3 / 0` |

---

## 3. Comandos de validação e resultados medidos

Todos os comandos executados em `/data/tbg-origins-expansion-stack` com `CARGO_TARGET_DIR=/data/tbg-origins-expansion-stack-target`, máximo 2 jobs (`-j 2`), sob `flock -n -E 75 /tmp/tbg-validation-$(id -u).lock`:

- `cargo fmt --all -- --check` — **OK**
- `python3 scripts/refresh-content-catalog.py --check` — **OK** (catálogo revisão `27`)
- `python3 scripts/check-frame-rules.py` — **OK** (0 violações)
- `python3 tools/assets/cli.py registry --check` — **OK**
- `python3 -S tools/assets/world_surfaces/bake.py --check` — **OK**
- `cargo metadata --locked --no-deps --format-version 1 >/dev/null` — **OK**
- `cargo test --locked -j 2 -p tbg-world-client --lib` — **OK** (inclui `adr0064_fog_view_distinguishes_fogged_charted_and_walked_pixels`)
- `cargo test --locked -j 2 -p tbg-world-core --lib --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract --test live_handoff --test adr0063_justice_safe_zones_contract --test explorer_city` — **OK** (inclui testes unitários `discovery::tests::*`)
- `cargo test --locked -j 2 -p tbg-world-protocol` — **OK** (inclui `adr0064_discovery_wire_contract` e fixture `v1_32.hex`)
- `cargo check --locked -j 2 -p tbg-world-server --bin tbg-world-server --bin tbg-world-edge -p tbg-world-backend --bin tbg-backend-admin -p tbg-world-loadtest --bin tbg-world-loadtest` — **OK**
- `cargo test --locked -j 2 -p tbg-world-backend --lib` — **OK**
- `cargo test --locked -j 2 -p tbg-world-server --lib` — **OK** (`28 passed`)
- `scripts/origins-db-fixture.sh cargo test --locked -j 2 -p tbg-world-server --test adr0064_map_discovery_pg -- --ignored --test-threads=1 --nocapture` — **OK** (`1 passed`, `5,23 s`)
- `scripts/origins-db-fixture.sh cargo test --locked -j 2 -p tbg-world-server --test life_justice_pg -- --ignored --test-threads=1` — **OK** (`1 passed`, `49,18 s`)
- `cargo test --release --locked -j 2 -p tbg-world-server --lib capacity -- --ignored --nocapture` — **OK**
  - `[crowded, shared pass]` 256 jogadores, 4 regiões, 600 ticks: `owner p50 = 2,157 ms`, `p95 = 2,364 ms`, **`p99 = 2,425 ms`** (meta `<= 8,75 ms`), `max = 2,465 ms`; `snapshots avg 1382 B` (0 bytes de crescimento), `delta avg 69 B (5,0 %)`, `77.056` visões idênticas.
- Empacotamento e instalação Linux local (`packaging/linux/package.sh` + `install.sh`): verificado e instalado após o commit final desta etapa.

---

## 4. O que NÃO foi verificado

- **Windows:** build, instalação e capturas nativas em Windows não foram executados neste host Linux.
- **Compra interativa por clique no painel da Cartógrafa na captura visual:** a lógica completa de compra (recursos, Tupi Coins, validação de balcão, idempotência, conflito, saldo insuficiente e persistência após reinício) foi verificada de ponta a ponta no servidor real com PostgreSQL 19 em `adr0064_map_discovery_pg`; as capturas gráficas validaram o estado de névoa no minimapa/mapa tático e o estado pós-compra de carta na Floresta Exterior.
- **CI remoto do PR:** pendente da execução do GitHub Actions após o push desta branch.
