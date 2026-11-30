# P08 — Multiplayer, AOI e cliente inicial

**Branch** — `phase/origins-game-base`. O delta do servidor está no commit
`04ac0994`.

## Servidor

- O AOI inclui ameaças efetivas além do alcance geométrico e contabiliza
  reservas junto com os ocupantes ativos e retidos. O servidor publica
  snapshots completos e métricas agregadas de AOI, filas e ticks.
- O transporte diferencia encerramento por substituição, expiração,
  remoção e desligamento. A cadência mede o início da escrita do
  snapshot. Uma recuperação curta de ticks mantém a conexão e responde
  `Busy` na ordem dos comandos. Esses pontos resolvem os achados 5, 6 e 7.
- O PostgreSQL 19 descartável e clientes WebSocket reais provaram
  movimento mútuo, saída e reentrada por AOI, remoção de uma geração,
  substituição de sessão e progresso durante pausa de leitura.

## Cliente

O cliente Bevy usa a montaria provisória do registro, o terreno do
catálogo, câmera elevada, controles de teclado e um HUD de conexão.
Ele prevê só movimento local com a regra do core, reconcilia com
snapshots e interpola poses remotas. Os adaptadores nativo e web
preservam o protocolo v1.0. [Contrato visual](../ui/DESKTOP-UI-CONTRACT.md)

## Verificação

A compilação do servidor e do cliente Linux passou. Passaram dez testes
de core, onze do servidor, dois da P07, o cenário multiplayer real da
P08 e cinco regressões do registro AF01. Os comandos exatos e a evidência
do cliente estão nas [evidências da P08](../evidence/P08-MULTIPLAYER.md).

## Próxima etapa

Os achados 1, 2, 3, 4, 8 e 9 são tratados antes da transferência da P09.
A comparação visual entre Linux, Windows e navegador permanece pendente.
