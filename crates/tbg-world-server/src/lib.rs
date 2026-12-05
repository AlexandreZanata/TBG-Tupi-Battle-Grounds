//! Authoritative local Origins server and its runtime boundaries.

#![forbid(unsafe_code)]

mod application;
mod catalog;
mod config;
#[cfg(unix)]
pub mod edge;
pub mod edge_wire;
mod metrics;
mod operations;
pub mod persistence;
mod runtime;
mod transport;

pub use application::{RunningServer, ServerError, ShutdownReport, start};
pub use catalog::{load_catalog, load_catalog_for_migration};
pub use config::{Admission, ConfigError, ServerConfig};
pub use tbg_world_core::{MountLedger, RegionId, RegionRunId, SpawnOrdinal};
