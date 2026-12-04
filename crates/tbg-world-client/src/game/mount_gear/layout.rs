//! The gear panel's node tree, rebuilt from the last confirmed view: dinosaur chips, the five
//! slots around the chosen dinosaur's portrait, its stats now and with the chosen piece, and
//! the bag's pieces with their fit.
use super::{GearButton, GearUi, compare, text};
use crate::game::{
    GameCatalog, GameFrame, city,
    counter_kit::{BAD, CARD, GOLD, GOOD, INK, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, item_title, tr},
    i18n::{Locale, UiFont},
};
use bevy::prelude::*;
use tbg_world_core::genetics::EffectiveStats;
use tbg_world_protocol::{GearCard, GearView, MountLoadout};

/// Slots drawn left of the portrait, then right of it.
const LEFT: [u8; 3] = [1, 2, 3];
const RIGHT: [u8; 2] = [0, 4];

fn title(l: Locale, card: &GearCard) -> String {
    let name = item_title(l, &card.item_id);
    if card.upgrade == 0 {
        name.to_owned()
    } else {
        format!("{name} +{}", card.upgrade)
    }
}

/// A durability bar: green, amber when worn, red and labelled when broken.
fn wear(ui: &mut Ui, parent: Entity, durability: u16, max: u16) {
    let track = ui.node(
        parent,
        Node {
            width: percent(100),
            height: px(5),
            ..default()
        },
        CARD,
    );
    let share = f32::from(durability) / f32::from(max.max(1));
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
    let caption = if durability == 0 {
        format!(
            "{}  ·  0/{max}",
            tr(ui.l, "Quebrada: sem bônus", "Broken: no bonus")
        )
    } else {
        format!("{durability}/{max}")
    };
    ui.label(
        parent,
        caption,
        10.5,
        if durability == 0 { BAD } else { MUTED },
    );
}

