//! Paint the workshop counter: recipes on the left, the selected product with its ingredients
//! needed, held and missing, the batch, cost and result on the right, feedback with the
//! produced goods, and the private crafting history. The armoury's tabs paint in `armory`.
use super::{Mode, WorkshopButton, WorkshopUi, armory, held, text};
use crate::game::{
    GameCatalog, GameFrame, city,
    counter_kit::{BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui, rarity},
    hunter_bag::{item_icon, item_notes, item_title, tr},
    i18n::{Locale, UiFont},
};
use bevy::prelude::*;
use tbg_world_protocol::{CraftReceipt, CraftRecipe, CraftView};

const ROWS: usize = 5;

fn inputs(recipe: &CraftRecipe) -> impl Iterator<Item = (&str, u16)> {
    recipe
        .inputs
        .iter()
        .map(|g| (g.item_id.as_str(), g.quantity))
}

fn recipe_line(ui: &mut Ui, parent: Entity, view: &CraftView, i: usize, on: bool) {
    let l = ui.l;
    let r = &view.recipes[i];
    let line = ui.line(parent, WorkshopButton::Select(i as u8), on);
    let left = ui.node(
        line,
        Node {
            width: percent(55.),
            min_width: px(0),
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        },
        Color::NONE,
    );
    ui.trade_image(left, item_icon(&r.output.item_id), 44., 2.);
    let names = ui.col(left, 1., Val::Auto);
    let title = format!(
        "{} × {}",
        r.output.quantity,
        item_title(l, &r.output.item_id)
    );
    ui.label(names, title, 14., if r.status == 0 { PAPER } else { MUTED });
    let facts = text::status(l, r.status).map_or_else(
        || {
            let rarity = text::rarity(l, rarity(&r.output.item_id));
            format!("{} · {rarity}", text::category(l, r.category))
        },
        str::to_owned,
    );
    ui.label(names, facts, 11., MUTED);
    let right = ui.col(line, 2., percent(43.));
    let needs = ui.goods(right, inputs(r));
    let ready = r.status == 0
        && r.inputs
            .iter()
            .all(|g| held(view, &g.item_id) >= g.quantity);
    ui.label(right, needs, 11., if ready { GOOD } else { MUTED });
}

pub(super) fn list(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView) {
    let l = ui.l;
    if state.mode == Mode::Recipes {
        let filter = ui.row(parent, 6.);
        let all = WorkshopButton::Everything(false);
        ui.button(
            filter,
            tr(l, "Disponíveis", "Available"),
            Some(all),
            !state.everything,
        );
        let every = WorkshopButton::Everything(true);
        ui.button(filter, tr(l, "Todas", "All"), Some(every), state.everything);
    }
    let shown: Vec<usize> = (0..view.recipes.len())
        .filter(|i| state.mode.lists(&view.recipes[*i], state.everything))
        .collect();
    if shown.is_empty() {
        let none = tr(l, "Nenhuma receita nesta aba.", "No recipes on this tab.");
        ui.label(parent, none, 13., MUTED);
    }
    let pages = shown.len().div_ceil(ROWS).max(1);
    let page = state.page.min(pages - 1);
    for &i in shown.iter().skip(page * ROWS).take(ROWS) {
        recipe_line(ui, parent, view, i, i == usize::from(state.selected()));
    }
    if pages > 1 {
        let nav = ui.row(parent, 6.);
        let back = (page > 0).then_some(WorkshopButton::Page(-1));
        ui.button(nav, "‹", back, false);
        ui.label(nav, format!("{} / {pages}", page + 1), 12., MUTED);
        let next = (page + 1 < pages).then_some(WorkshopButton::Page(1));
        ui.button(nav, "›", next, false);
    }
}

fn ingredients(ui: &mut Ui, parent: Entity, view: &CraftView, recipe: &CraftRecipe, batch: u16) {
    let l = ui.l;
    ui.label(parent, tr(l, "Ingredientes", "Ingredients"), 12., MUTED);
    for g in &recipe.inputs {
        let need = u32::from(g.quantity) * u32::from(batch);
        let have = u32::from(held(view, &g.item_id));
        let row = ui.row(parent, 8.);
        ui.trade_image(row, item_icon(&g.item_id), 38., 2.);
        let short = need.saturating_sub(have);
        let caption = if short > 0 {
            format!(
                "{need} × {}  ·  {} {have}  ·  {} {short}",
                item_title(l, &g.item_id),
                tr(l, "na bolsa", "in bag"),
                tr(l, "faltam", "missing"),
            )
        } else {
            let bag = tr(l, "na bolsa", "in bag");
            format!("{need} × {}  ·  {bag} {have}", item_title(l, &g.item_id))
        };
        ui.label(row, caption, 12., if short > 0 { BAD } else { PAPER });
    }
}

