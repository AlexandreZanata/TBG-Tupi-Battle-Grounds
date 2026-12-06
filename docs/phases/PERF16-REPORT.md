# PERF16 — Relatório: módulo base de performance e regras

**Branch** — `perf/origins-ultra-multiplayer-fluidity` (mesmo PR do PERF15).

**Estado** — Entregue para revisão em PR. Nada foi publicado. O visual é o mesmo, com prova por
imagem. O ganho medido desta etapa é pequeno; o que ela entrega é a base e as regras para o
jogo continuar leve conforme novos módulos entram.

Evidência, em inglês: [módulo base de performance](../perf/evidence/PERFORMANCE-CORE-2026-12-06.md).
Decisão: [ADR-0060](../decisions/ADR-0060-performance-core.md).
Regras: [regras de performance](../perf/RULES.md).

## O que foi criado

1. **Módulo base `crates/tbg-world-client/src/perf/`.** É o único lugar que decide como os
   sistemas de um quadro rodam. Um app chama `perf::install` e recebe a política de execução
   do PERF15 e as ferramentas de auditoria:
   - tempo por sistema (`TBG_SYSTEM_TRACE`);
   - censo de escritas (`TBG_WRITE_CENSUS`): quais componentes cada quadro reescreve e em quais
     entidades;
   - inventário de interface oculta (`TBG_HIDDEN_UI`): quais painéis fechados continuam
     custando.
2. **Regras em `docs/perf/RULES.md`, citadas no `AGENTS.md`.** São 9 regras do quadro, 4 do
   servidor, 4 de imagem e assets e 6 de medição. Cada uma traz o que fazer, o número medido
   que a justificou e como conferir.
3. **Guarda automática no CI** (`scripts/check-frame-rules.py`). Um PR que leia o relógio do
   sistema em código de quadro, bloqueie um sistema, faça I/O de arquivo em sistema do jogo ou
   troque o executor falha na checagem. As 30 exceções existentes estão listadas com o motivo.

## O que a auditoria mostrou

- **Os sistemas do próprio jogo são leves:** 87 sistemas somam 0,64 ms por quadro. O resto da
  atualização é trabalho do motor, que cresce com o que o jogo cria.
- **Nenhum ponto bloqueia o quadro numa sessão de jogo.** O áudio já decodifica em thread
  própria; as leituras de arquivo restantes são de inicialização, configurações e ferramentas
  de captura.
- **A interface reescrevia 18 componentes por quadro sem mudar o valor**, com o personagem
  parado: barras de vida e de recarga, retrato, ícone da arma, dois marcadores e a visibilidade
  de três painéis fechados. Cada escrita fazia o motor recalcular o layout.
- **547 dos 711 nós de interface estão em painéis fechados**, que o motor percorre em todo
  quadro mesmo assim. Os maiores: configurações (175 nós) e mapa cheio (102).

## O que foi otimizado

| Medida | Antes | Depois |
|---|---|---|
| Escritas desnecessárias de interface por quadro, parado | 18 | 0 |
| Layout da interface, média por quadro (build de diagnóstico) | 0,421 / 0,437 ms | 0,369 / 0,409 ms |
| Atualização do mundo, mediana, sozinho (rodada limpa) | 2,97 ms | 2,89 ms |
| FPS, sozinho na cidade (rodada limpa) | 101,2 | 101,5 |
| FPS, 25 jogadores (rodadas limpas) | 89,8 / 88,0 | 88,0 |

O FPS não mudou além da variação entre rodadas: neste display a thread de renderização é o
limite do quadro. Imagens congeladas da mesma cena: a base contra ela mesma difere em 13,3 %
dos pixels e a base contra o depois em 9,9 % e 7,9 %, o mesmo piso.

Três capturas dividiram a GPU com trabalho de outra frente (VRAM acima de 2.734 MiB) e estão
marcadas na evidência.

## O que foi medido e não adotado

- **Compilação com LTO e uma unidade de código por crate.** O projeto não define perfil de
  compilação. Medi: cidade 99,0 / 97,7 FPS no padrão contra 102,9 / 95,6; floresta 122,9 /
  113,7 contra 125,9 / 125,8; 25 jogadores 88,2 contra 85,2. Sem ganho além da variação, e o
  build limpo leva 19 minutos. Não adotei.
- **Limite de bytes enviados à GPU por quadro.** Em 1.400 quadros houve um envio de 6,4 ms.
  Sem cena que mostre o engasgo, não há como provar o ganho.
- **Reconstruir agora todos os painéis fechados.** São mais de vinte painéis e cada um precisa
  de teste próprio com o painel aberto. Ficou como regra para painéis novos e como lista
  ordenada de dívida.

## Validação executada

- `cargo test --release -p tbg-world-client --lib`: 326 testes passaram, 3 ignorados.
- Builds release do cliente, normal e de diagnóstico, com no máximo dois jobs e sob a trava
  compartilhada.
- `cargo fmt --all -- --check`, `scripts/refresh-content-catalog.py --check`,
  `scripts/check-frame-rules.py`, `cargo metadata --locked` e `git diff --check`: sem
  apontamentos. Um arquivo de teste com `sleep` e leitura de relógio fez a guarda falhar, como
  esperado, e foi removido.
- Capturas no display privado com GPU, intercaladas entre antes e depois.
- Não rodei as suítes do servidor, do core e do loadtest: o código deles não mudou.

## Limites e próximos passos

1. Converter o painel de configurações e o mapa cheio para nascerem ao abrir: tira 277 dos 547
   nós ocultos. Precisa de teste de cada painel aberto.
2. A sessão real (COSMIC), Windows e o perfil automático da Intel não foram medidos nesta
   etapa.
3. O launcher, a cena offline e o Asset Lab ainda não instalam o módulo base; cada um precisa
   de medição antes.
