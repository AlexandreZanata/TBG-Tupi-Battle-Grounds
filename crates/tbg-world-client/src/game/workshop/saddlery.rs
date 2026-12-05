//! ECO05 mount artisan tabs: craft one saddle or armor piece (its slot, modifiers, durability
//! and the coats it fits), upgrade or repair an owned piece in the bag or installed on a
//! dinosaur (now and after side by side), and list the owner's gear. Every number is the
//! authority's last view; a service names the piece by its instance.
use super::{Mode, WorkshopButton, WorkshopUi, armory, layout, text};
use crate::game::{
    GameCatalog,
    counter_kit::{BAD, GOLD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, item_notes, item_title, tr},
    i18n::Locale,
    mount_gear::text as gear,
};
use bevy::prelude::*;
use tbg_world_protocol::{CraftView, GEAR_INSTALLED, GearCard, GearOffer};

fn title(l: Locale, card: &GearCard) -> String {
    let name = item_title(l, &card.item_id);
    if card.upgrade == 0 {
        name.to_owned()
    } else {
        format!("{name} +{}", card.upgrade)
    }
}

fn place(l: Locale, card: &GearCard) -> String {
    if card.place == GEAR_INSTALLED {
        format!(
            "{} {}",
            tr(l, "Instalada no dinossauro nº", "Installed on dinosaur no."),
            card.mount
        )
    } else {
        tr(l, "Na bolsa", "In your bag").to_owned()
    }
}

/// The saddle or armor recipe's product: what it is, what it adds and which coats it fits.
fn forge_detail(
    ui: &mut Ui,
    parent: Entity,
    state: &WorkshopUi,
    (view, game): (&CraftView, &GameCatalog),
    pending: bool,
) {
    let l = ui.l;
    let Some(recipe) = view
        .recipes
        .get(usize::from(state.selected()))
        .filter(|r| state.mode.lists(r, true))
    else {
        ui.label(
            parent,
            tr(l, "Escolha uma peça.", "Choose a piece."),
            13.,
            MUTED,
        );
        return;
    };
    let product = &recipe.output.item_id;
    ui.trade_image(parent, item_icon(product), 112., 4.);
    ui.label(parent, item_title(l, product), 17., GOLD);
    if let (Some(about), _) = item_notes(l, product) {
        ui.label(parent, about, 12., PAPER);
    }
    if let Some(piece) = &recipe.gear {
        let what = format!(
            "{}  ·  {}",
            gear::slot(l, piece.slot),
            gear::mods(l, piece.mods)
        );
        ui.label(parent, what, 12.5, PAPER);
        let durability = format!(
            "{} {}",
            tr(l, "Durabilidade", "Durability"),
            recipe.max_durability
        );
        ui.label(parent, durability, 12., MUTED);
        let coats: Vec<String> = piece.fits.iter().map(|o| gear::coat(l, game, *o)).collect();
        let fits = if coats.is_empty() {
            tr(
                l,
                "Ainda não serve em nenhum dinossauro.",
                "Fits no dinosaur yet.",
            )
            .to_owned()
        } else {
            format!("{}: {}", tr(l, "Serve em", "Fits"), coats.join(", "))
        };
        ui.label(parent, fits, 12., GOOD);
    }
    if let Some(why) = text::status(l, recipe.status) {
        ui.label(parent, why, 13., BAD);
    }
    ui.label(parent, tr(l, "Ingredientes", "Ingredients"), 12., MUTED);
    armory::needs(ui, parent, view, &recipe.inputs);
    let result = format!(
        "{}: 1 × {}  ·  {}",
        tr(l, "Resultado", "Result"),
        item_title(l, product),
        armory::price(l, recipe.cost)
    );
    ui.label(parent, result, 14., GOLD);
    let ready = !pending && state.limit(view) > 0 && view.wallet >= u64::from(recipe.cost);
    ui.button(
        parent,
        tr(l, "Fabricar", "Craft"),
        ready.then_some(WorkshopButton::Confirm),
        ready,
    );
    let note = tr(
        l,
        "Cada peça é única e vai para a bolsa. Equipe-a na Casa da Montaria.",
        "Each piece is unique and goes to your bag. Fit it at the Mount Stable.",
    );
    ui.label(parent, note, 11., MUTED);
}

