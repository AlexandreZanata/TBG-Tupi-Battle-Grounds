# Relatório SR00–SR05 — Stylized Realism

Branch local `phase/sr-stylized-realism`, criada a partir de
`phase/origins-game-base` (`78703a8b`) na worktree `/data/tbg-origins-af00`.
Nada foi enviado ao GitHub, mesclado ou publicado. O TBG Classic em
`legacy/tbg-classic/` não foi alterado.
[Decisão ADR-0022](../decisions/ADR-0022-stylized-realism.md) ·
[Roadmap SR](ROADMAP.md) · [Status](STATUS.md) ·
[Evidências](evidence/SR00-SR05.md)

## Resumo

O raptor piloto deixou de ser um loft de 16 lados com 2.176 triângulos
e textura só de cor. Agora é esculpido no Blender a partir de um
esqueleto anatômico e de massas musculares (campos de distância),
polígonizado com OpenVDB (escultura de cerca de 1 milhão de faces, que
nunca sai do Blender), reduzido para 7.418 triângulos no jogo e
"assado" em mapas de cor, normal, rugosidade e oclusão. A mesma malha,
o mesmo rig e os mesmos clipes servem às três propostas de arte. A
câmera ganhou órbita, zoom suavizado, antecipação, tratamento de
oclusão com histerese e névoa. A floresta passou a ser montada por
modelos do Asset Registry sobre um terreno em chunks.

## O que existia (SR00)

| Item | Antes |
| --- | --- |
| Raptor | Template `theropod_light_pilot_v1`, 2.176 triângulos, 1 textura 512 px só de cor, 371.540 bytes |
| Boca | Malha fechada; a mandíbula só se flexionava |
| Floresta | Malhas Rust procedurais facetadas (prismas e bolhas), sem sombras e sem névoa |
| Câmera | Presets 45°/12 m, 58°/18 m, 34°/7,5 m; sem órbita; teclas relativas ao mundo |
| Desempenho (RAPTOR-01, Xvfb) | Linux 15–34 FPS; Chrome 43–51 FPS |

Os arquivos v1 foram preservados em `.local/evidence/SR/baseline/` e
renderizados com o mesmo estúdio usado depois (`renders/before-*`).

## Raptor piloto (SR01)

- **Anatomia** baseada em dromeossaurídeos grandes (*Deinonychus*,
  *Utahraptor*): tíbia maior que o fêmur, metatarso curto, segundo dedo
  erguido com a garra em foice, dedos III e IV de apoio, caudofemoral
  ligando coxa e cauda, cauda longa e rígida, braços dobrados com três
  dedos. [Referências e estilização](ANATOMY.md)
- **Estilização declarada**, não apresentada como reconstrução: cabeça
  8% maior, pescoço mais alto e grosso, escamas em vez de penas, dentes
  levemente visíveis, sobrancelha marcada e pupila em fenda.
- **Compatibilidade**: o ID `raptor_forest`, os 28 nomes de juntas
  `theropod_light_v1`, os estados `idle`/`walk`/`attack`, os clipes,
  as durações, a velocidade de referência de 1,4 m/s e o contato da
  mordida no quadro 7 foram mantidos. Como a pose de repouso mudou, o
  template foi versionado para `theropod_light_pilot_v2`; o v1 continua
  servindo aos presets AF03.
- **Garras e dentes** são cascas fechadas rígidas a uma junta.
- **Pesos** vêm da posse anatômica das massas (no máximo 4 influências);
  cabeça e mandíbula se separam exatamente na linha dos lábios.

## Materiais, bake e variações (SR02)

Escamas, escudos dorsais, dobras da garganta, manchas, olhos, gengivas,
dentes e garras são nós procedurais na escultura e chegam ao jogo só
como texels: cor 1024 px, normal 1024 px e ORM 512 px (oclusão,
rugosidade, metálico 0). Um material e uma primitiva por raptor,
tangentes MikkTSpace exportadas. UV com costuras anatômicas (aproveitamento
de cerca de 70% do atlas, contra 30% com projeção automática).

| Proposta | ID | Aparência | Definição muscular | Bytes do GLB |
| --- | --- | --- | ---: | ---: |
| A — natural | `raptor_forest_a` | Tons terrosos, listras discretas, escamas de 7 mm | 0,35 | 3.547.864 |
| B — semirrealista | `raptor_forest` | Pele esverdeada, manchas irregulares, escamas de 8 mm | 0,85 | 3.690.848 |
| C — fantástica | `raptor_forest_c` | Ardósia com faixas laranja e acento turquesa na cabeça | 0,60 | 3.883.428 |

