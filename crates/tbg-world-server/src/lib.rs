//! Authoritative local Origins server and its runtime boundaries.

#![forbid(unsafe_code)]

mod application;
mod catalog;
mod config;
mod metrics;
mod operations;
pub mod persistence;
mod runtime;
mod transport;

pub use application::{RunningServer, ServerError, ShutdownReport, start};
pub use catalog::load_catalog;
pub use config::{Admission, ConfigError, ServerConfig};
