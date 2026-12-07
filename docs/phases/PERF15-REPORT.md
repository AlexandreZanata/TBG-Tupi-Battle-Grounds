# PERF15 — Relatório: fluidez do multiplayer em Ultra

**Branch** — `perf/origins-ultra-multiplayer-fluidity`, a partir de `3fdd13f7` (0.9.3).

**Estado** — Entregue para revisão em PR. Nada foi publicado em produção nem no servidor
público. O visual do Ultra é o mesmo, com prova por imagem. As metas de 120 FPS e P95 de
8,33 ms **não foram atingidas no display de captura**; a sessão real (COSMIC, painel de
165 Hz) ainda não foi medida.

Evidência completa, em inglês: [fluidez do multiplayer em Ultra](../perf/evidence/ULTRA-MULTIPLAYER-FLUIDITY-2026-12-06.md).
Decisões: [ADR-0058](../decisions/ADR-0058-held-direction-prediction.md) e
[ADR-0059](../decisions/ADR-0059-frame-schedule-executor.md).

## Causas, da maior para a menor

1. **A GPU estava presa num limite de energia (ambiente, não código).** Desde 04/12 às 16:46 o
   driver marcava `SW Power Cap` e `SW Thermal Slowdown` sem parar, mesmo em repouso. O mesmo
   build, na mesma cena, rendia 45,7 FPS preso e 90,8 FPS depois de reiniciar o `nvidia-powerd`
   (com a sua autorização). Foi a maior perda de fluidez e coincide com o período das
   atualizações recentes. Pode voltar: o laboratório agora registra esse estado em cada captura.
2. **O personagem local dava trancos (jogo, corrigido).** O servidor anda uma vez por tick
   de 50 ms na direção mantida. O cliente previa um passo por mensagem enviada. Com qualquer
   atraso ou agrupamento de mensagens os dois divergiam, e cada divergência virava um par de
   correções de 11 a 15 cm. Como a câmera em terceira pessoa é rígida ao personagem, a tela
   inteira dava o tranco. Com 25 jogadores em volta eram 2,4 correções por segundo.
3. **A atualização do mundo tinha cauda longa (jogo, corrigido).** Nenhum sistema era pesado.
   O executor multithread do Bevy entrega cada um dos cerca de 170 sistemas por quadro ao pool
   de threads, e o quadro esperava essas entregas, ainda mais com a máquina ocupada. Os
   sistemas agora rodam em ordem na thread dona de cada mundo. O grafo de renderização e os
   laços paralelos internos continuam paralelos.
4. **No display de captura, a thread de renderização limita o quadro (não corrigido).** Em
   Ultra ela gasta cerca de 3,3 ms de trabalho e cerca de 4,9 ms esperando dentro da
   apresentação do driver (`vkQueuePresentKHR`). O compositor de captura não oferece
   sincronização explícita; o COSMIC oferece. É possível que essa espera não exista na sua
   sessão, mas isso é hipótese até ser medido.
5. **O teste de carga não entrava no servidor atual (ferramenta, corrigido).** Sem isso não
   havia como medir multidão na versão base.

## Antes e depois

Explorer City, Ultra, 1920×1080, VSync desligado, display de captura, janelas de 30 s. Só
valores medidos, um por rodada, em rodadas intercaladas com a máquina e a GPU livres de outros
trabalhos.

| Métrica | Sozinho, antes | Sozinho, depois | 25 jogadores, antes | 25 jogadores, depois |
|---|---|---|---|---|
| FPS médio | 89,2 / 89,6 | 94,7 / 95,4 | 79,7 / 75,4 | 80,9 / 82,1 |
| Quadro P95 (ms) | 15,27 / 15,09 | 12,90 / 13,74 | 16,60 / 19,43 | 16,97 / 15,94 |
| Quadro P99 (ms) | 19,29 / 17,38 | 14,94 / 16,51 | 20,38 / 22,74 | 20,85 / 18,88 |
| 1 % low (FPS) | 46,4 / 53,4 | 60,4 / 56,0 | 42,9 / 40,4 | 44,2 / 49,3 |
| 0,1 % low (FPS) | 39,9 / 46,4 | 45,2 / 46,8 | 34,5 / 33,4 | 35,5 / 43,9 |
| Microtravamentos por minuto (quadros acima de 16,7 ms) | 154 / 82 | 20 / 46 | 224 / 644 | 280 / 174 |
| Quadros acima de 33,3 ms | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| CPU: atualização do mundo, mediana (ms) | 5,43 / 5,46 | 3,35 / 3,18 | 7,71 / 8,86 | 5,88 / 5,68 |
| CPU: atualização do mundo, P99 (ms) | 15,00 / 12,50 | 7,16 / 8,51 | 18,01 / 19,59 | 15,94 / 13,81 |
| GPU: soma das passagens (ms) | 4,12 / 4,22 | 4,28 / 4,28 | 5,18 / 5,17 | 5,16 / 5,28 |
| Correções de posição por segundo | 0,00 / 0,17 | 0,00 / 0,17 | 2,47 / 2,43 | 0,00 / 0,13 |
| Variação da velocidade na tela | 16,5 % / 15,6 % | 3,1 % / 3,4 % | 31,2 % / 35,0 % | 3,0 % / 3,3 % |
| RAM do cliente (GiB) | 3,1 | 3,1 a 3,2 | 3,1 a 3,2 | 3,1 |
| VRAM em uso (GiB) | 2,67 | 2,67 | 2,67 | 2,67 |
| Passo do servidor, P99 (ms) | não medido | não medido | 1,5 / 2,4 | 2,7 / 2,0 |
| Draw calls | não medido | não medido | não medido | não medido |

Outras cenas, mesmo método:

