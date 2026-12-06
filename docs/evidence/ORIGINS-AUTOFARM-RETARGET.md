# Auto-Farm: fleeing herds and the claw bite (2026-12-06)

The owner reported on the installed 0.9.3 (`3fdd13f7`) that the Auto-Farm stopped once the
hunted animals ran off, and that with the claw armed the dinosaur stood beside a capybara without
biting. The decision is recorded as the 2026-12-06 amendment of
[ADR-0049](../decisions/ADR-0049-starter-paths.md).

## Causes

| Report | Cause |
|---|---|
| The hunt stops when the animals move away | A passive herd turns `Returning` after its flight (ADR-0025 `flee_together`, `flee_ticks`, then the walk home and `home_recovery_ticks`). The authority accepts strikes and shots on a returning passive animal (`strike_fauna`), but the client targeted `Live` rows only: `can_target`, the attack and shot intents, the order goal, the cursor pick, the radar and the Auto-Farm picker all dropped the herd, so the strip lost its card and the hunt waited. |
| The claw stands beside the prey | Since ADR-0028 the melee chase stopped at the server's reach (`range_cm` 180 + both half extents − 25 cm: 2.29 m for an Adult Raptor and a Young Capybara), while `strike_target` waits until the mouth touches the target plus the 30 cm lunge (about 1.8 m). With a weapon the shot hid it; with the claw nothing was sent, and after 8 s the hunt set the animal aside and repeated the same stop on the next one. |

## Change

- `game/sync/huntable.rs`: one rule, `huntable_life`: `Live`, or `Returning` for a passive species
  of the catalog. It feeds `can_target`, `prepare_attack`, `prepare_shoot`, `strike_target`,
  `shoot_target`, the cursor pick, the radar and the Auto-Farm picker. A returning combatant stays
  excluded (C013-I04).
- `game/orders.rs`: the melee stop is again `min(mouth-to-skin − 10 cm, server reach − 25 cm)`.
- `tbg-world-core` `select_aim` accepts the same returning passive animal that `strike_fauna`
  already accepts. Strikes, shots, wire and content are unchanged.

## Validation

Worktree `/data/tbg-origins-autofarm`, branch `fix/origins-auto-farm-retarget` from `origin/main`
`3fdd13f7`, target `/data/tbg-origins-autofarm-target`, shared validation lock, two jobs.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Pass |
| `cargo test --release --locked -j 2 -p tbg-world-core --test wildlife_response --test p06_core_contract --test p06_content_contract --test adr0026_navigation_contract` | 37 passed, including the new `adr0025_passive_member_walking_home_can_be_aimed_and_struck_again` and the extended toxodon test (a returning combatant can be neither aimed nor struck) |
| `cargo test --release --locked -j 2 -p tbg-world-core --test adr0028_ranged_contract` | 3 passed |
| `cargo test --release --locked -j 2 -p tbg-world-client --lib` | 321 passed, 3 ignored, including `adr0049_a_claw_chase_closes_until_the_bite_can_land`, `adr0025_a_chase_stays_on_a_passive_animal_walking_home` and `autofarm_keeps_hunting_a_passive_herd_walking_home` |
| `cargo build --release --locked -j 2 -p tbg-world-server` / `-p tbg-world-client` | Pass |

### Live Linux run

This branch's release server ran against a disposable loopback PostgreSQL
(`scripts/origins-frontier-fixture.sh … tunnel`). One dev character played on a private
1920 × 1080 Xvfb with the RTX 4060 (Vulkan, Ultra), first with this branch's client and then with
the installed 0.9.3 client, at the Hunting Farm of Explorer City. Input was synthetic XTest on
that display only. Frames were captured every 2.5 s. No frame timing is claimed from Xvfb.

| Scenario | 0.9.3 client | This branch |
|---|---|---|
| Claw armed (Q), Auto-Farm on Capybara Jr. | Adult Raptor circles the herd at about 2 m; experience stays at 243/300 for 40 s (16 frames) | Bites on arrival; experience 0 → 59 in 25 s, the Juvenile evolves to Adult and the hunt goes on for 65 s with a target in every frame |
| Besta Tupi, Auto-Farm on Capybara Jr. | A frame shows five live capybaras walking home a few metres away with no card and no target | No such frame; the fleeing herd keeps its card and target |

With the Besta Tupi both clients gained the same 156 experience in 40 s. An Alpha Raptor empties
the six-animal pen faster than it respawns (240 ticks each), so both runs also show frames with
only carcasses on the ground and no card. That wait is expected. The owner's first screenshot
shows two carcasses, which matches it. The captures are kept outside Git in
`/data/tbg-origins-autofarm-qa` (`compare-claw.png`, `compare-herd.png`).

Not run: Windows, the deployed VPS server, and the aim change against a 0.9.3 server (the
0.9.3 server refuses that cosmetic aim, which changes no outcome).
