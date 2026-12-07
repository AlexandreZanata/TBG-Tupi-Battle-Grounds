//! What the open update notice does on each frame: follow the updater's phase and answer the cursor.
//! Every system writes only when the value changes (`docs/perf/RULES.md`, F3).

use super::{
    Gate, Secondary, text,
    view::{Body, Fill, Spinner},
};
use crate::{
    desktop_update::{Control, Phase, Updater},
    frontier_ui as ui,
    game::settings::SettingsState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use std::sync::atomic::Ordering;

/// The body speaks of an unavailable fix when the check found nothing newer.
pub(super) fn refresh(
    updater: Res<Updater>,
    gate: Res<Gate>,
    settings: Res<SettingsState>,
    mut body: Query<&mut Text, With<Body>>,
) {
    if !updater.is_changed() && !gate.is_changed() {
        return;
    }
    let words = text::body(
        settings.active_locale(),
        gate.notice,
        matches!(updater.state, Phase::Latest),
    );
    for mut shown in &mut body {
        if shown.0 != words {
            shown.0 = words.to_owned();
        }
    }
}

/// The share of the package downloaded; full once it is verified and waiting for the restart.
fn downloaded(updater: &Updater) -> f32 {
    match &updater.state {
        Phase::Downloading(release) => updater
            .count
            .load(Ordering::Relaxed)
            .saturating_mul(100)
            .checked_div(release.size)
            .unwrap_or(0)
            .min(100) as f32,
        Phase::Ready(_) | Phase::Restarting => 100.,
        _ => 0.,
    }
}

pub(super) fn progress(updater: Res<Updater>, mut fill: Query<&mut Node, With<Fill>>) {
    let width = percent(downloaded(&updater));
    for mut node in &mut fill {
        if node.width != width {
            node.width = width;
        }
    }
}

/// The arrows turn while the updater works and rest otherwise.
pub(super) fn spin(
    time: Res<Time>,
    updater: Res<Updater>,
    mut arrows: Query<&mut UiTransform, With<Spinner>>,
) {
    let busy = matches!(
        updater.state,
        Phase::Checking | Phase::Downloading(_) | Phase::Restarting
    );
    let wanted = if busy {
        UiTransform::from_rotation(Rot2::radians(time.elapsed_secs() * 1.8))
    } else {
        UiTransform::IDENTITY
    };
    for mut transform in &mut arrows {
        if *transform != wanted {
            *transform = wanted;
        }
    }
}

/// Gold edge under the cursor on the panel's two buttons.
pub(super) fn hover(
    mut buttons: Query<(
        &RelativeCursorPosition,
        &mut BorderColor,
        Option<&Control>,
        Has<Secondary>,
    )>,
) {
    for (cursor, mut border, control, secondary) in &mut buttons {
        if !secondary && !control.is_some_and(|control| control.gate) {
            continue;
        }
        let rest = if secondary { ui::BORDER } else { ui::BRONZE };
        let wanted = BorderColor::all(if cursor.cursor_over() {
            ui::GOLD_BRIGHT
        } else {
            rest
        });
        if *border != wanted {
            *border = wanted;
        }
    }
}
