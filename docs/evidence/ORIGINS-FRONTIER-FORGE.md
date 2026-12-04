# Frontier Forge (ECO03)

The first production chain of the Explorer City. Maíra at the Frontier Forge refines hunted goods into tradable materials and components, using the Universal Crafting Core ([ADR-0038](../decisions/ADR-0038-universal-crafting-core.md), [guide](../economy/CRAFTING.md)).

## Where to play

Ride to the crafts district of the capital, approach the **Ferraria da Fronteira** and press **G**. Choose **Refinar**, **Componentes** or **Receitas**, pick a recipe, set the quantity and press **Fabricar**. Products appear in the bag only after the forge confirms; then the anvil sounds and the panel shows what was made and consumed. **Histórico** lists your receipts, even after reconnecting.

## In the native Linux client

[Recording (78 s, at 2.5× speed)](media/origins-frontier-forge/forge-demo.mp4) · [Hunted materials in the bag](media/origins-frontier-forge/hunted-bag.jpg) · [Batch quote](media/origins-frontier-forge/batch-quote.jpg) · [Seven bone plates](media/origins-frontier-forge/bone-plates.jpg) · [Component](media/origins-frontier-forge/component.jpg) · [All recipes](media/origins-frontier-forge/all-recipes.jpg) · [History](media/origins-frontier-forge/history.jpg)

`scripts/origins-market-demo.sh … forge` staged a disposable world against a release `serve --dev` and PostgreSQL 19. The explorer stands at the forge carrying what a hunt leaves in the bag: 22 bones, 9 plant fibers, 6 capybara pelts and 4 toxodon hides. The release client (pt-BR) ran on a private headless display.

| Step | What the screen showed (authority values) |
| --- | --- |
| Counter | `[G] Ferraria da Fronteira · Maíra`, without "Em breve". The Refinar tab lists six recipes, and the iron ingot reads "Aguarda uma fonte de minério no mundo". |
| Quote | Placa de osso at Max: "21 × Osso animal · na bolsa 22", "Resultado: 7 × Placa de osso · sem custo". |
| Craft 7 plates | Card "+7 Placa de osso / −21 Osso animal", line "Fabricado: 7 × Placa de osso · #1"; the ingredient turns red ("na bolsa 1 · faltam 2"). |
| Craft 2 ropes | "+2 Corda vegetal / −8 Fibra vegetal · #2". |
| Component | Placa de osso reforçada at Max (2): "+2 / −4 Placa de osso · −2 Corda vegetal · #3"; the rope's freed slot took the product (still 24 free slots). |
| Metallurgy | Ferragens and Placa metálica are listed as awaiting an ore source, with the button disabled. |
| History | #3, #2 and #1 with date, station `capital_forge` and the consumed inputs. |

**Operator report on that world:** minted 5,000 = treasuries 5,000 (the merchant seed only), balanced, with no divergences. The three crafts created goods, not coins.

**Two notes on the recording:**

- **Default selection.** On the Componentes and Receitas tabs the default selection first showed a recipe the tab does not list. That was fixed after the recording: the panel now selects the first listed recipe.
- **Not filmed.** The hunt itself (the bag was seeded with pickup rows), the market purchase and the bank round trip; they are proven in the contract below.

## Contract on PostgreSQL (two wire clients, real authority)

`scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server --test frontier_forge_pg -- --ignored` checks, on the release path:

1. **The counter.** Station `capital_forge`, 9 recipes, a batch limit of 20, and the iron ingot `awaiting_source`.
2. **A batch.** Five plates in one operation: 22 → 7 bones, 5 plates, receipt #1 (batch 5, 15 consumed), coins unchanged.
3. **A replay.** The same revision returns receipt #1 and consumes nothing.
4. **A conflict.** The same revision with batch 4 returns `Conflict`.
5. **Refusals.** Batch 3 with 7 bones (`MissingItems`), batch 21 (`BatchTooLarge`), the ingot (`Unavailable`) and a wrong catalog (`RecipeChanged`) consume nothing.
6. **A race.** Two crafts sent back to back for one stack of six fibers: one `Applied`, one `MissingItems`, leaving 2 fibers and 1 rope.
7. **A full bag.** With 30 slots full, one rope (the fiber stack stays) returns `InventoryFull` with 9 fibers kept. With exactly 8 fibers, two ropes consume the stack and use its freed slot.
8. **Away from the forge.** At the bank a craft is refused (`RuleRejected`), while `Receipt #1` (5 plates) and the history (#2, #1) are still readable.
9. **The bank and the market.** The plates go into the bank, come back out, and are sold to Davi (5 × 12 TC), giving a wallet of 90.
10. **Reconciliation.** The ledger is clean, minted is unchanged by crafting, and there is exactly 1 `crafting.completed` event per committed craft (3).

Result: **1 passed** (3.5 s). The Resource Market contract still passes with its new offers.

## Quick weapons HUD fix

Each quick-weapon slot used to shrink its frame to a small box that wide weapon renders overflowed. The frame now spans the slot, and the render sits inside it above the name. [Before](media/origins-frontier-forge/quickbar-before.jpg) · [After](media/origins-frontier-forge/quickbar-after.jpg)

## Other checks

| Check | Result |
| --- | --- |
| `tbg-world-protocol` tests (wire 1.16, every fixture at the new minor, full workshop frame ≤ 20 KiB, craft bounds) | ✅ |
| `p06_content_contract` with the forge capabilities enabled; backend content pack with the new items and recipes | ✅ |
| `cargo check` of the backend, server (lib, bin, tests) and client | ✅ |
| Asset gates (`cli.py registry --check`, `bake.py --check`) with ten new 128 px icons | ✅ |

**The anvil cue `sfx_ui_craft_01/02`** is synthesized from the Audio Factory recipe `ui/workshop`. It was rendered and loudness-matched to −26 LUFS with ffmpeg, because the factory's Python environment (`soundfile`) is not installed on this machine. Running `python tools/audio/cli.py generate ui/workshop` in the audio environment reproduces it.
