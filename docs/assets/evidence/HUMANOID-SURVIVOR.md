# Sobreviventes da fronteira — anatomia dos personagens

O proprietário escolheu **A · Explorador de Fronteira** em 2 de dezembro de 2026. O piloto partiu de `human_base` no commit `9f57a92b`. As primeiras capturas do original foram feitas antes da edição do gerador. As alternativas B e C foram exportadas para diretórios privados. Após a escolha, os cinco personagens restantes receberam a base A, com a identidade visual de cada receita.

![As três propostas renderizadas de seus GLBs](humanoid-refinement/propostas.webp)

## Corpo, rosto e vestuário

A receita mantém o adulto de referência de 1,75 m em A-pose. A altura externa do Explorador, incluindo o cabelo, mede 1,759 m na malha exportada. O volume da caixa torácica, o relevo das clavículas e escápulas, a transição do oblíquo, os braços, coxas e panturrilhas derivam de massas dimensionadas nos marcos do esqueleto. A escultura corporal subdividida usada no bake contém 2.173.136 triângulos. A porção correspondente da malha do piloto usa 1.014. A figura de argila isola essa superfície para compará-la na pose de referência.

![Escultura corporal e superfície usada pelo jogo](humanoid-refinement/escultura.webp)

Os anéis da mandíbula e do crânio controlam as proporções do rosto. As pálpebras partilham vértices com a abertura orbital. A esclera segue uma curvatura própria, e íris e pupila usam a região correspondente do atlas. A sutura labial acompanha a superfície da pele. As orelhas têm borda e cavidade. As mechas opacas nascem da linha do cabelo e convergem para a coroa. A barba varia por personagem. Uma mão tem quatro dedos separados, polegar em oposição, unhas e pesos distribuídos entre a palma, o grupo dos dedos e o polegar.

A túnica de viagem inclui barras abertas sobre as coxas, cinto, bandoleira, fivela, punhos e bolsa. A roupa continua usando uma primitiva e um material. O atlas contém cor, normal e o mapa combinado de oclusão, rugosidade e metal. A projeção Cycles ocupa a metade esquerda. A direita reserva ilhas para rosto, olhos, cabelo, tecido e acessórios. Os seis GLBs podem usar o mesmo conjunto de shaders do cliente. Animação facial e simulação física de tecido e cabelo ficam para uma etapa futura.

![Comparação do rosto, mão, tecido e topologia](humanoid-refinement/anatomia.webp)
![Frente, perfil e costas do modelo exportado](humanoid-refinement/vistas.webp)

## Aparências jogáveis

O soldado preserva o capacete e o uniforme camuflado. O colete segue o tórax e três bolsos rasos têm foles e abas modelados. A batedora preserva a trança, o porte mais esguio e a faixa azul-esverdeada. Seu perfil facial e a receita da despenseira usam densidade de barba zero. Os retratos 224 × 256 e os dois turntables de oito ângulos de cada aparência vêm dos GLBs publicados pela Factory. O portal de cadastro incorpora esses mesmos PNGs no servidor compilado.

![Três personagens jogáveis exportados](humanoid-refinement/jogadores.webp)

## Trabalhadores do posto

O agricultor veste camisa azul-esverdeada e chapéu de palha. A copa oca e a aba com a frente levantada deixam as sobrancelhas e o rosto visíveis sob o chapéu. A despenseira usa avental com dois bolsos sobre o quadril e prende o cabelo num coque. O carreteiro usa uma pala curta de couro, gola de trabalho, alça diagonal e bolsa nas costas. Cada roupa acompanha os pesos do rig comum e usa o atlas do próprio trabalhador.

![Vestuário e rostos dos três trabalhadores](humanoid-refinement/trabalhadores.webp)

## Animação, encaixes e contatos

A hierarquia de 27 juntas, os nove sockets e as durações dos 16 clipes registrados foram comparados nos GLBs original e aprovado. A pose de referência mais larga do piloto desloca as juntas, no máximo, 2,96 mm. O contato da sela é calculado sobre a geometria entre as coxas. Sua coordenada de repouso varia 31,39 mm em relação ao original. Os clipes de montar e desmontar são produzidos novamente com esse ponto. Na composição do modelo final com o raptor e a sela, os dois anchors coincidem a 0,000 mm no repouso. A distância da base do dedo do pé à superfície mais próxima da sela, amostrada em RideIdle, RideWalk e RideRun, é 14,61 mm nos dois lados, tal como no original. Essa medida inclui a espessura da bota.

