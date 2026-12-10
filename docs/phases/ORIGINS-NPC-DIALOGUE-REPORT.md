# TBG Origins — falas de NPCs e Crônicas da Fronteira

**Data** 10 de dezembro de 2026. **Base visual** PR #204 até `3edecb70`,
incluindo o trabalho de refino até `483dd32d`. **Processamento de voz**
ZONOS3-Mini GGML/CUDA em loopback, RTX 4060 e uma solicitação por vez.
[ADR-0074](../decisions/ADR-0074-npc-spoken-dialogue.md)

## Missões e interação

O catálogo em uso tem 173 missões e contratos, 28 NPCs de serviço e três
trabalhadores rurais. As referências antigas a cinco missões iniciais foram
substituídas no jogo pelas Crônicas. O validador usa os arquivos atuais e
verifica os 28 objetivos de conversa pelo ID real do NPC. Cada missão
tem falas de oferta, andamento, entrega e conclusão. Aceite e recusa
compartilham falas do próprio NPC que responde ao resultado do servidor.
A oferta autoaceita de Aruan usa seu destinatário de entrega como voz.

A história da Ferraria indica Davi para comprar madeira e fibra e Maíra
para entregar na Ferraria. Os 24 contratos diários e semanais agora
declaram o objetivo e o prazo na fala de andamento. O painel mostra
o objetivo e a contagem do passo ativo, além da fala. O jogador pode
avançar o assunto ou pular o áudio sem enviar uma intenção de recompensa.
O estado e os recibos continuam autoritativos no protocolo 1.34 e na
migração 1022. Catálogo 34 e pacote de conteúdo de servidor 20 registram
as mudanças.

## Elenco proposto

As características abaixo são propostas de elenco baseadas no nome, modelo
e papel do NPC. Os dois Jaci e os dois Ubiratã têm IDs distintos no conteúdo.
O catálogo de elenco guarda o perfil por idioma, o ritmo, os controles,
duas misturas locais e três falas ambiente por personagem.

| Personagem | Local e papel | Gênero | Idade | Temperamento |
| --- | --- | --- | --- | --- |
| Caiubi | Arena dos Ancestrais · Organizador de Duelos | Masculino | Jovem | Vivaz |
| Jacira | Arena dos Ancestrais · Instrutora de Combate | Feminino | Adulto | Direto |
| Ubiratã | Arena dos Ancestrais · Mestre da Arena | Masculino | Idoso | Comando direto |
| Tobias | Terras Altas Ancestrais · Capataz da mina | Masculino | Adulto | Seco |
| Aruan | Cidade dos Aprendizes · Mestre dos Aprendizes | Masculino | Idoso | Paciente |
| Alda | Cidade dos Exploradores · Boticária | Feminino | Idoso | Calmo |
| Bento | Cidade dos Exploradores · Almoxarife | Masculino | Idoso | Preciso |
| Bira | Cidade dos Exploradores · Corretor de trocas | Masculino | Jovem | Acolhedor |
| Celina | Cidade dos Exploradores · Guia de expedições | Feminino | Adulto | Preciso |
| Davi | Cidade dos Exploradores · Mercador de recursos | Masculino | Adulto | Acolhedor |
| Gael | Cidade dos Exploradores · Armeiro | Masculino | Adulto | Firme |
| Iara | Cidade dos Exploradores · Cultivadora | Feminino | Adulto | Calmo |
| Inês | Cidade dos Exploradores · Curtidora | Feminino | Adulto | Prático |
| Iraci | Cidade dos Exploradores · Artesã de selas | Feminino | Idoso | Prático |
| Jaci | Cidade dos Exploradores · Mestra artesã | Feminino | Adulto | Prático |
| Jaci | Cidade dos Exploradores · Tecelã | Feminino | Jovem | Vivaz |
| Joana | Cidade dos Exploradores · Cartógrafa | Feminino | Adulto | Seguro |
| Luzia | Cidade dos Exploradores · Curadora | Feminino | Idoso | Curioso |
| Lídia | Cidade dos Exploradores · Tesoureira | Feminino | Adulto | Preciso |
| Maíra | Cidade dos Exploradores · Ferreira | Feminino | Adulto | Firme |
| Nilo | Cidade dos Exploradores · Mestre do estábulo | Masculino | Adulto | Paciente |
| Raul | Cidade dos Exploradores · Arauto dos clãs | Masculino | Idoso | Direto |
| Rosa | Cidade dos Exploradores · Carreteira | Feminino | Jovem | Prático |
| Rui | Cidade dos Exploradores · Instrutor | Masculino | Jovem | Firme |
| Sol | Cidade dos Exploradores · Mensageira de eventos | Feminino | Jovem | Vivaz |
| Tadeu | Cidade dos Exploradores · Taverneiro | Masculino | Adulto | Acolhedor |
| Tainá | Cidade dos Exploradores · Comerciante do criatório | Feminino | Adulto | Acolhedor |
| Ubiratã | Cidade dos Exploradores · Armeiro ancestral | Masculino | Adulto | Seguro |
| Zélia | Cidade dos Exploradores · Encarregada da horta | Feminino | Adulto | Acolhedor |
| Caetano | Floresta Exterior · Mestre serrador | Masculino | Idoso | Seco |
| Bruna | Bacia Ribeirinha · Mestra canteira | Feminino | Adulto | Direto |

