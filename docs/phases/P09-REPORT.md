# P09 — Travessia e recuperação entre regiões

**Branch** — `phase/origins-game-base`. A fase começou no commit
`dbf4f5a7`, com os pré-requisitos da revisão verificados.

## Entrega

A passagem usa apenas a entrada autoritativa do personagem no portal.
O runtime reserva o destino, congela a origem e espera a resolução do
PostgreSQL antes de publicar a nova região. O commit ou aborto deixa um
recibo terminal na mesma transação da revisão de posição. A conexão
preserva a geração da sessão e recebe uma nova época ao chegar.

O wire 1.1 informa espera, rejeição e aborto no HUD. O cliente deixa de
enviar intenções enquanto a decisão estiver pendente, conserva a visão
autoritativa da origem e limpa a cena antiga antes do novo baseline.
As mudanças estão nos contratos C007, C009, C015, C017, C018 e C022.
[Decisão de protocolo](../decisions/ADR-0019-passage-wire-profile.md)

## Verificação

Dois testes com PostgreSQL 19 e WebSocket reais passaram em 4,41 s.
Eles cobriram ida e volta, reconexão concorrente durante a passagem,
remoção pelo AOI, recibos repetidos, aborto, checkpoints obsoletos e
reinício no local confirmado. A compilação focada e os testes do
núcleo, servidor, wire e cliente também passaram.
[Comandos e evidências](../evidence/P09-HANDOFF.md)

O escopo é um único processo. O teste confirma a posição durável após
reinício. Medições da janela de perda e da apresentação em cada
desktop permanecem pendentes. A P10 pode acrescentar combate e
liquidação de recompensa.
