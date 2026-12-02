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
| 1 | Anterior | 458,72 | 146,22 | 2,88 | 3,99 | 142,66 | 9,73 | 688,30 | 33,12 |
| 1 | A otimizado | 488,21 | 267,59 | 2,81 | 3,45 | 143,74 | 9,72 | 654,22 | 33,04 |
| 1 | A experimental | 394,79 | 54,81 | 5,59 | 13,27 | 140,15 | 9,33 | 676,39 | 74,39 |
| 10 | Anterior | 521,77 | 253,11 | 2,29 | 3,06 | 159,39 | 47,02 | 641,59 | 30,04 |
| 10 | A otimizado | 494,94 | 153,70 | 2,93 | 4,73 | 177,56 | 50,52 | 691,66 | 99,47 |
| 10 | A experimental | 520,71 | 260,17 | 2,46 | 2,97 | 173,02 | 49,20 | 652,67 | 215,47 |
| 25 | Anterior | 446,78 | 243,14 | 2,83 | 3,61 | 222,90 | 113,27 | 636,91 | 31,81 |
| 25 | A otimizado | 462,51 | 220,72 | 2,71 | 3,43 | 212,36 | 107,80 | 624,63 | 30,46 |
| 25 | A experimental | 472,11 | 241,43 | 2,84 | 3,74 | 201,16 | 105,97 | 633,96 | 27,02 |
| 50 | Anterior | 478,83 | 271,56 | 2,69 | 3,07 | 283,03 | 210,70 | 635,32 | 28,76 |
| 50 | A otimizado | 411,99 | 209,73 | 3,43 | 4,41 | 296,20 | 211,73 | 648,43 | 38,37 |
| 50 | A experimental | 449,46 | 195,19 | 2,95 | 4,26 | 291,44 | 209,72 | 638,01 | 30,84 |
| 100 | Anterior | 354,00 | 155,85 | 3,92 | 5,22 | 465,66 | 431,38 | 640,74 | 110,45 |
| 100 | A otimizado | 364,12 | 192,85 | 3,84 | 4,81 | 434,12 | 424,73 | 639,61 | 36,25 |
| 100 | A experimental | 361,89 | 191,00 | 3,83 | 4,65 | 458,30 | 429,32 | 639,07 | 111,76 |

Cada humano equipado apresentou duas primitivas de malha. A contagem observada foi de 2, 20, 50, 100 e 200 nas cinco cenas, com duas referências de material compartilhadas. Cada captura confirmou uma cadeia de IK ativa por humano. O cliente amostrou uma janela de até 600 quadros após o carregamento e antes da gravação da imagem. O 1% low usa a média dos tempos da cauda mais lenta.

O tempo de animação mede a janela do agendador Bevy que engloba o sistema de animação. O tempo de IK vem de dentro do solucionador e cobre o grupo inteiro. A carga mede até o carregamento de todos os modelos da cena. A memória é o pico residente do processo Linux, que inclui a engine. O laboratório mede o cliente em uma máquina. A carga do servidor para mil conexões distribuídas exige um ensaio de rede separado.

O cliente usado no ensaio tem SHA-256 `25ad59303b55a06b6592d9d1f58021413544b8d8611de9821d051bf8a7b8052c`. Cada linha representa uma passagem independente. A ordem alternada reduz diferenças de carga ao longo do ensaio, mas ainda há variabilidade entre processos, sobretudo ao carregar os modelos.

O perfil A otimizado é o padrão aprovado. O experimental permanece disponível para comparação. A captura com a câmera de jogo e o perfil de mundo online a 1920 × 1080 complementam esta matriz de geometria.

Na câmera de jogo, o explorador ocupa cerca de 150 pixels de altura num quadro de 1920 × 1080. Na mesma posição, com a mesma arma e o mesmo cliente, a diferença mais visível no recorte ampliado está no contorno e nas sombras do rosto. O modelo experimental acrescentou 5.102 triângulos e 166.528 bytes no LOD0. Os quadros foram capturados diretamente do jogo.

![Perfil principal e experimental lado a lado na câmera real](../assets/evidence/humanoid-refinement/camera-jogo.webp)

## Reprodução

```sh
python3 scripts/origins-private-display.py python3 scripts/origins-humanoid-profile.py \
  --client /caminho/tbg-world-client --assets assets --model /caminho/anterior \
  --compare optimized=assets/characters/human_base --compare experimental=/caminho/experimental \
  --output /caminho/crowd-final
```