Um segundo ensaio compara os vértices com mais de 50% de influência da coxa ou da canela ao corpo animado do raptor. A superfície vem apenas da malha exportada sob a raiz do GLB. Um primeiro diagnóstico incluiu a esfera auxiliar de dois metros que o importador do Blender cria para desenhar ossos. A medição abaixo exclui essa esfera. A distância assinada usa três raios para classificar o vértice. Valores negativos indicam profundidade sob a superfície. O pior par de todas as amostras aprovadas foi a canela do cavaleiro contra a coxa direita do raptor.

| Clipe e quadro | Original esq. / dir. (mm) | Explorador A esq. / dir. (mm) |
| --- | ---: | ---: |
| RideIdle · 3 | +7,90 / −5,92 | −0,51 / +11,02 |
| RideWalk · 9 | +17,77 / −15,24 | +10,63 / +3,85 |
| RideRun · 6 | +17,69 / −19,27 | +10,32 / −2,34 |

O Blender compara 133 vértices de cada perna do Explorador A e 390/394 no original. A densidade de amostragem acompanha as respectivas topologias. A medição representa a pose exportada antes do IK do cliente. A captura lateral nativa do cavaleiro sentado mostra o contorno da coxa, joelho e bota até o estribo do lado visível. A profundidade por vértice no quadro 6 pós-IK permanece sem medição. [Amostras do modelo original](humanoid-refinement/contacts-original.json) · [Amostras do modelo aprovado](humanoid-refinement/contacts-approved.json)

A pose de espera transfere carga para uma perna, compensa o tronco e usa um ciclo respiratório de 2,4 s. Marcha, corrida, reação, morte, seis poses de combate e transições montadas conservam os eventos e velocidades definidos no projeto. O gerador curva o polegar de apoio da Besta sem transladar a palma. No piloto anterior à correção, a penetração máxima da mão de apoio em Aim era 16,01 mm. O GLB final mede 0,51 mm no mesmo instante, e 0,11 mm no pico do recuo. O mesmo ensaio registra até 10,89 mm localmente na mão de apoio durante a recarga e 3,88 mm na mão direita em Aim. São amostras dos vértices dos dedos contra a superfície da Besta no Blender. O cliente ainda aplica seu IK no socket, e os dedos compartilham articulação. A precisão individual de cada falange fica como limitação. O ensaio mede cortes nos quadros indicados, sem certificar ausência de interseção ao longo de todos os clipes.

![Marcha, corrida e montaria](humanoid-refinement/movimento.webp)
![Mira, disparo e recarga](humanoid-refinement/acoes.webp)

## Malha, orçamento e perfil experimental

| Ativo | Triângulos | Vértices exportados | Bytes GLB | Materiais / primitivas |
| --- | ---: | ---: | ---: | ---: |
| Base anterior · LOD0 | 4.698 | 3.134 | 3.408.560 | 1 / 1 |
| Base anterior · LOD1 | 1.972 | 1.551 | 677.948 | 1 / 1 |
| Explorador A · LOD0 | 4.898 | 3.903 | 3.321.100 | 1 / 1 |
| Explorador A · LOD1 | 2.022 | 1.842 | 689.448 | 1 / 1 |
| Explorador experimental · LOD0 | 10.000 | 7.298 | 3.487.628 | 1 / 1 |

Os índices de vértice de GPU incluem separações de UV, normal e tangente. A família usa no máximo quatro influências por vértice. O original continua recuperável na revisão inicial. O experimental conserva os mesmos clipes, pesos máximos e materiais e permanece fora do registro do jogo. O LOD1 remove as unhas abaixo da escala útil, reduz o atlas a 256² e protege olhos, ponte nasal e lábios durante a simplificação. Ombros, quadris, cotovelos e joelhos ainda dependem da superfície SDF simplificada e dos pesos da família. Mãos, olhos, boca, crânio e acessórios usam amostragem dirigida. A malha do tronco ainda exibe alguma angularidade no extremo de um close. A aprovação escolheu a configuração otimizada para jogadores e NPCs.

