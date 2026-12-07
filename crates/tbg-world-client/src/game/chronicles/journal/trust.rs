//! The trust and titles tab (`ADR-0067` §7, C-T01): each NPC's trust percent and level as the
//! server reports it, the contract periods with their countdowns, and the titles earned so far.

use bevy::prelude::*;

use super::view::Context;
use crate::{
    frontier_ui as theme,
    game::{
        chronicles::{
            catalog::{self, catalog},
            clock,
        },
        counter_kit::{CARD, GOLD, MUTED, PAPER, Ui},
        hunter_bag::tr,
    },
};

fn bar(ui: &mut Ui, parent: Entity, value: u8) {
    let track = ui.node(
        parent,
        Node {
            width: px(180),
            height: px(8),
            ..default()
        },
        theme::ELEVATED,
    );
    ui.node(
        track,
        Node {
            width: percent(f32::from(value.min(100))),
            height: percent(100),
            ..default()
        },
        GOLD,
    );
}

fn trust_rows(ui: &mut Ui, parent: Entity, ctx: &Context) {
    let l = ui.l;
    ui.label(parent, tr(l, "Confiança", "Trust"), 15., GOLD);
    // The NPCs the server reports trust with; the others with Chronicles business are counted.
    let ids: Vec<&str> = ctx
        .journal
        .trust
        .iter()
        .filter(|(_, percent)| **percent > 0)
        .map(|(id, _)| id.as_str())
        .collect();
    let mut strangers: Vec<&str> = Vec::new();
    for quest in &catalog().quests {
        for id in [quest.giver.as_deref(), quest.turn_in.as_deref()]
            .into_iter()
            .flatten()
        {
            if !ids.contains(&id) && !strangers.contains(&id) {
                strangers.push(id);
            }
        }
    }
    if ids.is_empty() {
        ui.label(
            parent,
            tr(l, "Ninguém conhece você ainda.", "Nobody knows you yet."),
            13.,
            MUTED,
        );
    }
    for id in ids {
        let value = ctx.journal.trust_of(id);
        let name = ctx.npcs.get(id).map_or(id, |n| n.name.as_str());
        let level = catalog()
            .meta
            .trust_level(value)
            .map_or("", |t| catalog::tr(l, &t.label));
        let card = ui.node(
            parent,
            Node {
                width: percent(100),
                padding: UiRect::axes(px(12), px(6)),
                column_gap: px(12),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::all(px(1)),
                ..default()
            },
            CARD,
        );
        ui.label(card, name, 14., PAPER);
        let right = ui.row(card, 10.);
        bar(ui, right, value);
        ui.label(right, format!("{value}%  ·  {level}"), 13., GOLD);
    }
    if !strangers.is_empty() {
        ui.label(
            parent,
            format!(
                "· {} {}",
                strangers.len(),
                tr(
                    l,
                    "moradores ainda não conhecem você",
                    "residents do not know you yet"
                )
            ),
            12.5,
            MUTED,
        );
    }
}

pub(super) fn periods(ui: &mut Ui, parent: Entity, ctx: &Context) {
    let l = ui.l;
    let p = &ctx.journal.periods;
    let limits = &catalog().meta.contracts;
    ui.label(parent, tr(l, "Contratos", "Contracts"), 15., GOLD);
    let left = |end| clock::left(ctx.now, end).unwrap_or_else(|| "—".into());
    ui.label(
        parent,
        format!(
            "{}: {}  ·  {} {}  ·  {} {}/{} TC",
            tr(l, "Diários renovam em", "Dailies renew in"),
            left(p.day_end_unix),
            tr(l, "vagas", "slots"),
            limits.daily_slots,
            tr(l, "pagos", "paid"),
            p.daily_paid,
            limits.daily_coin_cap
        ),
        13.,
        PAPER,
    );
    ui.label(
        parent,
        format!(
            "{}: {}  ·  {} {}  ·  {} {}/{} TC",
            tr(l, "Semanais renovam em", "Weeklies renew in"),
            left(p.week_end_unix),
            tr(l, "vagas", "slots"),
            limits.weekly_slots,
            tr(l, "pagos", "paid"),
            p.weekly_paid,
            limits.weekly_coin_cap
        ),
        13.,
        PAPER,
    );
}

fn titles(ui: &mut Ui, parent: Entity, ctx: &Context) {
    let l = ui.l;
    let all = &catalog().meta.titles;
    ui.label(
        parent,
        format!(
            "{}  ({}/{})",
            tr(l, "Títulos", "Titles"),
            ctx.journal.titles.len(),
            all.len()
        ),
        15.,
        GOLD,
    );
    for title in all {
        let earned = ctx.journal.titles.contains(&title.id);
        let (name, tint) = if earned {
            (
                format!("♦ {}", catalog::tr(l, &title.name)),
                theme::GOLD_BRIGHT,
            )
        } else {
            (
                format!("◊ {}", tr(l, "Título por revelar", "Title to reveal")),
                MUTED,
            )
        };
        ui.label(parent, name, 13.5, tint);
    }
}

pub(super) fn paint(ui: &mut Ui, parent: Entity, ctx: &Context) {
    trust_rows(ui, parent, ctx);
    titles(ui, parent, ctx);
    periods(ui, parent, ctx);
}
