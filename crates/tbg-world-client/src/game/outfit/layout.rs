//! The equipment screen's node tree, rebuilt from the last confirmed outfit view: the worn
//! slots in two columns around the whole-body figure, the totals now and after the change, the
//! chosen piece's card (`selection`), and the bag's wearables.
use super::{OutfitButton, OutfitUi, Totals, compare, text};
use crate::appearance::wear::wear_catalog;
use crate::frontier_ui as theme;
use crate::game::{
    GameFrame,
    counter_kit::{BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, item_title, tr},
    i18n::{Locale, UiFont},
    mount_gear::text::speed,
    mount_status::rarity_color,
};
use bevy::prelude::*;
use std::cmp::Ordering;
use tbg_world_protocol::{OutfitView, WearCard};

/// Slots drawn left of the figure, top to bottom, then right of it.
const LEFT: [u8; 7] = [0, 2, 1, 3, 4, 7, 5];
const RIGHT: [u8; 7] = [6, 8, 9, 10, 11, 12, 13];

pub(super) fn title(l: Locale, card: &WearCard) -> String {
    let name = item_title(l, &card.item_id);
    if card.upgrade == 0 {
        name.to_owned()
    } else {
        format!("{name} +{}", card.upgrade)
    }
}

pub(super) fn rarity(card: &WearCard) -> u8 {
    wear_catalog()
        .item(&card.item_id)
        .map_or(0, |item| item.rarity)
}

/// A durability bar: green, amber when worn, red and labelled when broken.
pub(super) fn durability(ui: &mut Ui, parent: Entity, card: &WearCard) {
    let (now, max) = (card.durability, card.max_durability);
    let track = ui.node(
        parent,
        Node {
            width: percent(100),
            height: px(4),
            ..default()
        },
        CARD,
    );
    let share = f32::from(now) / f32::from(max.max(1));
    let color = match share {
        s if s <= 0. => BAD,
        s if s < 0.3 => Color::srgb(0.93, 0.66, 0.3),
        _ => GOOD,
    };
    ui.node(
        track,
        Node {
            width: percent(share * 100.),
            height: percent(100),
            ..default()
        },
        color,
    );
    if now == 0 {
        let broken = tr(ui.l, "Quebrada: sem bônus", "Broken: no bonus");
        ui.label(parent, format!("{broken}  ·  0/{max}"), 10., BAD);
    }
}

fn slot_line(ui: &mut Ui, parent: Entity, state: &OutfitUi, view: &OutfitView, slot: u8) {
    let l = ui.l;
    let on = state.slot == Some(slot);
    let line = ui.line(parent, OutfitButton::Slot(slot), on);
    ui.cmd.entity(line).insert(Node {
        width: percent(100),
        min_height: px(52),
        padding: UiRect::axes(px(6), px(4)),
        column_gap: px(6),
        border: UiRect::all(px(1)),
        align_items: AlignItems::Center,
        ..default()
    });
    let worn = view.worn.iter().find(|card| card.slot == slot);
    match worn {
        Some(card) => ui.trade_image(line, item_icon(&card.item_id), 40., 2.),
        None => ui.trade_image(line, "ui/field-kit/slot.png", 40., 6.),
    }
    let names = ui.col(line, 1., percent(100));
    ui.label(names, text::slot(l, slot), 10., GOLD);
    let Some(card) = worn else {
        // A slot another piece covers (a long robe on the legs) reads as taken.
        let cover = view
            .worn
            .iter()
            .find(|card| super::occupied(card, card.slot).contains(&slot));
        let caption = cover.map_or_else(
            || tr(l, "Vazio", "Empty").to_owned(),
            |card| format!("{} {}", tr(l, "Coberto por", "Covered by"), title(l, card)),
        );
        ui.label(names, caption, 10.5, MUTED);
        return;
    };
    ui.label(names, title(l, card), 11., rarity_color(rarity(card)));
    durability(ui, names, card);
}

