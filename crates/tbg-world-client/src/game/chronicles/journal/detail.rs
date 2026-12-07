//! The detail of one quest (`ADR-0067` §7, C-J01): title, category, summary, giver, region,
//! difficulty, risk, objectives with the server's counts, rewards, trust and the actions it allows.
//! Counts come from the view; the client never decides that an objective is met.

use bevy::prelude::*;

use super::{
    JournalButton,
    model::{self, DetailActions},
    view::{Context, state_mark},
};
use crate::{
    frontier_ui as theme,
    game::{
        chronicles::{
            catalog::{self, Quest, catalog, text},
            clock,
            state::{QuestState, query},
        },
        counter_kit::{BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui},
        hunter_bag::{item_title, tr},
        i18n::{self, Locale},
    },
};

fn state_text(l: Locale, state: QuestState) -> &'static str {
    match state {
        QuestState::Locked => tr(l, "Bloqueada", "Locked"),
        QuestState::Offered { .. } => tr(l, "Disponível", "Available"),
        QuestState::Active => tr(l, "Em andamento", "In progress"),
        QuestState::Ready => tr(l, "Pronta para concluir", "Ready to complete"),
        QuestState::Done => tr(l, "Concluída", "Completed"),
    }
}

fn facts(ui: &mut Ui, parent: Entity, ctx: &Context, quest: &Quest, state: QuestState) {
    let l = ui.l;
    let mut lines: Vec<(String, Color)> = Vec::new();
    if let Some(npc) = quest.giver.as_deref().and_then(|id| ctx.npcs.get(id)) {
        lines.push((
            format!("{}: {}", tr(l, "Quem pede", "Given by"), npc.name),
            PAPER,
        ));
    }
    if let Some(npc) = quest
        .turn_in
        .as_deref()
        .filter(|t| quest.giver.as_deref() != Some(*t))
        .and_then(|id| ctx.npcs.get(id))
    {
        lines.push((
            format!("{}: {}", tr(l, "Entregar a", "Turn in to"), npc.name),
            PAPER,
        ));
    }
    if let Some(region) = quest.region.as_deref().and_then(|k| ctx.game.0.region(k)) {
        lines.push((
            format!(
                "{}: {}",
                tr(l, "Região", "Region"),
                i18n::region_name(l, region)
            ),
            PAPER,
        ));
    }
    let mut level = format!(
        "{}: {}",
        tr(l, "Dificuldade", "Difficulty"),
        text::difficulty(l, &quest.difficulty)
    );
    if let Some(n) = quest.recommended_level {
        level.push_str(&format!(
            "  ·  {} {n}",
            tr(l, "Nível sugerido", "Suggested level")
        ));
    }
    lines.push((level, PAPER));
    let (risk, notice) = text::risk(l, &quest.risk);
    let tint = if text::risky(&quest.risk) { BAD } else { MUTED };
    lines.push((
        format!("{}: {risk}  —  {notice}", tr(l, "Risco", "Risk")),
        tint,
    ));
    let mut status = state_text(l, state).to_owned();
    if let QuestState::Offered { expires_unix } = state
        && let Some(left) = clock::left(ctx.now, expires_unix)
    {
        status.push_str(&format!("  ·  {} {left}", tr(l, "expira em", "expires in")));
    }
    let (_, color) = state_mark(state);
    lines.push((format!("{}: {status}", tr(l, "Situação", "Status")), color));
    for (line, color) in lines {
        ui.label(parent, line, 13., color);
    }
}

fn objectives(ui: &mut Ui, parent: Entity, ctx: &Context, quest: &Quest, state: QuestState) {
    let l = ui.l;
    if matches!(state, QuestState::Locked) {
        return;
    }
    let row = ctx.journal.row(&quest.id);
    let shown = match state {
        QuestState::Done => quest.steps.len().saturating_sub(1),
        _ => query::shown_step(quest, row),
    };
    ui.label(parent, tr(l, "Objetivos", "Objectives"), 14., GOLD);
    let card = ui.node(
        parent,
        Node {
            width: percent(100),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            padding: UiRect::axes(px(12), px(8)),
            border: UiRect::all(px(1)),
            ..default()
        },
        CARD,
    );
    let mut last_step = usize::MAX;
    for (step, objective, count) in query::counts(quest, row) {
        if step > shown {
            break;
        }
        if step != last_step {
            last_step = step;
            if quest.steps.len() > 1 {
                let title = quest
                    .steps
                    .get(step)
                    .map_or("", |s| catalog::tr(l, &s.title));
                let tint = if step < shown { MUTED } else { PAPER };
                ui.label(card, title, 13., tint);
            }
        }
        // Done quests show every objective complete; the counts left the view with the quest.
        let count = if state == QuestState::Done {
            objective.count
        } else {
            count
        };
        let met = count >= objective.count;
        let mark = if met { "√" } else { "•" };
        let line = ui.row(card, 8.);
        ui.label(
            line,
            format!("{mark} {}", catalog::tr(l, &objective.text)),
            13.,
            if met { GOOD } else { PAPER },
        );
        if objective.count > 1 || !met {
            ui.label(line, format!("{count}/{}", objective.count), 13., GOLD);
        }
    }
    if shown + 1 < quest.steps.len() && state != QuestState::Done {
        ui.label(
            card,
            tr(l, "… a jornada continua", "… the journey goes on"),
            12.,
            MUTED,
        );
    }
}

