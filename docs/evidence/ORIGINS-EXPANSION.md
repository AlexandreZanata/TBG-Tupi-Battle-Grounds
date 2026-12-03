# TBG Origins — clãs, mercado e eventos

Consolidação de 2 de dezembro de 2026. Código validado até `e895c07c`,
a partir do handoff `927efb38` e da base `4fb660b1`.

## Entrega

- Clãs persistentes com sigla única, quatro cargos, convites,
  candidaturas, histórico e Clan XP. A taxa de criação é configurável
  e começa em zero.
- Mercado no Explorer Outpost com quatro comerciantes, estoque,
  compra, venda, escambo, troca combinada e receitas de demonstração.
  Tupi Coins usam a carteira e o ledger existentes. Fabricações com
  duração mantêm o trabalho e a entrega no PostgreSQL.
- Quatro definições sazonais com calendário oficial desativado.
  Ocorrências fixam a revisão e os perfis mudam luz, névoa e adereços
  do mapa. O operador pode iniciar, consultar e encerrar testes.
- Brontossauro Ancestral compartilhado com fases cooperativas,
  dois ataques telegrafados, dano efetivo por conta, recompensa
  proporcional, recibos persistentes e Ground Loot compartilhado.
- Os painéis Bevy abrem com **K** para clãs, **U** perto de um
  comerciante e **N** para eventos e World Boss. Para criar um clã,
  digite `Nome | Sigla | Descrição` e selecione **Criar clã**.

## Código e conteúdo

- `crates/tbg-world-server/src/runtime/expansion.rs` liga as
  intenções e as respostas privadas ao servidor Preview. A sequência,
  a região e a sessão passam pela autoridade existente.
- `crates/tbg-world-server/src/persistence/exp_*` usam as filas
  limitadas e o PostgreSQL do jogo. As migrations `1007` a `1010`
  estendem clãs, comércio, encontros e calendário.
- `crates/tbg-world-core/src/region/boss/` aplica combate, fases
  e contribuição. `crates/tbg-world-protocol/src/expansion.rs`
  define o enquadramento privado da versão 1.12.
- `crates/tbg-world-client/src/game/expansion/` concentra interfaces e
  apresentação. Os comerciantes e o World Boss usam modelos provisórios.

O [guia de conteúdo](../backend/EXP-ORIGINS.md) mostra como cadastrar um
evento anual, adicionar um World Boss e configurar recompensas, lojas,
ofertas, materiais e receitas. O manifesto validado tem 12 arquivos na
revisão 4.

## Demonstração com servidor real

A fixture do projeto abriu um PostgreSQL 19 descartável e usou contas
autenticadas e o protocolo binário 1.12. Quatro cenários passaram.

| Cenário | Resultado observado |
| --- | --- |
| Clãs | Duas contas criaram e integraram um clã. A promoção indevida foi negada. O cargo autorizado, a lista, o saldo e a sigla reapareceram após reconexão. |
| Mercado | Saldo insuficiente foi rejeitado. Compra, venda e escambo foram exercitados. Dois jogadores disputaram a última unidade e só um comprou. A reconexão recuperou saldo e inventário. Repetir o pedido registrou uma única transação. |
| Calendário | Uma ocorrência manual sobreviveu ao reinício. O servidor enviou seu perfil ambiental e o retirou ao encerrar. O teste PostgreSQL adicional confirmou identificador estável e início local à meia-noite de 29 de fevereiro em America/Cuiaba. |
| World Boss | Cinco contas derrotaram um encontro com 4.500 HP fixados para a fixture. Foram contabilizados 4.500 pontos de dano e autorizados e creditados 10.000 TC. As cinco carteiras somaram o mesmo valor após reinício. Duas contas recolheram drops compartilhados distintos. Um pedido expirado foi cancelado antes do primeiro checkpoint. A repetição administrativa retornou zero pagamentos pendentes e manteve os totais. |

Os oito testes focados de persistência e cálculo e os 21 testes
focados de simulação e wire passaram, contando a nova unidade de
enquadramento 1.12. O Brontossauro do catálogo conserva 500.000 HP.
As amostras da fixture medem o cenário reduzido e não uma carga de VPS.

No cenário do boss com repetição administrativa, o servidor
processou 181 ticks em 158.546 µs acumulados. A média foi
de 876 µs por tick e o máximo de 2.654 µs.
A consulta usou o endpoint de métricas local enquanto os cinco
clientes ainda estavam conectados.

## Checagens

Os comandos Cargo abaixo foram executados sob a trava
`/tmp/tbg-validation-$(id -u).lock` com `CARGO_BUILD_JOBS=2`.

- `cargo check --locked --offline -p tbg-world-server --bin tbg-world-server`.
- `cargo test --locked --offline -p tbg-world-protocol --lib expansion::tests`.
- `cargo test --locked --offline -p tbg-world-protocol -p tbg-world-core --test p06_wire_contract --test p09_wire_contract --test p10_wire_contract --test ground_visibility --test world_boss_contract`.
- `scripts/origins-db-fixture.sh cargo test --locked --offline -p tbg-world-server --lib persistence::exp_ -- --include-ignored --test-threads=1`.
- `scripts/origins-db-fixture.sh cargo test --locked --offline -p tbg-world-server --test exp_clans_wire --test exp_commerce_wire --test exp_events_wire --test exp_world_boss_preview -- --include-ignored --test-threads=1`.
- `cargo check --locked --offline -p tbg-world-client --lib` e o mesmo comando com `--target wasm32-unknown-unknown`. A checagem WASM registrou avisos preexistentes de áudio e código condicional.
- Em uma fixture separada, o teste `c020_i05_publication_adopts_verified_revision_and_preserves_active_occurrence` publicou uma revisão real e confirmou que um worker existente a carregou, preservando a revisão de uma ocorrência já ativa.
- `git diff --check` e conferência dos tamanhos e SHA-256 do manifesto.

## Pendências

A mudança visual foi confirmada na troca de perfil pelo protocolo.
Capturas comparáveis em Linux, Windows e navegador desktop ficam
pendentes no [contrato visual](../ui/DESKTOP-UI-CONTRACT.md). A
demonstração usou 4.500 HP e não mediu CPU nem memória. O cenário
com 500.000 HP e uma captura no cliente durante a troca de revisão
ficam pendentes.

O piloto aplica iluminação, névoa, adereços, ofertas sazonais e bosses.
Trocas de música, céu, fauna comum, recursos e territórios por temporada
ainda precisam de integração com seus respectivos sistemas. As peças de
equipamento definem slots e requisitos, com os encaixes visuais
definitivos pendentes. A liquidação pendente é reprocessada
automaticamente pelo servidor. O operador também pode repetir um
lote para um encontro. A revisão de ofertas passa pela
publicação de conteúdo, e mudanças físicas na posição dos mercadores
precisam de uma atualização do cliente.

Nenhum deploy foi realizado.
