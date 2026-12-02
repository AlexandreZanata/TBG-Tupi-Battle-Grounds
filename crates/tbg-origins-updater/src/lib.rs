//! Verified desktop client releases, reversible activation and portable launch forwarding.

mod archive;
mod install;
mod release;

pub use install::{Installation, Prepared, handoff, ready};
pub use release::{Release, Version, latest};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Offline,
    RateLimited,
    InvalidPackage,
    Storage,
    Unsupported,
    Busy,
    Changed,
}
type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Storage
    }
}
