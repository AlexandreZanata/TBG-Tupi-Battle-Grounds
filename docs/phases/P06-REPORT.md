# P06 — Fundação Rust do TBG Origins

**Estado** — Implementada. Compilação e testes contratuais locais concluídos.

**Branch** — `phase/origins-foundation`. A P06 parte do commit P05
`1ea000b263d80c7b31e2644cc9377d3b0cda3afe`. O ponto de preservação do
Classic é `51daeee6b887759e6143a556703deed6939244b7`.

## Entregas e decisões

- A raiz fixa Rust 1.99.0 e registra um [manifesto](../../Cargo.toml) e
  um [lockfile](../../Cargo.lock) próprios. A fundação contém dois crates
  independentes, `tbg-world-core` e `tbg-world-protocol`.
- O [núcleo](../../crates/tbg-world-core/src/lib.rs) mantém duas regiões
  com IDs e gerações tipados. O chamador avança ticks explícitos de 20 Hz.
  O estado em centímetros usa movimento inteiro com verificação de
  limites e obstáculos, controle por geração de sessão e área de
  interesse calculada por grade incremental.
- O [catálogo](../../content/catalog.json) contém capital, floresta,
  montaria, criatura, ataque e recompensa. O núcleo valida os bytes
  fornecidos pelo chamador antes de publicar o registro em memória.
  JSON, limites de leitura, SHA-256 e o gerador determinístico estão
  documentados na [ADR-0012](../decisions/ADR-0012-foundation-catalog-format.md).
- O [protocolo v1.0](../../crates/tbg-world-protocol/src/lib.rs) valida
  envelopes Postcard, tamanhos, identificadores, sequências e snapshots
  completos. As fixtures fixam os bytes de cada opcode. O transporte
  WebSocket e a autenticação são entregas da P07.
- Os contratos C002–C007, C011 e C014 registram implementação parcial
  com escopo de fundação. A admissão, a persistência, a replicação ao
  vivo, a travessia, o combate e a apresentação dependem de suas fases.
  Os números de sintonia continuam propostos. [Índice](../contracts/INDEX.md)

## Verificação

Passaram a compilação focada de ambos os crates e 23 testes contratuais
sob o lock compartilhado e com dois jobs Cargo. Os testes incluem a
ordem dos ticks, as gerações, a colisão, o índice espacial, a rejeição de
catálogos inválidos e 22 fixtures de bytes da versão 1.0. O grafo
resolvido confirmou a separação do Classic. Os comandos, os resultados
e as pendências estão nas [evidências da P06](../evidence/P06-FOUNDATION.md).

## Publicação e próxima fase

O proprietário autorizou explicitamente o envio da branch e o merge
de P00–P06 na `main` pelo GitHub. A entrega usa o check obrigatório
do repositório e mantém a ativação de releases do Classic sob controle
do proprietário.

A P07 aguarda instrução. Seu gate de entrada requer um PostgreSQL
isolado para executar migrações e verificar o servidor autoritativo,
as sessões e a persistência do Origins.
