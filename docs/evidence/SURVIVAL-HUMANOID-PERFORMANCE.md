# Desempenho dos humanos

Os testes exercitaram o GLB de perto, a animação de mira e a cinemática inversa usada pelo jogo para posicionar a mão de apoio na Besta Tupi. Cada combinação usou o mesmo cliente Linux em release, Vulkan e RTX 4060 Laptop, com área de renderização de 1280 × 720 em um monitor virtual privado. As três versões se alternaram dentro de cada tamanho de grupo.

| Modelo | Triângulos | Vértices exportados | Primitivas | Materiais | GLB em bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Anterior | 4.698 | 3.134 | 1 | 1 | 3.408.560 |
| A otimizado | 4.898 | 3.903 | 1 | 1 | 3.321.100 |
| A experimental | 10.000 | 7.298 | 1 | 1 | 3.487.628 |

## Tempo de quadro, animação e memória

| Humanos | Modelo | FPS médios | 1% low em FPS | p95 em ms | p99 em ms | Animação em µs | IK em µs | RSS de pico em MiB | Carga em ms |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | Anterior | 446,32 | 178,56 | 4,18 | 5,07 | 133,43 | 9,50 | 654,23 | 55,72 |
| 1 | A otimizado | 541,73 | 256,16 | 2,32 | 3,40 | 129,48 | 8,78 | 650,50 | 49,27 |
| 1 | A experimental | 456,81 | 154,84 | 4,31 | 5,70 | 131,86 | 8,87 | 644,48 | 30,27 |
| 10 | Anterior | 503,25 | 195,21 | 3,43 | 4,98 | 163,86 | 49,49 | 655,71 | 102,64 |
| 10 | A otimizado | 354,38 | 116,90 | 5,22 | 6,57 | 194,68 | 56,35 | 654,33 | 46,70 |
| 10 | A experimental | 393,51 | 158,51 | 4,79 | 5,77 | 186,55 | 55,19 | 654,12 | 55,48 |
| 25 | Anterior | 331,54 | 111,19 | 5,38 | 6,29 | 287,59 | 151,64 | 648,48 | 31,91 |
| 25 | A otimizado | 392,42 | 153,66 | 4,66 | 5,79 | 247,74 | 130,05 | 656,48 | 35,41 |
| 25 | A experimental | 413,57 | 164,27 | 4,84 | 5,68 | 290,62 | 146,47 | 654,16 | 32,43 |
| 50 | Anterior | 366,83 | 143,00 | 4,96 | 6,45 | 372,40 | 274,59 | 657,97 | 68,75 |
| 50 | A otimizado | 445,88 | 176,50 | 3,98 | 4,81 | 299,71 | 230,42 | 654,98 | 54,64 |
| 50 | A experimental | 296,35 | 118,00 | 6,32 | 7,33 | 411,75 | 301,85 | 657,67 | 70,40 |
| 100 | Anterior | 291,00 | 107,08 | 6,69 | 8,48 | 434,70 | 433,72 | 669,46 | 32,59 |
| 100 | A otimizado | 261,59 | 116,83 | 6,44 | 7,88 | 570,63 | 541,83 | 658,07 | 54,62 |
| 100 | A experimental | 344,21 | 120,55 | 5,71 | 7,30 | 584,81 | 553,36 | 657,71 | 43,90 |

Cada humano equipado apresentou duas primitivas de malha. A contagem observada foi de 2, 20, 50, 100 e 200 nas cinco cenas, com duas referências de material compartilhadas. Cada captura confirmou uma cadeia de IK ativa por humano. O cliente amostrou uma janela de até 600 quadros após o carregamento e antes da gravação da imagem. O 1% low usa a média dos tempos da cauda mais lenta.

O tempo de animação mede a janela do agendador Bevy que engloba o sistema de animação. O tempo de IK vem de dentro do solucionador e cobre o grupo inteiro. A carga mede até o carregamento de todos os modelos da cena. A memória é o pico residente do processo Linux, que inclui a engine. O laboratório mede o cliente em uma máquina. A carga do servidor para mil conexões distribuídas exige um ensaio de rede separado.

O cliente usado no ensaio tem SHA-256 `2ef07f283f848199d29b6541d29c84a418e501615eb22ce653937cde46d961c5`. Cada linha representa uma passagem independente. A ordem alternada reduz diferenças de carga ao longo do ensaio, mas ainda há variabilidade entre processos, sobretudo ao carregar os modelos.

Com 100 personagens, o A otimizado mediu 261,59 FPS de média e 116,83 FPS no 1% low. Na passagem experimental foram 344,21 e 120,55. A variação entre as passagens limita a inferência sobre o efeito isolado da contagem de triângulos. A escolha aprovada leva em conta a silhueta na câmera do jogo, o orçamento geométrico e o tamanho do arquivo. O perfil A otimizado é o padrão aprovado. O experimental permanece disponível para comparação. A captura com a câmera de jogo e o perfil de mundo online a 1920 × 1080 complementam esta matriz de geometria.

Na câmera de jogo, o explorador ocupa cerca de 150 pixels de altura num quadro de 1920 × 1080. Na mesma posição, com a mesma arma e o mesmo cliente, a diferença mais visível no recorte ampliado está no contorno e nas sombras do rosto. O modelo experimental acrescentou 5.102 triângulos e 166.528 bytes no LOD0. Os quadros foram capturados diretamente do jogo na revisão integrada anterior aos ajustes de CPU e do minimapa, com os mesmos GLBs de personagem e arma. Os tempos da tabela foram medidos novamente no executável final.

![Perfil principal e experimental lado a lado na câmera real](../assets/evidence/humanoid-refinement/camera-jogo.webp)

## Reprodução

```sh
python3 scripts/origins-private-display.py python3 scripts/origins-humanoid-profile.py \
  --client /caminho/tbg-world-client --assets assets --model /caminho/anterior \
  --compare optimized=assets/characters/human_base --compare experimental=/caminho/experimental \
  --output /caminho/crowd-sealed
```