As três têm 7.418 triângulos, 5.374 vértices, as mesmas UVs, o mesmo
rig e os mesmos clipes (teste `tests.test_theropod`). Renders de frente,
lado, costas, perspectiva, wireframe, close da cabeça, pés e quadros de
Idle, Walk e Attack foram feitos no mesmo estúdio, câmera, luz, resolução
e pose usados para o v1.

No protótipo, **F5** alterna A → B → C mantendo a pose.

## Animações (SR03)

- **Idle** 2,4 s: respiração, transferência de peso com os pés fixos,
  olhar da cabeça, mandíbula que respira, cauda em S.
- **Walk** 1,0 s: fator de apoio 0,56 com deslocamento do pé igual a
  1,4 m/s (sem deslizamento), oscilação vertical e lateral da pelve,
  rolagem digitígrada do pé, recolhimento na fase aérea, cabeça
  estabilizada, cauda defasada.
- **Attack** 0,8 s: antecipação com a boca abrindo até 40°, extensão do
  pescoço e investida, mandíbula fechada no quadro 7 (contato),
  recuo e recuperação até o quadro 24.
- Run não foi criado: o protótipo tem uma única velocidade de locomoção.

## Câmera (SR04)

| Preset | Antes | Agora |
| --- | --- | --- |
| A · Trail | 45° / 12 m | 38° / 10,5 m |
| B · Overlook | 58° / 18 m | 55° / 17 m |
| C · Close | 34° / 7,5 m | 28° / 7 m |

Órbita com Q/E ou arrasto com o botão direito (inclinação 24°–64°),
zoom 6–20 m suavizado, antecipação de 1,1 m na direção do movimento,
aproximação imediata diante de troncos, copas, rochas e terreno com
retorno suave (2,5/s), plano distante de 150 m e névoa linear de 38 a
125 m. Toda suavização é exponencial e independente da taxa de quadros
(teste unitário). As teclas de movimento passaram a ser relativas à
câmera, arredondadas para as oito direções do núcleo. A câmera só
enquadra o que a cena já contém; no cliente online, a cena contém só
o que o servidor replica.

## Ambiente de referência (SR05)

- Kit Ancestral Forest produzido pela mesma Asset Factory: duas árvores
  com raízes tabulares e copa em guarda-chuva, duas rochas facetadas com
  musgo, tronco caído, arbusto, samambaia e grama. Todos entram pelo
  Asset Registry; nenhum código Rust é específico de espécie ou árvore.
- Terreno em chunks de 24 m com relevo, trilha de terra afundada e
  pintada, clareira de treino pisoteada, serrapilheira sob as copas e
  rocha em encostas.
- Distribuição por seed: bosques, anel de árvores na borda (limite
  natural), cobertura de grama, samambaias, pedregulhos e troncos,
  sempre fora da trilha e da clareira.
- Uma cascata de sombra (igual no WebGL2), luz quente, ambiente frio e
  névoa. Grama some além de 42 m e samambaias além de 60 m.

| Modelo | Triângulos LOD 0 | Teto proposto | Bytes | Texturas |
| --- | ---: | ---: | ---: | --- |
| Árvores A e B | 1.948 / 1.950 | 2.000 | 957.796 / 957.912 | 512 px cor e normal, ORM 256 px |
| Rochas A e B | 280 / 280 | 300 | 168.296 / 158.612 | 256 px, ORM 128 px |
| Tronco caído | 290 | 300 (rocha como referência) | 227.092 | 256 px, ORM 128 px |
| Arbusto | 280 | 120 (vegetação pequena) | 175.896 | 256 px, ORM 128 px |
| Samambaia | 70 | 120 | 7.812 | Cor por vértice |
| Grama | 36 | 120 | 6.288 | Cor por vértice |

O arbusto passa do teto de vegetação pequena (280 contra 120); ele é
tratado como volume opaco de média distância e fica registrado como
desvio para a revisão do SR07.

## Medições

Ambiente: Linux nativo, build de depuração, Xvfb 1280 × 720, RTX 4060
via Vulkan. São valores **observados**, de uma execução por linha.

**Cena do protótipo (HUD durante captura de tela e vídeo):** v1 lia
29–32 FPS e 31–34 ms com 498 entidades; a cena SR lê 17–24 FPS e
41–59 ms com 4.580 entidades. O aumento vem principalmente dos ~700
modelos do registry, cada um instanciando sua hierarquia de cena; o
SR07 prevê instâncias de malha compartilhada para objetos estáticos.

**Asset Lab (Walk, p50/p95/p99 em ms, espaçamento 2,5 m):**

| Raptores | v1 | v2 |
| ---: | --- | --- |
| 1 | 31,6 / 47,4 / 50,9 | 31,0 / 50,6 / 69,0 |
| 10 | 34,8 / 48,9 / 53,7 | 34,8 / 51,0 / 53,6 |
| 25 | 40,6 / 59,4 / 74,5 | 37,1 / 54,3 / 60,6 |
| 50 | 41,2 / 56,9 / 64,5 | 43,0 / 64,9 / 94,8 |

