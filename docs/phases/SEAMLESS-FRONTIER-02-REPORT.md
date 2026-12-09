# Seamless Frontier — Etapa 2/2: relatório (Biomas Vivos, Horizontes Infinitos e Arena Ancestral)

Pedido do dono de 2026-12-08. Ramo `feat/origins-seamless-frontier`, cortado de `main` em
`29c9ad9d` (Origins 0.9.4.2) e integrado com os PRs #198 e #199 (vídeo Intel integrado).
Plano e divisão de trabalho: [SEAMLESS-FRONTIER-02-PLAN.md](SEAMLESS-FRONTIER-02-PLAN.md).
Decisões: [ADR-0068](../decisions/ADR-0068-living-biomes-and-infinite-horizons.md) (biomas e
horizontes), [ADR-0069](../decisions/ADR-0069-frontier-fauna-library.md) (fauna) e
[ADR-0070](../decisions/ADR-0070-ancestral-arena.md) (Arena Ancestral).

## Resumo

- As regiões deixaram de parecer um tabuleiro vazio: relevo suave coerente com a colisão,
  três camadas de paisagem (perto, meio e longe), bordas naturais, atmosfera por bioma e
  vegetação própria de cada bioma.
- 28 plantas, rochas e grupos distantes novos saíram da Asset Factory.
- A Cidade dos Bandidos ganhou quartéis fortificados para as três organizações (Garra de Cinza,
  Dente de Ferro e Coroa de Geada).
- A nova região 15, **Arena Ancestral**, é alcançada por estrada a partir da Bacia Ribeirinha.
  Ela tem duelo, combate livre e combate em grupo sem crime, sem perdas, sem lavagem de
  reputação e sem fuga de combate, com NPCs, plateia, painel compacto e uma cadeia opcional de
  5 missões.
- Fauna: três animais ambientes novos, manadas de beira de estrada e uma missão. As sete
  espécies novas de caça ficaram **retidas**, porque nenhum modelo passou na revisão (detalhes
  abaixo).

## O que foi entregue

### Ambiente e paisagem (ADR-0068)

- **Uma só função de altura.** O cliente desenha o relevo, e tudo o que pisa no chão lê a mesma
  função: avatar, criaturas, plantas e clique no chão. A autoridade nunca lê altura (LB-10), e
  água, plataformas, estruturas, praças, passagens e o coliseu continuam nivelados (LB-05).
- **Horizontes.** Silhuetas distantes na cúpula (mesas, picos e colinas por bioma), saia de
  terreno média com grupos distantes, e vales abertos em cada passagem (LB-07). As camadas
  média e distante não projetam sombra nem têm vento, física ou IA (LB-09).
- **Perfis de bioma** em `assets/presentation/landscapes.json`: amplitude, inclinação, cobertura,
  bordas, praias, arredores e atmosfera. Valores fora dos limites revisados são recusados
  (LB-02).
- **Arena:** areia batida no campo e na passarela, terra pisada sob as arquibancadas, coliseu
  plano e sem nenhuma planta natural dentro do muro externo.

### Botânica (Asset Factory)

São 28 recursos novos, todos validados pela factory (`cli.py validate`: 28/28, sem achados) e
fotografados no Asset Lab:

| Bioma | Recursos |
|---|---|
| Floresta | `flora_pityophyllum_c`, `flora_deadfall_a`, `cluster_broadleaf_canopy_a`, `cluster_conifer_stand_a` |
| Deserto de Areia e Cidade dos Bandidos | `flora_tussock_a`, `flora_snag_a`, `flora_ephedra_a`, `flora_cycadeoidea_a`, `flora_cycadeoidea_b`, `flora_sabalites_a`, `rock_desert_mesa_a`, `rock_desert_hoodoo_a`, `cluster_rock_outcrop_a` |
| Deserto Gelado | `flora_tussock_b`, `flora_frostheath_a`, `flora_pityophyllum_a`, `flora_pityophyllum_b`, `flora_deadfall_b`, `rock_frozen_snowcap_a`, `cluster_conifer_stand_b` |
| Terras Queimadas e Cidade dos Bandidos | `flora_tussock_c`, `flora_snag_b`, `flora_thornbush_a`, `flora_thornbush_b`, `flora_deadfall_c`, `rock_scorched_basalt_a`, `rock_scorched_cinder_a`, `cluster_deadwood_stand_a` |

