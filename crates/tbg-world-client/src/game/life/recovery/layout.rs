//! The recovery panel's node tree: heading, the explorer's and every dinosaur's health with
//! recovery, the healing consumables with their targets, loot offers and the answer line.

use bevy::prelude::*;
use tbg_world_protocol::{LifeView, MountLife};

use super::{RecoveryButton, standing_mounts};
use crate::game::{
    GameCatalog, city,
    counter_kit::{BAD, CARD, GOLD, GOOD, INK, MUTED, PAPER, Ui},
    hunter_bag::{item_icon, item_title, tr},
    life::{bag::Remedy, lane::Answer, text},
    mount_gear::text::coat,
};

const EXPLORER: Color = Color::srgb(0.74, 0.29, 0.19);
const MOUNT: Color = Color::srgb(0.32, 0.60, 0.42);

pub(super) struct Page<'a> {
    pub stable: bool,
    pub view: Option<&'a LifeView>,
    pub remedies: &'a [Remedy],
    pub pending: bool,
    pub answer: Option<Answer>,
}

/// A health bar with its caption inside a card row.
fn bar(ui: &mut Ui, parent: Entity, share: f32, color: Color, caption: String) {
    let track = ui.node(
        parent,
        Node {
            width: px(220),
            height: px(14),
            flex_shrink: 0.,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Color::srgb(0.16, 0.12, 0.10),
    );
    ui.node(
        track,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            width: percent(share.clamp(0., 1.) * 100.),
            ..default()
        },
        color,
    );
    ui.label(track, caption, 10.5, PAPER);
}

fn body_row(ui: &mut Ui, parent: Entity) -> Entity {
    ui.node(
        parent,
        Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(5)),
            column_gap: px(10),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        CARD,
    )
}

fn cooldown(l: crate::game::i18n::Locale, seconds: u16) -> (String, Color) {
    if seconds == 0 {
        (tr(l, "Cura pronta", "Heal ready").to_owned(), GOOD)
    } else {
        (format!("{} {seconds}s", tr(l, "Cura em", "Heal in")), MUTED)
    }
}

fn explorer(ui: &mut Ui, parent: Entity, view: &LifeView) {
    let l = ui.l;
    let row = body_row(ui, parent);
    let names = ui.col(row, 1., px(170));
    ui.label(names, tr(l, "Explorador", "Explorer"), 14., GOLD);
    ui.label(
        names,
        // The wire counts lives already ended; players count from their first life.
        format!(
            "{} {}",
            tr(l, "Vida nº", "Life no."),
            view.life.saturating_add(1)
        ),
        11.,
        MUTED,
    );
    let share = f32::from(view.human_hp) / f32::from(view.human_max.max(1));
    bar(
        ui,
        row,
        share,
        EXPLORER,
        format!("{} / {}", view.human_hp, view.human_max),
    );
    let (line, color) = cooldown(l, view.human_ready_s);
    let side = ui.col(row, 1., px(190));
    ui.label(side, line, 11.5, color);
}

/// The fallen dinosaur's state: a recovery button at the stable once its time has passed.
fn fallen(ui: &mut Ui, parent: Entity, page: &Page, mount: &MountLife) {
    let l = ui.l;
    if mount.recover_in_s > 0 {
        let wait = format!(
            "{}  ·  {}",
            tr(l, "Caída", "Fallen"),
            text::clock(u32::from(mount.recover_in_s))
        );
        ui.label(parent, wait, 11.5, GOLD);
    } else if page.stable {
        let action = (!page.pending).then_some(RecoveryButton::Recover(mount.instance));
        ui.button(
            parent,
            tr(l, "Recuperar (grátis, 25%)", "Recover (free, 25%)"),
            action,
            true,
        );
    } else {
        let go = tr(
            l,
            "Recupere na Casa da Montaria",
            "Recover at the Mount Stable",
        );
        ui.label(parent, go, 11.5, GOLD);
    }
}