## Piloto e medidas

O piloto de capital cobriu Davi, Maíra e Joana em PT-BR e EN-US. A comparação
mediu f0 mediana, centroide espectral e bytes falados por segundo. Variar
`pitch.pitch` de 0 para 1,5 levou a mediana de Davi de 102,56 para 148,15 Hz
em português e de 99,70 para 139,74 Hz em inglês. Trocar o ritmo de 12 para
17 elevou a taxa medida de 14,80 para 20,28 bytes por segundo em português.
Com `texture.authoritative` a 1,5, o centroide de Davi em português mudou de
679,46 para 657,07 Hz. A direção e a intensidade dependem do personagem.

A primeira rodada de 62 calibrações ficou abaixo do limiar proposto em 11
pares da mesma região e idioma. Ajustei cinco perfis, documentei duas
misturas de vozes padrão e repeti a rodada. Os 62 perfis finais passaram
no limiar acústico proposto.
[Medições do piloto](../evidence/media/origins-npc-dialogue/steering-pilot-metrics.json)
[Medições do elenco](../evidence/media/origins-npc-dialogue/casting-measurements.json)

## Licença e aceitação

O dono orientou em 10 de dezembro de 2026 o uso da documentação aberta
da Zyphra no GitHub como evidência para as vozes padrão. Os 12 embeddings
usados são byte a byte iguais aos do checkout oficial sob licença MIT.
Os pesos GGUF constam como Apache 2.0 no catálogo do modelo. A documentação
consultada identifica os presets por estilo e ID. A aprovação do dono
abrange os arquivos de jogo identificados pelo SHA-256.
[Proveniência e fontes](../audio/PROVENANCE.md)
[Evidência das 12 vozes oficiais](../evidence/media/origins-npc-dialogue/upstream-voice-licensing.json)

## Cliente Linux

O primeiro fixture abriu o painel de Aruan em português no executável
nativo, com GPU RTX 4060, Vulkan, 1280 × 720 e detalhe Medium. A missão
estava ausente na campanha opcional desse personagem de teste. O painel
exibiu a fala ambiente, o nome, o papel e os controles. O monitor de áudio
isolado registrou a fala e a correlação com o Ogg de referência chegou a
0,9984 aos 46,19 s. Uma medição EBU R128 da fala pronta para entrega em
português observou −14,9 LUFS e pico verdadeiro de −1,2 dBFS.
[Painel em português](../evidence/media/origins-npc-dialogue/aruan-ambient-pt-br.jpg)
[Medição do áudio do painel](../evidence/media/origins-npc-dialogue/aruan-ambient-audio-match.json)

O segundo fixture começou com a campanha pendente em inglês. O diálogo
com Aruan concluiu o objetivo e reproduziu a fala de entrega. A correlação
da captura com o Ogg dessa fala foi 0,9995 aos 50,11 s. Depois de confirmar
a entrega, a interface mostrou a recompensa de 5 TC e o PostgreSQL
gravou exatamente a ocorrência `ch01_q01_welcome|0`. O cliente e o
servidor usaram os binários do worktree e a raiz privada de revisão.
[Painel de entrega em inglês](../evidence/media/origins-npc-dialogue/aruan-mission-ready-en-us.jpg)
[Conclusão e recompensa em inglês](../evidence/media/origins-npc-dialogue/aruan-mission-complete-en-us.jpg)
[Medição da fala de entrega](../evidence/media/origins-npc-dialogue/aruan-mission-audio-match.json)

## Comandos e resultados

