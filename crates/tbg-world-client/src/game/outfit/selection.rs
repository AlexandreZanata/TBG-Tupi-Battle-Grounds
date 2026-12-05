//! The equipment screen's card for the chosen piece: what it is (rarity, class, slot, bonuses,
//! description, durability, provenance), what returns to the bag, its set with the whole-set
//! preview, and only the actions that apply to it: wear, take off, or one of the dyes.
use super::layout::{durability, title};
use super::{OutfitButton, OutfitUi, target_slot, text};
use crate::appearance::wear::{WearItem, dye_color, wear_catalog};
use crate::frontier_ui as theme;
use crate::game::{
    counter_kit::{GOLD, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, tr},
    i18n::Locale,
    mount_status::rarity_color,
};
use bevy::prelude::*;
use tbg_world_protocol::{OutfitView, WearCard};

fn about(ui: &mut Ui, parent: Entity, card: &WearCard, item: &WearItem) {
    let l = ui.l;
    let row = ui.row(parent, 8.);
    ui.trade_image(row, item_icon(&card.item_id), 56., 3.);
    let names = ui.col(row, 2., Val::Auto);
    ui.label(names, title(l, card), 14., rarity_color(item.rarity));
    let kind = format!(
        "{}  ·  {}  ·  {}",
        text::rarity(l, item.rarity),
        text::class(l, &item.wear.class),
        text::slot(l, card.slot)
    );
    ui.label(names, kind, 10.5, MUTED);
    ui.label(parent, text::mods(l, card.mods), 11.5, PAPER);
    let description = match l {
        Locale::PtBr => item.description_pt.as_deref(),
        _ => item.description_en.as_deref(),
    };
    if let Some(description) = description {
        ui.label(parent, description, 10.5, MUTED);
    }
    durability(ui, parent, card);
    let mut facts = vec![
        format!(
            "{} {}/{}",
            tr(l, "Durabilidade", "Durability"),
            card.durability,
            card.max_durability
        ),
        text::origin(l, card.origin, &card.maker),
    ];
    if card.bound {
        facts.push(tr(l, "Vinculada a você", "Bound to you").to_owned());
    }
    ui.label(parent, facts.join("  ·  "), 10.5, MUTED);
}

/// The set the piece belongs to: how much of it is worn, and the whole-set preview.
fn set_line(ui: &mut Ui, parent: Entity, state: &OutfitUi, view: &OutfitView, set: &str) {
    let l = ui.l;
    let members: Vec<&WearItem> = wear_catalog()
        .items
        .iter()
        .filter(|item| item.wear.set.as_deref() == Some(set))
        .collect();
    let worn = view
        .worn
        .iter()
        .filter(|card| members.iter().any(|item| item.id == card.item_id))
        .count();
    let row = ui.row(parent, 8.);
    let line = format!(
        "{}: {worn}/{} {}",
        text::set(l, set),
        members.len(),
        tr(l, "peças vestidas", "pieces worn")
    );
    ui.label(row, line, 11., GOLD);
    let caption = if state.set_preview {
        tr(l, "Ver meu equipamento", "Show my outfit")
    } else {
        tr(l, "Prévia do conjunto", "Preview the set")
    };
    ui.button(
        row,
        caption,
        Some(OutfitButton::SetPreview),
        state.set_preview,
    );
}

/// The dye palette of a worn, dyeable piece: the current dye is marked, the others apply.
fn palette(ui: &mut Ui, parent: Entity, card: &WearCard, pending: bool) {
    let l = ui.l;
    let dyes = &crate::appearance::catalog::catalog().dyes;
    let current = dyes.get(usize::from(card.dye)).map_or("", |dye| {
        crate::appearance::catalog::localized(&dye.name, l)
    });
    ui.label(
        parent,
        format!("{}: {current}", tr(l, "Tingimento", "Dye")),
        11.,
        MUTED,
    );
    let row = ui.node(
        parent,
        Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(4),
            row_gap: px(4),
            ..default()
        },
        Color::NONE,
    );
    for (index, _) in dyes.iter().enumerate() {
        let Ok(dye) = u8::try_from(index) else {
            break;
        };
        let on = dye == card.dye;
        let swatch = ui.node(
            row,
            Node {
                width: px(22),
                height: px(22),
                border: UiRect::all(px(if on { 2 } else { 1 })),
                ..default()
            },
            dye_color(dye).unwrap_or(theme::IVORY),
        );
        ui.cmd.entity(swatch).insert(BorderColor::all(if on {
            theme::GOLD
        } else {
            theme::BORDER
        }));
        if !on && !pending {
            ui.cmd.entity(swatch).insert((
                OutfitButton::Dye(dye),
                bevy::ui::RelativeCursorPosition::default(),
            ));
        }
    }
}

/// The chosen piece: what it is, what changes, and the actions that really apply.
pub(super) fn selection(ui: &mut Ui, parent: Entity, state: &OutfitUi, view: &OutfitView) {
    let l = ui.l;
    // Nothing applies while a request is pending or the authority would refuse a change.
    let pending = state.pending.is_some() || state.access != super::access::Access::Free;
    let card = ui.col(parent, 5., percent(100));
    if let Some(piece) = state.chosen(view) {
        let Some(item) = wear_catalog().item(&piece.item_id) else {
            return;
        };
        about(ui, card, piece, item);
        let slot = target_slot(view, piece, state.slot);
        let off: Vec<String> = slot
            .map(|slot| {
                let placed = WearCard {
                    slot,
                    ..piece.clone()
                };
                let kept: Vec<&WearCard> = super::kept(view, &placed, slot).collect();
                view.worn
                    .iter()
                    .filter(|worn| !kept.contains(worn))
                    .map(|worn| title(l, worn))
                    .collect()
            })
            .unwrap_or_default();
        if !off.is_empty() {
            let line = format!(
                "{} {}",
                tr(l, "Volta para a bolsa:", "Back to the bag:"),
                off.join(", ")
            );
            ui.label(card, line, 10.5, MUTED);
        }
        if let Some(set) = item.wear.set.as_deref() {
            set_line(ui, card, state, view, set);
        }
        let caption = slot.map_or_else(
            || tr(l, "Vestir", "Wear").to_owned(),
            |slot| format!("{} ({})", tr(l, "Vestir", "Wear"), text::slot(l, slot)),
        );
        let ready = !pending && slot.is_some();
        ui.button(card, &caption, ready.then_some(OutfitButton::Wear), ready);
        return;
    }
    let Some(worn) = state.worn(view) else {
        let hint = match state.slot {
            Some(slot) => format!(
                "{}: {}",
                text::slot(l, slot),
                tr(
                    l,
                    "vazio. Escolha na bolsa uma peça que sirva aqui.",
                    "empty. Choose a piece from the bag that fits here."
                )
            ),
            None => tr(
                l,
                "Escolha um lugar ou uma peça da bolsa para comparar.",
                "Choose a slot or a piece from the bag to compare.",
            )
            .to_owned(),
        };
        ui.label(card, hint, 11.5, MUTED);
        return;
    };
    let Some(item) = wear_catalog().item(&worn.item_id) else {
        return;
    };
    about(ui, card, worn, item);
    if let Some(set) = item.wear.set.as_deref() {
        set_line(ui, card, state, view, set);
    }
    if item.wear.dyeable {
        palette(ui, card, worn, pending);
    }
    let action = (!pending).then_some(OutfitButton::Remove);
    ui.button(card, tr(l, "Tirar", "Take off"), action, false);
}
