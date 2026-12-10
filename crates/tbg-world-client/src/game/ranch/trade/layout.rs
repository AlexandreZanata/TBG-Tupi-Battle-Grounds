//! Paint the ranch counter: the confirmed balance and roster room, the species filter, the
//! listed individuals with their real portraits, one individual's sheet and the pinned one to
//! compare, the three payments with what the bag and purse hold, confirmation and feedback.
use super::{PAYMENTS, ROWS, RanchTradeUi, TradeButton, text};
use crate::game::{
    GameCatalog, GameFrame, city,
    counter_kit::{self, BAD, GOLD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::tr,
    i18n::{Locale, UiFont},
    mount_status::rarity_color,
    ranch::{family_name, stock},
};
use bevy::prelude::*;
use tbg_world_core::content::{Catalog, Diet, ExhibitFamily};
use tbg_world_protocol::{RanchBoard, RanchOffer, RanchPayment, RanchView};

/// A real-model portrait on the dark backing the HUD mount card uses: the item tiles' white
/// backing turned the green renders into silhouettes.
fn portrait(ui: &mut Ui, parent: Entity, icon: &str, size: f32) {
    let frame = ui.node(
        parent,
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.,
            padding: UiRect::all(px(3.)),
            border: UiRect::all(px(1.)),
            ..default()
        },
        crate::frontier_ui::CARD,
    );
    ui.image(frame, icon, size - 8.);
}

/// Coins and bundle units one payment takes for `offer`.
fn cost(offer: &RanchOffer, payment: RanchPayment) -> (u32, u16) {
    match payment {
        RanchPayment::Coins => (offer.price, 0),
        RanchPayment::Materials => (0, offer.units),
        RanchPayment::Mixed => (offer.mixed_coins, offer.mixed_units),
    }
}

fn cost_caption(l: Locale, offer: &RanchOffer, payment: RanchPayment) -> String {
    let bundles = tr(l, "lotes", "bundles");
    match cost(offer, payment) {
        (coins, 0) => format!("{coins} TC"),
        (0, units) => format!("{units} {bundles}"),
        (coins, units) => format!("{units} {bundles} + {coins} TC"),
    }
}

/// Why the confirmed view cannot pay `payment` now; `None` when it can.
fn shortfall(
    l: Locale,
    view: &RanchView,
    board: &RanchBoard,
    offer: &RanchOffer,
    payment: RanchPayment,
) -> Option<&'static str> {
    if view.roster >= view.roster_capacity {
        return Some(tr(l, "Plantel cheio.", "Roster full."));
    }
    let (coins, units) = cost(offer, payment);
    if view.wallet < u64::from(coins) {
        return Some(tr(l, "Tupi Coins insuficientes.", "Not enough Tupi Coins."));
    }
    let short = board.bundle.iter().enumerate().any(|(i, good)| {
        let held = u32::from(view.owned.get(i).copied().unwrap_or(0));
        held < u32::from(good.quantity) * u32::from(units)
    });
    short.then(|| tr(l, "Materiais insuficientes.", "Not enough materials."))
}

fn header(
    ui: &mut Ui,
    panel: Entity,
    frame: &GameFrame,
    game: &GameCatalog,
    context: &city::ServiceContext,
    view: Option<&RanchView>,
) {
    let l = ui.l;
    let top = ui.header(panel);
    let heading = ui.row(top, 10.);
    let service = context.building(game);
    if let Some(s) = service {
        ui.image_rect(heading, city::portrait(&s.npc.model), 42., 48.);
    }
    let place = context.place(game);
    let icon = place.map_or("grand_ranch", |p| p.icon.as_str());
    ui.image(heading, format!("ui/map_icons/{icon}.png"), 30.);
    let names = ui.col(heading, 1., Val::Auto);
    ui.title(names, tr(l, "Comércio de montarias", "Mount Trade"));
    let who = service.map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 12., MUTED);
    let purse = ui.row(top, 6.);
    ui.image(purse, "ui/icons/tupi_coin.png", 18.);
    let balance = frame.wallet_balance.unwrap_or(0);
    let available = tr(l, "disponíveis", "available");
    ui.label(purse, format!("{balance} TC  {available}"), 15., PAPER);
    if let Some(v) = view {
        let roster = tr(l, "Plantel", "Roster");
        let line = format!("  ·  {roster} {}/{}", v.roster, v.roster_capacity);
        ui.label(purse, line, 13., MUTED);
    }
    ui.close(top);
}

