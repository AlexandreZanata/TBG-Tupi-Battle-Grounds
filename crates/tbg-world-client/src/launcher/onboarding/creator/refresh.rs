//! Moves slider fills and readouts in place after an edit, so dragging never rebuilds the panel.

use bevy::prelude::*;

use super::{edit::Slider, names};
use crate::{game::settings::SettingsState, launcher::form::Form};

/// The gold part of a slider's rail; its width is the value in percent.
#[derive(Component)]
pub(in crate::launcher) struct SliderFill(pub(super) Slider);

/// The number (or height in metres) beside a slider.
#[derive(Component)]
pub(in crate::launcher) struct SliderReadout(pub(super) Slider);

pub(in crate::launcher) fn refresh(
    form: Res<Form>,
    settings: Res<SettingsState>,
    mut fills: Query<(&SliderFill, &mut Node)>,
    mut readouts: Query<(&SliderReadout, &mut Text)>,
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
    for (readout, mut text) in &mut readouts {
        text.set_if_neq(Text::new(names::readout(
            creator.recipe(),
            readout.0,
            locale,
        )));
    }
}
