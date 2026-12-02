//! Restricted host operator token file loader (`0640` / non-world-readable enforcement, `BE24` §5.1).

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::accounts::AccountRole;
use crate::error::{BackendError, BackendResult};

use super::MIN_OPERATOR_TOKEN_BYTES;

/// One operator entry inside `TBG_ORIGINS_ADMIN_TOKENS_FILE` (never in git, never logged).
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperatorTokenSpec {
    pub actor_id: String,
    pub role: AccountRole,
    pub token: String,
}

impl std::fmt::Debug for OperatorTokenSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OperatorTokenSpec")
            .field("actor_id", &self.actor_id)
            .field("role", &self.role)
            .field("token", &"<redacted>")
            .finish()
    }
}

/// Loads operator tokens from `path`, refusing world-readable permissions (`mode & 0o007 != 0`),
/// weak tokens (`< 32` bytes), or `Player` roles (`BE24` §5.1).
pub fn load_operator_tokens_file(path: &Path) -> BackendResult<Vec<OperatorTokenSpec>> {
    let meta = fs::metadata(path).map_err(|e| {
        BackendError::InvalidInput(format!(
            "cannot stat admin tokens file {}: {e}",
            path.display()
        ))
    })?;
    if !meta.is_file() {
        return Err(BackendError::InvalidInput(format!(
            "admin tokens path {} is not a regular file",
            path.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o007 != 0 {
            return Err(BackendError::PermissionDenied(format!(
                "refusing world-accessible admin tokens file {} (mode {:04o}; expected 0640 or 0600)",
                path.display(),
                mode
            )));
        }
    }

    let raw = fs::read(path).map_err(|e| {
        BackendError::InvalidInput(format!(
            "cannot read admin tokens file {}: {e}",
            path.display()
        ))
    })?;
    let specs: Vec<OperatorTokenSpec> = serde_json::from_slice(&raw)
        .map_err(|e| BackendError::InvalidInput(format!("invalid admin tokens JSON: {e}")))?;
    if specs.is_empty() {
        return Err(BackendError::InvalidInput(
            "admin tokens file must define at least one operator".into(),
        ));
    }
    for spec in &specs {
        if spec.actor_id.trim().is_empty() {
            return Err(BackendError::InvalidInput(
                "operator actor_id cannot be empty".into(),
            ));
        }
        if spec.role == AccountRole::Player {
            return Err(BackendError::PermissionDenied(format!(
                "operator {} cannot hold Player role",
                spec.actor_id
            )));
        }
        if spec.token.len() < MIN_OPERATOR_TOKEN_BYTES {
            return Err(BackendError::InvalidInput(format!(
                "operator {} token shorter than {MIN_OPERATOR_TOKEN_BYTES} bytes",
                spec.actor_id
            )));
        }
    }
    Ok(specs)
}
