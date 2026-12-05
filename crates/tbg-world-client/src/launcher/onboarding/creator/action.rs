//! The creator's controls as launcher choices, and what pressing one does to the form.

use tbg_world_core::BodyFrame;

use super::{
    edit::{Feature, Slider},
    stage::View,
    state::{Creator, CreatorMode, Tab},
};
use crate::launcher::{
    Choice,
    api::IdentitySetup,
    form::{Form, LOOKS, Page},
};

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
    /// The history arrows over the portrait: back to the previous look, or forward again.
    Undo,
    Redo,
    View(View),
    Compare,
    ClearCompare,
    /// The account page's one-time customization of an explorer without a recorded look.
    Customize,
}

/// Applies a pressed creator control. Slider edits refresh in place; the rest redraw the page.
pub(in crate::launcher) fn act(form: &mut Form, action: Action) {
    let creator = &mut form.onboarding.creator;
    if !matches!(action, Action::Step(..) | Action::Track(_)) {
        // Any other control ends a slider gesture, so its next edit is a new history step.
        creator.seal();
    }
    let redraw = match action {
        Action::Track(_) => {
            // Arrow keys now step this slider.
            form.keyboard = Some(Choice::Creator(action));
            false
        }
        Action::Step(slider, delta) => return edit_slider(form, |c| c.step(slider, delta.into())),
        Action::Customize => return customize(form),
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

/// Opens the creator for the one-time customization, starting from the preset of the legacy
/// look the explorer wears now. Only an account the server reports as `available` may.
fn customize(form: &mut Form) {
    let available = form.onboarding.identity.map(|identity| identity.setup);
    if available != Some(IdentitySetup::Available) {
        return;
    }
    let look = LOOKS.get(form.appearance).unwrap_or(&LOOKS[0]).0;
    form.onboarding.creator = Creator::from_legacy_look(CreatorMode::LegacyOnce, look);
    form.open(Page::OnboardExplorer);
}

fn edit_recipe(creator: &mut Creator, action: Action) -> bool {
    match action {
        Action::Frame(frame) => creator.set_frame(frame),
        Action::Pick(feature, value) => creator.pick(feature, value),
        Action::Preset(preset) => creator.choose_preset(preset),
        Action::Randomize => creator.randomize(),
        Action::Restore => creator.restore(),
        Action::Undo => creator.undo(),
        Action::Redo => creator.redo(),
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
