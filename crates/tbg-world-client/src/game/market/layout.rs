//! Paint the merchant counter: confirmed balance and merchant funds, offers with shared stock,
//! production and the player's quantities, supply orders, the selected terms and total,
//! feedback, and the private history.
use super::{MarketButton, MarketUi, Mode, text};
use crate::game::{
    GameCatalog, GameFrame, city,
    counter_kit::{BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui, rarity},
    hunter_bag::{item_facts, item_icon, item_title, tr},
    i18n::{Locale, UiFont},
};
use bevy::prelude::*;
use tbg_world_protocol::{BarterGood, MarketOffer, MarketOrder, MarketView};

fn barter_goods(ui: &mut Ui, parent: Entity, goods: &[BarterGood], size: f32) -> String {
    let tiles = ui.node(
        parent,
        Node {
            column_gap: px(6.),
            row_gap: px(6.),
            flex_wrap: FlexWrap::Wrap,
            ..default()
        },
        Color::NONE,
    );
    for good in goods {
        ui.trade_image(tiles, item_icon(&good.item_id), size, 3.);
    }
    goods
        .iter()
        .map(|good| format!("{}× {}", good.quantity, item_title(ui.l, &good.item_id)))
        .collect::<Vec<_>>()
        .join(" + ")
}

const ROWS: usize = 6;

/// The wire indices of the offers this tab shows.
fn listed(view: &MarketView, mode: Mode) -> Vec<usize> {
    match mode {
        Mode::Buy => (0..view.offers.len())
            .filter(|i| view.offers[*i].sell_price > 0)
            .collect(),
        Mode::Sell => (0..view.offers.len())
            .filter(|i| view.offers[*i].buy_price > 0)
            .collect(),
        Mode::Barter => (0..view.barters.len()).collect(),
        Mode::Orders => (0..view.orders.len()).collect(),
    }
}

fn price(o: &MarketOffer, mode: Mode) -> u32 {
    if mode == Mode::Sell {
        o.buy_price
    } else {
        o.sell_price
    }
}

fn offer_line(ui: &mut Ui, parent: Entity, view: &MarketView, mode: Mode, i: usize, on: bool) {
    let o = &view.offers[i];
    let l = ui.l;
    let line = ui.line(parent, MarketButton::Select(i as u8), on);
    let left = ui.row(line, 8.);
    ui.trade_image(left, item_icon(&o.item_id), 44., 3.);
    let names = ui.col(left, 1., Val::Auto);
    ui.label(names, item_title(l, &o.item_id), 14., PAPER);
    let category = item_facts(l, &o.item_id).map_or("", |f| f.0);
    let facts = format!("{category} · {}", text::rarity(l, rarity(&o.item_id)));
    ui.label(names, facts, 11., MUTED);
    let right = ui.col(line, 1., Val::Auto);
    ui.label(right, format!("{} TC", price(o, mode)), 14., GOLD);
    let held = format!(
        "{} {}{}  ·  {} {}",
        tr(l, "Estoque", "Stock"),
        o.stock,
        text::rate(o.per_hour).map_or_else(String::new, |r| format!("  ·  {r}")),
        tr(l, "Você", "You"),
        o.owned
    );
    ui.label(right, held, 11., MUTED);
}

/// The coin and goods paid for one lot of an order, as tiles and a caption.
fn order_reward(ui: &mut Ui, parent: Entity, o: &MarketOrder, size: f32, lots: u16) -> String {
    let lots = u32::from(lots.max(1));
    let goods: Vec<BarterGood> = o
        .rewards
        .iter()
        .map(|g| BarterGood {
            item_id: g.item_id.clone(),
            quantity: u8::try_from(u32::from(g.quantity) * lots).unwrap_or(u8::MAX),
        })
        .collect();
    let mut caption = barter_goods(ui, parent, &goods, size);
    if o.reward_coins > 0 {
        let coins = format!("{} TC", o.reward_coins * lots);
        caption = if caption.is_empty() {
            coins
        } else {
            format!("{caption} + {coins}")
        };
    }
    caption
}

fn order_line(ui: &mut Ui, parent: Entity, view: &MarketView, i: usize, on: bool) {
    let o = &view.orders[i];
    let l = ui.l;
    let line = ui.line(parent, MarketButton::Select(i as u8), on);
    let left = ui.col(line, 2., Val::Auto);
    let asked = barter_goods(ui, left, std::slice::from_ref(&o.request), 40.);
    ui.label(left, asked, 12., PAPER);
    ui.label(line, "→", 16., GOLD);
    let right = ui.col(line, 2., Val::Auto);
    let paid = order_reward(ui, right, o, 40., 1);
    ui.label(right, paid, 12., GOLD);
    let left_lots = format!(
        "{} {}/{}  ·  {}",
        tr(l, "Lotes", "Lots"),
        o.lots_left,
        o.lots_per_cycle,
        text::countdown(o.ends_in)
    );
    ui.label(right, left_lots, 11., MUTED);
}

