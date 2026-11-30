//! Validate local listener and browser-origin configuration before startup.

use std::{fmt, net::SocketAddr, ops::RangeInclusive};

use axum::http::Uri;

/// C008 proposed range for the optional kernel send queue of gameplay sockets.
/// The lower end stays below one 9 KiB view so a fixture can stall a writer quickly.
const SEND_BUFFER_BYTES: RangeInclusive<u32> = 1024..=1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    InvalidListener,
    OverlappingListeners,
    InvalidBrowserOrigin,
    InvalidSendBuffer,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidListener => "Origins P07 listeners must use loopback addresses",
            Self::OverlappingListeners => "gameplay and operations require distinct listeners",
            Self::InvalidBrowserOrigin => {
                "browser Origin requires an exact HTTP scheme, host and port"
            }
            Self::InvalidSendBuffer => {
                "gameplay send buffer must be between 1024 and 1048576 bytes"
            }
        })
    }
}

impl std::error::Error for ConfigError {}

pub struct ServerConfig {
    pub(crate) gameplay: SocketAddr,
    pub(crate) operations: SocketAddr,
    pub(crate) dev_enabled: bool,
    pub(crate) browser_origin: Option<String>,
    pub(crate) gameplay_send_buffer: Option<u32>,
}

impl ServerConfig {
    pub fn new(
        gameplay: SocketAddr,
        operations: SocketAddr,
        dev_enabled: bool,
        browser_origin: Option<String>,
    ) -> Result<Self, ConfigError> {
        if !gameplay.ip().is_loopback() || !operations.ip().is_loopback() {
            return Err(ConfigError::InvalidListener);
        }
        if gameplay == operations && gameplay.port() != 0 {
            return Err(ConfigError::OverlappingListeners);
        }
        if browser_origin
            .as_deref()
            .is_some_and(|value| !is_exact_origin(value))
        {
            return Err(ConfigError::InvalidBrowserOrigin);
        }
        Ok(Self {
            gameplay,
            operations,
            dev_enabled,
            browser_origin,
            gameplay_send_buffer: None,
        })
    }

    /// Bound the kernel send queue of every accepted gameplay socket (C008-I01/I02).
    /// Unset keeps the operating system default and its autotuning.
    pub fn with_gameplay_send_buffer(mut self, bytes: u32) -> Result<Self, ConfigError> {
        if !SEND_BUFFER_BYTES.contains(&bytes) {
            return Err(ConfigError::InvalidSendBuffer);
        }
        self.gameplay_send_buffer = Some(bytes);
        Ok(self)
    }
}

fn is_exact_origin(value: &str) -> bool {
    if value.len() > 256 || value.contains(['*', '@']) {
        return false;
    }
    let Ok(uri) = value.parse::<Uri>() else {
        return false;
    };
    let (Some(scheme @ ("http" | "https")), Some(authority)) = (uri.scheme_str(), uri.authority())
    else {
        return false;
    };
    authority.port_u16().is_some_and(|port| port != 0)
        && !authority.host().is_empty()
        && value == format!("{scheme}://{authority}")
}
