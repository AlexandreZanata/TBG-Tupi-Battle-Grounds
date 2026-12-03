//! Transport-independent Origins v1.2 wire messages and bounded codecs.

#![forbid(unsafe_code)]

mod client;
mod forage;
pub use forage::{ForageView, GroundDrop, InventoryStack, InventoryView, MAX_VISIBLE_DROPS};
mod codec;
mod customization;
pub use customization::{
    MAX_MOUNT_OPTIONS, MAX_MOUNT_SKINS, MAX_STYLE_ROWS, MountAction, MountCustomizationView,
    MountIntent, MountItemOption, MountResult, MountSkinOption, MountStyle, MountStyleRow,
    MountStyles,
};
mod reward;
mod server;
mod stable;
mod view;

pub use client::{
    ClientMsg, Hello, Intent, IntentKind, MAX_WEAPON_ID, Resync, decode_client, decode_hello,
    encode_client,
};
pub use codec::{
    HEADER_LEN, MAGIC, MAX_CLIENT_FRAME, MAX_CONTROL_FRAME, MAX_ENTITY_ROW, MAX_SNAPSHOT_FRAME,
    MAX_SNAPSHOT_ROWS, VERSION_MAJOR, VERSION_MINOR, WireError,
};
pub use reward::{RewardCommit, RewardNotice, RewardPhase};
pub use server::{
    EntityLife, EntityRow, FarmNotice, IntentResult, MAX_ACTION, ProtocolErrorCode, RegionBegin,
    ResultCode, RiderPose, ServerMsg, Snapshot, TransferNotice, TransferPhase, Welcome,
    decode_server, encode_server,
};
pub use stable::{MAX_STABLE_ROWS, MountExperience, StableView};
pub use view::{ClientSequence, ClientView};

/// Development characters can use their saved local appearance; lower bits always identify the actor to peers.
pub const LOCAL_APPEARANCE_PREFERENCE: u8 = 0x80;
