# TBG Origins — montarias titãs, Criatório e refino visual

**Data** 10 de dezembro de 2026. **Base** 0.9.6, `9450ad86`, obtida com
`git fetch origin main`. A branch `codex/origins-mounts-polish` incorpora o
trabalho visual local até `483dd32d` e continua em worktree próprio sob
`/data/origins-mounts-polish`. O checkout principal conserva seus arquivos de
trabalho. Os commits de código e recursos verificados são `623e1d60` e
`e3e1aa43`.
[ADR-0073](../decisions/ADR-0073-ranch-titan-mounts.md)

## Montarias e Grande Criatório

- T-Rex e Brontossauro entram no comércio como indivíduos persistentes. O
  catálogo conserva as formas originais e acrescenta três pelagens fixas por
  família. Os dois usam seus rigs, selas e mesmas regras de corrida e vida por
  indivíduo. A compra mantém os genes, a experiência e a identidade do
  animal listado.
- O Criatório abre também Parasaurolophus e Triceratops. As sete famílias
  ocupam até 24 ofertas, dentro do protocolo 1.34, e usam os termos de compra
  por moedas, materiais ou misto. T-Rex e Brontossauro têm preço-base proposto
  de 1.500 e 1.800 TC. O preço individual depende do nível e da raridade.
- A compra é do animal. As selas podem ser compradas por 480 e 520 TC no
  comerciante ou fabricadas e mantidas pelo Artesão de Montarias. O
  equipamento é instalado na Casa da Montaria. Os modelos de exibição usam
  a forma publicada do animal oferecido, inclusive quando um herbívoro
  jovem já atingiu a forma adulta.
- Duas baias fechadas ocupam terrenos livres da capital. A do T-Rex tem
  28 × 20 m, com portão duplo de 6 m. A do Brontossauro tem 34 × 22 m,
  com portão duplo de 8 m. A escala de exposição proposta é 1,00 e 0,95.
  Cada baia tem duas vagas, alimentação, água, tratador e inspeção do
  lado de fora das cercas. O portão público de 10 m continua na rota.
  [Baias no Asset Lab](../evidence/media/origins-mounts-polish-ranch/pens-asset-lab.jpg)
  [Baias de dia e à noite no Blender](../evidence/media/origins-mounts-polish-ranch/pens-day-night-blender.jpg)
- O desembarque calcula folga a partir do corpo montado e rejeita um destino
  dentro da cápsula da própria montaria. O teste desse movimento também
  encontrou uma perda do máximo de vida ao remontar sem roster. A remonta
  agora recupera a vida registrada no animal estacionado. O ataque natural
  frontal do Brontossauro usa a pisada, de acordo com a direção do golpe.
- Os estribos foram ajustados para o alcance das pernas do cavaleiro. A
  amostragem de 42 clipes, com 3.095 quadros, manteve os tornozelos do
  explorador de referência dentro do alcance teórico do solver de dois
  ossos. A passada bruta chega abaixo do plano de repouso em 14,9 cm no
  Rex e 7,7 cm no Brontossauro. A compensação da pose no terreno precisa
  ser julgada no cliente nativo.
  [Selas antes e depois](../evidence/media/origins-titan-mounts/saddles-asset-lab.jpg)
  [Pelagens no Asset Lab](../evidence/media/origins-titan-mounts/ranch-coats-asset-lab.jpg)
- Os LODs montáveis do T-Rex têm 7.306, 4.500 e 1.820 triângulos. Os do
  Brontossauro têm 5.368, 3.424 e 1.374. O LOD2 anterior do Brontossauro
  chegava a perder corpo e cauda porque as faces de pele ficavam com o
  mesmo identificador de material usado para remover dentes. A correção
  realoca essa identificação e conserva a silhueta no LOD2.
  [T-Rex antes e depois no Blender](../evidence/media/origins-titan-mounts/tyrannosaurus-studio-comparison.jpg)
  [Brontossauro antes e depois no Blender](../evidence/media/origins-titan-mounts/brontosaurus-studio-comparison.jpg)
  [Chefes no Blender](../evidence/media/origins-titan-mounts/titans-wild-studio.jpg)