fn barter_line(ui: &mut Ui, parent: Entity, view: &MarketView, i: usize, on: bool) {
    let b = &view.barters[i];
    let line = ui.line(parent, MarketButton::Select(i as u8), on);
    let left = ui.col(line, 2., Val::Auto);
    let given = barter_goods(ui, left, &b.inputs, 40.);
    ui.label(left, given, 12., PAPER);
    ui.label(line, "→", 16., GOLD);
    let right = ui.col(line, 2., Val::Auto);
    let taken = barter_goods(ui, right, &b.outputs, 40.);
    ui.label(right, taken, 12., PAPER);
}

fn list(ui: &mut Ui, parent: Entity, state: &MarketUi, view: &MarketView) {
    let shown = listed(view, state.mode);
    let pages = shown.len().div_ceil(ROWS).max(1);
    let page = state.page.min(pages - 1);
    for &i in shown.iter().skip(page * ROWS).take(ROWS) {
        let on = i == usize::from(state.selected());
        match state.mode {
            Mode::Barter => barter_line(ui, parent, view, i, on),
            Mode::Orders => order_line(ui, parent, view, i, on),
            _ => offer_line(ui, parent, view, state.mode, i, on),
        }
    }
    if pages > 1 {
        let nav = ui.row(parent, 6.);
        ui.button(
            nav,
            "‹",
            (page > 0).then_some(MarketButton::Page(-1)),
            false,
        );
        ui.label(nav, format!("{} / {pages}", page + 1), 12., MUTED);
        let next = (page + 1 < pages).then_some(MarketButton::Page(1));
        ui.button(nav, "›", next, false);
    }
}

fn offer_terms(ui: &mut Ui, parent: Entity, state: &MarketUi, view: &MarketView) -> Option<u64> {
    let l = ui.l;
    let o = view.offers.get(usize::from(state.selected()))?;
    let unit = price(o, state.mode);
    if unit == 0 {
        return None;
    }
    let head = ui.row(parent, 10.);
    ui.trade_image(head, item_icon(&o.item_id), 88., 6.);
    let names = ui.col(head, 2., Val::Auto);
    ui.label(names, item_title(l, &o.item_id), 17., GOLD);
    let (category, stack, value) = item_facts(l, &o.item_id).unwrap_or(("", 0, 0));
    ui.label(
        names,
        format!("{category} · {}", text::rarity(l, rarity(&o.item_id))),
        12.,
        MUTED,
    );
    let terms = if state.mode == Mode::Buy {
        tr(
            l,
            "O comerciante vende cada unidade por",
            "The merchant sells each unit for",
        )
    } else {
        tr(
            l,
            "O comerciante paga por unidade",
            "The merchant pays per unit",
        )
    };
    let about = format!(
        "{terms} {unit} TC.\n{} {value} TC  ·  {} {stack}\n{} {}/{}  ·  {} {}  ·  {} {}",
        tr(l, "Valor de referência", "Reference value"),
        tr(l, "pilha", "stack"),
        tr(l, "Estoque", "Stock"),
        o.stock,
        o.maximum,
        tr(l, "Na bolsa", "In bag"),
        o.owned,
        tr(l, "Espaços livres", "Free slots"),
        view.free_slots,
    );
    ui.label(parent, about, 12., PAPER);
    if let Some(rate) = text::production(l, o) {
        ui.label(parent, rate, 12., GOOD);
    }
    Some(u64::from(unit))
}

fn order_terms(ui: &mut Ui, parent: Entity, state: &MarketUi, view: &MarketView) -> Option<u64> {
    let l = ui.l;
    let o = view.orders.get(usize::from(state.selected()))?;
    ui.label(
        parent,
        tr(l, "Você entrega por lote", "You deliver per lot"),
        12.,
        MUTED,
    );
    let asked = barter_goods(ui, parent, std::slice::from_ref(&o.request), 82.);
    let held = format!("{asked}  ·  {} {}", tr(l, "Na bolsa", "In bag"), o.owned);
    ui.label(parent, held, 14., PAPER);
    ui.label(
        parent,
        tr(l, "Você recebe por lote", "You receive per lot"),
        12.,
        MUTED,
    );
    let paid = order_reward(ui, parent, o, 82., 1);
    ui.label(parent, paid, 14., GOLD);
    let budget = u64::from(o.reward_coins) * u64::from(o.lots_left);
    let about = format!(
        "{} {}/{}  ·  {} {}/{}\n{} {}  ·  {} {budget} TC",
        tr(l, "Lotes restantes no ciclo", "Lots left this cycle"),
        o.lots_left,
        o.lots_per_cycle,
        tr(l, "Seus lotes", "Your lots"),
        o.mine,
        o.mine_limit,
        tr(l, "Prazo", "Deadline"),
        text::countdown(o.ends_in),
        tr(l, "Orçamento restante", "Budget left"),
    );
    ui.label(parent, about, 12., PAPER);
    let note = tr(
        l,
        "Encomenda limitada: paga pelo caixa e pelo estoque do estabelecimento.",
        "Limited order: paid from the establishment's funds and stock.",
    );
    ui.label(parent, note, 11., MUTED);
    Some(u64::from(o.reward_coins))
}