Os 24 recursos de perto entram no mundo por **substituição**, nunca por acréscimo, para não
pesar no quadro:
- peças do muro natural e topos de afloramentos viram mesas, chaminés de pedra, basalto, cinza
  vulcânica e rochas com neve;
- os lagos do oásis alternam palmeiras e cicadáceas;
- as bordas das florestas ganham coníferas e troncos caídos.

Nenhuma região ficou com mais entidades. A Cidade dos Bandidos ficou com 270 a menos, em parte porque 52
troncos secos e arbustos que nasciam em cima dos prédios agora só crescem nos afloramentos naturais. Os
quatro grupos `cluster_*` são versões distantes simplificadas e ainda não estão no mundo, porque
precisam de distância mínima e máxima de desenho antes de entrar. Manifesto:
[SEAMLESS-BOTANY.md](../assets/SEAMLESS-BOTANY.md).

### Arquitetura (Asset Factory)

São 55 peças: 32 do kit do coliseu e 23 do kit fora-da-lei. Incluem portões, arco de ossos,
arquibancadas em degraus, torres, estandartes, estátuas (rex, titã e chifrudo), paliçadas,
torres de vigia, bastiões e portarias. Manifesto:
[SEAMLESS-ARCHITECTURE.md](../assets/SEAMLESS-ARCHITECTURE.md).

- **Coliseu:** montado por `tools/world/arena_kit_layout.py`, com 89 estruturas e 105
  obstáculos. Cada caixa de colisão contém o pivô da peça desenhada nela, e as peças largas
  declaram área ocupada, então o cliente nunca enche o coliseu de pedras.
- **Cidade dos Bandidos:** quatro quartéis (Garra de Cinza, Dente de Ferro oeste e leste, Coroa de
  Geada) e oito peças de rua, gerados por `tools/world/generate_outlaw_quarters.py`, que confere
  limites, vãos, plataformas, passagens, praça, áreas de movimento das patrulhas e estradas.

### Arena Ancestral (ADR-0070)

- **Região 15 `ancestral-arena`**, toda Verde, ligada só pela estrada `river-basin/arena-road`.
- **Entrada pedida:** quem pisa no campo sem pedir é espectador, e os guardiões o levam até o
  ponto de preparação mais próximo (ARENA-I13, conferido no cliente real).
- **Sem crime e sem perdas:** a vida durável fica guardada na entrada e volta intacta na saída.
  Golpes permitidos não geram crime, marca, desgaste, morte nem evento de vida (I01 e I02).
- **Sem lavagem de reputação e sem fuga:** fugitivos e quem está em combate não entram, não
  desafiam e não são desafiados (I05). Sair do campo ou perder o controle durante uma luta conta
  como derrota (I08).
- **Modos:** duelo em quatro raias, combate livre no campo e luta em grupo de até 5 por lado,
  formada pelos grupos dos dois desafiantes. Sempre por desafio aceito, com contagem, luta ao
  vivo de 3 minutos e resultado.
- **Sem recompensa por lutar:** vitórias, derrotas e empates só alimentam estatísticas e
  objetivos de missão.
- **Missões:** cadeia opcional de 5 missões, mais o título "Combatente da Arena". Os objetivos de
  luta contam só adversários distintos.
- **Interface:** botão compacto no HUD (situação, aceitar ou recusar, "Entrar na areia" e sair),
  painel da arena no Mestre da Arena e no Organizador de Duelos, e aparência própria para o
  Mestre, o Instrutor e o Organizador.
- **Plateia:** não autoritativa, sentada em quatro blocos ao lado dos grandes portões, com
  guardiões nos portões do campo e tratadores nos postes. São 6, 12, 18 ou 24 espectadores
  conforme o perfil gráfico. Nada disso colide nem chega ao servidor.
- **Protocolo:** wire 1.34 (intenção `0x1f` e visão `0xa6`) e migração 1022 (lutas da arena).

### Fauna (ADR-0069)

- **Animais ambientes, só no cliente:** lagartixa (`fauna_gobekko_a`), lêmingue
  (`fauna_dicrostonyx_a`) e argentávis (`fauna_argentavis_a`). Não têm autoridade.