fn filters(ui: &mut Ui, body: Entity, state: &RanchTradeUi, board: &RanchBoard) {
    let l = ui.l;
    let row = ui.node(
        body,
        Node {
            column_gap: px(6.),
            row_gap: px(6.),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        },
        Color::NONE,
    );
    let all = format!("{} ({})", tr(l, "Todos", "All"), board.offers.len());
    ui.button(row, &all, Some(TradeButton::Family(0)), state.family == 0);
    for (i, family) in board
        .families
        .iter()
        .enumerate()
        .filter(|(_, family)| family.open)
    {
        let Some(species) = stock::family(&family.key) else {
            continue;
        };
        let name = family_name(l, species);
        let index = u8::try_from(i + 1).unwrap_or(u8::MAX);
        let count = board
            .offers
            .iter()
            .filter(|offer| usize::from(offer.family) == i)
            .count();
        let caption = format!("{name} ({count})");
        ui.button(
            row,
            &caption,
            Some(TradeButton::Family(index)),
            state.family == index,
        );
    }
}

fn place_line(l: Locale, offer: &RanchOffer) -> String {
    if offer.slot.is_empty() {
        tr(l, "No piquete", "In the paddock").to_owned()
    } else {
        format!("{} {}", tr(l, "Baia", "Slot"), offer.slot)
    }
}

fn offer_line(ui: &mut Ui, parent: Entity, catalog: &Catalog, offer: &RanchOffer, on: bool) {
    let l = ui.l;
    let line = ui.line(parent, TradeButton::Select(offer.instance), on);
    let left = ui.row(line, 8.);
    portrait(ui, left, stock::offer_icon(catalog, offer), 46.);
    let names = ui.col(left, 1., Val::Auto);
    let title = format!(
        "{}  Nº {}",
        stock::offer_name(l, catalog, offer),
        offer.instance
    );
    ui.label(names, title, 14., PAPER);
    let quality = f32::from(offer.quality_bps) / 100.0;
    let facts = format!(
        "{} {}  ·  {}  ·  {quality:.1}%",
        tr(l, "Nv.", "Lv."),
        offer.level,
        stock::rarity(l, offer.rarity)
    );
    ui.label(names, facts, 11., rarity_color(offer.rarity));
    let right = ui.col(line, 1., Val::Auto);
    ui.label(right, format!("{} TC", offer.price), 14., GOLD);
    ui.label(right, place_line(l, offer), 11., MUTED);
}

fn list(ui: &mut Ui, main: Entity, catalog: &Catalog, state: &RanchTradeUi, board: &RanchBoard) {
    let l = ui.l;
    let col = ui.col(main, 6., percent(44.));
    let listed = state.listed(board);
    let current = state.current(board).map(|o| o.instance);
    if listed.is_empty() {
        let empty = tr(l, "Aguardando reposição", "Awaiting restock");
        ui.label(col, empty, 14., MUTED);
    }
    let pages = listed.len().div_ceil(ROWS).max(1);
    let page = state.page.min(pages - 1);
    for offer in listed.iter().skip(page * ROWS).take(ROWS) {
        offer_line(ui, col, catalog, offer, Some(offer.instance) == current);
    }
    if pages > 1 {
        let pager = ui.row(col, 8.);
        ui.button(pager, "<", Some(TradeButton::Page(-1)), false);
        ui.label(pager, format!("{}/{pages}", page + 1), 13., MUTED);
        ui.button(pager, ">", Some(TradeButton::Page(1)), false);
    }
    for family in board.families.iter().filter(|f| f.open) {
        let Some(species) = stock::family(&family.key) else {
            continue;
        };
        let name = family_name(l, species);
        let listed = board
            .offers
            .iter()
            .filter(|o| {
                board
                    .families
                    .get(usize::from(o.family))
                    .is_some_and(|f| f.key == family.key)
            })
            .count();
        let next = if listed >= usize::from(family.capacity) {
            tr(l, "estoque completo", "fully stocked").to_owned()
        } else {
            format!(
                "{} {}",
                tr(l, "reposição em", "restock in"),
                stock::wait(family.restock_in_s)
            )
        };
        let line = format!("{name}: {listed}/{}  ·  {next}", family.capacity);
        ui.label(col, line, 11., MUTED);
    }
}