fn detail(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView, pending: bool) {
    let l = ui.l;
    let Some(recipe) = view
        .recipes
        .get(usize::from(state.selected()))
        .filter(|r| state.mode.lists(r, true))
    else {
        ui.label(
            parent,
            tr(l, "Escolha uma receita.", "Choose a recipe."),
            13.,
            MUTED,
        );
        return;
    };
    let product = &recipe.output.item_id;
    let head = ui.row(parent, 10.);
    ui.trade_image(head, item_icon(product), 92., 5.);
    let names = ui.col(head, 2., Val::Auto);
    ui.label(names, item_title(l, product), 17., GOLD);
    let kind = text::category(l, recipe.category);
    let facts = format!("{kind} · {}", text::rarity(l, rarity(product)));
    ui.label(names, facts, 12., MUTED);
    if let (Some(about), _) = item_notes(l, product) {
        ui.label(parent, about, 12., PAPER);
    }
    if let Some(why) = text::status(l, recipe.status) {
        ui.label(parent, why, 13., BAD);
    }
    let limit = state.limit(view);
    let batch = state.batch.clamp(1, limit.max(1));
    ingredients(ui, parent, view, recipe, batch);
    let made = u32::from(recipe.output.quantity) * u32::from(batch);
    let cost = u64::from(recipe.cost) * u64::from(batch);
    let price = if cost == 0 {
        tr(l, "sem custo", "no cost").to_owned()
    } else {
        format!("{cost} TC")
    };
    let result = format!(
        "{}: {made} × {}  ·  {}",
        tr(l, "Resultado", "Result"),
        item_title(l, product),
        price
    );
    ui.label(parent, result, 14., GOLD);
    let row = ui.row(parent, 5.);
    ui.label(row, tr(l, "Quantidade", "Quantity"), 12., MUTED);
    for (caption, step) in [("−5", -5), ("−1", -1)] {
        ui.button(row, caption, Some(WorkshopButton::Batch(step)), false);
    }
    ui.label(row, batch.to_string(), 15., PAPER);
    for (caption, step) in [("+1", 1), ("+5", 5)] {
        ui.button(row, caption, Some(WorkshopButton::Batch(step)), false);
    }
    ui.button(row, tr(l, "Máx.", "Max"), Some(WorkshopButton::Max), false);
    let ready = !pending && limit > 0;
    let caption = format!("{} ×{batch}", tr(l, "Fabricar", "Craft"));
    ui.button(
        parent,
        &caption,
        ready.then_some(WorkshopButton::Confirm),
        ready,
    );
    let note = tr(
        l,
        "A fabricação só é concluída quando a ferraria confirma.",
        "Crafting completes only when the forge confirms it.",
    );
    ui.label(parent, note, 11., MUTED);
}

fn receipt_line(ui: &mut Ui, parent: Entity, r: &CraftReceipt) {
    let l = ui.l;
    let node = Node {
        width: percent(100),
        padding: UiRect::axes(px(8), px(4)),
        column_gap: px(10),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    };
    let line = ui.node(parent, node, CARD);
    let left = ui.row(line, 8.);
    ui.trade_image(left, item_icon(&r.output.item_id), 40., 2.);
    let names = ui.col(left, 1., Val::Auto);
    // ECO04: a service names what it did to the weapon.
    let made = match r.operation {
        tbg_world_protocol::UPGRADE_OPERATION => format!(
            "{}: {}",
            tr(l, "Aprimorada", "Upgraded"),
            item_title(l, &r.output.item_id)
        ),
        tbg_world_protocol::REPAIR_OPERATION => format!(
            "{}: {}",
            tr(l, "Reparada", "Repaired"),
            item_title(l, &r.output.item_id)
        ),
        _ => format!(
            "{} × {}",
            r.output.quantity,
            item_title(l, &r.output.item_id)
        ),
    };
    ui.label(names, made, 13., PAPER);
    let used: Vec<String> = r
        .consumed
        .iter()
        .map(|g| format!("−{} {}", g.quantity, item_title(l, &g.item_id)))
        .collect();
    let meta = format!(
        "{}  ·  {}  ·  #{}  ·  {}",
        text::when(r.unix_seconds),
        r.station,
        r.revision,
        used.join(", ")
    );
    ui.label(names, meta, 11., MUTED);
    let coins = if r.coins == 0 {
        "—".to_owned()
    } else {
        format!("−{} TC", r.coins)
    };
    ui.label(line, coins, 13., GOLD);
}

