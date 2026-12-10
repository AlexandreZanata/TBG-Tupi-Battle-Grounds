# TBG Origins · Atlas e portões da Cidade dos Exploradores

Base de código `65afee31707bfd07a5b204f2b1944a732ce3bae2`. Candidato local com catálogo 36 na branch `codex/origins-atlas-discovery`. A revisão do catálogo remove os blocos dos postes antigos da estrada oeste.

## Portões e travessia

- O portão leste liga a Cidade dos Exploradores à Floresta Exterior. A divisa compartilhada fica em `X=100 m` no mundo.
- O portão oeste liga a cidade à Cidade dos Iniciantes. A divisa compartilhada fica em `X=-80 m`.
- O servidor integra o movimento até a divisa e troca a autoridade usando a mesma posição global. O cliente mantém o terreno vizinho carregado e conserva a posição relativa da câmera. Os dois portais mágicos seguem o fluxo próprio.
- As seis malhas exportadas têm pelo menos 13,1195 m de largura livre a 8,50 m de altura. Sobre a faixa física de 13 m, a altura mínima medida é 8,5098 m. O envelope montado do Brontossauro, medido com sela e cavaleiro e incluindo todos os clipes inspecionados, chega a 9,9042 m de largura e 7,2493 m de altura.
- As duas estruturas foram inspecionadas no Blender e no Asset Lab Linux. [Portão leste](media/ORIGINS-CITY-ROAD-GATES/east-asset-lab.png) · [Portão oeste](media/ORIGINS-CITY-ROAD-GATES/west-asset-lab.png)

## Atlas

O raio autoritativo aumentou de 20 m para 28,28 m, aproximadamente o dobro da área circular nominal. O quadriculado existente e os registros de exploração e cartas são preservados. O clique em terreno revelado usa a posição selecionada. As setas deslocam a carta e o fechamento do atlas mantém a ordem ativa.

## Evidência nativa

Um Brontossauro equipado atravessou os dois portões por ordens de clique em pontos de terreno, em Linux com tela virtual e PostgreSQL descartável. No leste, o banco confirmou a Floresta Exterior em `(-2960,0)` cm locais. Entre as amostras imediatamente antes e depois da divisa, o personagem avançou 10 cm no mundo e a câmera deslocou-se 0,54 m. No oeste, o banco confirmou a Cidade dos Iniciantes em `(2940,0)` cm locais, com 40 cm de avanço do personagem e 0,12 m de deslocamento da câmera. Esses valores descrevem amostras de continuidade e não são medições de desempenho. [Brontossauro no leste](media/ORIGINS-CITY-ROAD-GATES/east-brontosaurus.png) · [Brontossauro no oeste](media/ORIGINS-CITY-ROAD-GATES/west-brontosaurus.png)

## Comandos de verificação

Os comandos Cargo utilizaram o bloqueio `/tmp/tbg-validation-$(id -u).lock`, dois jobs e o cache local.

```sh
cargo test --offline -p tbg-world-core --lib --test adr0031_mount_experience_contract --test adr0062_running_stamina_contract --test p06_content_contract --test p06_core_contract --test wildlife_response
cargo test --offline -p tbg-world-core --test p06_core_contract --test adr0061_gateway_clearance
cargo test --offline -p tbg-world-core --test adr0027_riding_contract
cargo build --offline -p tbg-world-server -p tbg-world-client --bins
cargo test --offline -p tbg-world-client --lib game:: -- --skip game::living::profile::tests::bundled_profiles_cover_every_rigged_registry_asset
scripts/origins-db-fixture.sh cargo test --offline -p tbg-world-server --test p09_handoff_contract -- --test-threads=1
scripts/origins-db-fixture.sh cargo test --offline -p tbg-world-server --test adr0064_map_discovery_pg -- --ignored --test-threads=1
python3 scripts/check-frame-rules.py
python3 scripts/refresh-content-catalog.py --check
python3 tools/assets/cli.py registry --check
git diff --check
```

O teste de cobertura ampla de perfis de animação acusa a falta do perfil de `borhyaena` na base. A validação Windows e a comparação de desempenho com builds Release em tela privada permanecem pendentes.
