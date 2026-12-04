//! ADR-0035 onboarding in the native launcher: the explorer's pending choices and the module façade.

pub(super) mod character;
pub(super) mod flow;
mod looks;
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
    pub(in crate::launcher) mount: usize,
    pub(in crate::launcher) weapon: usize,
    pub(in crate::launcher) receipt: Option<Receipt>,
}
impl Draft {
    fn restart(&mut self) {
        self.mount = 0;
        self.weapon = 0;
        self.receipt = None;
    }
}
