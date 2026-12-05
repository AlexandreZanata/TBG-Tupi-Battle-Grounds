//! ADR-0047 character creator: edits the explorer's 48-byte appearance recipe tab by tab and
//! shows it live on the launcher portrait.
//!
//! The creator lives on the onboarding [`super::Draft`], so the launcher's version-driven redraw
//! draws it like any other page. Slider drags and arrow keys change the draft without a redraw;
//! [`refresh`] moves the fills and readouts in place and [`mirror`] dresses the portrait.

mod action;
mod edit;
mod names;
mod permanence;
mod refresh;
mod request;
mod slider_input;
mod stage;
mod state;
pub(in crate::launcher) mod stored;
pub(in crate::launcher) mod view;

pub(in crate::launcher) use action::{Action, act};
pub(in crate::launcher) use names::{height, preset_name};
pub(in crate::launcher) use refresh::refresh;
pub(in crate::launcher) use request::{identity, onboard_fields};
pub(in crate::launcher) use slider_input::{drag, keys};
pub(in crate::launcher) use stage::{Stage, mirror, steer};
pub(in crate::launcher) use state::{Creator, CreatorMode, Tab};
