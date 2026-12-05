//! Moves slider fills and readouts in place after an edit, so dragging never rebuilds the panel,
//! and dims the history arrows that have nowhere to go.

use bevy::prelude::*;

use super::{action::Action, edit::Slider, names};
use crate::{
    game::settings::SettingsState,
    launcher::{
        components::{INK, MUTED},
        form::Form,
    },
};

/// The gold part of a slider's rail; its width is the value in percent.
#[derive(Component)]
pub(in crate::launcher) struct SliderFill(pub(super) Slider);

/// The number (or height in metres) beside a slider.
#[derive(Component)]
pub(in crate::launcher) struct SliderReadout(pub(super) Slider);

/// The caption of an undo or redo arrow.
#[derive(Component)]
pub(in crate::launcher) struct HistoryArrow(pub(super) Action);

impl HistoryArrow {
    pub(super) fn color(available: bool) -> Color {
        if available {
            INK
        } else {
            MUTED.with_alpha(0.45)
        }
    }
}

pub(in crate::launcher) fn refresh(
    form: Res<Form>,
    settings: Res<SettingsState>,
    mut fills: Query<(&SliderFill, &mut Node)>,
    mut readouts: Query<(&SliderReadout, &mut Text)>,
    mut arrows: Query<(&HistoryArrow, &mut TextColor)>,
) {
    if !form.is_changed() {
        return;
    }
    let creator = &form.onboarding.creator;
    let locale = settings.active_locale();
    for (fill, node) in &mut fills {
        node.map_unchanged(|node| &mut node.width)
            .set_if_neq(percent(creator.slider(fill.0)));
    }
    for (arrow, mut color) in &mut arrows {
        let available = match arrow.0 {
            Action::Undo => creator.can_undo(),
            _ => creator.can_redo(),
        };
        color.set_if_neq(TextColor(HistoryArrow::color(available)));
    }
    for (readout, mut text) in &mut readouts {
        text.set_if_neq(Text::new(names::readout(
            creator.recipe(),
            readout.0,
            locale,
        )));
    }
}
