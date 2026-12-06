# Expansão 01 — Relatório: cabelo "transparente" no jogo

**Branch** — `fix/origins-hair-prepass`, a partir de `origin/main`
(`3fdd13f7`, Origins 0.9.3). Esta é a etapa 1 do pedido de expansão de
2026-12-06 e vai sozinha para a `main`: não muda protocolo, servidor, banco
nem conteúdo.

**Estado** — corrigido e verificado no Linux nativo, nos quatro perfis
gráficos. Windows não foi verificado.

## O que acontecia

O cabelo do explorador aparecia claro e vazado no jogo, mostrando o fundo
do quadro no lugar dos fios. No criador de personagem e no Asset Lab ele
aparecia certo.

As camadas externas do cabelo ficam mais ralas por um valor gravado nos
vértices. A passagem principal do renderizador levava esse valor em conta
ao decidir quais fios desenhar. A passagem de profundidade, que toda câmera
do mundo roda antes, não levava. Ela marcava como "ocupado" um ponto onde
depois nada era desenhado, e o que estava atrás também não aparecia ali.
Sobrava a cor de fundo.

O criador e o Asset Lab não usam essa passagem de profundidade. Por isso o
defeito nunca apareceu nas capturas de asset.

## O que mudou

- A passagem de profundidade e a de sombra agora testam o mesmo valor que a
  passagem principal (`third_party/bevy_pbr`, registrado em
  `ORIGINS-PATCH.md`).
- O Asset Lab ganhou a opção `--depth-prepass`, que renderiza a captura pelo
  mesmo caminho da câmera do jogo. Esse tipo de defeito passa a aparecer
  na captura.
- Um teste focado (C022-I02) trava a regra no shader.

Nenhum asset, textura, material ou limite foi alterado. O visual aprovado do
cabelo é o mesmo.

## O que foi medido

Linux nativo, RTX 4060, Vulkan, display privado.

- **Asset Lab**, cabelo preto longo visto por trás, com a passagem de
  profundidade ligada: os pontos com a cor de fundo dentro da silhueta caíram
  de **3 355 para 315**. Duas capturas do visual aprovado, sem a passagem,
  diferem entre si em 422 pontos (a diferença é a fase da animação
  parada). O resultado corrigido fica dentro dessa faixa.
- **No jogo**, explorador montado na Cidade dos Exploradores, quadro
  congelado, nos perfis Low, Medium, High e Ultra: cabelo claro e vazado
  antes, cabelo escuro e cheio depois, nos quatro.

![No jogo: antes em cima, depois embaixo](../evidence/media/origins-hair-prepass/game-before-after.jpg)

Os números completos, os comandos e as imagens do Asset Lab estão na
[evidência](../evidence/ORIGINS-HAIR-PREPASS.md).

## Validação

Sob a trava compartilhada de compilação, com dois jobs:

- `cargo build --release --locked -p tbg-world-client` — concluído;
- `cargo test --release --locked -p tbg-world-client --lib -- appearance:: asset_lab::`
  — 19 passaram, 1 ignorado, 0 falharam;
- `cargo build --release --locked -p tbg-world-server` — concluído (usado no
  mundo local das capturas e no pacote);
- `cargo fmt --check` e `git diff --check` — limpos.

A suíte completa não rodou. A mudança é um shader, uma opção do Asset Lab
e um teste.

## Não verificado

- Windows.
- Custo de quadro. O shader de profundidade e de sombra dos meshes com
  recorte e cor de vértice ganhou uma multiplicação. Não fiz medição de
  tempo.
- Barbas, sobrancelhas e os outros estilos de cabelo, um a um. Usam o mesmo
  caminho de material do estilo capturado.
- Outros jogadores vistos de longe (LOD1 em diante) não foram capturados à
  parte.

## Instalação local

O build Linux desta branch foi instalado localmente. Ele substitui o build
da PR #184 (`cddee03f`) que estava instalado. Este build parte da `main` e
não contém as mudanças de desempenho daquela PR.