- A varredura de deformação do Blender cobriu os 80 clipes nos 14 GLBs
  publicados dos quatro modelos-base. Todas as posições amostradas foram
  finitas. Ainda houve arestas abaixo de 10% do comprimento em repouso,
  sobretudo na morte. Por LOD, o Rex montável teve 85/85/0 ocorrências,
  o Rex selvagem 69/65/10/0, o Brontossauro montável 2/2/0 e o selvagem
  0/0/0/0. Os pinçamentos observados seguem como pendência visual.
  [Dados de deformação, T-Rex](../evidence/media/origins-titan-mounts/tyrannosaurus_mount-deformation.json)
  [Dados de deformação, Brontossauro](../evidence/media/origins-titan-mounts/brontosaurus_mount-deformation.json)

## Medidas de passagem

O corpo do T-Rex mede 7,46 m de comprimento em repouso. O do Brontossauro
mede 12,46 m. Em amostras a 30 Hz, o movimento reto com cavaleiro chegou a
1,41 m de largura e 3,33 m de altura para o T-Rex e 2,91 m de largura e
3,80 m de altura para o Brontossauro. Com 30 cm de folga lateral por lado
e 75 cm no topo, os vãos retos propostos são **2,01 × 4,08 m** e
**3,51 × 4,55 m**. A abertura de 8,10 m nos modelos de portal é livre por
cima. A volta do Brontossauro chega a 6,63 m de largura. Sua varredura de
cauda chega a 9,90 m, e o pico da pisada pesada chega a 7,25 m de altura.
São medidas de animação. A travessia do servidor usa a pegada e a faixa
coberta pelo contrato de navegação.

## Refino visual integrado

A branch inclui a retirada das travessas dos três portais de deserto,
a abertura já existente dos outros quatro portais, o véu com dissipação
no topo, a paridade do vínculo e da pose de repouso das três montarias no
launcher, nove modelos de cidade e posto, as primeiras composições de
horizonte e decorações de borda das trilhas. O relatório anterior tem
os comparativos Linux e o ensaio de instalação dessa etapa.
[Relatório do refino visual](ORIGINS-VISUAL-POLISH-REPORT.md)

O Curtume ganhou ligação de cobre entre os tanques e uma placa de couro.
A Oficina de Fibras ganhou um cabrestante e amostras de tecido. O Centro de
Eventos ganhou um quadro de anúncios ligado ao obelisco. Cada um mantém a
mesma área no mapa, com uma malha e um material por LOD. Os nove GLBs
cresceram 186.036 bytes antes dos mips.
[Comparativo no Asset Lab](../evidence/media/origins-visual-polish-city/works-and-events-asset-lab.jpg)
[Comparativo no Blender](../evidence/media/origins-visual-polish-city/works-and-events-blender.jpg)

A membrana do Tupandactylus já foi refeita e 13 retratos foram publicados na
etapa anterior. O Giganotossauro ganhou uma linha de boca menos clara e
contínua nos três LODs. A verificação confirmou os mesmos dados de geometria,
rig e animação e as mesmas resoluções de mapa. A revisão pela folha, pelo
close e pelos LODs cobre as 30 espécies. O passe de escultura, material e
deformação das demais espécies segue aberto. O ensaio do Notiomastodon foi
interrompido durante o primeiro mapa Cycles, sob pressão de RAM e swap, antes
de publicar qualquer arquivo.
[Revisão da fauna](../evidence/media/origins-visual-polish-creatures/skin-review/README.md)
[Boca do Giganotossauro no Asset Lab](../evidence/media/origins-visual-polish-creatures/skin-review/giganotosaurus-mouth-asset-lab.jpg)
[Boca e LODs do Giganotossauro no Blender](../evidence/media/origins-visual-polish-creatures/skin-review/giganotosaurus-mouth-and-lods.jpg)

## Verificação do núcleo

Os builds de Rust usam o lock não bloqueante
`/tmp/tbg-validation-1000.lock`, dois jobs por comando e um pacote por vez.
O espelho temporário do worktree usa
`CARGO_TARGET_DIR=/tmp/tbg-origins-mounts-polish/cargo-target`.