![Comparação dos detalhes de perto e de longe](humanoid-refinement/densidades.webp)

A medição com o cliente Linux usa a câmera real e 1, 10, 25, 50 e 100 instâncias. Os tempos de quadro, carregamento, memória, animação e IK são mantidos junto às condições do ensaio. A capacidade de 1.000 jogadores distribuídos depende de uma medição própria do servidor. O Blender CPU comprova os quadros do modelo e da roupa. Capturas equivalentes do Windows e navegador desktop permanecem pendentes. [Medições do cliente e metodologia](../../evidence/SURVIVAL-HUMANOID-PERFORMANCE.md) · [Contrato de apresentação](../../ui/DESKTOP-UI-CONTRACT.md)

## Verificação da família exportada

| Ativo | Triângulos LOD0 / LOD1 | Bytes nos dois LODs | SHA-256 abreviado LOD0 / LOD1 |
| --- | ---: | ---: | --- |
| `human_base` | 4.898 / 2.022 | 4.010.548 | `f04b46ae0872` / `4c863ec1ab99` |
| `frontier_soldier` | 4.900 / 2.024 | 4.124.048 | `121fd712a0a9` / `7cfa991cb74c` |
| `relic_scout` | 4.898 / 2.022 | 4.015.984 | `38b3685256fb` / `2d20239ba8eb` |
| `farmer_grower` | 4.898 / 2.022 | 3.995.640 | `5c3365d10c33` / `f7f9cf1d9263` |
| `farmer_storekeeper` | 4.898 / 2.022 | 3.989.812 | `98d735c6f937` / `7c1abc2fa84c` |
| `farmer_carter` | 4.900 / 2.024 | 4.003.908 | `328abae49180` / `a87f4b977b5c` |

A Factory verificou os doze GLBs em formato binário e seus seis registros, incluindo malha, orientação, materiais, rig, animações, sockets, licença e orçamento. Todas as seis entradas retornaram `passed` com a lista de achados vazia. Todas preservam a hierarquia de juntas, os nomes dos sockets e as durações dos clipes dos respectivos originais. A validação também conferiu dimensões e hashes dos nove PNGs da seleção. A aprovação artística da direção A foi dada pelo proprietário. O estado de revisão visual por versão continua `pending` no registro da Factory. [Métricas e hashes completos](humanoid-refinement/factory-and-portraits.json)

## Reprodução local

Na raiz do repositório, com Blender 4.5 LTS e Python instalados, execute uma geração da Factory por vez. O comando `roster` usa o GLB registrado e escreve o retrato e os dois conjuntos de oito ângulos. O perfil experimental tem sua própria saída privada.

```bash
python3 tools/assets/cli.py build human_base
python3 tools/assets/cli.py build frontier_soldier
python3 tools/assets/cli.py build relic_scout
python3 tools/assets/cli.py build farmer_grower
python3 tools/assets/cli.py build farmer_storekeeper
python3 tools/assets/cli.py build farmer_carter
python3 tools/assets/cli.py roster human_base
python3 tools/assets/cli.py roster frontier_soldier
python3 tools/assets/cli.py roster relic_scout
python3 tools/assets/cli.py validate human_base frontier_soldier relic_scout farmer_grower farmer_storekeeper farmer_carter
blender -b -t 2 --python-exit-code 2 -P tools/assets/previews/human_variants.py -- A /tmp/hum-study/experimental --experimental --record-sculpt
blender -b -t 2 --python-exit-code 2 -P tools/assets/previews/human_study.py -- assets/characters/human_base/lod0.glb /tmp/hum-study/A
blender -b -t 2 --python-exit-code 2 -P tools/assets/previews/human_contacts.py -- assets/characters/human_base/lod0.glb /tmp/hum-study/contacts.json
```

Os parâmetros `height_m`, `shoulder_scale`, `hip_scale`, `build`, `muscularity`, `face_width`, `jaw_width`, `nose_length` e `stubble` são limitados pela receita. `survivor` aceita os estilos inteiros de 0 a 3. `0` preserva a construção anterior. As direções privadas B e C usam a mesma ferramenta de variantes com `--palette-study`, que projeta o tronco a 512 px e mantém o atlas do rosto a 1024².
