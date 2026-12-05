# PERF14 — Relatório: cache de skinning na GPU

**Branch** — `perf/origins-gpu-skin-cache`. A fase partiu de `a2516fd3`
(spec aprovada) e de `06f2ed97`, o merge de `origin/main` (`36917d48`)
feito no portão de entrada.

**Estado** — **Parada no portão do SC00 (2026-12-05).** O probe recuperou
**1,14 ms** nas três passagens com 25 jogadores. A regra exige pelo menos
2,0 ms. Nenhum código entrou na branch, então não há nada a reverter. Os
passos SC01 a SC08 não foram executados. O [handoff para agentes](PERF14-HANDOFF.md)
registra o que não repetir e onde estão os rascunhos.

## Nível de validação

Modo de frente de trabalho, sem suíte. Rodei só o que o portão de entrada e
o SC00 pedem, sob as travas compartilhadas:

- quatro builds release em chamadas separadas: servidor, loadtest, cliente
  base e cliente de diagnóstico;
- quatro capturas de multidão na Intel, em ordem ABBA.

Nenhum `cargo check` nem teste rodou, porque nenhum código Rust foi
commitado.

## Portão do SC00

O cliente de diagnóstico (`$W/runs/skin/sc00-diag.patch`, nunca
commitado) desenha os meshes com skin na pose de repouso, com a transformação
do mesh. Ele não faz a mistura de juntas, o laço de morph nem a leitura das
juntas. É o vertex shader mais barato que um cache pode oferecer.

Configuração: Intel UHD, perfil automático (Low, escala 0,6, FXAA), Explorer
City, `--crowd 25`, 30 s por rodada. Os tempos são de GPU, em ms.

| Rodada | FPS | Quadro médio | Prepass | Sombra | Principal | Soma das três |
|---|---|---|---|---|---|---|
| base r1 | 38,4 | 26,05 | 2,90 | 2,87 | 12,64 | 18,41 |
| diag r1 | 37,7 | 26,53 | 2,18 | 2,34 | 12,76 | 17,29 |
| diag r2 | 37,6 | 26,60 | 2,17 | 2,46 | 12,57 | 17,21 |
| base r2 | 35,3 | 28,32 | 2,87 | 2,85 | 12,64 | 18,36 |
| **Média base** | 36,9 | | 2,885 | 2,857 | 12,643 | **18,385** |
| **Média diag** | 37,6 | | 2,177 | 2,404 | 12,669 | **17,250** |
| **Recuperado** | | | 0,708 | 0,454 | −0,026 | **1,135** |

As duas rodadas de cada lado concordam em menos de 0,1 ms. Os FPS oscilaram
com a carga da máquina (base r2 caiu para 35,3) e não decidem nada aqui.

**Decisão: parar.** 1,14 ms fica abaixo de 2,0 ms. O próprio cache ainda
pagaria o despacho de compute (estimado em 0,5–1,0 ms) e a leitura do
buffer, então não alcançaria os 1,2 ms líquidos da regra de 5 %.

### O que os números mostram

- **O probe funcionou.** As invocações de vertex ficaram idênticas
  (1.386.497 por passagem) e as primitivas recortadas mudaram (921.801 →
  923.607), como esperado para a pose de repouso.
- **As passagens de profundidade não são limitadas pela matemática do
  skinning.** Sem skinning nenhum, a prepass ainda custa 2,18 ms. No C3, a
  mesma prepass sem os meshes com skin custava 0,27 ms. A maior parte do
  custo dos personagens nessas passagens é volume de geometria (cerca de
  1,4 M vértices e 0,9 M triângulos), e um cache não reduz isso.
- **A passagem principal tem um fator de confusão.** Na pose de repouso, as
  invocações de fragmento subiram 9,5 % (1,065 M → 1,166 M), porque os
  braços abertos cobrem mais pixels. A economia de vertex da passagem
  principal, se existe, ficou escondida por esse trabalho extra. As
  passagens de profundidade quase não sombreiam fragmentos (cerca de 35 mil
  nas duas versões), então os 1,16 ms delas são uma medida limpa.

Se o dono quiser tirar a dúvida da passagem principal, um segundo probe
resolveria: calcular o skinning completo, mas emitir a pose de repouso com
um `select` que o compilador não consegue eliminar. Base e probe teriam a
mesma cobertura de fragmentos. São mais um build e duas rodadas, fora do
escopo aprovado, por isso não o executei.

## Portão de entrada

- Merge de `origin/main` sem rebase, no commit `06f2ed97`.
- Servidor e loadtest refeitos a partir de `06f2ed97`, em
  `$W/bin/SK/server` e `$W/bin/SK/loadtest`. As entradas existentes de
  `bin/` ficaram intactas.
