# Expansão 02 — Relatório: portais temáticos por bioma e Materialização Ancestral

**Branch** — `feat/origins-ancestral-transit`, a partir de `origin/main` (`3fdd13f7`, Origins
0.9.3). Esta é a etapa 2 do pedido de expansão de 2026-12-06 e vai sozinha para a `main`: é
puramente apresentação/assets/áudio do cliente, sem mudança de protocolo, servidor, banco ou
catálogo de jogo.

**Estado** — verificado no Linux nativo com GPU privada (Asset Lab, os 4 biomas no jogo, os 4
perfis gráficos, travessia local com saída/chegada e visão de observador); instalado localmente.
Windows não foi verificado.

## O que mudou

- **Portais de verdade em todas as passagens (`ADR-0061`, `assets/presentation/gateways.json`)**:
  além da ruína da Cidade dos Exploradores (`ancestral_gateway_ruin`), três novos portais de bioma
  foram produzidos pela Asset Factory (LOD0–LOD3, mips de superfície e registro revisão 821):
  - `gateway_forest_roots` — pilares de pedra com musgo e raízes (Floresta Exterior);
  - `gateway_basin_basalt` — colunas hexagonais de basalto (Bacia Ribeirinha);
  - `gateway_highlands_monolith` — monólitos estratificados com fósseis (Terras Altas Ancestrais).
  Todas as seis passagens do mundo agora usam um portal temático (o antigo quadro azul plano ficou
  apenas como fallback para passagens sem posicionamento no catálogo).
- **Materialização Ancestral (`game/transit/`, shaders `transit_dissolve.wesl`,
  `transit_wisps.wesl`, `human_skin.wesl`, `human_wear.wesl`, `ancestral_gateway.wesl`)**:
  máquina de estados pura derivada das notificações de passagem que o cliente já recebe
  (`Idle → Preparing → Dissolving → AwaitingDestination → Materializing → Complete`, ou `Aborted`).
  Desintegra e recompõe em conjunto pele, cabelo/barba, vestes ADR-0056, arma, montaria, sela e
  equipamento de montaria usando variantes com alpha mask (mantendo sombra e profundidade coerentes)
  e nuvem de partículas fluindo entre o personagem e o véu do portal.
- **Visão de observadores (`game/transit/observers.rs`)**:
  sem qualquer dado extra na rede — outros jogadores que desaparecem a até 4 m de um gatilho
  desintegram no lugar, e jogadores que surgem a até 4 m de uma plataforma de chegada se
  materializam a partir da luz do portal (após 2 s de estabilização da região, limite de 6 efeitos
  e 3 luzes simultâneos).
- **Banco de áudio procedural de portais (`tools/audio/game_bank/portal_bank.py`,
  `game/audio/portal.rs`)**:
  zumbido espacial por bioma e pistas de carga, desintegração, absorção, materialização e aborto.

## O que foi inspecionado e verificado

Linux nativo, RTX 4060, Vulkan, display privado.

- **Asset Lab**: capturas reais de `gateway_forest_roots`, `gateway_basin_basalt` e
  `gateway_highlands_monolith` inspecionadas (geometria, placas, joias, pedras de passagem e
  abertura livre).
- **No jogo — 4 biomas (perfil High)**: `capital/forest-gate` (ruína), `outer-forest/capital-gate`
  e `basin-gate` (raízes), `river-basin/forest-gate` (basalto) e `ancient-highlands/basin-gate`
  (monólito). Nenhum quadro azul plano restante.
- **No jogo — 4 perfis gráficos**: `Low`, `Medium`, `High` e `Ultra` capturados em
  `outer-forest/capital-gate`, com pilares, véu de energia e iluminação estáveis nos quatro perfis.
- **No jogo — Materialização Ancestral ao vivo**:
  - admissão no login (`admission_materialize.png`);
  - travessia montada local `capital/forest-gate → outer-forest` com desintegração na saída
    (`crossing_dissolve.png`) e materialização na chegada (`crossing_materialize.png`);
  - observador em `capital` assistindo outro jogador desintegrar no portal (`observer_dissolve.png`);
  - observador em `outer-forest` assistindo `Explorador #30` se materializar a partir do fluxo de
    partículas do portal (`observer_arrive.png`).

![Os quatro portais temáticos no jogo: Cidade, Floresta, Bacia e Terras Altas](../evidence/media/origins-ancestral-transit/biome-gateways-sheet.jpg)

![Materialização Ancestral ao vivo: saída local, chegada local, observador na saída e observador na chegada](../evidence/media/origins-ancestral-transit/transit-materialization-sheet.jpg)

## Validação executada

Sob a trava compartilhada de compilação, no máximo 2 jobs:

- `cargo fmt --all -- --check` — limpo.
- `python3 scripts/refresh-content-catalog.py --check` — limpo.
- `python3 tools/assets/cli.py registry --check` — limpo (revisão 821, 0 achados).
- `python3 -S tools/assets/world_surfaces/bake.py --check` — limpo (507 GLBs, 361 tails).
- `PYTHONPATH=tools/assets python3 -m unittest tools/assets/tests/test_gateway_biomes.py` — 4/4 passaram.
- `PYTHONPATH=tools/audio python3 -m unittest tools/audio/tests/test_portal_bank.py` — 7/7 passaram.
- `cargo test --locked -p tbg-world-core --test adr0061_gateway_clearance` — 100% aprovado (G1–G3, C005-I06).
- `cargo test --locked -p tbg-world-client --lib` — 345 passaram, 0 falharam, 3 ignorados.
- `cargo build --release --locked -p tbg-world-client` — concluído.

## Não verificado / adiado (registrado no ADR-0061)

- Windows.
- Captura ao vivo de travessia abortada/recusada e travessia a pé (a regra de jogo atual ADR-0027
  exige montaria para atravessar passagens; o caminho de aborto/reverso e o suporte de `on_foot`
  estão cobertos pela máquina de estados e pelos testes unitários em `game/transit/machine/tests.rs`).
- Revisão auditiva humana dos sons procedurais de portal (níveis e distâncias são propostos).
- Colisão sólida dos pilares nas regiões externas (hoje apenas a capital tem obstáculos autorais nos
  pilares; adicionar obstáculos nas outras regiões exige mudança de catálogo de conteúdo e fica para
  a etapa de expansão de mundo).
- Medição isolada de tempo de quadro comparando antes/depois na `main`.

## Instalação local

Build Linux desta branch empacotado com `packaging/linux/package.sh` (com o cliente desta branch e o
servidor da `main`) e instalado localmente com `install.sh`.