- **Manadas de beira de estrada** de espécies que já existem, nas Florestas da Trilha 1 a 5:
  gasparinissaura, mussauro, estegouros, secernossauro e megatério. Elas trazem a missão
  `side_fauna_roadside_herds`.
- **Retidas:** protocerátopo, oviraptor, mamute-lanoso (com o alfa), rinoceronte-lanoso,
  lobo-terrível e megalânia, com suas 8 missões.
  - O conteúdo, a economia, o saque e as missões estão prontos, mas nenhum modelo 3D passou na
    revisão. O protocerátopo foi rejeitado por deformações e animação esticada.
  - Para não mostrar caixas magenta nem animais com o modelo de outra espécie, o gerador só
    libera uma espécie quando o modelo dela estiver publicado.
  - Liberar depois não exige edição manual (passos no ADR-0069).

### Correção incluída: vídeo Intel integrado (PRs #198 e #199)

O travamento relatado na 0.9.4.2 (Iris Xe no Ubuntu, código `12:1:85dffdfb`) foi reproduzido no
vídeo Intel desta estação com o mesmo tipo de código. Ele vem do shader do chão: mudanças pequenas
nele alternam o compilador da Intel entre funcionar e travar, e o caminho seguro do #199 sozinho
não impede isso. Na 0.9.5, o chão sem tingimento de bioma volta a compilar o shader da 0.9.3, que
rodava no notebook afetado. O vídeo Intel integrado usa o caminho seguro (desenho direto e luzes
agrupadas na CPU) em qualquer sistema, sem perder FPS aqui. O cliente e o lançador gravam
`game.log` e `launcher.log`. O notebook afetado não foi testado. Relatório:
[INTEL-IGPU-CRASH-REPORT.md](INTEL-IGPU-CRASH-REPORT.md).

## Números desta versão

| Item | Antes | Agora |
|---|---|---|
| Wire | 1.33 | 1.34 |
| Revisão do catálogo de conteúdo | 30 | 31 |
| Revisão do manifesto do backend | 16 | 17 |
| Migração do backend | 1021 | 1022 |
| Regiões | 14 | 15 |
| Missões (total / secundárias) | 167 / 47 | 173 / 53 |
| Registro de assets | 384 KiB, revisão 915 | 1 MiB (proposto, ADR-0068), revisão 970 |
| Obstáculos por região | 128 | 192 (igual a estruturas) |

## Validação executada

Tudo na árvore final de integração (`27bb8228` e os commits de testes e documentos seguintes),
build release, uma chamada de Cargo por pacote, no máximo dois jobs, sob a trava do host
(`/data/tbg-origins-seamless-work/qa/locked.sh`).

| Comando | Resultado |
|---|---|
| `cargo fmt --all -- --check` | ok |
| `python3 scripts/check-frame-rules.py` | ok |
| `cargo test --release --locked -p tbg-world-core --no-fail-fast` | 211 passaram, 0 falharam |
| `cargo test --release --locked -p tbg-world-protocol --no-fail-fast` | 112 passaram, 0 falharam, 2 ignorados |
| `cargo test --release --locked -p tbg-world-client --no-fail-fast` | 484 passaram, 0 falharam, 3 ignorados |
| `cargo test --release --locked -p tbg-world-backend` e `-p tbg-world-server` (sem banco) | tudo passa, exceto as suítes que exigem o PostgreSQL de teste |
| `python3 tools/assets/cli.py registry --check` | ok (revisão 970) |
| `python3 -S tools/assets/world_surfaces/bake.py --check` | ok (mips refeitos para as plantas e os kits) |
| `refresh-content-catalog.py --check`, `refresh-backend-manifest.py --check`, `chronicles-catalog-report.py --check`, `generate_frontier_fauna.py --check` | ok |
| `tbg-backend-admin validate-content` no conteúdo da 0.9.4.2 e no novo | ok (revisão 16 com 167 missões; revisão 17 com 173) |

**Ensaio do instalador** (receita de `docs/backend/CHRONICLES-OPERATIONS.md`), com o binário novo
num PostgreSQL descartável:
1. `migrate` com o conteúdo da 0.9.4.2: código 0.
2. `rebind-catalog`: código 0.
3. `migrate` com o conteúdo novo: código 0.