fn slot_card(ui: &mut Ui, parent: Entity, mount: &MountLoadout, slot: u8, pending: bool) {
    let l = ui.l;
    let card = ui.node(
        parent,
        Node {
            width: px(132),
            min_height: px(92),
            padding: UiRect::all(px(6)),
            row_gap: px(3),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        CARD,
    );
    ui.label(card, text::slot(l, slot), 11., GOLD);
    let Some(piece) = mount.pieces.iter().find(|p| p.slot == slot) else {
        let empty = if matches!(slot, 0 | 2) {
            tr(l, "Vazio", "Empty")
        } else {
            tr(l, "Sem peça ajustada ainda", "No fitted piece yet")
        };
        ui.label(card, empty, 11., MUTED);
        return;
    };
    let row = ui.row(card, 4.);
    ui.image(row, item_icon(&piece.item_id), 26.);
    ui.label(row, title(l, piece), 11.5, PAPER);
    wear(ui, card, piece.durability, piece.max_durability);
    let action = (!pending).then_some(GearButton::Unequip(slot));
    ui.button(card, tr(l, "Remover", "Remove"), action, false);
}

fn portrait(ui: &mut Ui, parent: Entity, game: &GameCatalog, mount: &MountLoadout) {
    let l = ui.l;
    let col = ui.col(parent, 4., px(150));
    if let Some(path) = text::portrait(game, mount.mount_ref) {
        ui.image(col, path, 140.);
    }
    ui.label(col, text::coat(l, game, mount.mount_ref), 14., GOLD);
    ui.label(col, format!("Nº {}", mount.instance), 11., MUTED);
}

fn stats(
    ui: &mut Ui,
    parent: Entity,
    (natural, now, after): (EffectiveStats, EffectiveStats, Option<EffectiveStats>),
) {
    let l = ui.l;
    let card = ui.node(
        parent,
        Node {
            width: percent(100),
            padding: UiRect::all(px(8)),
            row_gap: px(4),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        CARD,
    );
    let heading = if after.is_some() {
        tr(
            l,
            "Genética  ·  Agora  ·  Com a peça",
            "Genes  ·  Now  ·  With the piece",
        )
    } else {
        tr(
            l,
            "Genética  ·  Com os equipamentos",
            "Genes  ·  With the gear",
        )
    };
    ui.label(card, heading, 11., MUTED);
    let base = text::rows(l, natural);
    let current = text::rows(l, now);
    let next = after.map(|a| text::rows(l, a));
    for (index, (name, value)) in base.iter().enumerate() {
        let row = ui.row(card, 8.);
        ui.label(row, format!("{name}: {value}"), 12.5, MUTED);
        ui.label(row, format!("→ {}", current[index].1), 12.5, PAPER);
        if let Some(next) = &next {
            let better = compare_value(index, now, after.unwrap_or(now));
            let color = match better {
                std::cmp::Ordering::Greater => GOOD,
                std::cmp::Ordering::Less => BAD,
                std::cmp::Ordering::Equal => MUTED,
            };
            ui.label(row, format!("→ {}", next[index].1), 12.5, color);
        }
    }
}

/// Whether row `index` rises (Greater) or falls with the piece.
fn compare_value(index: usize, now: EffectiveStats, after: EffectiveStats) -> std::cmp::Ordering {
    match index {
        0 => after.max_hp.cmp(&now.max_hp),
        1 => after.damage.cmp(&now.damage),
        2 => after.defense.cmp(&now.defense),
        _ => after.step_cm.cmp(&now.step_cm),
    }
}

fn bag(ui: &mut Ui, parent: Entity, state: &GearUi, view: &GearView) {
    let l = ui.l;
    ui.label(parent, tr(l, "Na bolsa", "In your bag"), 12., MUTED);
    if view.bag.is_empty() {
        let none = tr(
            l,
            "Nenhuma sela ou armadura na bolsa. O Artesão de Montarias fabrica as peças.",
            "No saddle or armor in your bag. The Mount Artisan makes them.",
        );
        ui.label(parent, none, 12., MUTED);
    }
    for (i, card) in view.bag.iter().enumerate() {
        let on = state.piece == Some(card.instance);
        let line = ui.line(parent, GearButton::Piece(i as u8), on);
        let left = ui.row(line, 6.);
        ui.image(left, item_icon(&card.item_id), 28.);
        let names = ui.col(left, 1., Val::Auto);
        ui.label(names, title(l, card), 12.5, PAPER);
        let what = format!(
            "{}  ·  {}",
            text::slot(l, card.slot),
            text::mods(l, card.mods)
        );
        ui.label(names, what, 10.5, MUTED);
        let fits = state.fits(card);
        let fit = if fits {
            tr(l, "Serve", "Fits")
        } else {
            tr(l, "Não serve", "Does not fit")
        };
        ui.label(line, fit, 11., if fits { GOOD } else { BAD });
    }
}

pub(super) fn paint(
    cmd: &mut Commands,
    root: Entity,
    state: &GearUi,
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
    let panel = ui.node(
        root,
        Node {
            width: px(900),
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
    let heading = ui.row(panel, 10.);
    ui.image(heading, "ui/map_icons/mount_stable.png", 30.);
    let names = ui.col(heading, 1., Val::Auto);
    ui.label(
        names,
        tr(
            l,
            "Casa da Montaria  ·  Equipamentos",
            "Mount Stable  ·  Gear",
        ),
        21.,
        GOLD,
    );
    let who = context.building(game).map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 12., MUTED);
    let Some(view) = frame.gear.as_deref() else {
        ui.label(
            panel,
            tr(l, "Consultando o tratador…", "Asking the stable keeper…"),
            14.,
            MUTED,
        );
        return;
    };
    if view.mounts.is_empty() {
        let none = tr(
            l,
            "Você ainda não tem dinossauros.",
            "You have no dinosaurs yet.",
        );
        ui.label(panel, none, 14., MUTED);
        return;
    }
    let chips = ui.row(panel, 6.);
    for (i, m) in view.mounts.iter().enumerate() {
        let name = text::coat(l, game, m.mount_ref);
        let on = i == usize::from(state.mount);
        ui.button(chips, &name, Some(GearButton::Mount(i as u8)), on);
    }
    let Some(mount) = state.loadout(view) else {
        return;
    };
    let pending = state.pending.is_some();
    let body = ui.row(panel, 14.);
    ui.cmd.entity(body).insert(Node {
        align_items: AlignItems::FlexStart,
        column_gap: px(14),
        ..default()
    });
    // The five slots around the dinosaur's portrait.
    let around = ui.row(body, 8.);
    let left = ui.col(around, 6., Val::Auto);
    for slot in LEFT {
        slot_card(&mut ui, left, mount, slot, pending);
    }
    portrait(&mut ui, around, game, mount);
    let right = ui.col(around, 6., Val::Auto);
    for slot in RIGHT {
        slot_card(&mut ui, right, mount, slot, pending);
    }
    let side = ui.col(body, 7., px(330));
    let chosen = state.chosen(view).filter(|card| state.fits(card));
    let (now, after) = compare(mount, chosen);
    let base = compare(
        &MountLoadout {
            pieces: Vec::new(),
            ..mount.clone()
        },
        None,
    )
    .0;
    stats(&mut ui, side, (base, now, after));
    bag(&mut ui, side, state, view);
    let ready = !pending && chosen.is_some();
    ui.button(
        side,
        tr(l, "Equipar", "Equip"),
        ready.then_some(GearButton::Equip),
        ready,
    );
    let note = tr(
        l,
        "Só a pé: desmonte para trocar a sela ou a armadura do dinossauro que você monta. Equipar não cura.",
        "On foot only: dismount to change the saddle or armor of the dinosaur you ride. Equipping never heals.",
    );
    ui.label(side, note, 10.5, MUTED);
    if pending {
        ui.label(
            panel,
            tr(
                l,
                "Aguardando o tratador…",
                "Waiting for the stable keeper…",
            ),
            13.,
            MUTED,
        );
    } else if let Some((line, good)) = text::outcome(l, Some(view.result), state.refused) {
        ui.label(panel, line, 13., if good { GOOD } else { BAD });
    }
}