fn figure(ui: &mut Ui, parent: Entity, image: Option<Handle<Image>>) {
    let l = ui.l;
    let frame = ui.node(
        parent,
        Node {
            width: px(222),
            height: px(385),
            border: UiRect::all(px(1)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        theme::CARD,
    );
    ui.cmd.entity(frame).insert(BorderColor::all(theme::BRONZE));
    match image {
        Some(image) => {
            ui.cmd.spawn((
                ImageNode::new(image),
                Node {
                    width: px(220),
                    height: px(381),
                    ..default()
                },
                ChildOf(frame),
            ));
        }
        None => ui.label(frame, tr(l, "Vestindo…", "Dressing…"), 12., MUTED),
    }
}

/// The figure's caption: what it shows, so a preview never passes for the real outfit.
fn figure_caption(ui: &mut Ui, parent: Entity, state: &OutfitUi, view: &OutfitView) {
    let l = ui.l;
    let caption = match (state.set_preview, state.set(view), state.chosen(view)) {
        (true, Some(set), _) => format!(
            "{}: {}",
            tr(l, "Prévia do conjunto", "Set preview"),
            text::set(l, set)
        ),
        (_, _, Some(_)) => tr(
            l,
            "Prévia com a peça escolhida",
            "Preview with the chosen piece",
        )
        .to_owned(),
        _ => tr(l, "Como os outros veem você", "As others see you").to_owned(),
    };
    ui.label(parent, caption, 10.5, MUTED);
}

/// One stat row: its name, the value now, and the value after the change in its colour.
fn stat(
    ui: &mut Ui,
    parent: Entity,
    name: &str,
    (now, after): (String, Option<String>),
    order: Ordering,
) {
    let row = ui.row(parent, 8.);
    ui.label(row, format!("{name}: {now}"), 12., PAPER);
    if let Some(after) = after {
        let color = match order {
            Ordering::Greater => GOOD,
            Ordering::Less => BAD,
            Ordering::Equal => MUTED,
        };
        ui.label(row, format!("→ {after}"), 12., color);
    }
}

fn totals(ui: &mut Ui, parent: Entity, view: &OutfitView, (now, after): (Totals, Option<Totals>)) {
    let l = ui.l;
    let card = ui.node(
        parent,
        Node {
            width: percent(100),
            padding: UiRect::all(px(8)),
            row_gap: px(3),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        CARD,
    );
    let heading = if after.is_some() {
        tr(
            l,
            "A pé  ·  Agora  →  Com a troca",
            "On foot  ·  Now  →  With the change",
        )
    } else {
        tr(l, "A pé, com o equipamento", "On foot, with the outfit")
    };
    ui.label(card, heading, 10.5, MUTED);
    let pick = |f: fn(&Totals) -> i64| (f(&now), after.as_ref().map(f));
    let rows: [(&str, fn(&Totals) -> i64); 3] = [
        (tr(l, "Vida máxima", "Max HP"), |t| i64::from(t.max_hp)),
        (tr(l, "Defesa", "Defense"), |t| i64::from(t.defense)),
        (tr(l, "Espaços extras", "Extra bag slots"), |t| {
            i64::from(t.bag)
        }),
    ];
    for (name, f) in rows {
        let (a, b) = pick(f);
        stat(
            ui,
            card,
            name,
            (a.to_string(), b.map(|b| b.to_string())),
            b.unwrap_or(a).cmp(&a),
        );
    }
    let walk = (speed(l, now.step_cm), after.map(|a| speed(l, a.step_cm)));
    let order = after.map_or(Ordering::Equal, |a| a.step_cm.cmp(&now.step_cm));
    stat(ui, card, tr(l, "Caminhada", "Walking"), walk, order);
    let base = format!(
        "{} {}  ·  {} {}",
        tr(l, "Sem equipamento:", "Unequipped:"),
        view.base_hp,
        tr(l, "vida,", "HP,"),
        speed(l, i32::from(view.base_step_cm))
    );
    ui.label(card, base, 10., MUTED);
    let note = tr(
        l,
        "Montado, os golpes atingem o dinossauro e só valem os equipamentos dele.",
        "Mounted, blows land on the dinosaur and only its own gear counts.",
    );
    ui.label(card, note, 10., MUTED);
}

fn bag(ui: &mut Ui, parent: Entity, state: &OutfitUi, view: &OutfitView) {
    let l = ui.l;
    let heading = format!("{} ({})", tr(l, "Na bolsa", "In your bag"), view.bag.len());
    ui.label(parent, heading, 12., MUTED);
    if view.bag.is_empty() {
        let none = tr(
            l,
            "Nenhuma peça de vestir na bolsa. O Ateliê do Explorador e a Armaria Ancestral fabricam peças.",
            "No wearable in your bag. The Explorer's Outfitter and the Ancestral Armoury make them.",
        );
        ui.label(parent, none, 11.5, MUTED);
    }
    for (index, card) in view.bag.iter().enumerate() {
        let Ok(index) = u8::try_from(index) else {
            break;
        };
        let item = wear_catalog().item(&card.item_id);
        let on = state.piece == Some(card.instance);
        let line = ui.line(parent, OutfitButton::Piece(index), on);
        let left = ui.row(line, 6.);
        ui.trade_image(left, item_icon(&card.item_id), 40., 2.);
        let names = ui.col(left, 1., Val::Auto);
        ui.label(names, title(l, card), 12., rarity_color(rarity(card)));
        let class = item.map_or("", |item| text::class(l, &item.wear.class));
        let what = format!(
            "{}  ·  {class}  ·  {}",
            text::slot(l, card.slot),
            text::mods(l, card.mods)
        );
        ui.label(names, what, 10., MUTED);
        let fits = state
            .slot
            .is_some_and(|slot| item.is_some_and(|item| item.slots().contains(&slot)));
        if fits {
            ui.label(line, tr(l, "Serve aqui", "Fits here"), 10.5, GOOD);
        } else if card.durability == 0 {
            ui.label(line, tr(l, "Quebrada", "Broken"), 10.5, BAD);
        }
    }
}

pub(super) fn paint(
    cmd: &mut Commands,
    root: Entity,
    state: &OutfitUi,
    frame: &GameFrame,
    image: Option<Handle<Image>>,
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
    let panel = crate::game::counter_kit::dialog(ui.cmd, root, 1180., 0.);
    ui.cmd.entity(panel).insert(Node {
        width: px(1180.),
        max_width: vw(96.),
        max_height: vh(90.),
        padding: UiRect::all(px(16.)),
        row_gap: px(10.),
        border: UiRect::all(px(1.)),
        border_radius: theme::radius(),
        flex_direction: FlexDirection::Column,
        ..default()
    });
    let header = ui.header(panel);
    let heading = ui.row(header, 10.);
    ui.image(heading, "ui/map_icons/explorer_outfitter.png", 30.);
    let names = ui.col(heading, 1., Val::Auto);
    ui.title(
        names,
        tr(l, "Equipamento do explorador", "Explorer equipment"),
    );
    let hint = tr(
        l,
        "Troque peças a pé, vivo e fora de combate. Tirar e vestir de novo não repara.",
        "Change pieces on foot, alive and out of combat. Taking off and wearing again never repairs.",
    );
    ui.label(names, hint, 11.5, MUTED);
    ui.button(
        header,
        tr(l, "Fechar [I]", "Close [I]"),
        Some(OutfitButton::Close),
        false,
    );
    let body = crate::game::counter_kit::dialog_body(ui.cmd, root, panel);
    let Some(view) = frame.outfit.as_deref() else {
        let waiting = tr(l, "Consultando seu equipamento…", "Reading your outfit…");
        ui.label(body, waiting, 14., MUTED);
        return;
    };
    let main = ui.row(body, 12.);
    ui.cmd.entity(main).insert(Node {
        align_items: AlignItems::FlexStart,
        column_gap: px(12),
        ..default()
    });
    let left = ui.col(main, 5., px(190));
    for slot in LEFT {
        slot_line(&mut ui, left, state, view, slot);
    }
    let center = ui.col(main, 6., px(230));
    ui.cmd.entity(center).insert(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: px(6),
        width: px(230),
        ..default()
    });
    figure(&mut ui, center, image);
    figure_caption(&mut ui, center, state, view);
    let right = ui.col(main, 5., px(190));
    for slot in RIGHT {
        slot_line(&mut ui, right, state, view, slot);
    }
    let side = ui.col(main, 8., px(470));
    totals(&mut ui, side, view, compare(view, state.change(view)));
    super::selection::selection(&mut ui, side, state, view);
    status(&mut ui, side, state, view);
    bag(&mut ui, side, state, view);
}

/// The request's state, beside the actions: waiting, the authority's answer, or why no change
/// applies now.
fn status(ui: &mut Ui, parent: Entity, state: &OutfitUi, view: &OutfitView) {
    let l = ui.l;
    if state.pending.is_some() {
        let line = tr(l, "Aguardando confirmação…", "Waiting for confirmation…");
        ui.label(parent, line, 12., MUTED);
    } else if let Some((line, good)) = text::outcome(l, Some(view.result), state.refused) {
        ui.label(parent, line, 12., if good { GOOD } else { BAD });
    }
    if let Some(why) = text::access(l, state.access) {
        ui.label(parent, why, 12., BAD);
    }
}
