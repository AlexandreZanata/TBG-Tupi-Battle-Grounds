# P12 — Cliente de carga e métricas privadas

**Branch** — `phase/origins-game-base`. O trabalho partiu de
`163fd380` e reaproveitou as provas reais de sessão, travessia e liquidação
de P07–P10.

## Entrega

O `tbg-world-loadtest` usa WebSocket e credenciais de desenvolvimento
emitidas pelo servidor. O binário aceita somente endereços loopback e
limita a execução a 25 clientes por até 60 segundos. Semente, distribuição
e cenário são explícitos. Há rotas de exploração, concentração, passagem,
reconexão e leitura lenta. O relatório JSON agrega estados e tráfego
sem registrar credenciais.

O endpoint privado mede processamento e atraso por tick separadamente,
para a volta do mundo e cada região. RTT, latência de fila e execução do
PostgreSQL, saturação e resultados têm contadores limitados. O CI de beta
mantém as três verificações obrigatórias e compila o novo binário no
job `server`. A prova com PostgreSQL e a medição ficam locais.

## Verificação de correção

O check dos dois binários passou. Dois testes unitários separaram atraso de
processamento e conferiram percentis. Uma fixture PostgreSQL 19 provocou
um timeout real de consulta de credenciais. O servidor continuou os ticks
e recuperou a admissão. Os dois casos do contrato de carga passaram em 10,99 s, com
dois clientes reais, movimento e duas reconexões. [Evidência](../evidence/P12-LOCAL-LOAD.md)

## Ensaio local

O ensaio único usou o commit `9290c3a4`, oito bots, 45 segundos, semente
12 e distribuição entre capital e floresta. Os oito clientes entraram,
quatro atravessaram e uma recompensa foi confirmada. O mundo registrou
913 amostras. Pelas faixas do histograma, o processamento ficou em até
3 ms no p95 e 5 ms no p99. O atraso de agendamento ficou em até 5 ms e
10 ms nos mesmos percentis. O servidor encerrou com zero efeitos pendentes.
[Comando, ambiente e métricas completas](../evidence/P12-LOCAL-LOAD.md)

O resultado cobre o cenário medido. Concentração, leitor lento, perfis
maiores e capacidade com clientes gráficos ainda precisam de evidência.