fn barter_terms(ui: &mut Ui, parent: Entity, state: &MarketUi, view: &MarketView) -> Option<u64> {
    let l = ui.l;
    let b = view.barters.get(usize::from(state.selected()))?;
    ui.label(parent, tr(l, "Você entrega", "You give"), 12., MUTED);
    let given = barter_goods(ui, parent, &b.inputs, 82.);
    ui.label(parent, given, 14., PAPER);
    ui.label(
        parent,
        tr(l, "Você recebe do estoque", "You receive from stock"),
        12.,
        MUTED,
    );
    let taken = barter_goods(ui, parent, &b.outputs, 82.);
    ui.label(parent, taken, 14., GOLD);
    let note = tr(
        l,
        "Sem moedas: os materiais trocam de dono na mesma operação.",
        "No coins: the goods change hands in one operation.",
    );
    ui.label(parent, note, 11., MUTED);
    Some(0)
}

fn detail(ui: &mut Ui, parent: Entity, state: &MarketUi, view: &MarketView, pending: bool) {
    let l = ui.l;
    let unit = match state.mode {
        Mode::Barter => barter_terms(ui, parent, state, view),
        Mode::Orders => order_terms(ui, parent, state, view),
        _ => offer_terms(ui, parent, state, view),
    };
    let Some(unit) = unit else {
        ui.label(
            parent,
            tr(l, "Escolha uma oferta.", "Choose an offer."),
            13.,
            MUTED,
        );
        return;
    };
    let limit = state.limit(view);
    let quantity = state.quantity.clamp(1, limit.max(1));
    let row = ui.row(parent, 5.);
    ui.label(row, tr(l, "Quantidade", "Quantity"), 12., MUTED);
    for (caption, step) in [("−10", -10), ("−1", -1)] {
        ui.button(row, caption, Some(MarketButton::Quantity(step)), false);
    }
    ui.label(row, quantity.to_string(), 15., PAPER);
    for (caption, step) in [("+1", 1), ("+10", 10)] {
        ui.button(row, caption, Some(MarketButton::Quantity(step)), false);
    }
    ui.button(row, tr(l, "Máx.", "Max"), Some(MarketButton::Max), false);
    let total = unit * u64::from(quantity);
    match state.mode {
        Mode::Buy | Mode::Sell => {
            let caption = if state.mode == Mode::Buy {
                tr(l, "Total a pagar", "Total to pay")
            } else {
                tr(l, "Total a receber", "Total to receive")
            };
            ui.label(parent, format!("{caption}: {total} TC"), 16., GOLD);
        }
        Mode::Orders => {
            if let Some(o) = view.orders.get(usize::from(state.selected())) {
                let row = ui.row(parent, 6.);
                // Caption, reward icons and amounts share one line under the quantity row.
                let caption = tr(l, "Total a receber", "Total to receive");
                ui.label(row, format!("{caption}:"), 15., GOLD);
                let paid = order_reward(ui, row, o, 26., quantity);
                ui.label(row, paid, 15., GOLD);
            }
        }
        Mode::Barter => {}
    }
    let ready = !pending && limit > 0;
    let caption = match state.mode {
        Mode::Barter | Mode::Orders => format!("{} ×{quantity}", text::confirm(l, state.mode)),
        _ => format!("{} {quantity}  ·  {total} TC", text::confirm(l, state.mode)),
    };
    ui.button(
        parent,
        &caption,
        ready.then_some(MarketButton::Confirm),
        ready,
    );
    if limit == 0 {
        let why = if state.mode == Mode::Orders {
            tr(
                l,
                "Sem lotes disponíveis neste ciclo ou materiais insuficientes na bolsa.",
                "No lots left this cycle or not enough materials in your bag.",
            )
        } else {
            tr(
                l,
                "Indisponível com o saldo, o estoque ou a bolsa atuais.",
                "Not possible with the current balance, stock or bag.",
            )
        };
        ui.label(parent, why, 11., MUTED);
    }
}

