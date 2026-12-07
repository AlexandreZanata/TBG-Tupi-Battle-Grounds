# Expansão Fronteira — Etapa 7: Bandidos NPC Montados e Cidade dos Bandidos (ADR-0066)

## Resumo

Esta etapa implementa bandos de bandidos NPC montados e agressivos, com líderes Alfas, níveis crescentes, três organizações distintas e a **Cidade dos Bandidos** (`bandit-city`, região `14`, catálogo revisão `29`, `ADR-0066`):

- **Três organizações de bandidos (`BanditOrg`) com níveis e montarias progressivos:**
  - **Garra de Cinza (`AshClaw`):** `bandit-raider` (Nv 6–12) e `bandit-raider-alpha` (Nv 12–18), montados em Raptors (`raptor_forest`), armados com Besta Tupi.
  - **Dente de Ferro (`IronFang`):** `bandit-pillager` (Nv 14–22) e `bandit-pillager-alpha` (Nv 20–26), montados em Carnotaurus (`carnotaurus_crimson`), armados com Bacamarte.
  - **Coroa de Geada (`FrostCrown`):** `bandit-marauder` (Nv 22–28) e `bandit-marauder-alpha` (Nv 28–34), montados em Carnotaurus Obsidiana (`carnotaurus_obsidian`) com armadura e Mosquete Longo.
- **Cidade dos Bandidos (`content/regions/bandit-city.json`, `online_id: 14`):**
  - Fortaleza sem lei (`red_zones` cobrindo toda a área fora dos santuários de chegada), paliçadas, torres de vigia, taverna/forja/armeiro/fogueiras fora-da-lei, ligada por portais de obsidiana à **Terra Arrasada** (`scorched-lands`) e às **Terras Altas Ancestrais** (`ancient-highlands`).
  - Abriga 4 bandos montados com Alfas representando as três organizações; bandos adicionais patrulham `trail-forest-2`, `trail-forest-4`, `sand-desert` e `frozen-desert`.
  - Preço da carta topográfica de `bandit-city` adicionado em `crates/tbg-world-core/src/discovery.rs` (`160 TC`, `60` madeira, `45` fibra).
- **Apresentação no cliente:**
  - `avatars.rs` reutiliza o pipeline real de cavaleiros (`riders::equip` e `riders::pose`) para exibir os bandidos montados com sela, arma equipada, armadura (Coroa de Geada) e identidade de facção.
  - `nameplates.rs` adiciona `PlateKind::Bandit` com placas carmesim exibindo organização, nível e diamante `♦` para líderes Alfa.
  - Suporte bilíngue (PT/EN), radar de Auto Farm e mapeamento de áudio Raptor/Carnotaurus adicionados.
- **Otimização de projeção para 14 regiões (sem alteração de comportamento):**
  - `RegionState::project_handles_with` + `visible_entity_view` em `crates/tbg-world-core/src/region/view.rs` e cache por tick `CachedRow` com `HandleHasher` em `crates/tbg-world-server/src/runtime/session/projection.rs` eliminam consultas repetidas à `BTreeMap` por espectador, reduzindo `project p50` de `5,837 ms` para `2,615 ms` e `owner p50` de `7,843 ms` para `4,875 ms` com 896 jogadores simultâneos em 14 regiões (`269.696` visões idênticas bit a bit à referência).

## Validação executada

- `python3 scripts/refresh-content-catalog.py --check` — OK (catálogo revisão `29`, 14 regiões, 50 ordinais públicos estáveis).
- `python3 scripts/check-frame-rules.py` — OK.
- `cargo fmt --all -- --check` — OK.
- `cargo test --locked -j 2 -p tbg-world-core --test adr0066_bandit_npcs_contract --test adr0065_world_expansion_contract --test p06_content_contract --test online_sector_contract --test p06_core_contract --test adr0029_outpost_contract --test explorer_city` — 31/31 passaram (`adr0066` 2/2).
- `cargo test --locked -j 2 -p tbg-world-core --lib region::view` — 1/1 passou.
- `cargo test --locked -j 2 -p tbg-world-protocol` — 100% passaram.
- `cargo test --locked -j 2 -p tbg-world-server --lib` — 28 passaram, 8 ignorados (PG/capacidade).
- `cargo test --locked -j 2 -p tbg-world-client --lib` — 333 passaram, 3 ignorados.
- `cargo test --release --locked -j 2 -p tbg-world-server --lib capacity -- --ignored --nocapture` (896 jogadores em 14 regiões):
  - `crowded, shared pass` (896 jogadores em 14 regiões — 3,5× o mundo original de 4 regiões / 256 jogadores; fixado com `taskset -c 2`): `step p50 = 2,445 ms`, `project p50 = 2,838 ms`, `owner p50 = 4,841 ms`, `owner p95 = 8,443 ms`, `owner p99 = 10,235 ms` (redução de 65% sobre a referência de `29,282 ms`). Todas as `269.696` visões codificadas idênticas à referência.
  - `spread, shared pass` (674 jogadores em 14 regiões): `owner p50 = 3,776 ms`, `p95 = 7,256 ms`, `p99 = 8,148 ms <= 8,75 ms`. Todas as `202.874` visões idênticas.

## Evidência visual (Vulkan NVIDIA, display privado Sway, perfil High)

Folha de contato: [bandit-npcs-sheet.jpg](../evidence/media/origins-bandit-npcs/bandit-npcs-sheet.jpg)

| Cena | Quadros | Média (ms / FPS) | p99 (ms) | >16,7 ms | >33,3 ms | Observação verificada |
|---|---:|---:|---:|---:|---:|---|
| `ashclaw` | 592 | 8,45 ms (118,3 FPS) | 12,36 ms | 1 | 0 | Bandidos montados em Raptors + Chefe Alfa (`♦`) com placas carmesim `Garra de Cinza · Nv 12–14` |
| `ironfang` | 540 | 9,27 ms (107,8 FPS) | 12,68 ms | 1 | 0 | Emboscada territorial agressiva dos Pilhadores em Carnotaurus (`Dente de Ferro`) |
| `frostcrown` | 526 | 9,53 ms (104,9 FPS) | 16,01 ms | 6 | 1 | Santuário de chegada junto ao portal de obsidiana para `Terra Arrasada` |
| `citadel` | 633 | 7,91 ms (126,5 FPS) | 12,38 ms | 0 | 0 | Minimapa sem lei da Cidade dos Bandidos e patrulhas no Auto Farm |

## Pendências / não verificado nesta etapa

- Build nativo Windows e teste visual no Windows ainda serão cobertos no pipeline da release `0.9.3.1` (Windows visual continua pendente de máquina física).
- A instalação local e a integração final de todas as frentes (incluindo os portais + desintegração da Etapa 2 e a consolidação para `main`) seguem na etapa de unificação `0.9.3.1`.
