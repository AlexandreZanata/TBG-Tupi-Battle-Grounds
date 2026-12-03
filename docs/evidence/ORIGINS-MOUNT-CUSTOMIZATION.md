# Personalização de montarias no Preview

Cada montaria conserva a própria configuração na Casa da Montaria. A mudança
usa a chave de propriedade existente, inclusive para as variantes de
Carnotauro e Anquilossauro. A coleção de skins desbloqueadas pertence ao
personagem. A migração 1011 é aditiva. O login continua selecionando o
Raptor inicial.

A primeira coleção usa quatro selas, duas skins de Raptor e um acabamento
de sela. Os exemplos vêm do Ground Loot existente. A prévia 3D pode
experimentar uma skin bloqueada. Só uma confirmação da autoridade altera
a aparência no mundo. Restaurar o padrão devolve os equipamentos para o
inventário e limpa as escolhas cosméticas quando há espaço para tudo.

## Demonstração com PostgreSQL isolado

Dois clientes conectados por WebSocket ao Preview 1.13 confirmaram o
seguinte percurso.

1. O dono consulta o Raptor, recebe os itens da sua bolsa e tenta equipar
   uma sela de Carnotauro. A autoridade retorna `Incompatible`. A skin
   ainda bloqueada retorna `SkinLocked`.
2. O dono equipa a sela reforçada, usa um token para desbloquear Ember e
   aplica a skin. O observador recebe os identificadores de sela 4 e skin 1.
   A consulta privada do observador não recebe os itens do dono.
3. Uma nova tentativa da mesma operação preserva a revisão 3. O dono
   seleciona o Carnotauro, equipa a sela 2 e volta ao Raptor com a
   configuração anterior.
4. Depois de um restart, a fixture grava 100 XP na tabela de progressão
   existente. O Raptor adulto reaparece com a sela 4 e a skin 1. A
   configuração do Carnotauro também é restaurada.

O teste transacional preenche a bolsa, troca duas selas, confirma a
devolução da instância original e repete a operação sem duplicação. Duas
solicitações concorrentes consomem ao todo um único token. A restauração
com bolsa cheia preserva a aparência e o equipamento. Depois de liberar
um espaço, a restauração devolve a sela e limpa a skin.

## Demonstração visual em Linux

O cliente nativo em Xvfb, a 1920 × 1080 e em inglês, abriu a Casa da
Montaria, experimentou Ember ainda bloqueada e alternou com a aparência
em uso. Também foram exercitados o giro e o zoom. Depois do desbloqueio,
a skin foi aplicada pela interface. A sela reforçada foi selecionada e
equipada pela aba Selas. As duas escolhas foram confirmadas no PostgreSQL.

![Prévia da skin Ember bloqueada](media/mount-customization/locked-skin-preview.jpg)

[Comparação com a aparência em uso](media/mount-customization/compare-equipped.jpg) ·
[Sela reforçada equipada](media/mount-customization/reinforced-saddle.jpg) ·
[Segunda sessão com as duas montarias visíveis](media/mount-customization/observer.jpg)

Na segunda sessão, o Raptor customizado está à esquerda e o Raptor padrão
à direita. A captura confirma a apresentação para uma conexão que acabou
de entrar na região. O teste do protocolo também verificou a atualização
com a sessão observadora já conectada.

## FPS e frametime

Amostras de oito segundos do mesmo cliente de desenvolvimento, a 1920 × 1080,
em Xvfb com renderização por software e VSync desligado. O Raptor ficou parado
no estábulo com o painel fechado, antes e depois de equipar Ember e a sela reforçada.

| Aparência | FPS médio | Frametime p95 |
| --- | ---: | ---: |
| Padrão | 13,53 | 88,02 ms |
| Personalizada | 13,41 | 95,37 ms |

## Validação

Todas as compilações usaram o lock de validação e dois jobs. Os testes de
PostgreSQL usaram `scripts/origins-db-fixture.sh`, que cria uma instância
temporária em loopback.

| Comando | Resultado |
| --- | --- |
| `cargo test --locked --offline -p tbg-world-core --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract --test live_handoff` | 31 testes passaram. |
| `cargo test --locked --offline -p tbg-world-protocol --test p06_wire_contract --test adr0031_wire_contract --test customization_wire_contract` | 16 testes passaram. |
| `cargo test --locked --offline -p tbg-world-backend --lib` | 3 testes passaram. |
| `cargo test --locked --offline -p tbg-world-server --lib c016_be004_mount_swaps_and_skin_unlocks_survive_replay -- --ignored --nocapture` | 1 teste passou no banco descartável. |
| `cargo test --locked --offline -p tbg-world-server --test customization_wire c011_c016_preview_mount_customization_survives_sessions_and_evolution -- --ignored --exact --nocapture` | 1 teste passou com duas sessões do Preview. |
| `cargo check --locked --offline -p tbg-world-server --bin tbg-world-server --bin tbg-world-edge -p tbg-world-loadtest --bin tbg-world-loadtest` | Compilação passou. |
| `cargo build --locked --offline -p tbg-world-client --bin tbg-world-client` e `cargo build --locked --offline -p tbg-world-server --bin tbg-world-server` | Ambos passaram no commit funcional e produziram a demonstração Linux. |
| `cargo check --locked --offline -p tbg-world-client --lib` e o mesmo comando com `--target wasm32-unknown-unknown` | Ambos passaram na integração anterior à correção de enquadramento. O WASM apresentou avisos de áudio e código preexistente. |
| `cargo fmt --all -- --check`, `git diff --check`, `python3 scripts/refresh-content-catalog.py --check`, `python3 tools/assets/cli.py registry --check`, `python3 -S tools/assets/world_surfaces/bake.py --check` | Passaram. A inspeção verificou 12 pares de sela e forma no registro. |

## Limites da entrega

- As seis posições de equipamento e seus tipos de encaixe estão modelados.
  A renderização inicial cobre selas e cosméticos de material. Variantes
  de geometria e armaduras skinned dependem de uma integração visual posterior.
- A obtenção no Preview 0.7.0 usa loot e inventário. Mercado, crafting,
  eventos anuais e World Bosses precisam estar ligados ao runtime antes de
  liberar essas fontes. Os exemplos exigem nível 1, que é o nível de
  personagem disponível no Preview atual.
- A projeção privada cobre até 16 definições de equipamento da bolsa e até
  64 cosméticos compatíveis por espécie. A expansão desses limites requer
  paginação no protocolo e no painel.
- A última tentativa de executar os demais alvos do gate de backend, o
  teste da imagem da autoridade e o novo check WASM retornou 75 no
  `flock -n`. A validação ficou pendente com o lock ocupado. Windows e
  navegador desktop também ficam pendentes.
- A suite completa, uma passagem de região com customização, a transferência
  de autoridade ao vivo com customização e a verificação da animação de
  montaria em todos os encaixes ficam pendentes.

[Guia de conteúdo e migração](../backend/MOUNT-CUSTOMIZATION-CONTENT.md) ·
[Contrato visual desktop](../ui/DESKTOP-UI-CONTRACT.md#modular-mount-customization)
