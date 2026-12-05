//! ADR-0048 outfitter tabs (Explorer's Outfitter, Ancestral Armoury): craft one wearable (its
//! slot, weight class, set, bonuses and durability, and a look on the explorer's own body
//! before it is made), upgrade or repair an owned piece, worn or in the bag (now and after side
//! by side), and list the owner's wearables. Every number is the authority's last view; a
//! service names the piece by its instance.
use super::{Mode, WorkshopButton, WorkshopUi, armory, layout, text};
use crate::appearance::wear::wear_catalog;
use crate::game::{
    counter_kit::{BAD, GOLD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, item_notes, item_title, tr},
    i18n::Locale,
    outfit::{class_name, mods_text, set_name, slot_name},
};
use bevy::prelude::*;
use tbg_world_protocol::{CraftView, WEAR_WORN, WearCard, WearOffer};

fn title(l: Locale, card: &WearCard) -> String {
    let name = item_title(l, &card.item_id);
    if card.upgrade == 0 {
        name.to_owned()
    } else {
        format!("{name} +{}", card.upgrade)
    }
}

fn place(l: Locale, card: &WearCard) -> String {
    if card.place == WEAR_WORN {
        format!("{} ({})", tr(l, "Vestida", "Worn"), slot_name(l, card.slot))
    } else {
        tr(l, "Na bolsa", "In your bag").to_owned()
    }
}

/// The figure wearing the product, or the button that asks for it.
fn preview(ui: &mut Ui, parent: Entity, state: &WorkshopUi, figure: Option<Handle<Image>>) {
    let l = ui.l;
    let row = ui.row(parent, 8.);
    let caption = if state.preview {
        tr(l, "Fechar prévia", "Close preview")
    } else {
        tr(l, "Prévia no seu corpo", "Preview on your body")
    };
    ui.button(row, caption, Some(WorkshopButton::Preview), state.preview);
    if !state.preview {
        return;
    }
    match figure {
        Some(image) => {
            ui.cmd.spawn((
                ImageNode::new(image),
                Node {
                    width: px(150),
                    height: px(260),
                    ..default()
                },
                ChildOf(row),
            ));
        }
        None => ui.label(row, tr(l, "Vestindo…", "Dressing…"), 12., MUTED),
    }
}

/// The wearable recipe's product: what it is, what it adds, its look, ingredients and cost.
fn forge_detail(
    ui: &mut Ui,
    parent: Entity,
    state: &WorkshopUi,
    (view, figure): (&CraftView, Option<Handle<Image>>),
    pending: bool,
) {
    let l = ui.l;
    let Some(recipe) = view
        .recipes
        .get(usize::from(state.selected()))
        .filter(|r| state.mode.lists(r, true))
    else {
        let none = tr(l, "Escolha uma peça.", "Choose a piece.");
        ui.label(parent, none, 13., MUTED);
        return;
    };
    let product = &recipe.output.item_id;
    let head = ui.row(parent, 10.);
    ui.trade_image(head, item_icon(product), 92., 4.);
    let names = ui.col(head, 2., Val::Auto);
    ui.label(names, item_title(l, product), 17., GOLD);
    if let Some(item) = wear_catalog().item(product) {
        let slots: Vec<&str> = item.slots().iter().map(|s| slot_name(l, *s)).collect();
        let mut kind = format!(
            "{}  ·  {}",
            class_name(l, &item.wear.class),
            slots.join(" / ")
        );
        if let Some(set) = item.wear.set.as_deref() {
            kind = format!("{kind}  ·  {}", set_name(l, set));
        }
        ui.label(names, kind, 11.5, MUTED);
    }
    if let Some(mods) = recipe.wear {
        ui.label(names, mods_text(l, mods), 12.5, PAPER);
    }
    let durability = format!(
        "{} {}",
        tr(l, "Durabilidade", "Durability"),
        recipe.max_durability
    );
    ui.label(names, durability, 11.5, MUTED);
    if let (Some(about), _) = item_notes(l, product) {
        ui.label(parent, about, 12., PAPER);
    }
    preview(ui, parent, state, figure);
    if let Some(why) = text::status(l, recipe.status) {
        ui.label(parent, why, 13., BAD);
    }
    ui.label(parent, tr(l, "Ingredientes", "Ingredients"), 12., MUTED);
    armory::needs(ui, parent, view, &recipe.inputs);
    let mut result = format!(
        "{}: 1 × {}  ·  {}",
        tr(l, "Resultado", "Result"),
        item_title(l, product),
        armory::price(l, recipe.cost)
    );
    let short = u64::from(recipe.cost).saturating_sub(view.wallet);
    if short > 0 {
        result = format!("{result}  ·  {} {short} TC", tr(l, "faltam", "missing"));
    }
    ui.label(parent, result, 14., if short > 0 { BAD } else { GOLD });
    let ready = !pending && state.limit(view) > 0 && view.wallet >= u64::from(recipe.cost);
    let craft = ready.then_some(WorkshopButton::Confirm);
    ui.button(parent, tr(l, "Fabricar", "Craft"), craft, ready);
    let note = tr(
        l,
        "Cada peça é única e vai para a bolsa. Vista-a na tela de Equipamento (tecla I).",
        "Each piece is unique and goes to your bag. Wear it from the Equipment screen (key I).",
    );
    ui.label(parent, note, 11., MUTED);
}

