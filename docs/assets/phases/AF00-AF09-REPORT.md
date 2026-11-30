# Asset Factory — relatório das fases AF00, AF02, AF01 e base da AF09

**Estado** — AF00 implementada como documentação. AF02 e AF01 implementadas
em escopo de assets de teste. A base da AF09 está implementada e verificada
no Linux nativo. Windows e navegador desktop continuam pendentes.

**Branch** — `phase/af00-asset-contracts`, criada a partir da `main` em
`393bc5fc`. Nada foi enviado ao GitHub.

## Instruções do proprietário

A primeira instrução pedia a auditoria, a trilha AF00–AF11 e a AF00. Uma
segunda instrução, no mesmo dia, pediu as etapas obrigatórias para criar a
base do laboratório e um CI apenas do Origins. Por isso a ordem executada
foi AF00, AF02, AF01 e a base da AF09, e o crate do cliente entrou antes da
P08. As duas decisões estão registradas na
[ADR-0015](../../decisions/ADR-0015-asset-factory.md) e na
[ADR-0014](../../decisions/ADR-0014-origins-only-ci.md).

## Entregas

- **AF00.** Os 14 contratos ART-001 a ART-014 estão no
  [índice](../CONTRACTS.md). Cada um declara o que já funciona e o que
  falta. Quatro ficam em Draft: direção de arte, anatomia, esqueleto
  humanoide e equipamentos. A trilha AF00–AF11 está no
  [roadmap de assets](../ROADMAP.md) e no roadmap principal, com uma
  especificação por fase.
- **AF02.** A CLI `tools/assets/cli.py` executa o Blender 4.5 LTS em modo
  headless a partir de receitas JSON. Um leitor independente valida o GLB
  exportado. A publicação e o registro só acontecem depois de todas as
  verificações estruturais passarem. Os comandos são `doctor`, `list`,
  `build`, `validate`, `inspect`, `registry`, `report` e `preview`.
- **AF01.** O crate `tbg-world-client` lê `assets/registry.json` com um
  parser estrito, compartilha modelos entre instâncias e expõe
  `spawn_asset`, `play_animation`, `attach_equipment` e `request_lod`. Um
  asset desconhecido ou um registro rejeitado mostra um placeholder magenta.
- **Base da AF09.** `cargo run -p tbg-world-client -- --asset-lab` lista os
  assets do registro, gira e aproxima a câmera, troca, pausa, reinicia e
  acelera animações, mostra esqueleto e sockets, multiplica instâncias,
  anexa um asset a um socket e grava captura e relatório de observação.
- **CI.** O workflow `ci` valida apenas o Origins e mantém o check
  obrigatório `check`. Os sete workflows do Classic e seus dois perfis
  Cargo foram movidos sem alterações para
  `legacy/tbg-classic/ci/archived-github/`.

## Verificação executada

- A fábrica gerou três assets de teste. Dois rebuilds forçados reproduziram
  bytes idênticos neste computador.
- A suíte Python reportou 26 testes aprovados. Sem Blender, 25 aprovados e
  1 ignorado com o motivo declarado.
- O teste de contrato do cliente reportou 5 aprovados. Os testes do núcleo
  e do protocolo continuam aprovados, com 23 no total.
- O teste de orientação usa um modelo assimétrico com pontos conhecidos. O
  cliente em execução reportou as posições previstas nas duas poses
  testadas, inclusive com a frente apontando para +X no facing 2.
- Um terceiro asset foi adicionado só com uma receita JSON. O binário já
  compilado o carregou sem alteração de Rust nem recompilação.
- Os vetores compartilhados encontraram uma divergência real entre o
  validador Python e o do cliente, que foi corrigida.
- Cada comando das três lanes do novo CI foi executado localmente. O
  workflow ainda não rodou no GitHub.

Os comandos, as métricas e as capturas estão na
[evidência da fábrica](../evidence/AF02-FACTORY.md), na
[evidência do cliente](../evidence/AF01-AF09-CLIENT.md) e na
[revisão de contratos](../evidence/AF00-CONTRACT-REVIEW.md). As verificações
de documentação foram `git diff --check` e um verificador de links
relativos, IDs de invariantes únicos e vocabulário de estados.

## Limites

- Só existem assets de teste: uma sonda de orientação e duas sondas com
  rig. Não existe dinossauro, humanoide, equipamento, textura nem LOD.
- A evidência gráfica é de um único alvo, Linux nativo em build de debug.
  Não há afirmação de paridade nem de desempenho.
- Uma execução do laboratório, em cerca de vinte, terminou com falha do
  driver gráfico. A causa não foi investigada.
- O laboratório ainda não monta cavaleiro, não mostra wireframe, draw
  calls, memória nem tempo de carregamento. A iluminação é provisória.
- O CI não executa Blender nem verifica o cliente em WASM.
- Com o CI do Classic arquivado, uma alteração em `legacy/tbg-classic/`
  passaria no check obrigatório sem validação do Classic.

## Decisões do proprietário

1. Licença dos scripts que usam a API Python do Blender, descrita na
   ART-014.
2. Instalação permanente do Blender 4.5 LTS. A cópia usada é temporária e,
   sem ela, `doctor` falha com código 3.
3. Revisão dos contratos em Draft e, depois da AF03, aprovação do visual.
4. Autorização para enviar a branch e abrir o pull request.

## Próxima fase

AF03, o gerador paramétrico de terópodes, aguarda instrução. O trabalho da
P07 em outro worktree também altera `Cargo.toml` e `Cargo.lock`, e a
integração das duas frentes exige resolver esses dois arquivos manualmente.
