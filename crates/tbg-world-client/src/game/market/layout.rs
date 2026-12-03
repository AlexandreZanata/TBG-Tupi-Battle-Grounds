//! Paint the merchant counter: confirmed balance and merchant funds, offers with shared stock and
//! the player's quantities, the selected terms and total, feedback, and the private history.
use super::{MarketButton, MarketUi, Mode, text};
use crate::game::{
    GameCatalog, GameFrame, city,
    hunter_bag::{item_facts, item_icon, item_title, tr},
    i18n::{self, Locale, UiFont},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};
use tbg_world_protocol::{BarterGood, MarketOffer, MarketView};

const INK: Color = Color::srgb(0.052, 0.077, 0.066);
const CARD: Color = Color::srgb(0.09, 0.13, 0.105);
const PICK: Color = Color::srgb(0.17, 0.23, 0.17);
const GOLD: Color = Color::srgb(0.89, 0.72, 0.44);
const EDGE: Color = Color::srgb(0.41, 0.34, 0.23);
const PAPER: Color = Color::srgb(0.95, 0.92, 0.83);
const MUTED: Color = Color::srgb(0.73, 0.76, 0.66);
const GOOD: Color = Color::srgb(0.55, 0.82, 0.52);
const BAD: Color = Color::srgb(0.92, 0.52, 0.42);
const ROWS: usize = 7;

#[derive(Deserialize)]
struct Loot {
    rarity: BTreeMap<String, u8>,
}

/// The same rarity table the authority uses for ground drops.
static RARITY: LazyLock<BTreeMap<String, u8>> = LazyLock::new(|| {
    serde_json::from_str::<Loot>(include_str!("../../../../../content/ground-loot.json"))
        .map(|l| l.rarity)
        .unwrap_or_default()
});

fn rarity(id: &str) -> u8 {
    RARITY.get(id).copied().unwrap_or(0)
}

struct Ui<'a, 'w, 's> {
    cmd: &'a mut Commands<'w, 's>,
    font: &'a UiFont,
    assets: &'a AssetServer,
    l: Locale,
}

impl Ui<'_, '_, '_> {
    fn node(&mut self, parent: Entity, node: Node, bg: Color) -> Entity {
        self.cmd
            .spawn((
                ChildOf(parent),
                node,
                BackgroundColor(bg),
                BorderColor::all(EDGE),
            ))
            .id()
    }
    fn row(&mut self, parent: Entity, gap: f32) -> Entity {
        let node = Node {
            column_gap: px(gap),
            align_items: AlignItems::Center,
            ..default()
        };
        self.node(parent, node, Color::NONE)
    }
    fn col(&mut self, parent: Entity, gap: f32, width: Val) -> Entity {
        let node = Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(gap),
            width,
            min_width: px(0),
            ..default()
        };
        self.node(parent, node, Color::NONE)
    }
    fn label(&mut self, parent: Entity, value: impl Into<String>, size: f32, color: Color) {
        self.cmd.spawn((
            ChildOf(parent),
            Text::new(value),
            i18n::ui_text_font(self.font, size),
            TextColor(color),
        ));
    }
    fn image(&mut self, parent: Entity, path: &'static str, size: f32) {
        self.cmd.spawn((
            ChildOf(parent),
            ImageNode::new(self.assets.load(path)),
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.,
                ..default()
            },
        ));
    }
    fn button(&mut self, parent: Entity, caption: &str, action: Option<MarketButton>, on: bool) {
        let node = Node {
            padding: UiRect::axes(px(10), px(5)),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            ..default()
        };
        let id = self.node(parent, node, if on { PICK } else { CARD });
        let color = match (action.is_some(), on) {
            (false, _) => MUTED,
            (true, true) => GOLD,
            (true, false) => PAPER,
        };
        if let Some(action) = action {
            self.cmd
                .entity(id)
                .insert((action, RelativeCursorPosition::default()));
        }
        self.label(id, caption, 13., color);
    }
    /// A full-width selectable line.
    fn line(&mut self, parent: Entity, action: MarketButton, on: bool) -> Entity {
        let node = Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(4)),
            column_gap: px(8),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        };
        let id = self.node(parent, node, if on { PICK } else { CARD });
        self.cmd
            .entity(id)
            .insert((action, RelativeCursorPosition::default()));
        id
    }
    fn goods(&mut self, parent: Entity, goods: &[BarterGood]) -> String {
        let l = self.l;
        let names: Vec<String> = goods
            .iter()
            .map(|g| format!("{}× {}", g.quantity, item_title(l, &g.item_id)))
            .collect();
        let row = self.row(parent, 4.);
        for g in goods {
            self.image(row, item_icon(&g.item_id), 22.);
        }
        names.join(" + ")
    }
}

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
    ui.image(left, item_icon(&o.item_id), 30.);
    let names = ui.col(left, 1., Val::Auto);
    ui.label(names, item_title(l, &o.item_id), 14., PAPER);
    let category = item_facts(l, &o.item_id).map_or("", |f| f.0);
    let facts = format!("{category} · {}", text::rarity(l, rarity(&o.item_id)));
    ui.label(names, facts, 11., MUTED);
    let right = ui.col(line, 1., Val::Auto);
    ui.label(right, format!("{} TC", price(o, mode)), 14., GOLD);
    let held = format!(
        "{} {}  ·  {} {}",
        tr(l, "Estoque", "Stock"),
        o.stock,
        tr(l, "Você", "You"),
        o.owned
    );
    ui.label(right, held, 11., MUTED);
}

