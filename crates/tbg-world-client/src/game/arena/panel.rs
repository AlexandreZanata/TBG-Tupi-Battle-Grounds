//! The Ancestral Arena counter (`ADR-0070`) at the Arena Master and the Duel Organizer:
//! standing and record, enter/leave, the invite switch, challenges each way, the explorers
//! that may be challenged and the bouts on the field. Paints one authoritative view.

use bevy::prelude::*;
use tbg_world_protocol::ArenaView;

use super::{ArenaButton, text};
use crate::game::{
    GameCatalog, city,
    counter_kit::{self, BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::tr,
};

/// Explorers listed as challengeable on the panel; the rest scroll off the authority's list.
const SHOWN_DUELISTS: usize = 12;

pub(super) fn paint(
    ui: &mut Ui,
    root: Entity,
    view: Option<&ArenaView>,
    game: &GameCatalog,
    context: &city::ServiceContext,
) {
    let l = ui.l;
    let panel = counter_kit::dialog(ui.cmd, root, 760., 68.);
    let header = ui.header(panel);
    let hrow = ui.row(header, 10.);
    ui.image(hrow, "ui/map_icons/training_ground.png", 30.);
    let names = ui.col(hrow, 1., Val::Auto);
    ui.title(names, tr(l, "Arena dos Ancestrais", "Ancestral Arena"));
    let who = context.building(game).map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 13., MUTED);
    ui.close(header);

    let body = counter_kit::dialog_body(ui.cmd, root, panel);
    ui.label(
        body,
        tr(
            l,
            "Na areia não há crime nem perdas: itens, moedas, montarias, experiência e genética ficam intactos. Quem cai volta à preparação. Fugitivos não lutam e crimes anteriores continuam valendo.",
            "On the sand there is no crime and nothing is lost: items, coins, mounts, experience and genetics stay intact. A fallen fighter returns to preparation. Fugitives cannot fight and earlier crimes still stand.",
        ),
        12.,
        MUTED,
    );
    let Some(view) = view else {
        ui.label(
            body,
            tr(l, "Consultando a arena…", "Asking the arena…"),
            14.,
            MUTED,
        );
        ui.button(
            body,
            tr(l, "Atualizar", "Refresh"),
            Some(ArenaButton::Refresh),
            false,
        );
        return;
    };
    if let Some((msg, good)) = text::result(l, view.result) {
        ui.label(body, msg, 13., if good { GOOD } else { BAD });
    }
    standing(ui, body, view);
    challenges(ui, body, view);
    duelists(ui, body, view);
    bouts(ui, body, view);
}

