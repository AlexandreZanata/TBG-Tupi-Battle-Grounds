//! Paint the journal frame (`ADR-0067` §7): header with the campaign state, the four tabs, the
//! quest list grouped by chapter, state or period, and the detail or trust pane beside it.

use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_protocol::ChronicleCampaign;

use super::{
    JournalButton, detail,
    model::{self, Heading, Row, Tab},
    trust,
};
use crate::{
    frontier_ui as theme,
    game::{
        GameCatalog,
        chronicles::{
            catalog::{self, catalog},
            npcs::NpcDirectory,
            state::{Chronicles, QuestState},
        },
        counter_kit::{self, GOLD, GOOD, INK, MUTED, PAPER, Ui},
        hunter_bag::tr,
        i18n::Locale,
    },
};

/// Everything a pane reads while painting.
pub(super) struct Context<'a> {
    pub journal: &'a Chronicles,
    pub npcs: &'a NpcDirectory,
    pub game: &'a GameCatalog,
    /// UNIX seconds, from the startup anchor.
    pub now: u64,
    pub refused: Option<&'static str>,
    /// The journal key's label, e.g. `T`.
    pub key: &'static str,
}

pub(super) fn spawn_root(commands: &mut Commands) -> Entity {
    commands
        .spawn((
            crate::game::map::GameplayHud,
            GlobalZIndex(46),
            bevy::ui::FocusPolicy::Pass,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .id()
}

fn campaign_line(l: Locale, campaign: ChronicleCampaign) -> &'static str {
    match campaign {
        ChronicleCampaign::Optional => tr(
            l,
            "A campanha espera por você com Aruan, na Cidade dos Iniciantes.",
            "The campaign awaits you with Aruan, in Beginners City.",
        ),
        ChronicleCampaign::Pending | ChronicleCampaign::Started => tr(
            l,
            "Registro das suas jornadas pela fronteira.",
            "A record of your journeys across the frontier.",
        ),
    }
}

fn header(ui: &mut Ui, panel: Entity, journal: &Chronicles, key: &str) {
    let l = ui.l;
    let header = ui.header(panel);
    let names = ui.col(header, 2., Val::Auto);
    ui.title(
        names,
        tr(l, "Crônicas da Fronteira", "Chronicles of the Frontier"),
    );
    ui.label(names, campaign_line(l, journal.campaign), 13., MUTED);
    let close = format!("{}  [{key} / Esc]", tr(l, "Fechar", "Close"));
    ui.button(header, &close, Some(JournalButton::Close), false);
}

fn tab_caption(l: Locale, tab: Tab) -> &'static str {
    match tab {
        Tab::Campaign => tr(l, "Campanha", "Campaign"),
        Tab::Quests => tr(l, "Missões", "Quests"),
        Tab::Contracts => tr(l, "Contratos", "Contracts"),
        Tab::Trust => tr(l, "Confiança e títulos", "Trust & titles"),
    }
}

fn tabs(ui: &mut Ui, panel: Entity, active: Tab) {
    let row = ui.row(panel, 6.);
    for tab in Tab::ALL {
        ui.button(
            row,
            tab_caption(ui.l, tab),
            Some(JournalButton::Tab(tab)),
            tab == active,
        );
    }
    ui.label(row, "  [Tab]  [↑ ↓]", 12., MUTED);
}

fn heading_text(l: Locale, heading: Heading) -> String {
    match heading {
        Heading::Chapter(i) => catalog()
            .meta
            .chapters
            .get(i)
            .map_or_else(String::new, |c| catalog::tr(l, &c.title).to_owned()),
        Heading::Ready => tr(l, "Prontas para concluir", "Ready to complete").into(),
        Heading::Active => tr(l, "Em andamento", "In progress").into(),
        Heading::Offered => tr(l, "Disponíveis", "Available").into(),
        Heading::Done => tr(l, "Concluídas", "Completed").into(),
        Heading::Daily => tr(l, "Contratos diários", "Daily contracts").into(),
        Heading::Weekly => tr(l, "Contratos semanais", "Weekly contracts").into(),
    }
}

/// The state glyph and tint of a list line.
pub(super) fn state_mark(state: QuestState) -> (&'static str, Color) {
    match state {
        QuestState::Locked => ("·", MUTED),
        QuestState::Offered { .. } => ("!", theme::GOLD_BRIGHT),
        QuestState::Active => ("♦", PAPER),
        QuestState::Ready => ("?", GOOD),
        QuestState::Done => ("√", MUTED),
    }
}

