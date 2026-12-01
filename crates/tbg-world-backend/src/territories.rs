//! Experimental guild territory control points with opt-in PvP flagging and ownership history (`BE017`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{GuildId, TimestampMs};
use crate::social::SocialStore;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerritoryState {
    pub territory_id: String,
    pub region_id: String,
    pub owner_guild_id: Option<GuildId>,
    pub contesting_guild_id: Option<GuildId>,
    pub control_progress: u32,
    pub pvp_enabled: bool,
    pub window_open_until_ms: Option<TimestampMs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerritoryHistoryEntry {
    pub territory_id: String,
    pub previous_guild_id: Option<GuildId>,
    pub new_guild_id: Option<GuildId>,
    pub reason: String,
    pub recorded_at_ms: TimestampMs,
}

/// Experimental territory control engine (PvP defaults strictly to `false`).
#[derive(Debug, Default, Clone)]
pub struct TerritoryStore {
    pub territories: BTreeMap<String, TerritoryState>,
    pub history: Vec<TerritoryHistoryEntry>,
}

impl TerritoryStore {
    pub fn from_catalog(catalog: &BackendCatalog) -> Self {
        let mut store = Self::default();
        for def in catalog.territories.values() {
            store.territories.insert(
                def.id.clone(),
                TerritoryState {
                    territory_id: def.id.clone(),
                    region_id: def.region_id.clone(),
                    owner_guild_id: None,
                    contesting_guild_id: None,
                    control_progress: 0,
                    pvp_enabled: def.pvp_enabled_by_default,
                    window_open_until_ms: None,
                },
            );
        }
        store
    }

    /// Opens a scheduled contest window and optionally enables opt-in PvP for that territory.
    pub fn open_contest_window(
        &mut self,
        territory_id: &str,
        enable_pvp: bool,
        until_ms: TimestampMs,
    ) -> BackendResult<()> {
        let t = self
            .territories
            .get_mut(territory_id)
            .ok_or_else(|| BackendError::NotFound(format!("territory {territory_id}")))?;
        t.window_open_until_ms = Some(until_ms);
        t.pvp_enabled = enable_pvp;
        Ok(())
    }

    /// Contributes guild capture progress during an open window and transfers ownership once threshold is met.
    pub fn contribute_capture(
        &mut self,
        catalog: &BackendCatalog,
        social: &SocialStore,
        territory_id: &str,
        guild_id: GuildId,
        points: u32,
        now_ms: TimestampMs,
    ) -> BackendResult<bool> {
        let def = catalog
            .territories
            .get(territory_id)
            .ok_or_else(|| BackendError::NotFound(format!("territory {territory_id}")))?;
        let guild = social
            .guilds
            .get(&guild_id)
            .ok_or_else(|| BackendError::NotFound("guild not found".into()))?;
        if guild.members.len() < def.min_guild_members {
            return Err(BackendError::PermissionDenied(format!(
                "guild needs at least {} members to contest {}",
                def.min_guild_members, territory_id
            )));
        }
        let state = self
            .territories
            .get_mut(territory_id)
            .ok_or_else(|| BackendError::NotFound(format!("territory {territory_id}")))?;
        if state.window_open_until_ms.is_none_or(|end| now_ms >= end) {
            return Err(BackendError::InvalidState(
                "territory contest window closed".into(),
            ));
        }

        if state.contesting_guild_id != Some(guild_id) {
            state.contesting_guild_id = Some(guild_id);
            state.control_progress = points;
        } else {
            state.control_progress = state.control_progress.saturating_add(points);
        }

        if state.control_progress >= def.control_points_required {
            let prev = state.owner_guild_id;
            state.owner_guild_id = Some(guild_id);
            state.control_progress = 0;
            state.contesting_guild_id = None;
            self.history.push(TerritoryHistoryEntry {
                territory_id: territory_id.to_string(),
                previous_guild_id: prev,
                new_guild_id: Some(guild_id),
                reason: "guild_capture".into(),
                recorded_at_ms: now_ms,
            });
            return Ok(true);
        }
        Ok(false)
    }

    pub fn is_pvp_enabled_in_region(&self, region_id: &str) -> bool {
        self.territories
            .values()
            .any(|t| t.region_id == region_id && t.pvp_enabled)
    }
}