- `cargo test --offline --locked -j 2 -p tbg-world-core --test adr0031_mount_experience_contract --test adr0035_mount_individual_contract --test adr0027_riding_contract --test adr0062_running_stamina_contract --test adr0061_gateway_clearance --test adr0044_body_contact_contract --test eco05_mount_gear_contract --test adr0029_outpost_contract --test adr0071_creature_expansion_contract --test adr0069_frontier_fauna_contract --test explorer_city --test grand_ranch --test live_handoff --test p06_core_contract --test p06_content_contract`
  passou com 69 testes. Inclui a sequência de andar, correr, desmontar e
  remontar os dois titãs no núcleo, o acesso público às baias e o percurso
  de 9 m antes a 3,5 m depois de cada portal.
- `cargo test --offline --locked -j 2 -p tbg-world-core --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract --test live_handoff --test adr0067_chronicles_npcs_contract --test adr0061_gateway_clearance --test grand_ranch --test adr0031_mount_experience_contract`
  repetiu os contratos relevantes no catálogo final com 50 testes aprovados.
- `cargo test --offline --locked -j 2 -p tbg-world-core --test adr0052_individual_ownership_contract`
  aprovou os três testes de aquisição, identidade e experiência individual.
- `cargo test --offline --locked -j 2 -p tbg-world-protocol --test p06_wire_contract --test adr0052_ranch_wire_contract --test eco05_mount_gear_wire_contract`
  passou com 17 testes.
- `cargo test --offline --locked -j 2 -p tbg-world-backend --lib --test account_security --test economy_fixes --test security_fixes --test distributed_fixes --test integrity_and_concurrency --test protocol_v2 --test adr0052_ranch_content`
  passou com 95 testes.
- `CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked -j 2 -p tbg-world-client --bin tbg-world-client`
  gerou o binário Linux de desenvolvimento.
- `cargo test --offline --locked -j 2 -p tbg-world-client --lib`, com os filtros
  separados `ranch`, `mount_profile`, `attack_style`, `locomotion`, `i18n`,
  `landscape`, `launcher` e `menu_scene`, passou com 63 testes no total. A
  repetição de `ranch` após corrigir o registro aprovou seis testes,
  incluindo a regressão que resolve todos os modelos das formas à venda.
- `cargo test --offline --locked -j 2 -p tbg-world-client --lib world_layout`
  aprovou os nove testes de layout, incluindo a folga de trilhas e portões.
- `cargo check --offline --locked -j 2 -p tbg-world-server --bin tbg-world-server --bin tbg-world-edge`,
  `cargo check --offline --locked -j 2 -p tbg-world-backend --bin tbg-backend-admin` e
  `cargo check --offline --locked -j 2 -p tbg-world-loadtest --bin tbg-world-loadtest`
  passaram nas verificações de compilação da CI.
- Em `tools/assets`, `python3 -m unittest tests.test_gateway_biomes tests.test_creature_lab tests.test_gait tests.test_mount_coats tests.test_titan_mount_fit`
  passou com 27 testes.

## PostgreSQL descartável

`scripts/origins-db-fixture.sh cargo test --offline --locked -j 2 -p tbg-world-server --test dino_commerce_pg -- --ignored --test-threads=1`
passou em 37,85 s. A suíte roda pelo protocolo real. Confere a compra dos dois
titãs, o recibo idempotente, os genes e a experiência, as duas selas na oficina,
o equipamento, a seleção, a reconexão, a remonta e a recusa do rebind sobre
personagens salvos dentro das novas baias. Também mantém as verificações de
`Sold`, `OfferChanged` e os termos de moeda, materiais e misto. O primeiro
ensaio recebeu `Busy` na abertura da oficina, e a repetição com nova tentativa
limitada apenas nessa resposta passou.

## Cliente Linux