fn rewards(ui: &mut Ui, parent: Entity, ctx: &Context, quest: &Quest) {
    let l = ui.l;
    let r = &quest.rewards;
    let mut parts = Vec::new();
    if r.coins > 0 {
        parts.push(format!("{} TC", r.coins));
    }
    for item in &r.items {
        parts.push(format!("{}× {}", item.qty, item_title(l, &item.item_id)));
    }
    for t in &r.trust {
        let who = ctx
            .npcs
            .get(&t.npc)
            .map_or(t.npc.as_str(), |n| n.name.as_str());
        parts.push(format!(
            "+{}% {} ({who})",
            t.points,
            tr(l, "confiança", "trust")
        ));
    }
    for chart in &r.charts {
        let name = ctx
            .game
            .0
            .region(chart)
            .map_or(chart.as_str(), |region| i18n::region_name(l, region));
        parts.push(format!("{}: {name}", tr(l, "Carta", "Chart")));
    }
    for title in &r.titles {
        if let Some(t) = catalog().meta.title(title) {
            parts.push(format!(
                "{}: {}",
                tr(l, "Título", "Title"),
                catalog::tr(l, &t.name)
            ));
        }
    }
    if parts.is_empty() {
        return;
    }
    ui.label(parent, tr(l, "Recompensas", "Rewards"), 14., GOLD);
    for part in parts {
        ui.label(parent, format!("◊ {part}"), 13., PAPER);
    }
}

fn actions(ui: &mut Ui, parent: Entity, ctx: &Context, quest: &Quest, acts: DetailActions) {
    let l = ui.l;
    if acts.in_person
        && let Some(npc) =
            model::contact(quest, ctx.journal.state(&quest.id)).and_then(|id| ctx.npcs.get(id))
    {
        ui.label(
            parent,
            format!(
                "{} {}.",
                tr(l, "Fale pessoalmente com", "Speak in person with"),
                npc.name
            ),
            13.,
            theme::GOLD_BRIGHT,
        );
    }
    if let Some(why) = ctx.refused {
        ui.label(parent, why, 13., BAD);
    }
    let row = ui.row(parent, 8.);
    match acts.track {
        Some(true) => ui.button(
            row,
            tr(l, "Parar de rastrear", "Stop tracking"),
            Some(JournalButton::Untrack),
            false,
        ),
        Some(false) => ui.button(
            row,
            tr(l, "Rastrear", "Track"),
            Some(JournalButton::Track),
            true,
        ),
        None => {}
    }
    if acts.claim {
        ui.button(
            row,
            tr(l, "Concluir", "Complete"),
            Some(JournalButton::Claim),
            true,
        );
    }
    if acts.accept {
        ui.button(
            row,
            tr(l, "Aceitar", "Accept"),
            Some(JournalButton::Accept),
            true,
        );
    }
    if acts.abandon {
        ui.button(
            row,
            tr(l, "Abandonar", "Abandon"),
            Some(JournalButton::Abandon),
            false,
        );
    }
}

pub(super) fn paint(ui: &mut Ui, parent: Entity, ctx: &Context, quest: &Quest) {
    let l = ui.l;
    let state = ctx.journal.state(&quest.id);
    if state == QuestState::Locked {
        ui.label(
            parent,
            tr(l, "Ainda não revelada", "Not revealed yet"),
            18.,
            MUTED,
        );
        ui.label(
            parent,
            tr(
                l,
                "Conclua as missões anteriores ou ganhe confiança para revelá-la.",
                "Finish earlier quests or earn trust to reveal it.",
            ),
            13.,
            MUTED,
        );
        if quest.requires_trust > 0
            && let Some(npc) = quest.giver.as_deref().and_then(|id| ctx.npcs.get(id))
        {
            ui.label(
                parent,
                format!(
                    "{} {}% {} {}",
                    tr(l, "Requer confiança", "Requires trust"),
                    quest.requires_trust,
                    tr(l, "com", "with"),
                    npc.name
                ),
                13.,
                GOLD,
            );
        }
        return;
    }
    ui.label(
        parent,
        catalog::tr(l, &quest.title),
        20.,
        theme::GOLD_BRIGHT,
    );
    ui.label(
        parent,
        format!(
            "{}  ·  {}",
            text::category(l, &quest.category),
            text::repeat(l, &quest.repeat)
        ),
        12.,
        MUTED,
    );
    ui.label(parent, catalog::tr(l, &quest.summary), 14., PAPER);
    facts(ui, parent, ctx, quest, state);
    objectives(ui, parent, ctx, quest, state);
    rewards(ui, parent, ctx, quest);
    let acts = model::actions(quest, state, ctx.journal.tracked.as_deref());
    actions(ui, parent, ctx, quest, acts);
}
