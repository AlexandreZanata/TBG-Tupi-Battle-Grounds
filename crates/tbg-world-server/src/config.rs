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

/// Who may open gameplay sockets (C010, C023, ADR-0023).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Admission {
    /// Gameplay sockets are closed (the default without a mode flag).
    Closed,
    /// Local development: direct loopback peers only; proxied requests are refused.
    Development,
    /// Protected preview: the host's TLS proxy forwards public players over
    /// loopback and reports each client address, which pays its own
    /// handshake budget. Admission still needs an operator-issued credential.
    Preview,
}

#[derive(Clone)]
pub(crate) struct HotConfig {
    pub socket: std::path::PathBuf,
    pub image: std::path::PathBuf,
    pub restore: bool,
}

pub struct ServerConfig {
    pub(crate) hot: Option<HotConfig>,
    pub(crate) gameplay: SocketAddr,
    pub(crate) operations: SocketAddr,
    pub(crate) admission: Admission,
    pub(crate) browser_origin: Option<String>,
}

impl ServerConfig {
    /// Private Unix edge and checkpoint file used only by the live handoff controller.
    #[cfg(unix)]
    pub fn with_handoff(
        mut self,
        socket: std::path::PathBuf,
        image: std::path::PathBuf,
        restore: bool,
    ) -> Result<Self, ConfigError> {
        if !socket.is_absolute() || !image.is_absolute() || socket == image {
            return Err(ConfigError::InvalidListener);
        }
        self.hot = Some(HotConfig {
            socket,
            image,
            restore,
        });
        Ok(self)
    }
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
            hot: None,
            gameplay,
            operations,
            admission: if dev_enabled {
                Admission::Development
            } else {
                Admission::Closed
            },
            browser_origin,
        })
    }

    /// Open gameplay to the protected preview behind the local TLS proxy.
    pub fn with_preview(mut self) -> Self {
        self.admission = Admission::Preview;
        self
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
