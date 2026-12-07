# Expansão 03 — Relatório: corrida e fôlego (a pé e montado)

**Branch** — `feat/origins-running-stamina`, empilhada sobre a base de integração
`integrate/origins-frontier-base` (`531d2866` = PR #184 `cddee03f` + Lawless Frontier ADR-0057 +
dois ajustes de compilação). Esta é a etapa 3 do pedido de expansão de 2026-12-06.

**Atenção sobre a base publicada** — para abrir o PR empilhado desta etapa, a branch base
`integrate/origins-frontier-base` foi publicada no repositório remoto, o que torna públicos os
commits locais do Lawless Frontier (ADR-0057, wire 1.29, migração 1018, catálogo revisão 25)
sobre a ponta da PR #184.

**Estado** — implementado no núcleo, protocolo, servidor e cliente; validado e capturado em Linux
nativo com GPU privada; instalado localmente. Windows não foi verificado.

## O que mudou

- **Regra determinística compartilhada (`ADR-0062`, `C011-I09`)**:
  `crates/tbg-world-core/src/stamina.rs` (`Pace`, `Runner`, `Stamina`, `RunRules`) e
  `crates/tbg-world-core/src/region/stamina.rs`. Cada personagem passa a ter um ritmo segurado
  (`Walk` ou `Run`) e duas reservas independentes de fôlego (uma para o explorador a pé e outra
  para o dinossauro montado). O corpo que carrega o personagem gasta fôlego enquanto corre (inclusive
  pressionando parede); o outro corpo descansa na taxa de repouso. Ao zerar, o corpo fica sem
  fôlego e é forçado a caminhar até recuperar o limiar configurado. Trocar de montaria na Casa da
  Montaria inicia o novo dinossauro descansado.
- **Valores propostos no catálogo (revisão 26, `content/mounts/starter-mount.json`)**:
  reserva máxima `1000`, volta a correr em `250`; explorador a pé passo `×1,64` (`11 → 18 cm/tick`,
  `3,6 m/s`), gasto `5/tick`, recuperação `2/tick` andando e `4/tick` parado; montaria passo `×1,40`
  (`15 → 21 cm/tick`, `4,2 m/s`), gasto `4/tick`, recuperação `2/tick` andando e `4/tick` parado.
  As animações de corrida já existentes são reutilizadas; nenhum clipe novo foi criado.
- **Protocolo wire 1.30 (`C007-wire-protocol.md`, `fixtures/v1_30.hex`)**:
  intenção do cliente `0x1c Sprint { dir_x, dir_z }`; `Snapshot` (`0x83`) e `SnapshotDelta` (`0x94`)
  carregam `self_stamina` (valor restante + bit 15 = sem fôlego; delta assinado `i16` em
  `DeltaHeader`). Somente o próprio jogador recebe sua leitura.
- **Predição e controles do cliente**:
  `Left Ctrl` / `Right Ctrl` pedem corrida (`Shift` permanece reservado ao modificador de PvP).
  `Timeline::replay` (`game/sync/prediction.rs`) aplica exatamente a mesma regra de `RunRules` tick
  a tick, incluindo o tick exato de exaustão e recuperação, e atualiza as trilhas antes do replay
  para que a transição montar/desmontar troque imediatamente o corpo previsto.
- **Barra de fôlego no HUD (`game/hud/stamina.rs`, regras F2, F3, F6, F8)**:
  montada na coluna de vitais do cartão superior esquerdo apenas enquanto o fôlego não está cheio,
  está sem fôlego ou a tecla de correr está pressionada; removida da árvore de UI ao descansar
  (F8), protegida por condição de execução (F2) e atualizada apenas quando o valor muda (F3/F6).
  Textos PT-BR/EN (`Fôlego` / `Sem fôlego`, `Stamina` / `Winded`) e ajuda de controles `[H]`
  atualizados.

## O que foi medido e verificado

### Capturas no jogo (Linux nativo, RTX 4060, Vulkan, display privado, perfil High)

- **Parado (`s3-idle`)**: montado em `(0, 0)`, `144,5 FPS` médios (`frame_ms_p50 = 6,14 ms`),
  nenhuma barra de fôlego presente na árvore do HUD (regra F8).
- **Correndo montado (`s3-sprint-mounted`)**: Raptor Jovem correndo pela praça (`X 4, Z -16`),
  `157,0 FPS` médios (`frame_ms_p50 = 5,71 ms`, `0` quadros acima de `16,7 ms`), barra de fôlego
  visível em verde-água (`Fôlego 73%`).
