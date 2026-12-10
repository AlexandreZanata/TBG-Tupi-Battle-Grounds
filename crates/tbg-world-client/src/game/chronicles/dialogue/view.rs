//! Paint the NPC dialogue (`ADR-0067` §7) in the city counter style: a nameplate header with the
//! speaker's emblem or portrait, role and trust, the line its quest state calls for, the quest
//! chooser, the risk notice and rewards of an offer, and the Accept / Complete / Deliver / Close row.

use bevy::prelude::*;

use super::{
    DialogueButton,
    model::{Entry, Line},
};
use crate::{
    frontier_ui as theme,
    game::{
        chronicles::{
            catalog::{self, catalog, text},
            dialogue_lines,
            npcs::NpcEntry,
            state::{Chronicles, QuestState, query},
        },
        city,
        counter_kit::{self, BAD, CARD, GOLD, GOOD, MUTED, PAPER, Ui},
        hunter_bag::{item_title, tr},
    },
};

pub(super) struct Speaker<'a> {
    pub npc: &'a NpcEntry,
    pub trust: u8,
    pub custom_look: bool,
}

/// The circular brass emblem of a speaker without a roster portrait.
fn emblem(ui: &mut Ui, parent: Entity, name: &str) {
    let ring = ui
        .cmd
        .spawn((
            Node {
                width: px(64),
                height: px(64),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(theme::ELEVATED),
            BorderColor::all(GOLD),
            ChildOf(parent),
        ))
        .id();
    let initial: String = name.chars().take(1).collect();
    ui.cmd.spawn((
        Text::new(initial),
        TextFont::from_font_size(34.).with_font(theme::title_font(ui.assets)),
        TextColor(theme::GOLD_BRIGHT),
        ChildOf(ring),
    ));
}

fn header(ui: &mut Ui, panel: Entity, speaker: &Speaker) {
    let l = ui.l;
    let header = ui.header(panel);
    let left = ui.row(header, 14.);
    if speaker.custom_look {
        emblem(ui, left, &speaker.npc.name);
    } else {
        ui.image_rect(left, city::portrait(&speaker.npc.model), 56., 64.);
    }
    let names = ui.col(left, 2., Val::Auto);
    ui.title(names, speaker.npc.name.as_str());
    ui.label(names, city::panel_text(l, &speaker.npc.role), 14., MUTED);
    let level = catalog()
        .meta
        .trust_level(speaker.trust)
        .map_or("", |t| catalog::tr(l, &t.label));
    ui.label(
        names,
        format!(
            "{} {}%  ·  {level}",
            tr(l, "Confiança", "Trust"),
            speaker.trust
        ),
        12.5,
        GOLD,
    );
    ui.close(header);
}

fn quote(
    ui: &mut Ui,
    body: Entity,
    entry: Option<&Entry>,
    speaker: &Speaker,
    special: Option<&str>,
) {
    let l = ui.l;
    let card = ui.node(
        body,
        Node {
            width: percent(100),
            padding: UiRect::axes(px(16), px(12)),
            border: UiRect::left(px(3)),
            ..default()
        },
        CARD,
    );
    ui.cmd.entity(card).insert(BorderColor::all(GOLD));
    let line = special
        .and_then(|cue| dialogue_lines::action(cue, l))
        .or_else(|| entry.map(|e| catalog::tr(l, e.text())))
        .or_else(|| dialogue_lines::bark(&speaker.npc.id, 0, l))
        .unwrap_or_else(|| tr(l, "Saudações, explorador.", "Greetings, explorer."));
    ui.label(card, format!("“{line}”"), 17., PAPER);
}

fn state_tag(l: crate::game::i18n::Locale, entry: &Entry) -> (&'static str, Color) {
    match (entry.line, entry.state) {
        (Line::Ready, _) => (tr(l, "Pronta", "Ready"), GOOD),
        (Line::Offer, _) => (tr(l, "Nova", "New"), theme::GOLD_BRIGHT),
        (Line::Done, _) => (tr(l, "Concluída", "Completed"), MUTED),
        (_, QuestState::Ready) => (tr(l, "Pronta", "Ready"), GOOD),
        _ => (tr(l, "Em andamento", "In progress"), PAPER),
    }
}

fn chooser(ui: &mut Ui, body: Entity, entries: &[Entry], selected: usize) {
    if entries.len() < 2 {
        return;
    }
    let l = ui.l;
    ui.label(body, tr(l, "Assuntos  [↑ ↓]", "Topics  [↑ ↓]"), 12., MUTED);
    for (i, entry) in entries.iter().enumerate() {
        let line = ui.line(body, DialogueButton::Select(i), i == selected);
        ui.label(line, catalog::tr(l, &entry.quest.title), 14., PAPER);
        let (tag, color) = state_tag(l, entry);
        ui.label(line, tag, 12., color);
    }
}

fn rewards_line(l: crate::game::i18n::Locale, entry: &Entry) -> Option<String> {
    let r = &entry.quest.rewards;
    let mut parts = Vec::new();
    if r.coins > 0 {
        parts.push(format!("{} TC", r.coins));
    }
    for item in &r.items {
        parts.push(format!("{}× {}", item.qty, item_title(l, &item.item_id)));
    }
    let trust: u32 = r.trust.iter().map(|t| u32::from(t.points)).sum();
    if trust > 0 {
        parts.push(format!("+{trust}% {}", tr(l, "confiança", "trust")));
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
    (!parts.is_empty()).then(|| parts.join("  ·  "))
}

fn details(ui: &mut Ui, body: Entity, entry: &Entry, journal: &Chronicles) {
    let l = ui.l;
    ui.label(
        body,
        catalog::tr(l, &entry.quest.title),
        18.,
        theme::GOLD_BRIGHT,
    );
    ui.label(body, catalog::tr(l, &entry.quest.summary), 14., PAPER);
    if entry.line == Line::Offer {
        let (risk, notice) = text::risk(l, &entry.quest.risk);
        let tint = if text::risky(&entry.quest.risk) {
            BAD
        } else {
            MUTED
        };
        ui.label(
            body,
            format!(
                "{}: {}  ·  {}: {}  —  {notice}",
                tr(l, "Dificuldade", "Difficulty"),
                text::difficulty(l, &entry.quest.difficulty),
                tr(l, "Risco", "Risk"),
                risk
            ),
            13.,
            tint,
        );
    }
    if entry.state == QuestState::Active {
        let row = journal.row(&entry.quest.id);
        let step = query::shown_step(entry.quest, row);
        for (_, objective, count) in
            query::counts(entry.quest, row).filter(|(at, _, _)| *at == step)
        {
            ui.label(
                body,
                format!(
                    "{}  ·  {count}/{}",
                    catalog::tr(l, &objective.text),
                    objective.count
                ),
                13.,
                PAPER,
            );
        }
    }
    if let Some(rewards) = rewards_line(l, entry) {
        ui.label(
            body,
            format!("{}: {rewards}", tr(l, "Recompensas", "Rewards")),
            13.,
            GOLD,
        );
    }
}

fn actions(ui: &mut Ui, panel: Entity, entry: Option<&Entry>, refused: Option<&str>) {
    let l = ui.l;
    if let Some(why) = refused {
        ui.label(panel, why, 13., BAD);
    }
    let row = ui.row(panel, 8.);
    let acts = entry.map(|e| e.actions).unwrap_or_default();
    let primary = acts.primary();
    let caption = |name: &str, on: bool| {
        if on {
            format!("{name}  [Enter]")
        } else {
            name.to_owned()
        }
    };
    use super::model::Primary;
    if acts.claim {
        let c = caption(
            tr(l, "Concluir", "Complete"),
            primary == Some(Primary::Claim),
        );
        ui.button(row, &c, Some(DialogueButton::Claim), true);
    }
    if acts.deliver {
        let c = caption(
            tr(l, "Entregar", "Deliver"),
            primary == Some(Primary::Deliver),
        );
        ui.button(
            row,
            &c,
            Some(DialogueButton::Deliver),
            primary == Some(Primary::Deliver),
        );
    }
    if acts.accept {
        let c = caption(tr(l, "Aceitar", "Accept"), primary == Some(Primary::Accept));
        ui.button(
            row,
            &c,
            Some(DialogueButton::Accept),
            primary == Some(Primary::Accept),
        );
    }
    ui.button(
        row,
        tr(l, "Avançar [PgDn]", "Next [PgDn]"),
        Some(DialogueButton::Next),
        false,
    );
    ui.button(
        row,
        tr(l, "Pular áudio", "Skip audio"),
        Some(DialogueButton::Skip),
        false,
    );
    ui.button(
        row,
        tr(l, "Até logo", "Farewell"),
        Some(city::CounterButton::Close),
        false,
    );
}

/// The whole dialogue under `root`.
pub(super) fn paint(
    ui: &mut Ui,
    root: Entity,
    speaker: &Speaker,
    entries: &[Entry],
    selected: usize,
    (margin, refused, special): (f32, Option<&str>, Option<&str>),
    journal: &Chronicles,
) {
    let panel = counter_kit::dialog(ui.cmd, root, 720., margin);
    header(ui, panel, speaker);
    let body = counter_kit::dialog_body(ui.cmd, root, panel);
    let entry = entries.get(selected);
    quote(ui, body, entry, speaker, special);
    chooser(ui, body, entries, selected);
    if let Some(entry) = entry {
        details(ui, body, entry, journal);
    }
    actions(ui, panel, entry, refused);
}
