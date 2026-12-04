# Evidence: independent life, the Botica and frontier justice (ECO06, ADR-0041)

**Setup.**

- Branch `phase/origins-life-justice`, stacked on ECO05.
- Native Linux release client and server (`cargo build --release`, separate invocations).
- A disposable loopback world (`scripts/origins-life-justice-demo.sh`) on the private sway display: NVIDIA RTX 4060 Laptop, Vulkan.
- Two explorers: A carries the Botica's consumables; B carries 80 units of materials. Both start in the outer forest's capybara meadow (frontier, PvP zone).

Nothing is deployed.

[Recording (3 min, 960×540)](media/origins-life-justice/life-justice-demo.mp4) shows two parts:

1. **A's view.** A citizen-attack warning, then the confirmed attack. A becomes Forasteiro, in combat. B's dinosaur falls and B is thrown clear. B is defeated; A becomes Bandido · Procurado; A claims 8 wood from the escrow.
2. **B's view.** At Casa da Montaria the fallen Raptor is recovered at 25 % (24/97) and B rides again.

## Linux reference captures

| Case | Capture |
| --- | --- |
| First attack on a citizen asks for confirmation (nothing is sent) | ![warning](media/origins-life-justice/attack-warning.jpg) |
| Confirmed: A is Forasteiro 10:00, in combat 30 s, exposed. B's dinosaur takes the hits (65/97), not B | ![outsider](media/origins-life-justice/outsider-in-combat.jpg) |
| B's view: dinosaur fallen ("Caída · recuperação em 1:56"), B on foot with own health (104/120), A shown as Forasteiro | ![fell](media/origins-life-justice/mount-fell-rider-clear.jpg) |
| B defeated: A is Bandido · Procurado 30:00; loot prompt "8× Madeira da floresta [C] Coletar", 18 s left | ![loot](media/origins-life-justice/bandit-loot.jpg) |
| Claimed with C: "Saque coletado!" | ![claimed](media/origins-life-justice/loot-claimed.jpg) |
| B respawns in the capital, whole; the dinosaur is still fallen. Death summary: life 0, defeated by Explorador 1, lost 8 wood; bow 108/120 (10 % PvP wear) | ![death](media/origins-life-justice/death-summary.jpg) |
| After a server restart: Casa da Montaria › Recuperação, fallen Raptor 0/97 with "Recuperar (grátis, 25%)"; loot protection 5:15 | ![stable](media/origins-life-justice/stable-recovery.jpg) |
| Recovered: "Feito.", Raptor 24/97, ridden again; explorer 120/120 apart | ![recovered](media/origins-life-justice/recovered.jpg) |
| The Bandit at the Resource Market: "Serviço indisponível para Bandidos" | ![refused](media/origins-life-justice/bandit-refused.jpg) |
| Lodge › Procurados: Explorador 1, Procurado, 29:34, last seen Cidade dos Exploradores, offline; no position | ![wanted](media/origins-life-justice/wanted-board.jpg) |
| Botica › Comprar serves the Bandit: herb 15, Tônico Restaurador 32, mount balm 40, mount tonic 95 | ![buy](media/origins-life-justice/botica-buy.jpg) |
| Botica › Recuperação: both bodies, cooldowns, healing items with "Usar em mim" / "Usar em Raptor da Floresta"; a herb on a whole explorer answers "Já está com a vida cheia." | ![recovery](media/origins-life-justice/botica-recovery.jpg) |

**Durable state at the end of the demo** ([dump](media/origins-life-justice/tables.txt)):

- A: `bandit`, 1774 s left. Only the 26 s spent in the frontier out of combat were served.
- B: `citizen`, one PvP death.
- Receipts: `claim` (loot 1) and `recover` (0 → 24).
- `death_loot` 1: 8 wood, victim life 0, `claimed`.

## Found by the demo and fixed

- **Session dropped when the Recuperação tab opened.** A pending life request let later movement inputs resolve first, breaking in-order results. Fixed: later inputs wait behind it (`aff31cc4`).

## Validation (targeted, under the shared lock)

| Command | Result |
| --- | --- |
| `cargo test -p tbg-world-core` | all pass, including `eco06_life_contract`, `eco06_justice_contract` and the amended `frontier_pvp_contract` |
| `cargo test -p tbg-world-protocol` | all pass, including `eco06_life_wire_contract` |
| `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test life_justice_pg -- --ignored` | 1 passed (≈50 s, two clients, three restarts) |
| `… --test mount_artisan_pg / frontier_forge_pg / preview_accounts / weaponsmith_pg / resource_market_pg -- --ignored` (each on a fresh fixture) | all pass |
| `scripts/origins-db-fixture.sh cargo test -p tbg-world-backend --test backend_migrations_pg` | 1 passed (1004–1012) |
| `cargo test -p tbg-world-server --lib` | 23 passed |
| `cargo test -p tbg-world-client --lib` | 162 passed |

**Pre-existing failures, not caused by ECO06.**

- `p07_server_contract`, `p08_multiplayer_contract`, `p10_combat_reward_contract` and `hot_runtime` fail inside `roster::load` (genetic core) on their minimal schema; traced with temporary instrumentation.
- `p07` also still expects server migrations 1–6.

## Pending

- Windows and desktop-web parity for the HUD block, nameplate standing, recovery, loot, death and wanted panels.
- Icons for the two mount consumables.
- The Botica's *Preparar* tab reuses the workshop panel heading.
- The life counter shows 0-based ("Vida nº 0" for the first life).
- Full suite and clippy not run.