- **Correndo a pé (`s3-sprint-foot`)**: explorador desmontado correndo a pé (`X 0, Z -13`),
  `148,3 FPS` médios (`frame_ms_p50 = 6,17 ms`, `0` quadros acima de `16,7 ms`), barra de fôlego
  visível (`Fôlego 67%`), enquanto a montaria estacionada aparece no cartão inferior.

![Parado sem barra (F8), correndo montado (Fôlego 73%) e correndo a pé (Fôlego 67%)](../evidence/media/origins-running-stamina/running-stamina-sheet.jpg)

### Capacidade do servidor (Regra S2 — `release`, 600 ticks)

Comando: `cargo test --release --locked -p tbg-world-server --lib capacity -- --ignored --nocapture`

- **Multidão (`crowded, shared pass`, 256 jogadores em 4 regiões)**:
  `owner p50 = 2,099 ms`, `p95 = 2,385 ms`, **`p99 = 2,754 ms`** (meta `<= 8,75 ms`),
  `tick p99 = 4,144 ms`, `77 056` visões codificadas idênticas ao caminho de referência;
  delta médio `69 B` (`5,0%` do snapshot completo), todos decodificados exatamente.
- **Espalhado (`spread, shared pass`, 161 jogadores em 4 regiões)**:
  `owner p99 = 1,224 ms`, `48 461` visões idênticas, delta médio `30 B` (`5,7%`).

## Validação executada

Sob a trava compartilhada de compilação (`/tmp/tbg-validation-$(id -u).lock`), no máximo 2 jobs,
em chamadas separadas para servidor e cliente:

- `cargo fmt --all -- --check` — limpo.
- `python3 scripts/refresh-content-catalog.py --check` — limpo (revisão 26).
- `python3 scripts/check-frame-rules.py` — limpo.
- `python3 tools/assets/cli.py registry --check` — limpo (revisão 818, 0 achados).
- `python3 -S tools/assets/world_surfaces/bake.py --check` — limpo.
- `cargo test --locked -p tbg-world-core` — 100% aprovado (inclui `stamina::tests` e 4 testes de
  contrato em `adr0062_running_stamina_contract`).
- `cargo test --locked -p tbg-world-protocol` — 100% aprovado (inclui `adr0062_running_wire_contract`
  e todos os fixtures canônicos `v1_30.hex`).
- `cargo test --locked -p tbg-world-server --lib` — 28 passaram, 0 falharam, 8 ignorados.
- `cargo test --locked -p tbg-world-client --lib` — 331 passaram, 0 falharam, 3 ignorados (inclui
  paridade de predição por 400 ticks através de exaustão e recuperação com 0 correções, troca
  imediata de corpo ao desmontar e visibilidade da barra de fôlego).
- `cargo check --locked --workspace --exclude tbg-world-client --all-targets` — limpo.
- Lane `server` do CI (`tbg-world-server`, `tbg-world-edge`, `tbg-backend-admin`, `tbg-world-loadtest`
  e suítes em memória de `tbg-world-backend`) — 100% aprovado.
- `scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server --lib vault::pg_test -- --ignored --test-threads=1` — aprovado; `accounts`, `customization`, `ground`, `lawless_pg_test` também passaram.
- `cargo build --release --locked -p tbg-world-server` e `cargo build --release --locked -p tbg-world-client` — concluídos.

## Não verificado / observações herdadas

- Windows (build e execução).
- Captura específica do estado visual "Sem fôlego" (cor alaranjada) no cliente ao vivo — coberto
  por testes unitários do HUD (`hud::stamina::tests`) e pela paridade de 400 ticks em `sync::tests`.
- Medição comparativa de `system-trace` antes/depois (o sistema da barra tem custo zero em repouso
  por `run_if` F2 e 0 nós em repouso por F8).
- Observações herdadas da base `integrate/origins-frontier-base` (fora do escopo da etapa 3):
  `life_justice_pg` falha numa asserção de drop PvP herdada do Lawless Frontier (25% vs 10% do
  ECO06 — será harmonizado na etapa 4); `adr0052_ranch_content` espera revisão de manifesto 13
  enquanto a base está em 15; `p07_server_contract` espera lista fixa de migrações `1..=11`.
- O item "Tônico Restaurador" (`stamina_tonic`) permanece curando vida conforme ADR-0062.

## Instalação local

Build Linux desta branch empacotado com `packaging/linux/package.sh` e instalado localmente com
`install.sh`.
