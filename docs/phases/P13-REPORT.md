# P13 — Consolidação da Technical Preview

**Branch** — `phase/origins-game-base`. A consolidação partiu de
`66694fd7`. O novo caso funcional está em `70db8cdd`.

**Estado** — **Parcial**, com o percurso local verificado no Linux e no
Chrome. O jogador pode sair da capital, lutar na floresta, receber uma
recompensa durável e recuperar o saldo ao reconectar. O Windows,
a correspondência visual exata e a aprovação da arte de gameplay
permanecem abertos.

## Entrega

- Reconciliei a tag de preservação e os 4.026 caminhos do manifesto com
  a árvore atual. As licenças, o arquivo histórico e o Classic congelado
  mantêm a integridade. Os manifestos resolvem cinco crates no Origins,
  cinco no Classic e três no MOBA.
- Revisei os 28 contratos e liguei seus invariantes às provas de código,
  testes e execução por plataforma. Os estados preservam os limites
  verificados e as partes de design ou pendentes.
- Atualizei os guias para iniciar o servidor isolado, emitir duas
  credenciais de desenvolvimento e usar o mesmo alvo Cargo no nativo e
  no navegador. O servidor e o loadtest têm grafos sem renderer.
- Preparei o PR #87 para a revisão da branch. O CI do beta continua com
  `quality`, `core` e `server` sob o status obrigatório `check`.

## Verificação

Passaram 11 casos focados do servidor nos alvos que usam as fixtures de
PostgreSQL 19 e os três casos do loadtest. O novo teste manteve um cliente
em movimento enquanto o outro lia lentamente na mesma região. O build
Linux e o pacote WASM atual passaram. No Chrome, um registro visual
inválido em uma cópia de teste manteve a sessão conectada e mostrou o
avatar de contingência.

Reaproveitei o ensaio P12 de oito bots por 45 segundos porque os insumos
da execução permanecem idênticos. Os limites da medição continuam
restritos ao cenário local de duas regiões.

[Comandos, SHAs e resultados](../evidence/ORIGINS-FOUNDATION-REPORT.md)

## Critérios em aberto

- O check estático do Classic passou. Practice e online continuam
  pendentes até haver binários correspondentes e dados descartáveis.
- Saturação de escrita no socket e concentração até o limite regional
  ainda precisam de ensaios próprios. O mesmo vale para interrupção
  abrupta em pontos da gravação e restauração de backup.
- Os modelos obrigatórios de gameplay ainda são provisórios. A aprovação
  artística e a validação gráfica Windows ficam para revisão. A prova
  local cobre a Technical Preview. A Alpha e a operação pública têm
  critérios e autorizações próprios.

[Revisão no GitHub](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/pull/87)
