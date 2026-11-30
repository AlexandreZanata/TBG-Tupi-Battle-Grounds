# Raptor Gameplay Prototype 01

O cliente abre o treino **Ancestral Forest — Test Grounds** com o
`raptor_forest`, um percurso de terra e um totem. O modo funciona
offline, sem credencial, e registra as mordidas de treino em memória.
O cliente consulta o alcance de 2,50 m e o cooldown de 1 s do
`contact-strike`. O acerto é validado pela regra de treino antes de
iniciar o clipe. O anel de impacto acompanha a animação.
[Decisão do protótipo](../decisions/ADR-0021-offline-raptor-prototype.md)

## Execução local

Na raiz da worktree do Origins, execute o binário Linux preparado nesta
sessão.

```sh
cd /data/tbg-origins-af00
/data/tbg-origins-af-target/debug/tbg-world-client --raptor-prototype
```

Em outro checkout, compile e execute com o mesmo argumento, conforme o
[guia de desenvolvimento](../DEVELOPMENT.md#raptor-gameplay-prototype-01).
No navegador desktop, sirva o resultado do Trunk em loopback e escolha
**Play the offline raptor prototype**. Clique no canvas para ter foco.

| Controle | Ação |
| --- | --- |
| WASD ou setas | Caminhar |
| Clique esquerdo ou Tab | Selecionar o totem |
| Espaço | Morder o totem selecionado dentro do alcance |
| Roda do mouse | Ajustar o zoom |
| F1, F2 e F3 | Alternar o preset da câmera |
| F4 | Ocultar ou mostrar diagnósticos |

## Raptor e animação

A receita do piloto conserva o contorno, os 2.176 triângulos, as UVs, o
material e a textura original de 512 × 512. A Asset Factory acrescenta
28 juntas `theropod_light_v1`, pesos regionais normalizados com até
três influências e os três clipes no mesmo GLB. O arquivo pesa 371.540
bytes e a revisão do Asset Registry é 18. A simulação local usa passos
de 7 cm a 20 Hz. Os clipes são amostrados a 30 Hz e a transição do
cliente usa 150 ms. [Receita](../../asset_source/creatures/raptor_forest.json) · [Catálogo](../assets/ASSET-CATALOG.md)

| Clipe | Duração | Comportamento |
| --- | ---: | --- |
| Idle | 2,4 s | Ciclo com respiração, cabeça e cauda |
| Walk | 1,0 s | Ciclo no lugar, com apoio alternado, cinemática inversa das pernas e cadência proporcional à velocidade real. A referência é 1,40 m/s. |
| Attack | 0,8 s | Mordida de uma execução, com antecipação, avanço, contato visual no quadro 7 a 30 Hz e recuperação |

A inspeção do GLB no Blender mediu deslocamento zero na raiz,
mesma posição dos tornozelos nas extremidades do ciclo Walk e
erro de compensação do pé em apoio inferior a 1 µm no ritmo
de referência. O pé em balanço teve entre 5,9 e 136,0 mm de
folga nas amostras a 30 Hz. A mandíbula flexiona durante
a antecipação. O focinho original é uma malha fechada, por isso a
abertura física e o interior da boca continuam pendentes. A revisão
automática de aprovação rejeitou a edição dessa topologia por
conflito com a preservação da malha. O piloto usa a flexão animada
e o alcance visual do pescoço para mostrar a mordida.

```sh
python3 tools/assets/cli.py build raptor_forest
python3 tools/assets/cli.py validate raptor_forest
python3 tools/assets/cli.py registry --check
```

AF04 e AF05 avançaram no piloto. Os outros dois raptors continuam
publicados como modelos estáticos. A montagem experimental com as mesmas
juntas e clipes passou pela validação estrutural nas duas outras anatomias.
Faltam a revisão visual das poses nesses modelos, Run, Hit, Death e a
aprovação artística. [Estado da Asset Factory](../assets/STATUS.md)

## Câmera e floresta

| Preset | Tecla | Inclinação | Azimute | Distância inicial |
| --- | --- | ---: | ---: | ---: |
| A · Trail | F1 | 45° | 45° | 12 m |
| B · Overlook | F2 | 58° | 45° | 18 m |
| C · Close | F3 | 34° | 30° | 7,5 m |

A câmera usa 45° de campo de visão, suavização exponencial de
8 s⁻¹ e zoom de 6 a 20 m. O terreno e obstáculos podem limitar
a distância efetiva. A câmera elevada, a leitura da silhueta e o alvo
visível aproveitaram a referência de Dino Storm. A trilha, o totem
e a identidade visual do raptor são do TBG.
[Galeria oficial de Dino Storm](https://dinostorm.com/en/media/)

A cena usa 96 × 96 m com a seed 236117. Como o registry não tinha
assets ambientais publicados, foram criadas malhas de teste simples
para árvores, arbustos, samambaias, grama, rochas, solo, trilha e totem.
As cinco malhas de vegetação e rochas usam instâncias e os mesmos
handles de material. Árvores, pedras e o totem têm colisores
simplificados. A cena usa luz direcional, luz ambiente e frustum
culling padrão do Bevy. O raptor carrega o LOD 0 de forma assíncrona.
[Layout declarativo](../../content/prototype/ancestral_forest.json)

## Arquivos

- `tools/assets/factory/` e `tools/assets/generators/` recebem a
  variante animada do template, o rig, os pesos e o bake dos clipes.
  `asset_source/creatures/raptor_forest.json`, o GLB, a procedência
  e o registro publicam o piloto local.
- `crates/tbg-world-client/src/prototype/` contém movimento, animação,
  câmera, floresta, totem e interface de diagnóstico. O executável e
  `crates/tbg-world-client/index.html` expõem a entrada de treino.
- `crates/tbg-world-core/src/movement.rs` permite usar a mesma
  integração por eixo com um teste local de colisão. O jogo online
  mantém o teste de colisão das regiões e sua autoridade de servidor.
- `docs/` registra a execução, as fases AF, a decisão offline e a
  correspondência de apresentação.

## Validação e evidências

[Evidências, comandos exatos e resultados por plataforma](../evidence/RAPTOR-PROTOTYPE-01.md)

Os arquivos de captura estão em `.local/evidence/RAPTOR-01/` nesta
worktree. A visualização de arte usa Blender 4.5.17 LTS. As imagens
e os vídeos do jogo usam a janela do cliente e entradas reais de
teclado e mouse.

| Evidência | Arquivo |
| --- | --- |
| Blender, Idle | `blender/idle.png` |
| Blender, seis momentos do Walk | `blender/walk-cycle.png` |
| Blender, antecipação, mordida, impacto e recuperação | `blender/attack-sequence.png` |
| Linux, câmera A e diagnósticos | `linux/01-camera-a-idle.png` |
| Linux, câmera B e visão geral | `linux/02-camera-b-overview.png` |
| Linux, câmera C | `linux/03-camera-c.png` |
| Linux, caminhada, seleção e mordida | `linux/raptor-prototype.mp4` |
| Linux, percurso com a câmera B | `linux/ancestral-forest-trail.mp4` |
| Chrome WebGL2, mordida e impacto | `web/06-bite-contact.png` |
| Chrome, comparação de câmeras e HUD oculto | `web-controls/02-camera-b.png`, `web-controls/03-camera-c.png`, `web-controls/04-hud-hidden.png` |
| Blender, sequência animada | `blender/raptor-motion.mp4` |

O Linux registrou 15 a 34 FPS e 29,6 a 65,2 ms durante a captura, com
498 entidades e LOD 0. No Chrome WebGL2, depois da inicialização, as
amostras ficaram em 43 a 51 FPS e 19,8 a 23,1 ms, com 494 entidades e
LOD 0. São amostras do HUD nos ambientes de captura. O Chrome confirmou
a caminhada a 1,40 m/s, o clique, a mordida, o retorno a Idle, as
três câmeras e a alternância do HUD.

## Limites desta entrega

O treino tem um piloto e um totem. A mensagem textual mantém o resultado
da última tentativa de ataque. O contador numérico mostra o cooldown
atual. Os tempos percentis,
memória residente, submissões de desenho e carga de produção continuam
pendentes. A comparação exata entre alvos desktop e os casos Windows e
viewport redimensionado precisam de evidência. O CI rápido de beta
segue a política já registrada. A validação ampla fica para a etapa
autorizada de release.
