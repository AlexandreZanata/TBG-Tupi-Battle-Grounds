# Creature Lab Expansion 01 — relatório da fase

Data: 2026-12-09. Decisão do dono: refazer as espécies do Creature Lab que não eram fiéis ao animal
real, criar dez novas e colocar as trinta no jogo. Decisão: [ADR-0071](../decisions/ADR-0071-creature-lab-expansion.md).
Entra na release 0.9.6 ([notas](../releases/origins-v0.9.6.md)).

## O que foi entregue

- **Trinta espécies no mundo**, com ordinais públicos `53..=82`, uma área de vida cada, em dez
  regiões. O servidor decide posição, combate, experiência e saque. Os números são propostos até uma
  partida de teste.
- **Trinta modelos** publicados pela Asset Factory (três LODs de cerca de 7000, 3000 e 1100
  triângulos, esqueleto e animações a 30 Hz), todos com `visual_review: pending`. A aprovação visual é
  do dono.
- **Caixas de colisão** (ADR-0044) medidas sobre os modelos finais publicados, não sobre as prévias do
  laboratório: 29 das 30 mudaram em relação à medição preliminar.
- **Nomes** em português e inglês e retratos no Auto-Farm.
- **Gerador único** `tools/world/generate_creature_expansion.py`, com regra de retenção: uma espécie só
  sai se o modelo estiver no registro. Nesta release nenhuma ficou retida.
- Capacidade do catálogo: `MAX_BODIES` 64 → 128 e `MAX_WILDLIFE` 48 → 96 (limites de carga apenas).
- Junto na mesma release: o PR #202 (o login e o botão Jogar passam a dizer o motivo real da falha).

Números: protocolo 1.34 (inalterado), migrações 1022 (inalteradas), revisão do catálogo 32, manifesto do
backend 18. Servidor e cliente precisam ser atualizados juntos.

## Como as 17 espécies pendentes foram fechadas

Três frentes usaram a fila única de Blender, no máximo três builds por espécie. Defeitos corrigidos
(detalhes em [STATUS.md](../creature_lab/STATUS.md)):

- **Olho que não aparecia** (*Skorpiovenator*, *Giganotosaurus*, *Borhyaena*): em crânios profundos a
  pele inchava além do globo ocular. `eye_surface=True` na especificação move a pintura do olho para a
  pele; só as espécies que ligam a chave são afetadas.
- *Maip*: lâmina na testa removida; *Noassauro*: garra da mão engrossada para sobreviver à resolução
  da malha; *Herrerassauro*: aresta não-manifold no LOD2 corrigida (`hip_dorsal` 0,15 → 0,14).
- *Talenkauen* (agora bípede), *Braquitraquelopan*, *Protipotério*, *Estupêndemis* e as três espécies
  nunca construídas (*Dinodontossauro*, *Prionossuco*, *Pampafoneu*) foram refeitas ou construídas e
  inspecionadas.

## Verificação

| Verificação | Resultado |
| --- | --- |
| `build.py <espécie> --force` das 30 (validador) | todas `passed` |
| `python3 -m unittest tests.test_creature_lab tests.test_gait` (em `tools/assets`) | 16 OK |
| `python3 tools/world/generate_creature_expansion.py --check` e `generate_frontier_fauna.py --check` | saída 0 |
| `cargo test --locked -p tbg-world-core` (2 jobs) | 214 passaram, 0 falharam |
| `cargo check --locked -p tbg-world-client --lib` e `-p tbg-world-server` | saída 0 |
| Ensaio do instalador com o conteúdo da 0.9.5 (`migrate`, `rebind-catalog`, `migrate`) num PostgreSQL descartável | os três com saída 0 |

A integração contínua do GitHub roda o restante (suítes de cliente, servidor e qualidade).

## Limites e itens em aberto

- **Balanceamento**: todos os números (vida, dano, XP, saque, cadência) são propostos e não foram
  medidos em partida.
- **Aprovação visual**: pendente para as 30 espécies. *Tupandactylus* mantém um vinco escuro curto na
  crista, vindo do bake/colapso de LOD; a correção exige mexer em código compartilhado.
- **Desempenho**: não foi medido o custo de 30 espécies a mais no mundo (nem carga de servidor nem
  quadros no cliente).
- **Login no Windows**: o servidor aceitou o login do jogador afetado; a falha é local (arquivo de sessão
  ou abertura do jogo). A causa exata continua sem prova até chegar o `launcher.log` dele; a 0.9.6 mostra
  o motivo na tela.
- Variantes de pelagem do laboratório, elites, alfas, missões e vegetação própria dos habitats ficam para
  uma etapa futura (ver o ADR).