**Suítes com PostgreSQL** (`scripts/origins-db-fixture.sh`, um banco novo por suíte,
`--include-ignored --test-threads=1`):

- **Passam:** `backend_migrations_pg`, `be25_admin_loopback_pg`, `be25_persistence_pg`,
  `protocol_v2`, `adr0070_arena_pg`, `adr0067_chronicles_pg`, `adr0064_map_discovery_pg`,
  `dino_commerce_pg`, `explorer_outfit_pg`, `life_justice_pg`, `regional_production_pg`,
  `tupi_coins_pg`, `be25_gateway_worker_pg` e `be25_load_ladder_pg`.
- **Corrigida nesta etapa:** `backend_migrations_pg` criava uma região sintética com o id online
  15, que agora pertence à Arena Ancestral. Ela passou a usar o próximo id livre.
- **Falhas que já existiam:** rodei as mesmas suítes no `main` (0.9.4.2 + #198) e elas falham
  nos mesmos testes, com as mesmas mensagens.
  - `customization_wire`, `frontier_forge_pg` e `resource_market_pg`: `Busy` no primeiro pedido
    logo após o login.
  - `be25_cutover_pg` e `be25_content_extensibility_pg`.
  - `living_skies_pg`: c029, `InvalidTuning climate.lunar`.
  - `mount_artisan_pg`, `weaponsmith_pg`, `preview_accounts` (3 de 6) e `hot_runtime`.
  - `p07_server_contract` (3 de 4), `p08_multiplayer_contract`, `p08_predecessor_contract`,
    `p09_handoff_contract` (2) e `p10_combat_reward_contract` (2 de 3).

**No cliente real** (release, tela privada com GPU):
- Os guardiões tiram da areia quem não entrou (ARENA-I13).
- O botão "Entrar na areia" aparece perto do campo.
- O coliseu é desenhado com portões, arco de ossos, estandartes, arquibancadas e barreira; a
  areia e a terra pisada aparecem sem tufos na passarela.
- A plateia aparece em blocos.
- A Cidade dos Bandidos mostra os quartéis e a nova vegetação.

## Desempenho

Builds release na tela privada com GPU, `--profile-walk` de 25 s, ABBA intercalado contra a
0.9.4.2. A máquina estava ocupada o tempo todo (carga média de 3,5 a 8, um servidor CUDA de voz
na GPU e testes de outros agentes). Por isso os números abaixo usam pares rodados lado a lado,
com carga parecida, e a mediana por execução. Os dados completos estão em
[`SEAMLESS-ENVIRONMENT-2026-12-08.md`](../perf/evidence/SEAMLESS-ENVIRONMENT-2026-12-08.md),
seção "Final integration 27bb8228".

- **Desertos no Ultra:** cerca de +0,2 ms no p95 (areia de 6,47 para 6,68 ms, terras queimadas
  de 6,26 para 6,47 ms) e +0,1 a 0,45 ms na mediana. A Cidade dos Bandidos fica em +0,8 ms na
  mediana. Tudo continua abaixo da meta de 8,33 ms, e o custo vem dos 740 a 1.240 objetos de
  vegetação a mais que restaram depois da poda.
- **Low:** a Cidade dos Bandidos fica em +0,3 ms na média e no p95, e nenhum quadro passa de
  16,7 ms.
- **Capital:** no Low, a atualização da CPU subiu de 2,45–2,53 ms para 2,79–2,87 ms (+0,3 ms) e
  a mediana do quadro +0,6 a 0,8 ms, com 50 a 90 entidades a mais. A vegetação da capital quase
  não mudou.
  - **Revisto em 2026-12-09: não é regressão.** Cada mundo de teste sorteia o próprio clima e a
    própria hora. Nesta comparação, o mundo da 0.9.5 rodava cerca de 2,7 horas de jogo atrás e,
    na capital, nublado com neblina, enquanto o da 0.9.4.2 estava de céu limpo. Com o mesmo clima
    nos dois lados, 4 pares em janela quieta deram +0,02 ms na atualização da CPU (desvio de
    0,09 ms), e a medição por sistema não mostrou nenhum sistema mais lento. A mediana do quadro
    ficou em +0,18 ms, dentro do ruído, mas quatro pares não bastam para fechar o lado da GPU.
  - No Ultra a capital ficou ilegível por causa do ruído.
- **Multidão:** a capital com 25 robôs fica igual nas duas versões, dentro do ruído (mediana de
  7,6 a 8,9 ms).
- **Arena com 24 espectadores e 25 robôs (Ultra):** mediana de 6,2 a 7,3 ms e p95 de 7,7 a
  9,9 ms com carga de 5,9 a 7,7. Uma execução ficou abaixo de 8,33 ms e outra acima. É preciso
  medir de novo com a máquina quieta antes de afirmar que cabe no orçamento.

Conclusão: ainda há uma regressão pequena no Ultra (+0,2 ms no p95 dos desertos). Ela fica
dentro da meta, mas não é "sem regressão".

**Ressalva (2026-12-09).** Todas as comparações acima tiveram o mesmo problema da capital: em
sete dos nove casos, o mundo da 0.9.5 tinha o tempo mais pesado, e em quatro casos do Ultra
chovia só desse lado. Os números de desertos, da Cidade dos Bandidos e da arena precisam ser
medidos de novo com o clima igualado (`match-climate.sh`) antes de serem lidos como custo da
0.9.5. Detalhes na seção "Capital Low main-world update" de
[`SEAMLESS-ENVIRONMENT-2026-12-08.md`](../perf/evidence/SEAMLESS-ENVIRONMENT-2026-12-08.md).

## Capturas

Todas foram feitas no cliente real, em build release, no Ultra e à tarde:

- **Arena e Cidade dos Bandidos** (rig `rqa`, mundo com o conteúdo final), em
  [`docs/evidence/media/origins-seamless-frontier/`](../evidence/media/origins-seamless-frontier/):
  - `arena-stands.jpg`: plateia em bloco nas arquibancadas e areia no campo.
  - `arena-walkway.jpg`: passarela sem tufos e terra pisada sob as arquibancadas.
  - `bandit-ashclaw.jpg`: quartel da Garra de Cinza com a vegetação e as mesas no horizonte.
- **Todas as 15 regiões**, com oito vistas cada e as espécies novas no lugar, em
  [`docs/evidence/media/origins-seamless-environment/`](../evidence/media/origins-seamless-environment/).
- **Peças de arquitetura** (Blender e Asset Lab), em
  [`docs/evidence/media/origins-seamless-architecture/`](../evidence/media/origins-seamless-architecture/).
- **Folhas da botânica**, em
  [`docs/evidence/media/origins-seamless-botany/`](../evidence/media/origins-seamless-botany/).

## Limites e próximos passos

- **Espécies retidas.** Protocerátopo, oviraptor, mamute-lanoso com o alfa, rinoceronte-lanoso,
  lobo-terrível e megalânia esperam modelos aprovados. Ao publicar cada modelo, basta rodar de
  novo `tools/world/generate_frontier_fauna.py`, e as 8 missões voltam junto (ADR-0069).
- **Grupos distantes da botânica.** Os quatro `cluster_*` ainda não estão no mundo, porque os
  objetos estáticos não têm distância mínima de desenho. Os grupos distantes atuais são formas
  procedurais.
- **Arquitetura.**
  - A Coroa de Geada usa muros de pedra gelada com portaria, bastiões e torre de madeira
    compartilhados.
  - As estátuas são estilizadas, entre 1.200 e 1.700 triângulos.
  - As peças do anel deixam de ser desenhadas a 134 m.
- **Câmera e arena.**
  - Uma câmera muito afastada pode entrar na pedra das arquibancadas (sem colisão de câmera).
  - O painel da arena não teve captura automática, porque exige clicar no NPC.
- **Não medido.**
  - O balanceamento das espécies novas nos níveis 18–28 (seguem retidas).
  - O Windows com vídeo Intel e o notebook afetado (as correções do #198 e do #199 foram verificadas só no Linux, no vídeo Intel desta estação).
- **Limite do registro.** O tamanho máximo do registro de assets subiu para 1 MiB e fica como
  proposto até ser revisado (ADR-0068). Dividir ou compactar o registro é o caminho depois disso.
- **Fauna retida e economia.** Nenhuma tabela de saque ou recurso novo entrou em uso. A economia
  das espécies retidas entra quando elas forem liberadas.
