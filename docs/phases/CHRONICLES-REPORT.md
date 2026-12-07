# Crônicas da Fronteira — Relatório de entrega

**Branch** — `feat/origins-chronicles-of-the-frontier`, sobre `47590ed2` com o `origin/main` (PR #193)
já incorporado. O envio, a integração e a publicação seguem o pedido do dono de 2026-12-07 e estão
registrados no PR e nas notas da versão 0.9.4.

**Estado** — Sistema completo de missões, campanha, tutorial, progressão regional e navegação guiada,
com servidor autoritativo e PostgreSQL, verificado no jogo real. O que não foi verificado está na
seção [O que ainda não foi verificado](#o-que-ainda-não-foi-verificado).

Decisão: [ADR-0067](../decisions/ADR-0067-chronicles-of-the-frontier.md). Evidência, em inglês:
[validação](../evidence/CHRONICLES-OF-THE-FRONTIER-2026-12-07.md). Catálogo gerado:
[CHRONICLES-CATALOG.md](../city/CHRONICLES-CATALOG.md). Operação:
[CHRONICLES-OPERATIONS.md](../backend/CHRONICLES-OPERATIONS.md).

## O que o jogador vê

1. **Só personagem novo começa a campanha.** Ele nasce na Cidade dos Iniciantes e a primeira missão
   já está aceita. Personagem que já existia não é teleportado, não é reintegrado e não ganha nada de
   novo: a campanha fica opcional, no diário e nos NPCs.
2. **Aruan, Mestre dos Aprendizes**, atende no alojamento da cidade, com visual do Criador de Personagem
   e reverência a quem chega. A conversa usa um painel de diálogo reutilizável, que também serve os
   balcões da cidade.
3. **Diário "Crônicas da Fronteira"** na tecla `T` (reatribuível): capítulos, detalhe da missão,
   objetivos com contagem, recompensa, aviso de risco e botões de acompanhar e abandonar.
4. **Marcadores nos NPCs**, no mundo e no mapa: `?` cinza em andamento, `!` azul secundária, `!` vermelho
   perigosa, `!` dourado campanha, `?` dourado pronta, ✓ verde concluída. Cada jogador vê o seu.
5. **Rastro Ancestral** na tecla `Y`: pegadas azuis até o objetivo acompanhado. A rota é calculada no
   cliente pela malha de navegação e pelo grafo de passagens da região. Nada vai pela rede.
6. **Rastreador** na tela, em primeira e terceira pessoa, avisos de progresso e pronta, e os sons do
   Audio Factory (nenhum arquivo de áudio novo).
7. **Contagem regressiva dos contratos** segue o relógio do servidor, não o do computador do jogador.

## O que existe

| Parte | Quantidade ou onde |
| --- | --- |
| Missões | 167 definições bilíngues (pt-BR e en-US): 95 principais, 47 secundárias, 24 modelos de contrato (15 diários, 9 semanais) e 1 preparada |
| Capítulos | 7 (10, 10, 8, 12, 30, 15 e 10 missões principais) |
| Tipos de objetivo | 32, todos com origem no servidor, exceto `ui_action` (limite de 15 moedas) e `evolve_mount` (só em missão preparada, nunca oferecida) |
| Recompensa | Moedas Tupi pelo livro-razão (`quest_rewards`), itens, confiança do NPC, cartas de região e títulos. **Nenhuma missão paga XP** |
| Motor | Um só, em `tbg-world-backend/src/quests/`, usado pelo servidor ao vivo e pelo protótipo do backend |
| Fio | Versão 1.33: intenção `0x1e Chronicles` e visão `0xa5` |
| Banco | Migração `1021-chronicles.sql`, só aditiva: progresso, estado e resgates, únicos por personagem, missão e ocorrência |

Valores de moedas, tetos de contrato e ganhos de confiança são **propostos**: nada foi medido com
jogadores.

## Segurança e economia

- O cliente nunca envia progresso nem recompensa. Ele envia intenções, e o servidor valida tamanho,
  dono, sequência, revisão e limite de taxa.
- O resgate grava moedas, itens, confiança, cartas e títulos numa só transação. A tela só mostra o
  efeito depois do commit. Resgatar duas vezes não paga duas vezes.
- Revisão antiga ou futura numa intenção é recusada e respondida com o diário inteiro.
- Eventos são indexados por tipo e alvo. Quem não tem missão aberta paga uma consulta.

## O que foi validado

Comandos, números e limites estão no documento de evidência. Em resumo:

- Protocolo, incluindo o arquivo de bytes do fio 1.33, passou.
- Regras do catálogo e do mundo (12 testes do motor e 16 de conteúdo) passaram.
- O fluxo real passou com servidor, cliente de fio e PostgreSQL descartável sobre o conteúdo e o Aruan
  de verdade: personagem novo entra, fala com o Aruan, resgata a primeira missão, tenta resgatar de
  novo, reconecta longe do NPC e o veterano não é reintegrado.
- Testes do cliente das Crônicas passaram.
- **Jogo real, servidor real.** Com o cliente de verdade, o servidor de verdade e um PostgreSQL
  descartável, um explorador novo chegou ao alojamento, conversou com o Aruan (`G`), resgatou a
  primeira missão (carteira de 0 para 5 TC, confiança em 5%), recebeu a segunda missão e a aceitou,
  e o rastreador mostrou os dois objetivos. O diário na tecla `T` mostrou a missão concluída. As
  imagens estão em `docs/media/chronicles/` com o prefixo `real-`.
- **Dois exploradores novos ao mesmo tempo** progridem e resgatam sem se misturar: cada um recebe
  5 TC e há duas linhas em `chronicle_claims`.
- Os 13 passos do workflow `check` foram repetidos localmente.

## Correções feitas durante a validação

- O contador de contratos usava o relógio do computador do jogador. A visão agora leva a hora do
  servidor (`now_unix`) e a contagem regressiva a segue.
- As visões das Crônicas passaram a ter um crédito de sessão só delas, para não disputar a reserva
  de controle com resgates e diálogos.
- Duas suítes de PostgreSQL ainda aceitavam a missão de exemplo antiga `quest_first_hunt`. Passaram a
  usar `ch01_q01_welcome` e voltaram a passar.

## Falhas que já existiam e não são desta entrega

Rodadas isoladas, cada uma em um banco novo, mostraram o mesmo conjunto de testes falhando na base
`47590ed2` antes de existir qualquer código das Crônicas: `hot_runtime`, `living_skies_pg`,
`mount_artisan_pg`, `p07`, `p08` (duas suítes), `p09`, `p10`, `preview_accounts`, `be25_cutover_pg`,
`be25_content_extensibility_pg` e `mount_experience`. O `weaponsmith_pg` e o login também falham de vez
em quando com `Busy` na base e na branch. A lista completa e os números estão no documento de
evidência. Elas continuam abertas e não foram mexidas aqui.

## Um problema achado e corrigido

O teste de capacidade (1.000 jogadores em 20 regiões) piorou com o catálogo novo: o p95 foi de 11,8 ms
na base para 38,9 ms em release. Havia duas causas no backend: o motor copiava o catálogo inteiro a
cada operação (já existia, mas o catálogo ficou muito maior) e o rastreador de missões copiava o índice
de 167 missões a cada evento. Foram corrigidos. Agora o p95 é de 5,1 ms em release e de 9,7 ms em debug,
abaixo da base nos dois casos. O servidor ao vivo não usava o caminho do rastreador.

## O que ainda não foi verificado

- Uma execução com vários jogadores reais ao mesmo tempo no cliente. O lado do servidor está coberto
  pelo teste de dois exploradores com PostgreSQL.
- O Rastro Ancestral (`Y`) no jogo real: as duas primeiras missões só têm objetivos de interface, que
  não têm lugar para apontar. O rastro está coberto pelos testes do cliente e pelas capturas de
  demonstração (`map-trail-ptbr.png`, `tracker-trail-ptbr.png`).
- Windows. Nenhuma execução foi feita nele.
- Equilíbrio em jogo. Nada foi medido com jogadores.

## Para integrar e publicar

1. O fio sobe de 1.32 para 1.33. **Servidor e cliente precisam sair juntos.**
2. A migração `1021` é aditiva. O catálogo muda (revisão 30), então a implantação precisa religar o
   catálogo (rebind). O instalador de versão faz o rebind do conteúdo novo primeiro.
3. O PR #193 já foi incorporado a este ramo sem conflito. Qualquer outra frente que use a versão 1.33 do
   fio ou a migração `1021` colide com esta.
4. A versão 0.9.4 foi construída, mas o instalador do VPS recusou a implantação (o carregador novo não lia o conteúdo da versão anterior); o mundo continuou na 0.9.3.1.01 e nenhum jogador viu a 0.9.4. A correção e o mesmo conteúdo saem na 0.9.4.1.