- Linha de base OFF: a rodada `base r1` acima, 38,4 FPS com quadro médio
  de 26,05 ms.
- Contagens de vértices com skin (`$W/runs/skin/asset-dump.txt`):

| Asset | lod0 | lod1 | Juntas | Morph targets |
|---|---|---|---|---|
| `human_base` | 13.841 (12.397 + 1.444) | 3.841 | 53 | 9, só posição |
| `identity_human` | 13.575 | 3.561 | 53 | 9, só posição |
| `raptor_forest` | 7.301 (6.979 + 322) | — | 28 | — |
| `arco_explorador` | 1.729 | 416 | 5 | — |

- Diretório de build `/data/tbg-origins-skin-cache-target`, semeado por
  cópia de `/data/tbg-origins-perf-consolidate-target`. Depois da cópia,
  `/data` ficou com mais de 30 GB livres.
- `/tmp/tbg-wlr` existia.

## Carga da máquina

A carga ficou entre 10,5 e 13,9 durante as rodadas, vinda de outras frentes.
Um cliente instalado (`03e52002`) estava ligado ao servidor de produção, com
cerca de 1,4 núcleo e a GPU NVIDIA entre 61 % e 100 %. Também rodavam dois
Blender, uma VM e um emulador Android. Não encerrei nenhum processo. Os
registros estão em `$W/runs/skin/sc00/*.host-*.txt` e `*.cpu.txt`.

A trava de captura de GPU ficou ocupada por outra frente (QA do Asset Lab)
entre 10:33 e 10:38. As rodadas pendentes rodaram quando ela liberou.

## Comandos executados

```bash
git fetch origin && git merge origin/main     # 06f2ed97
# Builds, cada um numa chamada, via $W/runs/skin/tools/build.sh:
flock -n -E 75 /tmp/tbg-validation-1000.lock env CARGO_BUILD_JOBS=2 \
  CARGO_TARGET_DIR=/data/tbg-origins-skin-cache-target \
  cargo build --release -p tbg-world-server --bin tbg-world-server
#   … -p tbg-world-loadtest --bin tbg-world-loadtest
#   … -p tbg-world-client --bin tbg-world-client          (base)
#   … -p tbg-world-client --bin tbg-world-client          (diag, com o patch)
# Capturas, via $W/runs/skin/tools/sc00.sh → run.sh:
flock -n -E 75 /tmp/tbg-gpu-capture-1000.lock $W/tools/tierrun.sh \
  $W/runs/skin/sc00/<rodada> $W/bin/SK/<base|diag>/tbg-world-client explorer-city \
  --legacy --repeat 1 --revision 06f2ed97… --preset Auto --adapter Intel \
  --duration 30 --crowd 25 --loadtest $W/bin/SK/loadtest/tbg-world-loadtest
python3 $W/tools/tiersum.py $W/runs/skin/sc00/<rodada>
```

`$W` é `/data/tbg-gfx-perf-work`. Os SHA-256 dos clientes começam com
`08d847c5` (base) e `36d723d7` (diag).

## O que não rodou, e por quê

A parada no SC00 tornou estes itens sem objeto:

- portão do SC03 e estatísticas `INTEL_DEBUG=vs,cs`;
- prova de pixels A, B e C, na Intel e na NVIDIA;
- medição do SC07 e regra de manutenção;
- `cargo test -p bevy_pbr --lib skin_cache`;
- conjunto B no Windows, `cargo check` para `wasm32` e captura no
  navegador.

Nenhuma mudança visual foi entregue, então não há entrada nova no
[contrato de correspondência visual](../ui/DESKTOP-UI-CONTRACT.md) nem
aprovação visual pendente.

## Desvios

1. **P0 é o merge.** A spec previa o cliente `1399c138` como base. O merge
   de entrada mudou o protocolo, então a base passou a ser `06f2ed97`.
2. **Servidor e loadtest próprios.** As capturas usaram
   `$W/bin/SK/server` e `$W/bin/SK/loadtest`, no lugar de `bin/Mserver` e
   `bin/Mloadtest`. Assets e conteúdo vieram desta worktree
   (`TBG_TIER_TREE`).
3. **Linha de base compartilhada.** A rodada OFF do portão de entrada é a
   `base r1` do SC00.
4. **Rascunhos fora do Git.** Enquanto a trava de GPU estava ocupada,
   rascunhei o SC01 ao SC03 (matemática compartilhada, chave
   `TBG_SKIN_CACHE`, blocos, ciclo de vida, tabelas e kernel). Eles nunca
   foram compilados. Guardei tudo em `$W/runs/skin/draft-sc01-sc03/` e,
   como patch único, em
   [`docs/perf/drafts/PERF14-skin-cache-draft.patch`](../perf/drafts/PERF14-skin-cache-draft.patch).