fn barter_line(ui: &mut Ui, parent: Entity, view: &MarketView, i: usize, on: bool) {
    let b = &view.barters[i];
    let line = ui.line(parent, MarketButton::Select(i as u8), on);
    let left = ui.col(line, 2., Val::Auto);
    let given = ui.goods(left, &b.inputs);
    ui.label(left, given, 12., PAPER);
    ui.label(line, "→", 16., GOLD);
    let right = ui.col(line, 2., Val::Auto);
    let taken = ui.goods(right, &b.outputs);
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
    ui.image(head, item_icon(&o.item_id), 48.);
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
    Some(u64::from(unit))
}

fn barter_terms(ui: &mut Ui, parent: Entity, state: &MarketUi, view: &MarketView) -> Option<u64> {
    let l = ui.l;
    let b = view.barters.get(usize::from(state.selected()))?;
    ui.label(parent, tr(l, "Você entrega", "You give"), 12., MUTED);
    let given = ui.goods(parent, &b.inputs);
    ui.label(parent, given, 14., PAPER);
    ui.label(
        parent,
        tr(l, "Você recebe do estoque", "You receive from stock"),
        12.,
        MUTED,
    );
    let taken = ui.goods(parent, &b.outputs);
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
    if state.mode != Mode::Barter {
        let caption = if state.mode == Mode::Buy {
            tr(l, "Total a pagar", "Total to pay")
        } else {
            tr(l, "Total a receber", "Total to receive")
        };
        ui.label(parent, format!("{caption}: {total} TC"), 16., GOLD);
    }
    let ready = !pending && limit > 0;
    let caption = match state.mode {
        Mode::Barter => format!("{} ×{quantity}", text::confirm(l, state.mode)),
        _ => format!("{} {quantity}  ·  {total} TC", text::confirm(l, state.mode)),
    };
    ui.button(
        parent,
        &caption,
        ready.then_some(MarketButton::Confirm),
        ready,
    );
    if limit == 0 {
        let why = tr(
            l,
            "Indisponível com o saldo, o estoque ou a bolsa atuais.",
            "Not possible with the current balance, stock or bag.",
        );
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
        ui.image(left, item_icon(&r.item_id), 26.);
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
    let panel = ui.node(
        root,
        Node {
            width: px(820),
            max_width: vw(94.),
            margin: UiRect::top(px(60)),
            padding: UiRect::all(px(16)),
            row_gap: px(10),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        INK,
    );
    let top = ui.node(
        panel,
        Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        Color::NONE,
    );
    let service = context.building(game);
    let heading = ui.row(top, 10.);
    ui.image(heading, "ui/map_icons/resource_market.png", 30.);
    let who = service.map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    let names = ui.col(heading, 1., Val::Auto);
    ui.label(
        names,
        tr(l, "Mercado de Recursos", "Resource Market"),
        21.,
        GOLD,
    );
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
    ui.button(top, caption, Some(toggle), state.history);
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
        let body = ui.row(panel, 14.);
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
