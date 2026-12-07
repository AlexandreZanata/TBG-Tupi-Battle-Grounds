//! The wanted board's node tree: heading, one row per bandit (name, notoriety, time left,
//! region last seen, online dot) and the page controls.

use bevy::prelude::*;
use tbg_world_core::{RegionId, Reputation};
use tbg_world_protocol::{WantedRow, WantedView};

use super::WantedButton;
use crate::game::{
    GameCatalog, city,
    counter_kit::{BAD, CARD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::tr,
    i18n::{self, Locale},
    life::{lane::Answer, standing, text},
};

/// Column widths: name, notoriety, time left, region, online.
const COLUMNS: [f32; 5] = [190., 160., 90., 170., 70.];

pub(super) struct Board<'a> {
    pub view: Option<&'a WantedView>,
    pub pending: bool,
    pub refused: Option<Answer>,
    pub palette: tbg_world_protocol::NameplatePalette,
}

fn region(l: Locale, game: &GameCatalog, id: u16) -> String {
    RegionId::new(u64::from(id))
        .and_then(|id| game.0.region_by_id(id))
        .map_or_else(
            || tr(l, "Desconhecida", "Unknown").to_owned(),
            |r| i18n::region_name(l, r).to_owned(),
        )
}

fn cells(ui: &mut Ui, parent: Entity, values: [(String, Color); 5], heading: bool) {
    let row = ui.node(
        parent,
        Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(5)),
            border: UiRect::all(px(if heading { 0. } else { 1. })),
            align_items: AlignItems::Center,
            ..default()
        },
        if heading { Color::NONE } else { CARD },
    );
    for ((value, color), width) in values.into_iter().zip(COLUMNS) {
        let cell = ui.col(row, 0., px(width));
        ui.label(cell, value, if heading { 11. } else { 13. }, color);
    }
}

fn bandit(
    ui: &mut Ui,
    parent: Entity,
    game: &GameCatalog,
    palette: &tbg_world_protocol::NameplatePalette,
    row: &WantedRow,
) {
    let l = ui.l;
    let (title, status_color) = if row.notoriety == 0 {
        (
            text::reputation(l, Reputation::Fugitive).to_owned(),
            standing::tint_with(palette, Reputation::Fugitive),
        )
    } else {
        (
            text::notoriety(l, row.notoriety)
                .unwrap_or_default()
                .to_owned(),
            standing::tint_with(palette, Reputation::Bandit),
        )
    };
    let (dot, dot_color) = if row.online {
        (format!("● {}", tr(l, "Sim", "Yes")), GOOD)
    } else {
        (format!("○ {}", tr(l, "Não", "No")), MUTED)
    };
    cells(
        ui,
        parent,
        [
            (row.name.clone(), status_color),
            (title, status_color),
            (text::clock(row.remaining_s), PAPER),
            (region(l, game, row.last_region), MUTED),
            (dot, dot_color),
        ],
        false,
    );
}

fn pages(ui: &mut Ui, parent: Entity, board: &Board, view: &WantedView) {
    let l = ui.l;
    let line = ui.row(parent, 8.);
    let free = !board.pending;
    let previous = (free && view.page > 0).then(|| WantedButton::Page(view.page - 1));
    ui.button(line, tr(l, "‹ Anterior", "‹ Previous"), previous, false);
    let of = format!(
        "{} {} {} {}",
        tr(l, "Página", "Page"),
        u16::from(view.page) + 1,
        tr(l, "de", "of"),
        view.pages.max(1)
    );
    ui.label(line, of, 12., MUTED);
    let next = view.page.checked_add(1).filter(|p| free && *p < view.pages);
    ui.button(
        line,
        tr(l, "Próxima ›", "Next ›"),
        next.map(WantedButton::Page),
        false,
    );
}

fn heading(ui: &mut Ui, panel: Entity, game: &GameCatalog, context: &city::ServiceContext) {
    let l = ui.l;
    let header = ui.header(panel);
    let row = ui.row(header, 10.);
    ui.image(row, "ui/map_icons/explorer_lodge.png", 30.);
    let names = ui.col(row, 1., Val::Auto);
    ui.title(names, tr(l, "Mural de Procurados", "Wanted Board"));
    let who = context.building(game).map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 13., MUTED);
    ui.close(header);
}

pub(super) fn paint(
    ui: &mut Ui,
    root: Entity,
    board: &Board,
    game: &GameCatalog,
    context: &city::ServiceContext,
) {
    let l = ui.l;
    let panel = crate::game::counter_kit::dialog(ui.cmd, root, 780., 68.);
    heading(ui, panel, game, context);
    let panel = crate::game::counter_kit::dialog_body(ui.cmd, root, panel);
    let about = tr(
        l,
        "Foragidos e bandidos da fronteira por notoriedade. O mural mostra a última região vista, nunca a posição.",
        "Frontier fugitives and bandits by notoriety. The board shows the region last seen, never a position.",
    );
    ui.label(panel, about, 12., MUTED);
    if let Some(Answer::Refused(code)) = board.refused {
        ui.label(panel, text::refusal(l, code), 13., BAD);
    }
    let Some(view) = board.view else {
        if board.pending || board.refused.is_none() {
            let reading = tr(l, "Consultando o mural…", "Reading the board…");
            ui.label(panel, reading, 14., MUTED);
        } else {
            // Nothing to page yet: a refused first page is asked again by hand, never in a loop.
            let retry = tr(l, "Tentar de novo", "Try again");
            ui.button(panel, retry, Some(WantedButton::Page(0)), false);
        }
        return;
    };
    let titles = [
        tr(l, "Nome", "Name"),
        tr(l, "Notoriedade", "Notoriety"),
        tr(l, "Tempo restante", "Time left"),
        tr(l, "Visto em", "Last seen in"),
        tr(l, "Online", "Online"),
    ]
    .map(|t| (t.to_owned(), MUTED));
    cells(ui, panel, titles, true);
    if view.rows.is_empty() {
        let none = tr(
            l,
            "Nenhum foragido ou bandido procurado no momento.",
            "No fugitives or bandits are wanted right now.",
        );
        ui.label(panel, none, 13., PAPER);
    }
    for row in &view.rows {
        bandit(ui, panel, game, &board.palette, row);
    }
    pages(ui, panel, board, view);
}