/// Why a listed piece has no quote: finished (highest level, full durability) or, short of
/// that, a service this counter cannot give now (a material awaiting its source).
fn unquoted(l: Locale, view: &CraftView, card: &WearCard, upgrade: bool) -> &'static str {
    match upgrade {
        true if card.upgrade >= view.max_upgrade => tr(l, "Nível máximo", "Highest level"),
        false if card.durability >= card.max_durability => tr(l, "Completa", "Full"),
        _ => tr(l, "Indisponível aqui", "Not offered here"),
    }
}

/// The owner's wearables this counter services, worn ones first.
fn pieces(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView) {
    let l = ui.l;
    if view.wear_services.is_empty() {
        let none = tr(
            l,
            "Nenhuma peça deste ofício vestida ou na bolsa.",
            "No piece of this craft worn or in your bag.",
        );
        ui.label(parent, none, 13., MUTED);
    }
    for (i, offer) in view.wear_services.iter().enumerate() {
        let Ok(index) = u8::try_from(i) else {
            break;
        };
        let on = index == state.weapon;
        let line = ui.line(parent, WorkshopButton::Weapon(index), on);
        let left = ui.row(line, 8.);
        ui.trade_image(left, item_icon(&offer.card.item_id), 46., 2.);
        let names = ui.col(left, 2., Val::Auto);
        ui.label(names, title(l, &offer.card), 14., PAPER);
        ui.label(names, place(l, &offer.card), 11., MUTED);
        let card = &offer.card;
        armory::wear(ui, names, card.durability, card.max_durability, 90.);
        let caption = match state.mode {
            Mode::Upgrade => offer.upgrade.as_ref().map_or_else(
                || unquoted(l, view, card, true).to_owned(),
                |q| armory::price(l, q.cost),
            ),
            Mode::Repair => offer.repair.as_ref().map_or_else(
                || unquoted(l, view, card, false).to_owned(),
                |q| armory::price(l, q.cost),
            ),
            _ => slot_name(l, card.slot).to_owned(),
        };
        ui.label(line, caption, 12., GOLD);
    }
}

fn card_header(ui: &mut Ui, parent: Entity, card: &WearCard) {
    let l = ui.l;
    ui.trade_image(parent, item_icon(&card.item_id), 112., 4.);
    ui.label(parent, title(l, card), 17., GOLD);
    let origin = crate::game::outfit::origin_text(l, card.origin, &card.maker);
    ui.label(parent, origin, 12., MUTED);
    ui.label(parent, mods_text(l, card.mods), 12.5, PAPER);
    ui.label(parent, place(l, card), 12., MUTED);
    armory::wear(ui, parent, card.durability, card.max_durability, 160.);
}

