# Expansão da Fronteira — Etapa 4: Zona Segura, Áreas Mistas, Justiça Completa e Cores de Nome pelo Servidor

- **Data:** 2026-12-06
- **Branch:** `feat/origins-justice-safe-zones` (empilhada sobre `feat/origins-running-stamina`, PR #186)
- **ADR / Contratos:** [`ADR-0063`](../decisions/ADR-0063-safe-zones-and-justice.md), [`C012`](../contracts/C012-combat-and-life-cycle.md), [`C021`](../contracts/C021-territories-and-pvp.md), [`C007`](../contracts/C007-wire-protocol.md) (wire `1.31`), migração backend `1019` (`migrations/backend/1019-justice-statuses.sql`).

## O que foi entregue

1. **Cidade dos Exploradores 100% Zona Segura (`C021-I05`):**
   - Toda a região `capital` permanece sob `default_risk = green` e `is_protected_zone == true` em toda a extensão da cidade. Nenhum ataque PvP pode originar-se ali, jogadores com tag de combate não podem atravessar portais para fugir para a cidade, não há saque PvP e o tempo de pena criminal fica pausado dentro de zonas protegidas.
2. **Política de Áreas Mistas (`C021-I01`, proposta em `ADR-0063`):**
   - **Zona Segura (Verde):** Cidade dos Exploradores e santuários de chegada de portais (sem PvP, sem saque, pena criminal pausada).
   - **Área Mista (Amarela):** PvP permitido sob a lei — legítima defesa de `30 s`, agressão não provocada torna o atacante **Forasteiro**, abates ilegais escalam para **Foragido** e depois **Bandido**, abates legais de criminosos concedem **Justiceiro**, e mortes PvP aplicam saque parcial de recursos (`25%`, ADR-0057). O HUD de zona, a legenda do mapa e as etiquetas da interface Lawless agora identificam explicitamente `ÁREA MISTA` / `MIXED AREA`.
   - **Terras Sem Lei (Vermelha):** PvP livre sem penalidade criminal, tag de combate de `10 s` e bolsas físicas de alto risco (ADR-0057).
3. **Os cinco status completos de justiça (valores propostos em `ADR-0063`, sujeitos a ajuste do dono):**
   - **Cidadão (`Citizen`, código `0`):** status legal padrão; cor `#8CD185` (verde calmo).
   - **Justiceiro (`Vigilante`, código `1`):** concedido ao jogador legal (`Cidadão` ou `Justiceiro`) que abate um criminoso (`Forasteiro`, `Foragido` ou `Bandido`) fora de Terras Sem Lei; dura `1800 s` (`30 min`, renovado a cada abate legal), decai online fora de combate inclusive na cidade, tem proteção legal idêntica à do Cidadão e acesso a todos os balcões de Cidadão; cor `#5CC8FF` (azul celeste).
   - **Forasteiro (`Outsider`, código `2`):** agressão não provocada contra jogador legal em Área Mista; dura `600 s` com tag de iniciador de `30 s`; cor `#F5B34C` (âmbar).
   - **Foragido (`Fugitive`, código `3`):** atribuído no **primeiro abate ilegal** da sequência (`streak_kills == 1`) **ou** quando um Forasteiro em tag de combate foge para um santuário Verde; dura `1200 s` (`20 min`), entra no Mural de Procurados (`notoriety = 0`), é barrado nos balcões comerciais restritos (`resource_market`, forjas, oficinas, etc.) e não pode depositar no banco; cor `#F27435` (laranja vivo).
   - **Bandido (`Bandit`, código `4`):** atribuído a partir do segundo abate ilegal na sequência (ou qualquer abate ilegal já sendo Foragido), com `1800 s` iniciais (`+900 s` por novo abate, teto `7200 s`) e quatro faixas de notoriedade (`Procurado`, `Perigoso`, `Criminoso habitual`, `Fora da lei`); barrado nos balcões restritos e depósitos no banco; cor `#F25244` (vermelho carmesim).
4. **Cor do nome do jogador definida pelo servidor (wire `1.31`):**
   - O servidor define a paleta sRGB oficial (`Reputation::DEFAULT_NAMEPLATE_RGB`) e envia `nameplate_colors: [[u8; 3]; 5]` (`15 bytes`) uma única vez no `Welcome` (`0x81`).
   - `EntityRow.standing` mantém exatamente **1 byte** (zero aumento em snapshots/deltas): bits `0..=4` carregam o código compacto `0..=7` (`0` Cidadão, `1` Justiceiro, `2` Forasteiro, `3` Foragido, `4..=7` Bandido notoriedade `1..=4`), bit `5` segue sendo o sinal de iniciador e bits `6..=7` seguem sendo o nível visual de carga da montaria (ADR-0057).
   - No cliente, `nameplates.rs`, o distintivo de reputação no HUD (`life/hud.rs`) e o Mural de Procurados (`life/wanted/layout.rs`) consomem diretamente a paleta enviada pelo servidor em `Welcome`, colorindo inclusive o nome de Cidadãos e Justiceiros.
5. **Persistência PostgreSQL (migração `1019`):**
   - `migrations/backend/1019-justice-statuses.sql` amplia a constraint `criminal_records_reputation_check` para `('citizen', 'vigilante', 'outsider', 'fugitive', 'bandit')` e atualiza o índice `criminal_records_wanted` para incluir `('fugitive', 'bandit')`.

## Validação executada (comandos exatos e resultados)

- **Qualidade, formatação e regras de quadro (`docs/perf/RULES.md`):**
  - `cargo fmt --all -- --check`: passou.
  - `python3 scripts/check-frame-rules.py`: passou.
  - `python3 scripts/refresh-content-catalog.py --check`: passou.
  - `python3 tools/assets/cli.py registry --check`: passou (`revision 818`, `0` achados).
  - `python3 -S tools/assets/world_surfaces/bake.py --check`: passou (`495` GLBs, `349` caudas empacotadas).
- **Simulação pura (`tbg-world-core`):**
  - `cargo test --locked -j 2 -p tbg-world-core --lib --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract --test live_handoff --test explorer_city`: passou (`57` unitários + contratos verdes).
  - `cargo test --locked -j 2 -p tbg-world-core --test eco06_justice_contract --test adr0063_justice_safe_zones_contract --test frontier_pvp_contract`: passou (`1` + `3` + `4` testes verdes, citando `C012-I01`, `C021-I01`, `C021-I05`).
- **Protocolo wire `1.31` (`tbg-world-protocol`):**
  - `cargo test --locked -j 2 -p tbg-world-protocol`: passou integralmente (incluindo `adr0063_justice_wire_contract`, `eco06_life_wire_contract` e todos os fixtures canônicos `v1_31.hex`).
- **Backend e servidor (`tbg-world-backend`, `tbg-world-server`):**
  - `cargo test --locked -j 2 -p tbg-world-backend --lib --test account_security --test economy_fixes --test security_fixes --test distributed_fixes --test integrity_and_concurrency --test protocol_v2`: passou integralmente.
  - `cargo check --locked -j 2 -p tbg-world-server --bin tbg-world-server --bin tbg-world-edge -p tbg-world-backend --bin tbg-backend-admin -p tbg-world-loadtest --bin tbg-world-loadtest`: passou.
  - `cargo test --locked -j 2 -p tbg-world-server --lib`: `28` passaram, `0` falharam (`8` ignorados).
- **Suítes PostgreSQL 19 (instância descartável, thread única):**
  - `scripts/origins-db-fixture.sh cargo test --locked -j 2 -p tbg-world-server --test life_justice_pg -- --ignored --test-threads=1 --nocapture`: passou (`1/1`, validando migração `1019`, Foragido no primeiro abate ilegal, saque de `25%` em Área Mista, Mural de Procurados, persistência após reinício e recusa no Mercado de Recursos).
  - `scripts/origins-db-fixture.sh cargo test --locked -j 2 -p tbg-world-server --lib persistence::lawless_pg_test -- --ignored --test-threads=1 --nocapture`: passou (`1/1`).
- **Cliente (`tbg-world-client`):**
  - `cargo test --locked -j 2 -p tbg-world-client --lib`: `332` passaram, `0` falharam (`3` ignorados).
- **Benchmark de capacidade em release (orçamento do dono em multidão `p99 <= 8,75 ms`):**
  - `cargo test --release --locked -j 2 -p tbg-world-server --lib capacity -- --ignored --nocapture`:
    - `[crowded, shared pass]` (`256` jogadores em `4` regiões, `600` ticks): `owner p99 = 2,520 ms` (`<= 8,75 ms`), `tick p99 = 3,821 ms`, `snapshots avg 1382 B` (idêntico à Etapa 3 — zero bytes extras por linha), `delta avg 69 B (5,0%)`, `77.056` visões codificadas idênticas.
    - `[spread, shared pass]` (`161` jogadores): `owner p99 = 1,421 ms`, `48.461` visões idênticas.
- **Capturas reais em GPU Vulkan no display privado (`High`, `1280x720`, `vsync: false`):**
  - **Cidade dos Exploradores (`Zona Segura`):** 5 exploradores lado a lado exibindo simultaneamente todas as 5 cores de nome definidas pelo servidor (`Cidadão` verde, `Justiceiro` azul celeste, `Forasteiro` âmbar, `Foragido` laranja, `Bandido · Perigoso` vermelho) + distintivo local `Cidadão` + selo `CIDADE DOS EXPLORADORES`. Média `7,79 ms` (`128,3 FPS`, `p50 7,13 ms`, `p99 14,72 ms`).
  - **Floresta Exterior (`ÁREA MISTA`):** jogador local como `Justiceiro 29:34` (distintivo azul celeste no HUD) com selo de zona `ÁREA MISTA` diante de `Foragido` e `Bandido · Perigoso`. Média `7,10 ms` (`140,9 FPS`, `p50 6,40 ms`, `p99 13,08 ms`).
  - Folha de evidência inspecionada visualmente: [`justice-safe-zones-sheet.jpg`](../evidence/media/origins-justice-safe-zones/justice-safe-zones-sheet.jpg).

## Empacotamento e instalação local Linux

- Empacotado via `packaging/linux/package.sh` e instalado localmente via `install.sh` a partir da build release validada desta branch.

## O que não foi verificado / decisões propostas

- **Windows:** não compilado nem verificado nesta etapa (somente alvo Linux nativo verificado).
- **Decisões propostas para revisão do dono:** tempos dos status (`Justiceiro 30 min`, `Forasteiro 10 min`, `Foragido 20 min`, `Bandido 30 min + 15 min/abate até 2 h`), promoção a `Foragido` tanto no 1º abate ilegal quanto ao fugir para santuário Verde com tag de combate, e os cinco valores RGB padrão definidos em `Reputation::DEFAULT_NAMEPLATE_RGB`.