/// The owner's pieces at this counter, installed ones first, with what the tab would do.
fn pieces(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView) {
    let l = ui.l;
    if view.gear_services.is_empty() {
        let none = tr(
            l,
            "Nenhuma sela ou armadura na bolsa ou nos seus dinossauros.",
            "No saddle or armor in your bag or on your dinosaurs.",
        );
        ui.label(parent, none, 13., MUTED);
    }
    for (i, offer) in view.gear_services.iter().enumerate() {
        let on = i == usize::from(state.weapon);
        let line = ui.line(parent, WorkshopButton::Weapon(i as u8), on);
        let left = ui.row(line, 8.);
        ui.trade_image(left, item_icon(&offer.card.item_id), 46., 2.);
        let names = ui.col(left, 2., Val::Auto);
        ui.label(names, title(l, &offer.card), 14., PAPER);
        ui.label(names, place(l, &offer.card), 11., MUTED);
        armory::wear(
            ui,
            names,
            offer.card.durability,
            offer.card.max_durability,
            90.,
        );
        let caption = match state.mode {
            Mode::Upgrade => offer.upgrade.as_ref().map_or_else(
                || tr(l, "Nível máximo", "Highest level").to_owned(),
                |q| armory::price(l, q.cost),
            ),
            Mode::Repair => offer.repair.as_ref().map_or_else(
                || tr(l, "Completa", "Full").to_owned(),
                |q| armory::price(l, q.cost),
            ),
            _ => gear::slot(l, offer.card.slot).to_owned(),
        };
        ui.label(line, caption, 12., GOLD);
    }
}

fn card_header(ui: &mut Ui, parent: Entity, card: &GearCard) {
    let l = ui.l;
    ui.trade_image(parent, item_icon(&card.item_id), 112., 4.);
    ui.label(parent, title(l, card), 17., GOLD);
    ui.label(
        parent,
        gear::origin(l, card.origin, &card.maker),
        12.,
        MUTED,
    );
    let what = format!(
        "{}  ·  {}",
        gear::slot(l, card.slot),
        gear::mods(l, card.mods)
    );
    ui.label(parent, what, 12.5, PAPER);
    ui.label(parent, place(l, card), 12., MUTED);
    armory::wear(ui, parent, card.durability, card.max_durability, 160.);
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
    let Some(offer) = view.gear_services.get(usize::from(state.weapon)) else {
        return;
    };
    card_header(ui, parent, &offer.card);
    let upgrade = state.mode == Mode::Upgrade;
    let (Some(quote), then) = (
        if upgrade {
            &offer.upgrade
        } else {
            &offer.repair
        },
        after(l, offer, upgrade),
    ) else {
        let why = if upgrade {
            format!(
                "{} (+{})",
                tr(
                    l,
                    "Nível máximo desta oficina",
                    "This workshop's highest level"
                ),
                view.max_upgrade
            )
        } else {
            tr(
                l,
                "Durabilidade completa: nada a reparar.",
                "Full durability: nothing to repair.",
            )
            .to_owned()
        };
        ui.label(parent, why, 13., MUTED);
        return;
    };
    ui.label(parent, then, 14., GOOD);
    armory::quote_body(ui, parent, view, quote);
    let ready = !pending && state.service(view).is_some();
    let caption = if upgrade {
        tr(l, "Aprimorar", "Upgrade")
    } else {
        tr(l, "Reparar", "Repair")
    };
    ui.button(
        parent,
        caption,
        ready.then_some(WorkshopButton::Confirm),
        ready,
    );
    let note = if upgrade {
        tr(
            l,
            "A peça mantém identidade, dono e desgaste; só os bônus aumentam. Instalada, vale na hora.",
            "The piece keeps its identity, owner and wear; only its bonuses rise. Installed, it counts at once.",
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

fn after(l: Locale, offer: &GearOffer, upgrade: bool) -> String {
    let card = &offer.card;
    match (upgrade, offer.upgraded) {
        (true, Some(mods)) => format!(
            "+{} → +{}  ·  {}",
            card.upgrade,
            card.upgrade + 1,
            gear::mods(l, mods)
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

/// The Equipment tab: one owned piece in full.
fn owned_detail(ui: &mut Ui, parent: Entity, state: &WorkshopUi, view: &CraftView) {
    let l = ui.l;
    let Some(offer) = view.gear_services.get(usize::from(state.weapon)) else {
        return;
    };
    card_header(ui, parent, &offer.card);
    let note = tr(
        l,
        "Equipe ou remova as peças na Casa da Montaria; aqui elas são fabricadas, aprimoradas e reparadas.",
        "Fit or remove pieces at the Mount Stable; here they are made, upgraded and repaired.",
    );
    ui.label(parent, note, 11.5, MUTED);
}

/// The mount artisan body for the open tab.
pub(super) fn body(
    ui: &mut Ui,
    panel: Entity,
    state: &WorkshopUi,
    (view, game): (&CraftView, &GameCatalog),
    pending: bool,
) {
    let row = ui.row(panel, 14.);
    let left = ui.col(row, 4., percent(50));
    let right = ui.col(row, 7., percent(50));
    match state.mode {
        Mode::Forge => {
            layout::list(ui, left, state, view);
            forge_detail(ui, right, state, (view, game), pending);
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
