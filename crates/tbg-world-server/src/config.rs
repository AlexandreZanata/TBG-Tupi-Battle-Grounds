//! Validate local listener and browser-origin configuration before startup.

use std::{fmt, net::SocketAddr};

use axum::http::Uri;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    InvalidListener,
    OverlappingListeners,
    InvalidBrowserOrigin,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidListener => "Origins P07 listeners must use loopback addresses",
            Self::OverlappingListeners => "gameplay and operations require distinct listeners",
            Self::InvalidBrowserOrigin => {
                "browser Origin requires an exact HTTP scheme, host and port"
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
        })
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
