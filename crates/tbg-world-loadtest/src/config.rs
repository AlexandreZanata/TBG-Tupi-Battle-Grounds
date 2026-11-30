//! Bound the local workload and read ordinary private development token files.

use std::{fs::File, io::Read, net::SocketAddr, path::Path, time::Duration};

use serde::Serialize;

use crate::{JOIN_INTERVAL, RunError};

pub const MAX_CLIENTS: usize = 25;
pub const MAX_SECONDS: u64 = 60;
const TOKEN_TEXT_LIMIT: u64 = 66;

pub(crate) const RECONNECT_RESET: Duration = Duration::from_secs(5);
pub(crate) const RECONNECT_PAUSE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scenario {
    Spread,
    Concentrated,
    Passage,
    Reconnect,
    SlowReader,
}

impl Scenario {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "spread" => Some(Self::Spread),
            "concentrated" => Some(Self::Concentrated),
            "passage" => Some(Self::Passage),
            "reconnect" => Some(Self::Reconnect),
            "slow-reader" => Some(Self::SlowReader),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Distribution {
    Capital,
    Split,
}

impl Distribution {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "capital" => Some(Self::Capital),
            "split" => Some(Self::Split),
            _ => None,
        }
    }
}

pub struct Config {
    pub(crate) endpoint: SocketAddr,
    pub(crate) clients: usize,
    pub(crate) duration: Duration,
    pub(crate) seed: u64,
    pub(crate) scenario: Scenario,
    pub(crate) distribution: Distribution,
}

impl Config {
    /// The application path is always /ws. No DNS name, URL credentials,
    /// query, proxy, or alternative route can redirect a development token.
    pub fn new(
        endpoint: SocketAddr,
        clients: usize,
        seconds: u64,
        seed: u64,
        scenario: Scenario,
        distribution: Distribution,
    ) -> Result<Self, RunError> {
        if !endpoint.ip().is_loopback() || endpoint.port() == 0 {
            return Err(RunError::Endpoint);
        }
        if !(1..=MAX_CLIENTS).contains(&clients)
            || !(1..=MAX_SECONDS).contains(&seconds)
            || (distribution == Distribution::Split && scenario != Scenario::Spread)
        {
            return Err(RunError::Workload);
        }
        let duration = Duration::from_secs(seconds);
        let last_join = JOIN_INTERVAL * (clients - 1) as u32;
        let final_admission = if scenario == Scenario::Reconnect {
            last_join + reconnect_offset(clients)
        } else {
            last_join
        };
        if duration < final_admission + Duration::from_secs(1) {
            return Err(RunError::Workload);
        }
        Ok(Self {
            endpoint,
            clients,
            duration,
            seed,
            scenario,
            distribution,
        })
    }
}

pub(crate) fn reconnect_offset(clients: usize) -> Duration {
    JOIN_INTERVAL * clients as u32 + RECONNECT_RESET + RECONNECT_PAUSE
}

pub struct Credentials(pub(crate) Vec<[u8; 32]>);

impl Credentials {
    pub fn from_directory(config: &Config, directory: &Path) -> Result<Self, RunError> {
        let mut credentials = Vec::with_capacity(config.clients);
        for ordinal in 1..=config.clients {
            let token = load_token(&directory.join(format!("{ordinal}.hex")))?;
            if credentials.contains(&token) {
                return Err(RunError::Credential);
            }
            credentials.push(token);
        }
        Ok(Self(credentials))
    }
}

fn load_token(path: &Path) -> Result<[u8; 32], RunError> {
    // Inspect before open as well, so an accidental pipe cannot block startup.
    let metadata = path.symlink_metadata().map_err(|_| RunError::Credential)?;
    if !metadata.is_file() || metadata.len() > TOKEN_TEXT_LIMIT {
        return Err(RunError::Credential);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(RunError::Credential);
        }
    }
    let mut text = String::with_capacity(TOKEN_TEXT_LIMIT as usize);
    File::open(path)
        .map_err(|_| RunError::Credential)?
        .take(TOKEN_TEXT_LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(|_| RunError::Credential)?;
    if text.len() > TOKEN_TEXT_LIMIT as usize {
        return Err(RunError::Credential);
    }
    let text = text.trim_ascii_end();
    if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(RunError::Credential);
    }
    let mut token = [0; 32];
    for (index, byte) in token.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16)
            .map_err(|_| RunError::Credential)?;
    }
    Ok(token)
}