fn identity(
    ui: &mut Ui,
    parent: Entity,
    catalog: &Catalog,
    board: &RanchBoard,
    offer: &RanchOffer,
) {
    let l = ui.l;
    let top = ui.row(parent, 12.);
    portrait(ui, top, stock::offer_icon(catalog, offer), 112.);
    let names = ui.col(top, 3., Val::Auto);
    ui.label(names, stock::offer_name(l, catalog, offer), 19., PAPER);
    let registry = format!("{} Nº {}", tr(l, "Registro", "Registry"), offer.instance);
    ui.label(names, registry, 13., MUTED);
    let family = stock::family_of(board, offer);
    let species = family.and_then(|f| stock::family(&f.key));
    if let Some(species) = species {
        let diet = match species.diet() {
            Diet::Predator => tr(l, "Predador", "Predator"),
            Diet::Herbivore => tr(l, "Herbívoro", "Herbivore"),
        };
        ui.label(
            names,
            format!("{}  ·  {diet}", family_name(l, species)),
            13.,
            PAPER,
        );
    }
    ui.label(names, place_line(l, offer), 12., MUTED);
    let saddle = if family.is_some_and(|f| f.saddle_included) {
        tr(l, "Sela incluída", "Saddle included")
    } else if matches!(
        species,
        Some(ExhibitFamily::Tyrannosaurus | ExhibitFamily::Brontosaurus)
    ) {
        tr(
            l,
            "Compre ou fabrique a sela da espécie e equipe-a na Casa da Montaria",
            "Buy or craft the species' saddle and fit it at Casa da Montaria",
        )
    } else {
        tr(
            l,
            "Sem sela: equipe uma na Casa da Montaria",
            "No saddle: fit one at Casa da Montaria",
        )
    };
    ui.label(names, saddle, 12., MUTED);
}

fn payment_modes(ui: &mut Ui, parent: Entity, state: &RanchTradeUi, offer: &RanchOffer) {
    let l = ui.l;
    let row = ui.row(parent, 6.);
    for (i, payment) in PAYMENTS.iter().enumerate() {
        let caption = format!(
            "{}  ·  {}",
            text::payment(l, *payment),
            cost_caption(l, offer, *payment)
        );
        let index = i as u8;
        ui.button(
            row,
            &caption,
            Some(TradeButton::Payment(index)),
            state.payment == index,
        );
    }
}

fn payment_details(
    ui: &mut Ui,
    parent: Entity,
    state: &RanchTradeUi,
    board: &RanchBoard,
    view: Option<&RanchView>,
    offer: &RanchOffer,
) {
    let l = ui.l;
    let (_, units) = cost(offer, state.payment());
    if units > 0 {
        let goods = stock::bundle_goods(board, units);
        let tiles: Vec<(&str, u16)> = goods
            .iter()
            .map(|(id, n)| (id.as_str(), u16::try_from(*n).unwrap_or(u16::MAX)))
            .collect();
        let caption = ui.goods(parent, tiles);
        ui.label(parent, caption, 12., PAPER);
        if let Some(view) = view {
            let held: Vec<String> = goods
                .iter()
                .enumerate()
                .map(|(i, (_, need))| format!("{}/{need}", view.owned.get(i).copied().unwrap_or(0)))
                .collect();
            let line = format!(
                "{} {}",
                tr(l, "Na bolsa:", "In the bag:"),
                held.join("  ·  ")
            );
            ui.label(parent, line, 12., MUTED);
        }
        let note = tr(
            l,
            "Os materiais viram ração e cama do criatório; nunca voltam ao comércio.",
            "Materials become the ranch's feed and bedding; they never return to trade.",
        );
        ui.label(parent, note, 11., MUTED);
    }
}