fn dinosaur(ui: &mut Ui, parent: Entity, page: &Page, game: &GameCatalog, mount: &MountLife) {
    let l = ui.l;
    let Some(view) = page.view else {
        return;
    };
    let row = body_row(ui, parent);
    let names = ui.col(row, 1., px(170));
    ui.label(names, coat(l, game, mount.mount_ref), 14., PAPER);
    let note = if mount.instance == view.active_mount {
        tr(l, "Selecionada", "Selected").to_owned()
    } else {
        format!("Nº {}", mount.instance)
    };
    ui.label(names, note, 11., MUTED);
    let share = f32::from(mount.hp) / f32::from(mount.max_hp.max(1));
    let caption = if mount.incapacitated {
        format!("{}  ·  0 / {}", tr(l, "Caída", "Fallen"), mount.max_hp)
    } else {
        format!("{} / {}", mount.hp, mount.max_hp)
    };
    bar(ui, row, share, MOUNT, caption);
    let side = ui.col(row, 1., px(190));
    if mount.incapacitated {
        fallen(ui, side, page, mount);
    } else {
        let (line, color) = cooldown(l, view.mount_ready_s);
        ui.label(side, line, 11.5, color);
    }
}

fn remedy(ui: &mut Ui, parent: Entity, page: &Page, game: &GameCatalog, item: &Remedy) {
    let l = ui.l;
    let row = body_row(ui, parent);
    let left = ui.row(row, 8.);
    ui.image(left, item_icon(&item.item_id), 28.);
    let names = ui.col(left, 1., Val::Auto);
    let title = format!("{}  ×{}", item_title(l, &item.item_id), item.quantity);
    ui.label(names, title, 13., PAPER);
    let whom = if item.mount {
        tr(l, "cura um dinossauro de pé", "heals a standing dinosaur")
    } else {
        tr(l, "cura o explorador", "heals the explorer")
    };
    ui.label(names, format!("+{}  ·  {whom}", item.amount), 11., MUTED);
    let buttons = ui.row(row, 5.);
    ui.cmd.entity(buttons).insert(Node {
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::FlexEnd,
        column_gap: px(5),
        row_gap: px(4),
        max_width: px(380),
        ..default()
    });
    let free = !page.pending;
    if !item.mount {
        let action = free.then_some(RecoveryButton::Consume {
            slot: item.slot,
            mount: 0,
        });
        ui.button(buttons, tr(l, "Usar em mim", "Use on me"), action, false);
        return;
    }
    let Some(view) = page.view else {
        return;
    };
    let mut any = false;
    for mount in standing_mounts(view) {
        any = true;
        let caption = format!(
            "{} {}",
            tr(l, "Usar em", "Use on"),
            coat(l, game, mount.mount_ref)
        );
        let action = free.then_some(RecoveryButton::Consume {
            slot: item.slot,
            mount: mount.instance,
        });
        ui.button(buttons, &caption, action, false);
    }
    if !any {
        let none = tr(l, "Nenhum dinossauro de pé", "No dinosaur standing");
        ui.label(buttons, none, 11.5, MUTED);
    }
}

fn loot(ui: &mut Ui, parent: Entity, page: &Page) {
    let l = ui.l;
    let Some(view) = page.view.filter(|v| !v.loot.is_empty()) else {
        return;
    };
    ui.label(
        parent,
        tr(l, "Saques de combate", "Combat loot"),
        12.,
        MUTED,
    );
    for offer in &view.loot {
        let row = body_row(ui, parent);
        let names = ui.col(row, 1., Val::Auto);
        ui.label(names, text::goods(l, &offer.goods), 13., PAPER);
        let left = format!(
            "{} {}s",
            tr(l, "Expira em", "Expires in"),
            offer.expires_in_s
        );
        ui.label(names, left, 11., MUTED);
        let action = (!page.pending).then_some(RecoveryButton::Claim(offer.loot));
        ui.button(row, tr(l, "Coletar", "Collect"), action, true);
    }
}