fn list(ui: &mut Ui, parent: Entity, ctx: &Context, rows: &[Row], selected: Option<usize>) {
    let l = ui.l;
    if rows.is_empty() {
        ui.label(
            parent,
            tr(l, "Nada por aqui ainda.", "Nothing here yet."),
            14.,
            MUTED,
        );
        return;
    }
    for row in rows {
        match *row {
            Row::Heading(h) => {
                ui.label(parent, heading_text(l, h), 13., GOLD);
                if let Heading::Chapter(i) = h
                    && let Some(chapter) = catalog().meta.chapters.get(i)
                {
                    ui.label(parent, catalog::tr(l, &chapter.summary), 11.5, MUTED);
                }
            }
            Row::Hidden(count) => ui.label(
                parent,
                format!(
                    "· {count} {}",
                    tr(l, "missões por revelar", "quests to reveal")
                ),
                12.5,
                MUTED,
            ),
            Row::Quest(index) => {
                let Some(quest) = catalog().quests.get(index) else {
                    continue;
                };
                let state = ctx.journal.state(&quest.id);
                let line = ui.line(parent, JournalButton::Quest(index), selected == Some(index));
                let (mark, tint) = state_mark(state);
                let tracked = ctx.journal.tracked.as_deref() == Some(quest.id.as_str());
                let title = if state == QuestState::Locked {
                    tr(l, "Ainda não revelada", "Not revealed yet").to_owned()
                } else {
                    catalog::tr(l, &quest.title).to_owned()
                };
                let left = ui.row(line, 8.);
                ui.label(left, mark, 15., tint);
                ui.label(
                    left,
                    title,
                    14.,
                    if state == QuestState::Locked {
                        MUTED
                    } else {
                        PAPER
                    },
                );
                if tracked {
                    ui.label(
                        line,
                        tr(l, "Rastreando", "Tracking"),
                        11.5,
                        theme::GOLD_BRIGHT,
                    );
                }
            }
        }
    }
}

fn column(ui: &mut Ui, parent: Entity, width: Val, grow: f32) -> Entity {
    let node = Node {
        width,
        height: percent(100),
        min_height: px(0),
        min_width: px(0),
        flex_grow: grow,
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(px(10)),
        border: UiRect::all(px(1)),
        ..default()
    };
    ui.node(parent, node, theme::CARD)
}

pub(super) fn paint(ui: &mut Ui, root: Entity, ctx: &Context, tab: Tab, selected: Option<usize>) {
    let panel = ui
        .cmd
        .spawn((
            Node {
                width: px(1040),
                max_width: vw(94.),
                height: px(680),
                max_height: vh(86.),
                padding: UiRect::all(px(18.)),
                row_gap: px(12.),
                border: UiRect::all(px(1.)),
                border_radius: theme::radius(),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(theme::BRONZE),
            RelativeCursorPosition::default(),
            ChildOf(root),
        ))
        .id();
    header(ui, panel, ctx.journal, ctx.key);
    tabs(ui, panel, tab);
    let body = ui.node(
        panel,
        Node {
            width: percent(100),
            flex_grow: 1.,
            min_height: px(0),
            column_gap: px(12),
            ..default()
        },
        Color::NONE,
    );
    if !tab.lists() {
        let pane = column(ui, body, percent(100), 1.);
        let inner = counter_kit::dialog_body(ui.cmd, root, pane);
        trust::paint(ui, inner, ctx);
        return;
    }
    let rows = model::rows(catalog(), ctx.journal, tab);
    let left = column(ui, body, px(370), 0.);
    let inner = counter_kit::dialog_body(ui.cmd, root, left);
    if tab == Tab::Contracts {
        trust::periods(ui, inner, ctx);
    }
    list(ui, inner, ctx, &rows, selected);
    let right = column(ui, body, Val::Auto, 1.);
    let pane = counter_kit::dialog_body(ui.cmd, right, right);
    match selected.and_then(|i| catalog().quests.get(i)) {
        Some(quest) => detail::paint(ui, pane, ctx, quest),
        None => ui.label(
            pane,
            tr(ui.l, "Escolha uma missão.", "Pick a quest."),
            14.,
            MUTED,
        ),
    }
}