fn purchase(
    ui: &mut Ui,
    parent: Entity,
    catalog: &Catalog,
    state: &RanchTradeUi,
    board: &RanchBoard,
    view: Option<&RanchView>,
    offer: &RanchOffer,
) {
    let l = ui.l;
    let payment = state.payment();
    let row = ui.row(parent, 8.);
    if state.confirming {
        let ask = format!(
            "{} {} Nº {} {} {}?",
            tr(l, "Confirmar a compra de", "Confirm buying"),
            stock::offer_name(l, catalog, offer),
            offer.instance,
            tr(l, "por", "for"),
            cost_caption(l, offer, payment)
        );
        ui.label(parent, ask, 14., GOLD);
        let caption = tr(l, "Confirmar compra", "Confirm purchase");
        ui.button(row, caption, Some(TradeButton::Confirm), true);
        ui.button(
            row,
            tr(l, "Cancelar", "Cancel"),
            Some(TradeButton::Cancel),
            false,
        );
        return;
    }
    let blocked = view
        .map(|v| shortfall(l, v, board, offer, payment))
        .unwrap_or(Some(tr(l, "Consultando o balcão…", "Asking the counter…")));
    let caption = format!(
        "{}  ·  {}",
        tr(l, "Comprar", "Buy"),
        cost_caption(l, offer, payment)
    );
    let action = (blocked.is_none() && state.pending.is_none()).then_some(TradeButton::Buy);
    ui.button(row, &caption, action, false);
    if let Some(reason) = blocked {
        ui.label(row, reason, 12., BAD);
    }
}

fn detail(
    ui: &mut Ui,
    main: Entity,
    catalog: &Catalog,
    state: &RanchTradeUi,
    board: &RanchBoard,
    view: Option<&RanchView>,
) {
    let l = ui.l;
    let col = ui.col(main, 8., percent(56.));
    let Some(offer) = state.current(board) else {
        let none = tr(
            l,
            "Escolha um animal da lista.",
            "Choose an animal from the list.",
        );
        ui.label(col, none, 14., MUTED);
        return;
    };
    identity(ui, col, catalog, board, offer);
    let pinned = state.pinned(board).filter(|p| p.instance != offer.instance);
    let pin_row = ui.row(col, 8.);
    let pin = if state.pinned == Some(offer.instance) {
        tr(l, "Deixar de comparar", "Stop comparing")
    } else {
        tr(l, "Fixar para comparar", "Pin to compare")
    };
    ui.button(
        pin_row,
        pin,
        Some(TradeButton::Pin),
        state.pinned == Some(offer.instance),
    );
    if let Some(other) = pinned {
        let against = format!(
            "{} {} Nº {}",
            tr(l, "Comparando com", "Comparing with"),
            stock::offer_name(l, catalog, other),
            other.instance
        );
        ui.label(pin_row, against, 12., MUTED);
    }
    stock::sheet(ui, col, offer, pinned);
    payment_details(ui, col, state, board, view, offer);
}

pub(super) fn paint(
    cmd: &mut Commands,
    root: Entity,
    state: &RanchTradeUi,
    frame: &GameFrame,
    game: &GameCatalog,
    context: &city::ServiceContext,
    (l, font, assets): (Locale, &UiFont, &AssetServer),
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
    let view = state.view.as_deref();
    let panel = counter_kit::dialog(ui.cmd, root, 1000., 68.);
    // The left HUD column ends near 500 px on the 1920 px reference: shift the wide sheet 40 px
    // right so it never covers the purse chip.
    ui.cmd
        .entity(panel)
        .entry::<Node>()
        .and_modify(|mut node| node.margin.left = px(80.));
    header(&mut ui, panel, frame, game, context, view);
    if let Some((line, good)) = text::outcome(l, view, state.refused, state.unanswered) {
        ui.label(panel, line, 14., if good { GOOD } else { BAD });
    }
    let body = counter_kit::dialog_body(ui.cmd, root, panel);
    let Some(board) = state.board.as_deref() else {
        let waiting = tr(
            l,
            "Consultando o estoque do criatório…",
            "Reading the ranch's stock…",
        );
        ui.label(body, waiting, 14., MUTED);
        return;
    };
    filters(&mut ui, body, state, board);
    let main = ui.node(
        body,
        Node {
            column_gap: px(16.),
            align_items: AlignItems::FlexStart,
            width: percent(100),
            ..default()
        },
        Color::NONE,
    );
    list(&mut ui, main, &game.0, state, board);
    detail(&mut ui, main, &game.0, state, board, view);
    if let Some(offer) = state.current(board) {
        // Keep the purchase reachable when the animal sheet scrolls on short windows.
        let footer = ui.node(
            panel,
            Node {
                width: percent(100),
                padding: UiRect::top(px(8.)),
                border: UiRect::top(px(1.)),
                flex_shrink: 0.0,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(14.),
                row_gap: px(6.),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            Color::NONE,
        );
        payment_modes(&mut ui, footer, state, offer);
        let action = ui.col(footer, 3., Val::Auto);
        purchase(&mut ui, action, &game.0, state, board, view, offer);
    }
}