| Cena | FPS antes | FPS depois | P99 antes (ms) | P99 depois (ms) |
|---|---|---|---|---|
| Cidade com atraso de 25 ms e variação de 0 a 30 ms | 85,7 / 87,9 / 88,8 | 94,3 / 93,7 | 19,56 / 18,77 / 18,06 | 18,29 / 17,40 |
| Floresta, sozinho | 98,7 / 107,7 | 110,6 / 114,5 | 18,11 / 16,46 | 15,78 / 15,61 |

Notas:

- "Variação da velocidade na tela" é o quanto a velocidade desenhada do personagem oscila de
  um quadro para o outro enquanto ele anda. É o número que mais corresponde à sensação de
  tranco: caiu de 16 a 35 % para 3 %.
- Com 25 jogadores o FPS médio foi de 78 para 81, dentro da diferença entre rodadas. O ganho
  ali está no movimento, não no FPS.
- **Draw calls:** não contados nesta frente. A contagem de 04/12 deu 85 por quadro nesta cena
  em High, e nada do que mudou aqui altera o que é desenhado.
- O código do servidor não mudou. Com 26 jogadores o passo do mundo ficou em no máximo 3,0 ms
  no P99 e nenhum tick atrasou em 4.876 por rodada. As metas são 20 ms no P95 e 35 ms no P99.
- Cinco capturas dividiram a máquina com um render do Blender de outra frente e ficaram fora
  da tabela. Estão listadas na evidência.

## Sessão longa

Dez minutos em Explorer City, Ultra, andando, com oito jogadores-robô circulando. Sem
degradação: o primeiro minuto rodou a 97,5 FPS e o décimo a 103,4, com P99 de 14 a 17,5 ms e
nenhum quadro acima de 33,3 ms nos minutos em que a máquina estava livre. A RAM do cliente
ficou em 3,0 GiB nos dois primeiros minutos e estável em 2,1 GiB depois. A VRAM em uso ficou
em 2,67 GiB. Houve duas correções de posição nos dez minutos. Nos minutos 2 a 4 um render do
Blender de outra frente ocupou a CPU e a GPU: o jogo caiu para 59 a 75 FPS, com 92 a 149 quadros
acima de 33,3 ms por minuto. Isso é disputa de máquina, não do jogo, e mostra o quanto outros
programas pesados abertos afetam a fluidez.

## Qualidade visual

Nenhuma configuração do Ultra foi alterada: resolução, texturas, sombras, vegetação, distância
de visão, LOD e animação são os mesmos. Prova por imagem congelada da mesma cena: a base contra
ela mesma difere em 3,5 % dos pixels (criaturas que o servidor move), e a base contra esta
branch difere em 5,0 % e 5,1 %, no mesmo piso. A primeira comparação tinha mostrado 52 % de
pixels com diferença de 1 a 3 níveis. A causa era a ferramenta de captura, que congelava um
quadro fora de fase, e ela foi corrigida.

## O que mudou no jogo

- A previsão do personagem local segue a regra do servidor: um passo por tick na direção
  mantida. A correção, quando existe, some em 250 ms em vez de mover a imagem de uma vez. O
  atraso entre o comando e a imagem é o mesmo de antes. Protocolo, cadência de mensagens e
  servidor não mudaram.
- Os sistemas de cada quadro rodam em ordem, sem passar pelo pool de threads.
- O `bevy_pbr` embarcado deixou de disparar vinte varreduras paralelas vazias por quadro.
- Ferramentas novas: `scripts/origins-fluidity-lab.py`, a linha do tempo por quadro
  (`TBG_FRAME_TIMELINE`) e o tempo por sistema (`--features system-trace`).

## Validação executada

- `cargo test --release -p tbg-world-client --lib`: 326 testes passaram, 3 ignorados.
- Builds release separados de cliente, servidor e loadtest, com no máximo dois jobs e sob a
  trava compartilhada.
- Capturas no display privado com GPU, intercaladas entre antes e depois, em duas ou três
  rodadas por cena.
- `cargo fmt --all -- --check`, `scripts/refresh-content-catalog.py --check`,
  `cargo metadata --locked` e `git diff --check`: sem apontamentos.
- `cargo test --release -p tbg-world-loadtest` com o banco de teste: 2 passaram e 2 falharam
  (`p12_load_contract`: reconexão e leitor lento). As mesmas duas falham do mesmo jeito no
  commit base `3fdd13f7`, então já estavam quebradas na main. Essa suíte usa PostgreSQL e não
  roda no CI. Não corrigi aqui.
- Não rodei a suíte do servidor nem o bench de capacidade: o código do servidor não mudou.
  Windows não foi medido.

## O que mexi na máquina

- Reiniciei o `nvidia-powerd`, com a sua autorização, para sair do limite de energia. Para
  isso troquei o perfil de energia para Performance e voltei para Balanced.
- Baixei os pacotes do Sway com `apt download` para uma pasta de trabalho, sem instalar nada
  no sistema, para ter um display de captura com GPU.
- Não encerrei nenhum processo seu nem de outras frentes.

## Limites e próximos passos

1. **Medir na sua sessão real.** É o que falta para saber se a espera na apresentação existe
   fora do display de captura. São cerca de 40 s com o jogo aberto na sua tela.
2. Se a espera existir também lá, o caminho é tirar a apresentação do caminho crítico da thread
   de renderização. É uma mudança no laço do renderizador e merece fase própria.
3. Custo de multidão na thread de renderização: 25 jogadores somam cerca de 1,5 ms ao quadro
   mediano.
4. Custos menores no mundo principal: interface (cerca de 1,2 ms, com 498 de 649 nós ocultos),
   visibilidade (1,2 ms) e transformações (0,7 ms).
5. Jogar em tela cheia mantém o Adaptive Sync do painel ativo no COSMIC.