O cliente nativo conectou ao PostgreSQL descartável e abriu o Comércio de
Montarias nos dois idiomas. O primeiro teste a 1280 × 720 revelou que o
botão de compra ficava cortado. No executável corrigido, uma captura em
Ultra, Vulkan e RTX 4060 confirmou o botão inteiro e os três pagamentos no
rodapé fixo. Os sete filtros ficaram visíveis na mesma captura. A compra,
o recibo e a montaria foram exercitados pelo protocolo com o fixture acima.
[Modal PT-BR e EN-US](../evidence/media/origins-mounts-polish-ranch/native-market-locales.jpg)
[Rodapé final a 720p](../evidence/media/origins-mounts-polish-ranch/native-720p-fixed-footer.jpg)

No candidato instalado em EN-US, o cliente comprou o T-Rex Obsidiana
nº 11 por 1.500 TC. O saldo caiu de 14.000 para 12.500 TC, o plantel
passou de 1/16 para 2/16 e o filtro mostrou a espera pela reposição.
O fixture registrou `tyrannosaurus-obsidian|1500` no PostgreSQL.
[Confirmação do T-Rex](../evidence/media/origins-mounts-polish-ranch/installed-tyrannosaurus-confirmation.jpg)
[Recibo do T-Rex](../evidence/media/origins-mounts-polish-ranch/installed-tyrannosaurus-receipt.jpg)

Em outro fixture, o candidato instalado em PT-BR comprou o Brontossauro
Argila nº 12 por 1.800 TC. O saldo caiu de 14.000 para 12.200 TC, o plantel
passou de 1/16 para 2/16 e o filtro exibiu “Aguardando reposição”.
O PostgreSQL registrou `brontosaurus-clay|1800`.
[Confirmação do Brontossauro](../evidence/media/origins-mounts-polish-ranch/installed-brontosaurus-confirmation.jpg)
[Recibo do Brontossauro](../evidence/media/origins-mounts-polish-ranch/installed-brontosaurus-receipt.jpg)

Em duas sessões separadas, o servidor do fixture admitiu um Brontossauro
Samambaia e um T-Rex Floresta previamente registrados no plantel. No
cliente instalado, o cavaleiro correu pela Cidade dos Exploradores,
desmontou, deixou o animal estacionado e remontou em cada sessão. A corrida
consumiu estamina nas duas montarias e o Brontossauro chegou a 88% na
captura. O HUD exibiu 280/280 de vida no Brontossauro e 220/220 no T-Rex
antes e depois. A caminhada em passo normal e o encaixe dos pés no terreno
ainda precisam de uma captura em movimento.
[Corrida e remonta do Brontossauro](../evidence/media/origins-mounts-polish-ranch/installed-brontosaurus-ride.jpg)
[Corrida e remonta do T-Rex](../evidence/media/origins-mounts-polish-ranch/installed-tyrannosaurus-ride.jpg)

O empacotador de release foi exercitado com o binário de desenvolvimento.
`GZIP=-1 packaging/linux/package.sh <binário-Linux> <diretório-do-pacote>`
gerou um arquivo de 1.871.554.784 bytes para `623e1d60` e de
1.871.551.036 bytes para `e3e1aa43`, com os vínculos corrigidos.
O `install.sh` rodou para ambos em `debian:bookworm-slim` com rede
desativada, imagem local e `XDG_DATA_HOME=/app-data`. A permissão de leitura
ao grupo foi aplicada somente à pasta descartável da versão.
`sha256sum -c --quiet SHA256SUMS` passou e `cmp` confirmou que o registro
instalado é idêntico ao do worktree em cada rodada.

O executável instalado reconectou ao fixture em Ultra a 1280 × 720 e
exibiu a entrada da baia do Brontossauro. A inspeção reconhecia o indivíduo
listado e a baia estava visualmente vazia. O diagnóstico encontrou nove
pelagens sem vínculo entre seu ID de montaria e o modelo, incluindo as de
Carnotaurus. O registro e as respectivas receitas agora carregam esses
vínculos, com os GLBs preservados e revalidados. A captura seguinte, no
mesmo cenário privado `ranch-brontosaurus-day` e da mesma posição, mostrou
o Brontossauro Dorso de Pedra anunciado na placa.
[Comparação da baia antes e depois do vínculo](../evidence/media/origins-mounts-polish-ranch/installed-brontosaurus-pen.jpg)
O pacote corrigido também foi executado no mesmo ponto em Ultra a 1280 ×
720, com Vulkan e RTX 4060. A variação de Argila apareceu na baia e o prompt
de inspeção identificou o mesmo indivíduo. Esse ensaio usou uma compilação
de desenvolvimento e a janela de diagnóstico do fixture.
[Brontossauro capturado no candidato instalado](../evidence/media/origins-mounts-polish-ranch/installed-brontosaurus-candidate.jpg)

