//! Indexed, event-driven Chronicles quest engine shared by the live server and the backend
//! prototype (`BE015`, `ADR-0067`). Pure: no SQL, I/O or wall clock.

mod character;
mod contracts;
mod event;
mod index;
mod markers;
mod progress;
mod queries;
mod reward;
mod store;

pub use character::{
    AcceptError, ActionError, CampaignState, Change, CharacterQuests, MAX_ACTIVE_QUESTS,
    MAX_NOTICES, Notice, NoticeKind,
};
pub use contracts::{Periods, draw as draw_contracts};
pub use event::{ANY, ChronicleEvent, GroupContext, norm};
pub use index::{ChronicleIndex, ObjRef};
pub use markers::Marker;
pub use progress::{QuestProgress, QuestStatus};
pub use queries::Delivery;
pub use reward::{ClaimPlan, plan as plan_claim};
pub use store::QuestStore;