/// A full-width row that is not itself a button, so the buttons inside it are unambiguous.
fn card(ui: &mut Ui, parent: Entity, own: bool) -> Entity {
    let node = Node {
        width: percent(100),
        padding: UiRect::axes(px(8), px(4)),
        column_gap: px(8),
        border: UiRect::all(px(1)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    };
    let id = ui.node(parent, node, CARD);
    if own {
        ui.cmd.entity(id).insert(BorderColor::all(GOLD));
    }
    id
}

fn standing(ui: &mut Ui, body: Entity, view: &ArenaView) {
    let l = ui.l;
    ui.label(body, text::standing(l, view), 15., GOLD);
    ui.label(body, text::record(l, view), 12.5, PAPER);
    let actions = ui.row(body, 8.);
    if view.entrant {
        ui.button(
            actions,
            tr(l, "Sair da areia", "Leave the sand"),
            Some(ArenaButton::Leave),
            false,
        );
    } else {
        let free = view.cooldown_seconds == 0;
        ui.button(
            actions,
            tr(l, "Combate livre", "Free combat"),
            free.then_some(ArenaButton::Enter),
            false,
        );
    }
    let (caption, next) = if view.invites_off {
        (tr(l, "Desafios: recusando", "Challenges: refusing"), true)
    } else {
        (tr(l, "Desafios: aceitando", "Challenges: accepting"), false)
    };
    ui.button(
        actions,
        caption,
        Some(ArenaButton::Invites(next)),
        !view.invites_off,
    );
    ui.button(
        actions,
        tr(l, "Atualizar", "Refresh"),
        Some(ArenaButton::Refresh),
        false,
    );
    ui.label(
        body,
        format!(
            "{} {}",
            tr(l, "Lutadores no combate livre:", "Free-combat fighters:"),
            view.free_fighters
        ),
        12.,
        MUTED,
    );
}

fn challenges(ui: &mut Ui, body: Entity, view: &ArenaView) {
    let l = ui.l;
    if view.incoming.is_empty() && view.outgoing.is_empty() {
        return;
    }
    ui.label(body, tr(l, "Desafios", "Challenges"), 14., PAPER);
    for row in &view.incoming {
        let line = card(ui, body, false);
        ui.label(
            line,
            format!(
                "{}  ·  {}  ·  {}",
                row.name,
                text::kind(l, row.group),
                text::clock(row.seconds_left)
            ),
            13.,
            PAPER,
        );
        let buttons = ui.row(line, 6.);
        ui.button(
            buttons,
            tr(l, "Aceitar", "Accept"),
            Some(ArenaButton::Accept(row.invite)),
            true,
        );
        ui.button(
            buttons,
            tr(l, "Recusar", "Decline"),
            Some(ArenaButton::Dismiss(row.invite)),
            false,
        );
    }
    for row in &view.outgoing {
        let line = card(ui, body, false);
        ui.label(
            line,
            format!(
                "{} {}  ·  {}  ·  {}",
                tr(l, "Aguardando", "Waiting for"),
                row.name,
                text::kind(l, row.group),
                text::clock(row.seconds_left)
            ),
            13.,
            MUTED,
        );
        ui.button(
            line,
            tr(l, "Retirar", "Withdraw"),
            Some(ArenaButton::Dismiss(row.invite)),
            false,
        );
    }
}

fn duelists(ui: &mut Ui, body: Entity, view: &ArenaView) {
    let l = ui.l;
    ui.label(body, tr(l, "Desafiar", "Challenge"), 14., PAPER);
    if view.duelists.is_empty() {
        ui.label(
            body,
            tr(
                l,
                "Nenhum explorador disponível na preparação agora.",
                "No explorer is free in the preparation grounds right now.",
            ),
            12.,
            MUTED,
        );
        return;
    }
    let busy = view.bout.is_some() || view.cooldown_seconds > 0;
    for row in view.duelists.iter().take(SHOWN_DUELISTS) {
        let line = card(ui, body, false);
        ui.label(line, row.name.clone(), 13., PAPER);
        let buttons = ui.row(line, 6.);
        let challenge = |group| ArenaButton::Challenge {
            character_id: row.character_id,
            group,
        };
        ui.button(
            buttons,
            text::kind(l, false),
            (!busy).then(|| challenge(false)),
            false,
        );
        ui.button(
            buttons,
            text::kind(l, true),
            (!busy).then(|| challenge(true)),
            false,
        );
    }
}

fn bouts(ui: &mut Ui, body: Entity, view: &ArenaView) {
    let l = ui.l;
    if view.bouts.is_empty() {
        return;
    }
    ui.label(body, tr(l, "Na areia", "On the sand"), 14., PAPER);
    for bout in &view.bouts {
        let line = card(ui, body, view.bout.is_some_and(|b| b.0 == bout.bout));
        ui.label(line, text::sides(bout), 13., PAPER);
        let state = if bout.live {
            format!(
                "{} · {}",
                text::kind(l, bout.group),
                text::clock(bout.seconds_left)
            )
        } else {
            format!(
                "{} {}",
                tr(l, "Gongo em", "Gong in"),
                text::clock(bout.seconds_left)
            )
        };
        ui.label(line, state, 12., if bout.live { GOOD } else { GOLD });
    }
}