No ensaio de diagnóstico, o profiler do cliente registrou 646 quadros em
55,07 s, com média de 11,73 FPS, mediana de 75,10 ms e p95 de 149,77 ms.
A cena marcou prontidão 20,35 s após o início. São medidas da compilação
de desenvolvimento no compositor privado e sem carga concorrente de
jogadores no fixture. A meta de 120 FPS requer medição do build otimizado
na sessão nativa de referência.

## Pendências de aceitação

- O Tupandactylus e o Giganotossauro receberam correções específicas. A
  revisão de referência das 30 espécies precede o passe completo de
  anatomia, material e deformação das outras 28.
- Nos titãs, a mancha avermelhada atrás do olho do T-Rex, os pinçamentos na
  morte e o encaixe nos corpos personalizados de menor estatura ainda
  requerem validação visual. A confirmação do pé no terreno em todas as
  passadas também segue aberta.
- A aprovação do dono, a comparação no Windows, a carga do launcher, os
  120 FPS estáveis e as chegadas montadas em cada destino de dia e à noite
  continuam sem validação qualificada. O ciclo contínuo entre a compra e a
  corrida montada com o mesmo indivíduo na sessão gráfica segue em aberto.
  O relatório anterior detalha as construções, marcos distantes e detalhes
  de trilha que ainda precisam de passagem visual completa.

## Catálogo de conteúdo e pacote de recursos

- `cargo fmt --all -- --check`, `git diff --check`,
  `python3 scripts/refresh-content-catalog.py --check`,
  `python3 scripts/refresh-backend-manifest.py --check`,
  `python3 scripts/check-frame-rules.py` e
  `cargo metadata --offline --locked --no-deps --format-version 1` passaram.
- `python3 -S tools/assets/cli.py registry --check` passou sem apontamentos.
  `python3 tools/world/generate_creature_expansion.py --check` passou
  com todas as espécies da expansão resolvidas.
- `python3 tools/assets/world_surfaces/bake.py` e
  `python3 -S tools/assets/world_surfaces/bake.py --check` concordaram
  em 909 GLBs, 580 conjuntos de mips empacotados e 2.187 cadeias de textura.
  As PNGs desses mips totalizam 405.356.075 bytes.
- Os arquivos distribuídos sob `assets/` somam 1.954.749.995 bytes, ante
  1.849.031.558 no commit-base da 0.9.6. O acréscimo sem compressão é de
  105.718.437 bytes (100,82 MiB). As seis pelagens dos titãs respondem por
  76.211.201 bytes antes dos mips e retratos. A soma exclui binários,
  fontes Blender e capturas de evidência.

## Pré-checagem de um banco restaurado

Antes de uma eventual implantação, use o executável candidato e uma cópia
restaurada e isolada do banco atual. Exporte `TBG_ORIGINS_MIGRATOR_URL` pelo
mecanismo local de segredo para essa cópia. O comando aplica a troca do
catálogo na cópia se todas as posições forem válidas. Ele retorna
`InvalidPlacement` e desfaz a transação se uma posição estiver bloqueada.

```sh
TBG_ORIGINS_CONTENT_DIR=/caminho/do/candidato/content \
  /caminho/do/candidato/tbg-world-server rebind-catalog \
  1575f6a2fc395bceb87c635789195c833f2789945236bb1a218a040953920162
```

O digest acima identifica o catálogo da 0.9.6 usado nesta frente. Se a
cópia usar outro catálogo, use o digest do manifesto efetivamente instalado.
