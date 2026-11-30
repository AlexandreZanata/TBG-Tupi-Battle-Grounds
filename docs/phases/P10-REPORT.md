# P10 — Combate montado e recompensa durável

**Branch** — `phase/origins-game-base`. A fase partiu de `805e6ee1`, com
travessia regional e recuperação verificadas na P09.

## Entrega

O servidor valida o alvo, alcance, linha de contato e cooldown da
intenção de ataque. A criatura do catálogo adquire um alvo elegível,
persegue, retorna ao ponto de origem e recebe uma nova identidade quando
reaparece após derrota. O golpe letal só resolve depois que o runtime
reserva capacidade para gravar a recompensa. O PostgreSQL confirma recibo
e saldo na mesma transação. O jogador derrotado volta ao ponto seguro
após o checkpoint da nova posição e recebe uma nova época de visão.

O wire 1.2 publica HP e estado de vida e envia cooldown, saldo e recibo
em suas projeções privadas. Tab seleciona uma criatura visível e Space
envia uma intenção. O HUD aguarda o servidor para atualizar HP e saldo.
As alterações cobrem C007, C009, C011–C013, C015–C018 e C022.
[Decisão de protocolo](../decisions/ADR-0020-combat-wire-profile.md)

## Verificação

Os três cenários reais passaram com PostgreSQL 19 e WebSocket. Dois
personagens disputaram a derrota e só o vencedor recebeu um crédito. O
saldo permaneceu após reinício. O replay concorrente reutilizou o recibo
quando o retorno da primeira gravação foi descartado. Uma falha de
permissão no `UPDATE` do saldo desfez a inserção do recibo. Um terceiro
cenário verificou zero HP, rejeição de movimento e respawn em ponto seguro
com nova época.

Os testes puros cobriram reserva insuficiente para o último golpe, contato,
cooldown, linha de visão, desconexão e novo ordinal da criatura. Passaram
17 testes de wire, 12 testes do cliente e 15 testes unitários do servidor.
[Comandos e evidências](../evidence/P10-COMBAT-REWARD.md)

## Pendências

A prova cobre um único processo, um perfil montado e a criatura atual.
A comparação visual exata e a execução no Windows permanecem pendentes. Os casos sintéticos de
saturação da IA e as medições de carga permanecem pendentes. A P11
cobre a interação de ponta a ponta nos três desktops.

A P11 confirmou esse percurso pela interface gráfica no Linux e no Chrome.
Os clientes atravessaram para a floresta, atacaram a criatura, exibiram o
crédito confirmado e recuperaram o saldo após reinício. [Prova gráfica da P11](../evidence/P11-DESKTOP-PRESENTATION.md)
