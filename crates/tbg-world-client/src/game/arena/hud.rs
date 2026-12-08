//! The compact Ancestral Arena chip (`ADR-0070`) shown in an arena region: standing and clock,
//! the first challenge received with accept/decline, and enter or leave when it applies.
//! The full panel lives at the Arena Master and the Duel Organizer.

use bevy::prelude::*;
use tbg_world_protocol::ArenaView;

use super::{ArenaButton, text};
use crate::{
    frontier_ui as theme,
    game::{
        counter_kit::{BAD, GOLD, MUTED, PAPER, Ui},
        hunter_bag::tr,
    },
};

pub(super) fn paint(ui: &mut Ui, root: Entity, view: &ArenaView, near_field: bool) {
    let l = ui.l;
    let node = Node {
        padding: UiRect::axes(px(12), px(6)),
        column_gap: px(10),
        border: UiRect::all(px(1)),
        align_items: AlignItems::Center,
        ..default()
    };
    let chip = ui.node(root, node, theme::SURFACE.with_alpha(0.86));
    ui.cmd.entity(chip).insert((
        BorderColor::all(theme::BRONZE),
        bevy::ui::FocusPolicy::Block,
    ));
    ui.image(chip, "ui/map_icons/training_ground.png", 22.);
    let fighting = view.bout.is_some() || view.entrant;
    ui.label(
        chip,
        text::standing(l, view),
        13.,
        if fighting { GOLD } else { PAPER },
    );
    if let Some(row) = view.incoming.first() {
        ui.label(
            chip,
            format!("{} · {}", row.name, text::kind(l, row.group)),
            12.5,
            PAPER,
        );
        ui.button(
            chip,
            tr(l, "Aceitar", "Accept"),
            Some(ArenaButton::Accept(row.invite)),
            true,
        );
        ui.button(
            chip,
            tr(l, "Recusar", "Decline"),
            Some(ArenaButton::Dismiss(row.invite)),
            false,
        );
    }
    if view.entrant && view.bout.is_none() {
        ui.button(
            chip,
            tr(l, "Sair", "Leave"),
            Some(ArenaButton::Leave),
            false,
        );
    } else if near_field && !view.entrant && view.cooldown_seconds == 0 {
        ui.button(
            chip,
            tr(l, "Entrar na areia", "Enter the sand"),
            Some(ArenaButton::Enter),
            false,
        );
    }
    if view.invites_off {
        ui.label(chip, tr(l, "Desafios off", "Challenges off"), 11.5, MUTED);
    }
    if let Some((msg, false)) = text::result(l, view.result) {
        ui.label(chip, msg, 11.5, BAD);
    }
}