Usei `CARGO_TARGET_DIR=/tmp/tbg-origins-mounts-polish/cargo-target` e
`CARGO_PROFILE_DEV_DEBUG=0` no Linux. Cada comando Cargo abaixo usou
`flock -n -E 75 /tmp/tbg-validation-1000.lock` e dois jobs.

- `cargo build --offline --locked -j 2 -p tbg-world-client --bin tbg-world-client`
  e `cargo build --offline --locked -j 2 -p tbg-world-server --bin tbg-world-server`
  geraram os binários nativos de desenvolvimento.
- `cargo test --offline --locked -j 2 -p tbg-world-client --lib dialogue`
  passou com 6 testes. O teste de pan e cancelamento encontrou um ganho
  espacial sem aplicação no mixer. A correção passou na repetição.
- `cargo test --offline --locked -j 2 -p tbg-world-client --lib settings`
  passou com 14 testes, incluindo persistência e compatibilidade das opções.
- `cargo test --offline --locked -j 2 -p tbg-world-backend --test chronicles_world`
  passou com 16 verificações autoritativas do catálogo e seus vínculos.
- `cargo test --offline --locked -j 2 -p tbg-world-core --test p06_content_contract --test p06_core_contract --test adr0067_chronicles_npcs_contract`
  passou com 23 testes após atualizar a expectativa de revisão para 34.
  `cargo test --offline --locked -j 2 -p tbg-world-core --lib npc_voice`
  aprovou o teste de compatibilidade do schema e de perfil incompleto.
- `scripts/origins-db-fixture.sh cargo test --offline --locked -j 2 -p tbg-world-server --test adr0067_chronicles_pg -- --ignored --test-threads=1`
  passou com 2 testes em 5,23 s. Inclui reconexão, intenções inválidas e duas
  recompensas independentes em PostgreSQL descartável.
- `python3 -m unittest discover -s tools/audio/dialogue -p 'test_*.py'`
  passou com 2 testes. `python3 tools/audio/dialogue/generate.py check`
  resolveu 31 personagens e 911 entradas bilíngues, incluindo 31 entradas
  de calibração. `python3 tools/audio/dialogue/generate.py measure --out
  /tmp/tbg-origins-npc-dialogue/review` aprovou os 62 perfis.
- `python3 scripts/refresh-content-catalog.py --check`,
  `python3 scripts/refresh-backend-manifest.py --check`,
  `python3 scripts/check-frame-rules.py` e `cargo fmt --all -- --check` passaram.
  A carga de arquivos de diálogo ficou na inicialização e no decodificador,
  e o controle do mixer tenta adquirir o bloqueio sem esperar pelo callback.
- `python3 -S tools/assets/cli.py registry --check`,
  `python3 -S tools/assets/world_surfaces/bake.py --check` e
  `python3 tools/world/generate_creature_expansion.py --check` passaram
  com o refino visual integrado. O pacote preservou o registro de assets.

## Candidato Linux 0.9.6.1

`RELEASE_TAG=origins-v0.9.6.1 ORIGINS_CANDIDATE_INSTALL=1 GZIP=-1 packaging/linux/package.sh <binário-Linux> <pasta-do-pacote>`
empacotou o binário de desenvolvimento do candidato `785acb11`. O arquivo
ficou com 1.871.638.485 bytes. O `install.sh` instalou em Debian Bookworm,
em XDG descartável, com rede desativada. O arquivo `VERSION` identificou
o canal candidato, `RELEASE` indicou `0.9.6.1`, `sha256sum -c --quiet
SHA256SUMS` passou e o registro instalado coincidiu byte a byte com o
do worktree. A verificação do empacotador encontrou zero clipes aprovados.
Esse ensaio ocorreu antes da aprovação das gravações.


## Gravações aprovadas para a 0.9.6.1

O dono aprovou todas as 1.760 gravações de jogo em 10 de dezembro de 2026.
A conferência examinou 1.822 arquivos na playlist. O pacote recolheu 880
falas em português do Brasil e 880 em inglês, somando 42.291.236 bytes
de áudio Ogg. As 62 amostras de calibração fazem parte da playlist local.
A ferramenta de publicação confrontou o texto e cada SHA-256 com o
catálogo. O teste de empacotamento usa caminhos portáveis nos dois
sistemas. A publicação segue pelo fluxo de tag como prévia oficial do
GitHub. O mundo público informou a 0.9.6 durante a preparação da entrega.
[Registro de aprovação](../evidence/media/origins-npc-dialogue/owner-voice-approval-0.9.6.1.json)