fn history(ui: &mut Ui, parent: Entity, view: &CraftView) {
    let l = ui.l;
    if view.history.is_empty() {
        let none = tr(l, "Nenhuma fabricação registrada.", "No recorded crafts.");
        ui.label(parent, none, 13., MUTED);
    }
    for r in &view.history {
        receipt_line(ui, parent, r);
    }
    let nav = ui.row(parent, 6.);
    let newer = (view.page > 0).then(|| WorkshopButton::HistoryPage(view.page - 1));
    ui.button(nav, tr(l, "Mais recentes", "Newer"), newer, false);
    let older = view
        .more
        .then(|| WorkshopButton::HistoryPage(view.page + 1));
    ui.button(nav, tr(l, "Anteriores", "Older"), older, false);
}

/// The success card: the confirmed product, never shown before the commit. A weapon shows
/// the instance as the authority left it.
fn produced(ui: &mut Ui, parent: Entity, view: &CraftView) {
    let applied = view.result == tbg_world_protocol::CraftResult::Applied;
    let Some(r) = view.receipt.as_ref().filter(|_| applied) else {
        return;
    };
    // ADR-0056: a wearable shows the instance as the authority left it.
    if let Some(card) = &r.wear {
        let node = Node {
            padding: UiRect::axes(px(10), px(6)),
            column_gap: px(10),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            ..default()
        };
        let line = ui.node(parent, node, CARD);
        ui.trade_image(line, item_icon(&card.item_id), 66., 4.);
        let names = ui.col(line, 2., Val::Auto);
        let level = if card.upgrade > 0 {
            format!(" +{}", card.upgrade)
        } else {
            String::new()
        };
        let head = format!("{}{level}", item_title(ui.l, &card.item_id));
        ui.label(names, head, 16., GOOD);
        let mods = crate::game::outfit::mods_text(ui.l, card.mods);
        ui.label(names, mods, 12., PAPER);
        armory::wear(ui, names, card.durability, card.max_durability, 120.);
        let place = if card.place == tbg_world_protocol::WEAR_WORN {
            tr(ui.l, "Vestida", "Worn")
        } else {
            tr(ui.l, "Na bolsa", "In your bag")
        };
        let origin = crate::game::outfit::origin_text(ui.l, card.origin, &card.maker);
        ui.label(names, format!("{origin}  ·  {place}"), 11., MUTED);
        return;
    }
    if let Some(card) = &r.weapon {
        let node = Node {
            padding: UiRect::axes(px(10), px(6)),
            column_gap: px(10),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            ..default()
        };
        let line = ui.node(parent, node, CARD);
        armory::render(ui, line, card.weapon_id, 128., 4.);
        let names = ui.col(line, 2., Val::Auto);
        let level = if card.upgrade > 0 {
            format!(" +{}", card.upgrade)
        } else {
            String::new()
        };
        let head = format!("{}{level}", item_title(ui.l, &card.item_id));
        ui.label(names, head, 16., GOOD);
        ui.label(names, armory::profile(ui.l, &card.stats), 12., PAPER);
        armory::wear(ui, names, card.durability, card.max_durability, 120.);
        let place = if card.place == tbg_world_protocol::WEAPON_IN_VAULT {
            tr(
                ui.l,
                "Guardada no cofre do banco",
                "Stored in your bank vault",
            )
        } else {
            tr(ui.l, "No cinto", "On your belt")
        };
        let origin = text::origin(ui.l, card.origin, &card.maker);
        ui.label(names, format!("{origin}  ·  {place}"), 11., MUTED);
        return;
    }
    let node = Node {
        padding: UiRect::axes(px(10), px(6)),
        column_gap: px(10),
        border: UiRect::all(px(1)),
        align_items: AlignItems::Center,
        ..default()
    };
    let card = ui.node(parent, node, CARD);
    ui.trade_image(card, item_icon(&r.output.item_id), 66., 4.);
    let names = ui.col(card, 1., Val::Auto);
    let made = format!(
        "+{} {}",
        r.output.quantity,
        item_title(ui.l, &r.output.item_id)
    );
    ui.label(names, made, 16., GOOD);
    let used: Vec<String> = r
        .consumed
        .iter()
        .map(|g| format!("−{} {}", g.quantity, item_title(ui.l, &g.item_id)))
        .collect();
    ui.label(names, used.join("  ·  "), 12., MUTED);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    cmd: &mut Commands,
    root: Entity,
    state: &WorkshopUi,
    (frame, figure): (&GameFrame, Option<Handle<Image>>),
    game: &GameCatalog,
    context: &city::ServiceContext,
    l: Locale,
    font: &UiFont,
    assets: &AssetServer,
) {
    cmd.entity(root).despawn_related::<Children>();
    if !state.open {
        return;
    }
    let mut ui = Ui {
        cmd,
        font,
        assets,
        l,
    };
    let panel = crate::game::counter_kit::dialog(ui.cmd, root, 920., 68.);
    let top = ui.header(panel);
    let heading = ui.row(top, 10.);
    let outfitter = context
        .building(game)
        .filter(|_| state.outfitter)
        .map(|s| s.id.as_str());
    let (icon, name) = if let Some(id) = outfitter {
        if id == "ancestral_armory" {
            (
                "ui/map_icons/ancestral_armory.png",
                tr(l, "Armaria Ancestral", "Ancestral Armoury"),
            )
        } else {
            (
                "ui/map_icons/explorer_outfitter.png",
                tr(l, "Ateliê do Explorador", "Explorer's Outfitter"),
            )
        }
    } else if state.artisan {
        (
            "ui/map_icons/mount_artisan.png",
            tr(l, "Artesão de Montarias", "Mount Artisan"),
        )
    } else if state.mode.armory() {
        (
            "ui/map_icons/weapon_workshop.png",
            tr(l, "Oficina do Armeiro", "Weaponsmith Workshop"),
        )
    } else {
        (
            "ui/map_icons/frontier_forge.png",
            tr(l, "Ferraria da Fronteira", "Frontier Forge"),
        )
    };
    ui.image(heading, icon, 30.);
    let names = ui.col(heading, 1., Val::Auto);
    ui.title(names, name);
    let who = context.building(game).map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 12., MUTED);
    let purse = ui.row(top, 6.);
    ui.image(purse, "ui/icons/tupi_coin.png", 18.);
    let balance = frame.wallet_balance.unwrap_or(0);
    ui.label(purse, format!("{balance} TC"), 15., PAPER);
    let caption = if state.history {
        tr(l, "Voltar", "Back")
    } else {
        tr(l, "Histórico", "History")
    };
    let toggle = WorkshopButton::History(!state.history);
    let actions = ui.row(top, 7.);
    ui.button(actions, caption, Some(toggle), state.history);
    ui.close(actions);
    let panel = crate::game::counter_kit::dialog_body(ui.cmd, root, panel);
    let view = frame.workshop.as_deref().filter(|v| !v.station.is_empty());
    let Some(view) = view else {
        let wait = if state.artisan || state.outfitter {
            tr(l, "Consultando o artesão…", "Asking the artisan…")
        } else if state.mode.armory() {
            tr(l, "Consultando o armeiro…", "Asking the weaponsmith…")
        } else {
            tr(l, "Consultando a ferreira…", "Asking the smith…")
        };
        ui.label(panel, wait, 14., MUTED);
        return;
    };
    let limits = if state.artisan || state.outfitter || state.mode.armory() {
        let one = if state.artisan || state.outfitter {
            tr(l, "Uma peça por operação", "One piece per operation")
        } else {
            tr(l, "Uma arma por operação", "One weapon per operation")
        };
        format!(
            "{}  ·  {} +{}  ·  {} {}",
            one,
            tr(l, "Aprimoramento até", "Upgrades up to"),
            view.max_upgrade,
            tr(l, "Espaços livres na bolsa", "Free bag slots"),
            view.free_slots
        )
    } else {
        format!(
            "{} {}  ·  {} {}",
            tr(l, "Até", "Up to"),
            format_args!(
                "{} {}",
                view.max_batch,
                tr(l, "por operação", "per operation")
            ),
            tr(l, "Espaços livres na bolsa", "Free bag slots"),
            view.free_slots
        )
    };
    ui.label(panel, limits, 12., MUTED);
    let pending = state.pending.is_some();
    if state.history {
        history(&mut ui, panel, view);
    } else if state.outfitter {
        super::tailoring::body(&mut ui, panel, state, (view, figure), pending);
    } else if state.artisan {
        super::saddlery::body(&mut ui, panel, state, (view, game), pending);
    } else if state.mode.armory() {
        armory::body(&mut ui, panel, state, view, pending);
    } else {
        let body = ui.row(panel, 14.);
        let left = ui.col(body, 4., percent(52));
        list(&mut ui, left, state, view);
        let right = ui.col(body, 7., percent(48));
        detail(&mut ui, right, state, view, pending);
    }
    if pending {
        let wait = if state.artisan || state.outfitter {
            tr(l, "Aguardando o artesão…", "Waiting for the artisan…")
        } else if state.mode.armory() {
            tr(l, "Aguardando o armeiro…", "Waiting for the weaponsmith…")
        } else {
            tr(l, "Aguardando a ferraria…", "Waiting for the forge…")
        };
        ui.label(panel, wait, 13., MUTED);
    } else {
        produced(&mut ui, panel, view);
        if let Some((line, good)) = text::outcome(l, Some(view), state.refused, state.unanswered) {
            ui.label(panel, line, 14., if good { GOOD } else { BAD });
        }
    }
}
