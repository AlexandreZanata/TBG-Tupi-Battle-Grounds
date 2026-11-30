//! Transport-independent Origins v1.1 wire messages and bounded codecs.

#![forbid(unsafe_code)]

mod client;
mod codec;
mod server;
mod view;

pub use client::{
    ClientMsg, Hello, Intent, IntentKind, Resync, decode_client, decode_hello, encode_client,
};
pub use codec::{
    HEADER_LEN, MAGIC, MAX_CLIENT_FRAME, MAX_CONTROL_FRAME, MAX_ENTITY_ROW, MAX_SNAPSHOT_FRAME,
    MAX_SNAPSHOT_ROWS, VERSION_MAJOR, VERSION_MINOR, WireError,
};
pub use server::{
    EntityRow, IntentResult, ProtocolErrorCode, RegionBegin, ResultCode, ServerMsg, Snapshot,
    TransferNotice, TransferPhase, Welcome, decode_server, encode_server,
};
pub use view::{ClientSequence, ClientView};
