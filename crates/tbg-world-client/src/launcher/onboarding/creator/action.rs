//! The creator's controls as launcher choices, and what pressing one does to the form.

use tbg_world_core::BodyFrame;

use super::{
    edit::{Feature, Slider},
    stage::View,
    state::{Creator, Tab},
};
use crate::launcher::{Choice, form::Form};

/// One creator control. It rides in [`Choice::Creator`], so it shares the launcher's hover,
/// click, sound and keyboard order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::launcher) enum Action {
    Tab(Tab),
    Frame(BodyFrame),
    /// A catalog entry: feature and index.
    Pick(Feature, u8),
    Preset(u8),
    /// The − and + buttons beside a slider.
    Step(Slider, i8),
    /// A slider's track: a press focuses it; [`super::drag`] follows the pointer.
    Track(Slider),
    Randomize,
    Restore,
    View(View),
    Compare,
    ClearCompare,
}

/// Applies a pressed creator control. Slider edits refresh in place; the rest redraw the page.
pub(in crate::launcher) fn act(form: &mut Form, action: Action) {
    let creator = &mut form.onboarding.creator;
    let redraw = match action {
        Action::Track(_) => {
            // Arrow keys now step this slider.
            form.keyboard = Some(Choice::Creator(action));
            false
        }
        Action::Step(slider, delta) => return edit_slider(form, |c| c.step(slider, delta.into())),
        Action::Tab(tab) => {
            creator.tab = tab;
            true
        }
        Action::View(view) => creator.stage.show(view),
        Action::Compare => creator.toggle_compare(),
        Action::ClearCompare => creator.clear_compare(),
        edit => edit_recipe(creator, edit),
    };
    if redraw {
        form.changed();
    }
}

fn edit_recipe(creator: &mut Creator, action: Action) -> bool {
    match action {
        Action::Frame(frame) => creator.set_frame(frame),
        Action::Pick(feature, value) => creator.pick(feature, value),
        Action::Preset(preset) => creator.choose_preset(preset),
        Action::Randomize => creator.randomize(),
        Action::Restore => creator.restore(),
        _ => false,
    }
}

/// Applies a slider edit without redrawing the panel. Only an edit made while the comparison
/// snapshot is shown redraws, because the toolbar then returns to the draft.
pub(super) fn edit_slider(form: &mut Form, change: impl FnOnce(&mut Creator) -> bool) {
    let showing_snapshot = form.onboarding.creator.comparing() == Some(true);
    if change(&mut form.onboarding.creator) && showing_snapshot {
        form.changed();
    }
}