fn history(ui: &mut Ui, parent: Entity, view: &MarketView) {
    let l = ui.l;
    if view.history.is_empty() {
        let none = tr(l, "Nenhuma operação registrada.", "No recorded operations.");
        ui.label(parent, none, 13., MUTED);
    }
    for r in &view.history {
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
        ui.trade_image(left, item_icon(&r.item_id), 42., 3.);
        let what = format!(
            "{}  ·  {} × {}",
            text::kind(l, r.kind),
            r.quantity,
            item_title(l, &r.item_id)
        );
        let names = ui.col(left, 1., Val::Auto);
        ui.label(names, what, 13., PAPER);
        let meta = format!(
            "{}  ·  {}  ·  #{}",
            text::when(r.unix_seconds),
            r.merchant,
            r.revision
        );
        ui.label(names, meta, 11., MUTED);
        let coins = match r.coins {
            0 => "—".to_owned(),
            c if c > 0 => format!("+{c} TC"),
            c => format!("−{} TC", c.unsigned_abs()),
        };
        ui.label(line, coins, 13., if r.coins > 0 { GOOD } else { GOLD });
    }
    let nav = ui.row(parent, 6.);
    let newer = (view.page > 0).then(|| MarketButton::HistoryPage(view.page - 1));
    ui.button(nav, tr(l, "Mais recentes", "Newer"), newer, false);
    let older = view.more.then(|| MarketButton::HistoryPage(view.page + 1));
    ui.button(nav, tr(l, "Anteriores", "Older"), older, false);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    cmd: &mut Commands,
    root: Entity,
    state: &MarketUi,
    frame: &GameFrame,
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
    let panel = crate::game::counter_kit::dialog(ui.cmd, root, 900., 68.);
    let top = ui.header(panel);
    let service = context.building(game);
    let place = context.place(game);
    let heading = ui.row(top, 10.);
    if let Some(s) = service {
        ui.image_rect(heading, city::portrait(&s.npc.model), 42., 48.);
    }
    let icon = place.map_or("resource_market", |p| p.icon.as_str());
    ui.image(heading, format!("ui/map_icons/{icon}.png"), 30.);
    let who = service.map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    let names = ui.col(heading, 1., Val::Auto);
    let title = place.map_or(tr(l, "Mercado de Recursos", "Resource Market"), |p| {
        tr(l, &p.pt_br, &p.en_us)
    });
    ui.title(names, title);
    ui.label(names, who, 12., MUTED);
    let purse = ui.row(top, 6.);
    ui.image(purse, "ui/icons/tupi_coin.png", 18.);
    let balance = frame.wallet_balance.unwrap_or(0);
    ui.label(
        purse,
        format!("{balance} TC  {}", tr(l, "disponíveis", "available")),
        15.,
        PAPER,
    );
    let toggle = MarketButton::History(!state.history);
    let caption = if state.history {
        tr(l, "Voltar", "Back")
    } else {
        tr(l, "Histórico", "History")
    };
    let actions = ui.row(top, 7.);
    ui.button(actions, caption, Some(toggle), state.history);
    ui.close(actions);
    let panel = crate::game::counter_kit::dialog_body(ui.cmd, root, panel);
    let Some(view) = frame.market.as_deref() else {
        ui.label(
            panel,
            tr(l, "Consultando o comerciante…", "Asking the merchant…"),
            14.,
            MUTED,
        );
        return;
    };
    let funds = format!(
        "{}: {} TC  ·  {} {}",
        tr(l, "Fundos do comerciante", "Merchant funds"),
        view.treasury,
        tr(l, "Espaços livres na bolsa", "Free bag slots"),
        view.free_slots
    );
    ui.label(panel, funds, 12., MUTED);
    let pending = state.pending.is_some();
    if state.history {
        history(&mut ui, panel, view);
    } else {
        let body = ui.node(
            panel,
            Node {
                width: percent(100.),
                align_items: AlignItems::FlexStart,
                column_gap: px(14.),
                ..default()
            },
            Color::NONE,
        );
        let left = ui.col(body, 4., percent(55));
        list(&mut ui, left, state, view);
        let right = ui.col(body, 8., percent(45));
        detail(&mut ui, right, state, view, pending);
    }
    if pending {
        ui.label(
            panel,
            tr(l, "Aguardando o servidor…", "Waiting for the server…"),
            13.,
            MUTED,
        );
    } else if let Some((line, good)) = text::outcome(l, Some(view), state.refused, state.unanswered)
    {
        ui.label(panel, line, 14., if good { GOOD } else { BAD });
    }
}
