//! Keep wear bars, durability numbers and the reload line current in place, so a shot or a
//! reload never rebuilds the satchel and the quick bar (the Auto-Farm flicker).

use super::widgets::AMBER;
use crate::{frontier_ui as theme, game::GameFrame};
use bevy::prelude::*;
use tbg_world_protocol::WeaponCard;

/// The fill of a wear bar for the weapon at this belt position; below `warn` it turns red.
#[derive(Component)]
pub(in crate::game) struct WearFill {
    pub slot: u8,
    pub warn: f32,
}

/// "Durability 117/120" for the weapon at this belt position.
#[derive(Component)]
pub(in crate::game) struct WearText {
    pub slot: u8,
    pub label: &'static str,
}

/// The armed weapon's reload line: its resting text and its text while reloading.
#[derive(Component)]
pub(in crate::game) struct ReloadText {
    pub idle: String,
    pub busy: String,
}

pub(super) fn share(card: &WeaponCard) -> f32 {
    f32::from(card.durability) / f32::from(card.max_durability.max(1))
}

pub(super) fn wear_color(card: &WeaponCard, warn: f32) -> Color {
    if card.durability == 0 || share(card) < warn {
        theme::DANGER
    } else {
        AMBER
    }
}

pub(super) fn reload_color(reloading: bool) -> Color {
    if reloading { AMBER } else { theme::SECONDARY }
}

#[allow(clippy::type_complexity)]
pub(in crate::game) fn refresh(
    frame: Res<GameFrame>,
    mut fills: Query<(&WearFill, &mut Node, &mut BackgroundColor)>,
    mut wear: Query<(&WearText, &mut Text), Without<ReloadText>>,
    mut reload: Query<(&ReloadText, &mut Text, &mut TextColor), Without<WearText>>,
) {
    let card = |slot: u8| {
        frame
            .arsenal
            .as_deref()
            .and_then(|belt| belt.weapons.get(usize::from(slot)))
    };
    for (fill, mut node, mut color) in &mut fills {
        let Some(card) = card(fill.slot) else {
            continue;
        };
        let width = percent(100. * share(card).clamp(0., 1.));
        if node.width != width {
            node.width = width;
        }
        color.set_if_neq(BackgroundColor(wear_color(card, fill.warn)));
    }
    for (line, mut text) in &mut wear {
        let Some(card) = card(line.slot) else {
            continue;
        };
        let value = format!("{} {}/{}", line.label, card.durability, card.max_durability);
        if text.0 != value {
            text.0 = value;
        }
    }
    let reloading = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .is_some_and(|entity| entity.action == crate::game::sync::ACTION_RELOAD);
    for (line, mut text, mut color) in &mut reload {
        let value = if reloading { &line.busy } else { &line.idle };
        if text.0 != *value {
            text.0.clone_from(value);
        }
        color.set_if_neq(TextColor(reload_color(reloading)));
    }
}