fn after(l: Locale, offer: &WearOffer, upgrade: bool) -> String {
    let card = &offer.card;
    match (upgrade, offer.upgraded) {
        (true, Some(mods)) => format!(
            "+{} → +{}  ·  {}",
            card.upgrade,
            card.upgrade + 1,
            mods_text(l, mods)
        ),
        (true, None) => String::new(),
        (false, _) => format!(
            "{} {} → {}",
            tr(l, "Durabilidade", "Durability"),
            card.durability,
            offer
                .repair
                .as_ref()
                .map_or(card.max_durability, |q| q.result)
        ),
    }
}

/// The chosen piece now and after the service, and the confirm button.
fn service_detail(
    ui: &mut Ui,
    parent: Entity,
    state: &WorkshopUi,
    view: &CraftView,
    pending: bool,
) {
    let l = ui.l;
    let Some(offer) = view.wear_services.get(usize::from(state.weapon)) else {
        return;
    };
    card_header(ui, parent, &offer.card);
    let upgrade = state.mode == Mode::Upgrade;
    let quote = if upgrade {
        &offer.upgrade
    } else {
        &offer.repair
    };
    let Some(quote) = quote else {
        let card = &offer.card;
        let why = match upgrade {
            true if card.upgrade >= view.max_upgrade => format!(
                "{} (+{})",
                tr(
                    l,
                    "Nível máximo desta oficina",
                    "This workshop's highest level"
                ),
                view.max_upgrade
            ),
            false if card.durability >= card.max_durability => tr(
                l,
                "Durabilidade completa: nada a reparar.",
                "Full durability: nothing to repair.",
            )
            .to_owned(),
            _ => tr(
                l,
                "Este serviço aguarda um material sem fonte no mundo.",
                "This service awaits a material with no source in the world yet.",
            )
            .to_owned(),
        };
        ui.label(parent, why, 13., MUTED);
        return;
    };
    ui.label(parent, after(l, offer, upgrade), 14., GOOD);
    armory::quote_body(ui, parent, view, quote);
    let ready = !pending && state.service(view).is_some();
    let caption = if upgrade {
        tr(l, "Aprimorar", "Upgrade")
    } else {
        tr(l, "Reparar", "Repair")
    };
    let confirm = ready.then_some(WorkshopButton::Confirm);
    ui.button(parent, caption, confirm, ready);
    let note = if upgrade {
        tr(
            l,
            "A peça mantém identidade, dono, tingimento e desgaste; só os bônus aumentam. Vestida, vale na hora.",
            "The piece keeps its identity, owner, dye and wear; only its bonuses rise. Worn, it counts at once.",
        )
    } else {
        tr(
            l,
            "O reparo restaura a durabilidade; uma peça quebrada volta a dar seus bônus.",
            "A repair restores durability; a broken piece gives its bonuses again.",
        )
    };
    ui.label(parent, note, 11., MUTED);
}

/// The fitting tab: one owned piece in full.
fn owned_detail(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView) {
    let l = ui.l;
    let Some(offer) = view.wear_services.get(usize::from(state.weapon)) else {
        return;
    };
    card_header(ui, parent, &offer.card);
    let note = tr(
        l,
        "Vista, tire ou tinja as peças na tela de Equipamento (tecla I); aqui elas são fabricadas, aprimoradas e reparadas.",
        "Wear, take off or dye pieces from the Equipment screen (key I); here they are made, upgraded and repaired.",
    );
    ui.label(parent, note, 11.5, MUTED);
}

/// The outfitter body for the open tab.
pub(super) fn body(
    ui: &mut Ui,
    panel: Entity,
    state: &WorkshopUi,
    (view, figure): (&CraftView, Option<Handle<Image>>),
    pending: bool,
) {
    // Top-aligned: the preview figure must not push the list down.
    let row = ui.node(
        panel,
        Node {
            column_gap: px(14),
            align_items: AlignItems::FlexStart,
            ..default()
        },
        Color::NONE,
    );
    let left = ui.col(row, 4., percent(50));
    let right = ui.col(row, 7., percent(50));
    match state.mode {
        Mode::Forge => {
            layout::list(ui, left, state, view);
            forge_detail(ui, right, state, (view, figure), pending);
        }
        Mode::Gear => {
            pieces(ui, left, state, view);
            owned_detail(ui, right, state, view);
        }
        _ => {
            pieces(ui, left, state, view);
            service_detail(ui, right, state, view, pending);
        }
    }
}
