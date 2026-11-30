# P07 — Servidor autoritativo e persistência inicial

**Estado** — Implementada. O teste de integração passou com WebSocket e
PostgreSQL reais.

**Branch** — `phase/origins-server`, derivada de
`cc6c11655890d764f7c31d7a35a21950467ad1f8`. As fases P00–P06 entraram na
`main` pelo [PR #86](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/pull/86)
no merge `393bc5fc18875cfb370292b6057b4af13a993ee6`. A P07 é uma entrega
local nesta branch.

## Entrega

- O [servidor headless](../../crates/tbg-world-server/src/lib.rs) usa Axum
  e Tokio, mantém a autoridade das duas regiões a 20 Hz e separa o tick
  das operações de rede e do PostgreSQL. Conexões locais autenticadas
  controlam o personagem por geração de sessão. O transporte envia
  snapshots completos e recibos de intenção.
- A [migração](../../migrations/0001-foundation.sql) cria apenas o esquema
  do Origins, com identidades, revisões, vínculos de credencial, posições,
  saldos iniciais e restrições de recibos. Credenciais expiram e ficam
  armazenadas como digest. A ferramenta local grava o token em um arquivo
  intencionalmente escolhido pelo operador.
- Checkpoints condicionam a atualização à região e à revisão esperadas.
  O servidor avança sua revisão somente após confirmação. O writer
  mantém uma trava de autoridade no PostgreSQL e o servidor interrompe
  admissões se perder essa conexão.
- O modo de desenvolvimento exige `--dev` e loopback. Health e métricas
  usam uma porta local separada. O encerramento registra confirmação do
  drain, incluindo checkpoints e liberação da autoridade de escrita.
  [Decisões](../decisions/ADR-0013-local-server-and-authority.md)

## Verificação

Passaram a compilação do binário, dois testes de integração, sete testes
do transporte e 15 regressões do core e catálogo. O teste real verificou
migração reaplicável, rejeições de admissão e frames, substituição de
sessão, movimento, ressincronização, persistência após reinício, falha de
checkpoint e encerramento ao perder a conexão de autoridade. Os comandos,
as versões, os resultados e as pendências estão nas
[evidências da P07](../evidence/P07-AUTHORITATIVE-SERVER.md).

## Próxima fase

A P08 aguarda instrução para ligar o primeiro cliente e verificar a
sincronização multiplayer real. Privacidade de produção, bloqueio TCP
prolongado, revogação externa imediata de uma sessão já aberta, recuperação
de transferências, economia e correspondência visual ainda precisam da
verificação correspondente. [Contratos](../contracts/INDEX.md)