fn status(ui: &mut Ui, parent: Entity, view: &LifeView) {
    let l = ui.l;
    if view.record.combat_s > 0 {
        let line = format!(
            "{} {}s  ·  {}",
            tr(l, "Em combate", "In combat"),
            view.record.combat_s,
            tr(
                l,
                "a cura espera o fim do combate",
                "healing waits until combat ends"
            ),
        );
        ui.label(parent, line, 12., BAD);
    }
    if view.protected_s > 0 {
        let line = format!(
            "{} {}",
            tr(
                l,
                "Bolsa protegida de saque por",
                "Bag protected from loot for"
            ),
            text::clock(u32::from(view.protected_s))
        );
        ui.label(parent, line, 11.5, MUTED);
    }
}

fn answer(ui: &mut Ui, parent: Entity, page: &Page) {
    let l = ui.l;
    if page.pending {
        ui.label(parent, tr(l, "Aguardando…", "Waiting…"), 13., MUTED);
        return;
    }
    let line = match page.answer {
        Some(Answer::Life(result)) => text::answer(l, result),
        Some(Answer::Refused(code)) => Some((text::refusal(l, code), false)),
        None => None,
    };
    if let Some((line, good)) = line {
        ui.label(parent, line, 13., if good { GOOD } else { BAD });
    }
}

fn heading(
    ui: &mut Ui,
    panel: Entity,
    page: &Page,
    game: &GameCatalog,
    context: &city::ServiceContext,
) {
    let l = ui.l;
    let row = ui.row(panel, 10.);
    let (icon, title) = if page.stable {
        (
            "ui/map_icons/mount_stable.png",
            tr(
                l,
                "Casa da Montaria  ·  Recuperação",
                "Mount Stable  ·  Recovery",
            ),
        )
    } else {
        (
            "ui/map_icons/frontier_apothecary.png",
            tr(l, "Botica  ·  Recuperação", "Apothecary  ·  Recovery"),
        )
    };
    ui.image(row, icon, 30.);
    let names = ui.col(row, 1., Val::Auto);
    ui.label(names, title, 21., GOLD);
    let who = context.building(game).map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 12., MUTED);
}

pub(super) fn paint(
    ui: &mut Ui,
    root: Entity,
    page: &Page,
    game: &GameCatalog,
    context: &city::ServiceContext,
) {
    let l = ui.l;
    let panel = ui.node(
        root,
        Node {
            width: px(820),
            max_width: vw(94.),
            margin: UiRect::top(px(60)),
            padding: UiRect::all(px(16)),
            row_gap: px(8),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        INK,
    );
    heading(ui, panel, page, game, context);
    let Some(view) = page.view else {
        ui.label(panel, tr(l, "Consultando…", "Checking…"), 14., MUTED);
        return;
    };
    status(ui, panel, view);
    explorer(ui, panel, view);
    for mount in &view.mounts {
        dinosaur(ui, panel, page, game, mount);
    }
    ui.label(
        panel,
        tr(
            l,
            "Consumíveis de cura na bolsa",
            "Healing consumables in your bag",
        ),
        12.,
        MUTED,
    );
    if page.remedies.is_empty() {
        let none = tr(
            l,
            "Nenhum consumível de cura na bolsa. Compre ou prepare na Botica.",
            "No healing consumables in your bag. Buy or brew them at the Apothecary.",
        );
        ui.label(panel, none, 12., MUTED);
    }
    for item in page.remedies {
        remedy(ui, panel, page, game, item);
    }
    loot(ui, panel, page);
    let note = tr(
        l,
        "Nada cura sozinho: a cura usa consumíveis fora de combate, com 30 s de recarga por tipo. Um dinossauro caído volta de pé na Casa da Montaria.",
        "Nothing heals by itself: healing uses consumables out of combat, with a 30 s cooldown per kind. A fallen dinosaur stands up at the Mount Stable.",
    );
    ui.label(panel, note, 10.5, MUTED);
    answer(ui, panel, page);
}