Até 25 raptores o custo fixo do build de depuração domina; com 50, o
v2 fica 4 a 13 ms mais lento no p50. A tabela completa (inclusive
espaçamento de 1,2 m, triângulos, juntas e entidades) está nas
[evidências](evidence/SR00-SR05.md#sr04sr05--camera-and-forest).
Cenários de 100, 200 e 500 não foram executados (exigem autorização).
Nenhum resultado gráfico é usado para afirmar capacidade de rede ou de
servidor.

**Bytes:** cada raptor tem 3,5–3,9 MB (v1: 0,37 MB); o kit inteiro soma
2,7 MB. Os 11 GLBs foram regenerados de forma reprodutível: a refatoração
do caminho de bake reproduziu o GLB do raptor byte a byte.

## Arquivos principais

| Área | Arquivos |
| --- | --- |
| Gerador do raptor | `tools/assets/generators/theropod_sr/` (esqueleto, massas, queratina, UV, pesos, rig, movimento, pele) |
| Caminho compartilhado | `tools/assets/generators/sculpt/` (SDF, superfície OpenVDB, bake) |
| Kit de floresta | `tools/assets/generators/forest_kit/`, `asset_source/environment/` |
| Templates e exportação | `tools/assets/factory/templates.py`, `tools/assets/exporters/gltf.py`, `tools/assets/generators/blender_entry.py` |
| Renders comparáveis | `tools/assets/previews/turnaround.py` |
| Cliente | `crates/tbg-world-client/src/prototype/{camera,controls,forest,hud,mod}.rs`, `prototype/forest/terrain.rs` |
| Asset Lab | `asset_lab/timing.rs` (p50/p95/p99), cenário de 25, `--spacing` |
| Conteúdo | `content/prototype/ancestral_forest.json` (layout v2), `asset_source/creatures/raptor_forest{,_a,_c}.json` |
| Documentos | `docs/sr/`, ADR-0022, ART-001 0.2.0, contrato de correspondência visual, roadmaps, DEVELOPMENT |

## Como executar

```sh
cd /data/tbg-origins-af00
python3 tools/assets/cli.py build raptor_forest      # ou raptor_forest_a, raptor_forest_c, forest_tree_a ...
python3 tools/assets/cli.py validate raptor_forest
python3 tools/assets/cli.py registry --check
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  CARGO_TARGET_DIR=/data/tbg-origins-af-target cargo build -p tbg-world-client --bin tbg-world-client
/data/tbg-origins-af-target/debug/tbg-world-client --raptor-prototype
```

Renders comparáveis de qualquer GLB:

```sh
blender --background --factory-startup --python tools/assets/previews/turnaround.py -- \
  /tmp/renders nome=assets/creatures/raptor_forest/lod0.glb --gpu
```

## Limitações

- Windows e navegador desktop não foram capturados nesta frente; a
  correspondência visual está **pendente** no contrato.
- As medições de desempenho usam build de depuração sob Xvfb; servem
  para comparar v1 e v2 no mesmo ambiente, não como desempenho final.
- O GLB de cada raptor tem cerca de 3,6 MB (orçamento ART-010 de 4 MiB
  por asset). LOD 1–3 com texturas próprias não cabem nesse orçamento
  sem texturas compartilhadas ou reduzidas (SR07).
- A decimação produz triângulos irregulares; uma retopologia com loops
  nas articulações fica para o futuro.
- Uma pequena mancha clara persiste logo abaixo do canto da boca, visível
  só em close: o bake enxerga a dobra da malha decimada. Foi reduzida
  (dentes afastados do canto, gaiola justa), mas a correção completa
  exige retopologia do canto ou bake composto por máscara UV.
- Copas que cobrem o jogador ainda não ficam translúcidas; a câmera se
  aproxima quando o volume de oclusão é atingido.
- O arbusto (280 triângulos) passa do teto proposto de vegetação pequena.
- O LOD, o streaming de chunks, o Animation LOD e o benchmark grande
  (100–500) estão especificados, não implementados.

## Próximas fases

1. **SR11 (dono):** escolher A, B ou C. Depois, promover a pintura
   escolhida para `raptor_forest` e retirar as outras duas entradas.
2. **SR07:** LODs do raptor e do kit, orçamento de bytes com texturas
   compartilhadas, seleção por distância com histerese.
3. **SR09:** rodar os cenários autorizados de 1, 10, 25 e 50 nas três
   plataformas; 100–500 só com autorização.
4. **SR06 e SR08:** streaming de chunks e Animation LOD, medidos.
5. **SR10:** revisão com P12 das cinco camadas (relevância, replicação,
   visibilidade, detalhe e animação).
