# Agricultores do Posto e escambo de materiais

Em 2 de dezembro de 2026, dois clientes independentes entraram em um servidor de testes com PostgreSQL 19 descartável. O servidor executou a implementação de `bb8d65d7`, catálogo 9 e protocolo 1.10. O SHA-256 do executável de teste foi `920d96a624534e82de27d49a232f79596220daea15397294d550e2083183ec28`. A conexão usou o mesmo WebSocket que o jogo. Os clientes enviaram movimentos e intenções de comércio e obtiveram os resultados privados depois do commit no PostgreSQL.

| Verificação | Resultado observado |
|---|---|
| Distância | A tentativa feita da praça foi rejeitada. O jogador caminhou pela abertura da cerca para conversar com Iara. |
| Colheita | Iara entregou 2 fibras. Seu estoque caiu de 48 para 46 e a bolsa do jogador passou de 0 para 2 fibras. A segunda colheita imediata foi recusada. |
| Escambo | Bento recebeu as 2 fibras, passando de 12 para 14. Seu estoque de ervas caiu de 48 para 47 e o jogador recebeu 1 erva. A revisão da bolsa passou de 1 para 2. |
| Repetição e insuficiência | As mesmas propostas retornaram os recibos originais. Uma operação diferente sobre uma revisão consumida retornou o estado corrente. A tentativa de trocar sem fibras preservou a bolsa e o estoque. |
| Reconexão e privacidade | O primeiro jogador voltou com a mesma erva. O segundo tinha a própria bolsa vazia e só recebeu sua consulta de estoque. |
| Rotina da fazenda | Foram observadas a ação de trabalho 9 e mudanças de posição para os três agricultores. Iara, Bento e Rosa tiveram 77, 39 e 69 posições distintas na amostra. |
| Encerramento | O servidor registrou 935 projeções, zero falhas de visão, zero ticks atrasados e zero sessões ao fim. Encerramento limpo, sem checkpoints, transferências ou recompensas pendentes. |

A unidade antiga que emitia contas temporárias saiu do pacote de origem. Os agricultores pertencem à região autoritativa, e suas identidades e estoques não dependem de sessões de bots. O executável de carga continua disponível para ensaios explícitos. Materiais usam unidades inteiras e o escambo não altera a carteira de moedas.

## Reprodução

```sh
scripts/origins-frontier-fixture.sh SERVER CONTENT SERVER OUTPUT farmers
scripts/origins-frontier-fixture.sh SERVER CONTENT SERVER OUTPUT farmer-panel CLIENT ASSETS
```

A primeira execução usa Docker, PostgreSQL e o serviço de jogo local. A segunda posiciona o jogador com comandos normais e fotografa o painel de cada agricultor em uma tela privada. É necessário disponibilizar os modelos correspondentes no diretório de assets da versão integrada. As métricas e os resultados brutos do ensaio de escambo estão em `/tmp/tbg-farmer-qa/verified` no host Linux de referência. Este ensaio cobre a simulação e o comércio por rede. A revisão das imagens e a comparação entre Linux, Windows e navegador pertencem à validação visual da versão integrada.

## Atualização de uma conta da versão pública 1.7

O ensaio integrou o cadastro de aparências e o escambo no commit `d46b7050`. A versão publicada do servidor 1.7 criou um personagem em um PostgreSQL 19 descartável usando o catálogo original de revisão 7, SHA-256 `e79f847da3c5598d0504045db8b6309b2ef121dfa92bc772cde5d4b2e99a9efa`. Esse catálogo precede o campo que limita o arco de mira da montaria. O leitor exclusivo de migração verificou os hashes dos arquivos originais antes de interpretar essa definição histórica.

O servidor 1.10 aplicou as migrações sob o catálogo antigo, executou `rebind-catalog` para a revisão 9 e confirmou novamente a migração. O PostgreSQL retornou os registros **1, 2, 3, 4, 5 e 6** e o digest final `340361b189809f068ac6d0431e9054a751c5507b7a798329d14411a0a6cc4c7a`. O checksum dos campos de identidade, montaria, região, coordenadas e saldo do personagem coincidiu antes e depois. A fixture encerrou com código 0. SHA-256 do servidor integrado de ensaio: `92dbebfde618a1e4173f86c999f6e3a57299ea7b42969832e1a43467465175ff`.

```sh
cargo test --offline -p tbg-world-core --test historical_catalog_migration
scripts/origins-db-fixture.sh /tmp/tbg-homesteads-upgrade-check.sh \
  /tmp/tbg-farm-server-legacy-fix /tmp/tbg-farmer-game/content
```

O teste de regressão passou em uma execução. Ele cobre as revisões 7, 8 e 9, a rejeição de um arquivo cujo hash diverge e a obrigatoriedade do arco de mira no leitor de gameplay. O log do ensaio com o executável público está em `/tmp/tbg-farmer-qa/legacy-upgrade.log` no host de referência.
