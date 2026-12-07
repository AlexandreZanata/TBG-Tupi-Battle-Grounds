//! Keep wear bars, reload text, remedy cooldowns, and hotbar XP current in place without UI rebuilds.

use super::widgets::AMBER;
use crate::{
    frontier_ui as theme,
    game::{GameCatalog, GameFrame, i18n, settings::SettingsState},
};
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

/// Center hotbar Mount XP fill bar updated in place.
#[derive(Component)]
pub(in crate::game) struct HotbarXpFill;

/// Center hotbar Mount XP label updated in place.
#[derive(Component)]
pub(in crate::game) struct HotbarXpLabel;

/// Remedy slot cooldown badge updated in place (`Display::None` when ready).
#[derive(Component)]
pub(in crate::game) struct RemedyCooldown {
    pub mount: bool,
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
    gameplay: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut fills: Query<
        (&WearFill, &mut Node, &mut BackgroundColor),
        (Without<HotbarXpFill>, Without<RemedyCooldown>),
    >,
    mut wear: Query<
        (&WearText, &mut Text),
        (
            Without<ReloadText>,
            Without<HotbarXpLabel>,
            Without<RemedyCooldown>,
        ),
    >,
    mut reload: Query<
        (&ReloadText, &mut Text, &mut TextColor),
        (
            Without<WearText>,
            Without<HotbarXpLabel>,
            Without<RemedyCooldown>,
        ),
    >,
    mut xp_fill: Query<
        &mut Node,
        (
            With<HotbarXpFill>,
            Without<WearFill>,
            Without<RemedyCooldown>,
        ),
    >,
    mut xp_label: Query<
        &mut Text,
        (
            With<HotbarXpLabel>,
            Without<WearText>,
            Without<ReloadText>,
            Without<RemedyCooldown>,
        ),
    >,
    mut cds: Query<
        (&RemedyCooldown, &mut Node, &mut Text),
        (
            Without<WearFill>,
            Without<HotbarXpFill>,
            Without<WearText>,
            Without<ReloadText>,
            Without<HotbarXpLabel>,
        ),
    >,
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

    if !xp_fill.is_empty() || !xp_label.is_empty() {
        let (xp_text, xp_share) = hotbar_xp(&frame, &gameplay, settings.active_locale());
        let target_w = percent(xp_share * 100.0);
        for mut n in &mut xp_fill {
            if n.width != target_w {
                n.width = target_w;
            }
        }
        for mut t in &mut xp_label {
            if t.0 != xp_text {
                t.0.clone_from(&xp_text);
            }
        }
    }

    let life = frame.life.as_deref();
    for (cd, mut node, mut text) in &mut cds {
        let remaining = life.map_or(0, |v| {
            if cd.mount {
                v.mount_ready_s
            } else {
                v.human_ready_s
            }
        });
        if remaining > 0 {
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
            let s = format!("{remaining}s");
            if text.0 != s {
                text.0 = s;
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

fn hotbar_xp(frame: &GameFrame, gameplay: &GameCatalog, locale: i18n::Locale) -> (String, f32) {
    let stages = frame
        .entities
        .iter()
        .find(|e| e.local)
        .and_then(|local| crate::game::catalog::mount_line(&gameplay.0, local.content_ref))
        .map_or(gameplay.0.mount().evolution(), |(s, _)| s);
    let form = stages
        .iter()
        .take_while(|stage| stage.experience() <= frame.experience)
        .count();
    let floor = form
        .checked_sub(1)
        .and_then(|i| stages.get(i))
        .map_or(0, |s| s.experience());
    let prefix = if locale == i18n::Locale::PtBr {
        "XP da montaria"
    } else {
        "Mount XP"
    };
    match stages.get(form) {
        Some(next) => {
            let span = next.experience().saturating_sub(floor).max(1);
            let into = frame.experience.saturating_sub(floor).min(span);
            (
                format!("{prefix} {} / {}", frame.experience, next.experience()),
                into as f32 / span as f32,
            )
        }
        None => (format!("{prefix} {} · MAX", frame.experience), 1.0),
    }
}
