//! ADR-0035 onboarding in the native launcher: the explorer's pending choices and the module façade.

pub(super) mod character;
pub(super) mod creator;
pub(super) mod flow;
mod offer;
mod receipt;
mod receipt_view;
mod text;
pub(super) mod view;

pub(super) use receipt::{Receipt, Status, status};

/// The choices made so far and, once confirmed, the server's receipt.
#[derive(Default)]
pub(in crate::launcher) struct Draft {
    /// The signed-in character; the account service checks it against the session.
    pub(in crate::launcher) character: Option<String>,
    /// ADR-0047: the explorer's look being created; its recipe is sent on confirmation.
    pub(in crate::launcher) creator: creator::Creator,
    /// ADR-0047: the account's identity state from the latest reply (or the cached look of a
    /// saved session); `None` until known or from servers that predate it.
    pub(in crate::launcher) identity: Option<crate::launcher::api::Identity>,
    pub(in crate::launcher) mount: usize,
    pub(in crate::launcher) weapon: usize,
    /// ADR-0049: how the mounted explorer is turned and zoomed on the starter pages.
    pub(in crate::launcher) ride: creator::Stage,
    pub(in crate::launcher) receipt: Option<Receipt>,
}
impl Draft {
    /// A fresh onboarding starts the creator from the preset of the legacy look chosen so far.
    fn restart(&mut self, legacy_look: &str) {
        self.creator =
            creator::Creator::from_legacy_look(creator::CreatorMode::Onboarding, legacy_look);
        self.mount = 0;
        self.weapon = 0;
        self.ride = creator::Stage::default();
        self.receipt = None;
    }
}
