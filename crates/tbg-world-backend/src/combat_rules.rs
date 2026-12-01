//! Data-driven combat abilities, cooldown enforcement, PvP gating, and two-phase consumable settlement (`BE009`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::BackendCatalog;
use crate::error::{BackendError, BackendResult};
use crate::ids::{CharacterId, TimestampMs};

/// Outcome of executing a data-driven ability on the authoritative server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityActivationOutcome {
    pub ability_id: String,
    pub damage_dealt: i32,
    pub healed_hp: i32,
    pub consumed_item: Option<String>,
    pub cooldown_until_ms: TimestampMs,
}

/// Per-character cooldown ledger tracked strictly on the authoritative server.
#[derive(Debug, Default, Clone)]
pub struct CombatCooldowns {
    ready_at: BTreeMap<(CharacterId, String), TimestampMs>,
}

impl CombatCooldowns {
    /// Verifies that the ability is off cooldown and legal in the current PvE/PvP context.
    pub fn validate_ready(
        &self,
        catalog: &BackendCatalog,
        character_id: CharacterId,
        ability_id: &str,
        pvp_target: bool,
        territory_pvp_enabled: bool,
        now_ms: TimestampMs,
    ) -> BackendResult<()> {
        let def = catalog
            .abilities
            .get(ability_id)
            .ok_or_else(|| BackendError::NotFound(format!("ability {ability_id}")))?;
        if pvp_target && !territory_pvp_enabled {
            return Err(BackendError::PermissionDenied(
                "PvP combat disabled outside opt-in territory".into(),
            ));
        }
        if def.requires_pvp_territory && !territory_pvp_enabled {
            return Err(BackendError::PermissionDenied(
                "ability requires active PvP territory".into(),
            ));
        }
        if let Some(&ready) = self.ready_at.get(&(character_id, ability_id.to_string())) {
            if now_ms < ready {
                return Err(BackendError::RateLimited(format!(
                    "ability {ability_id} on cooldown for {} ms",
                    ready - now_ms
                )));
            }
        }
        Ok(())
    }

    /// Commits cooldown ONLY after any required consumable has been durably settled.
    pub fn record_activation(
        &mut self,
        character_id: CharacterId,
        ability_id: &str,
        cooldown_ms: u64,
        now_ms: TimestampMs,
    ) -> TimestampMs {
        let ready = now_ms.saturating_add(cooldown_ms);
        self.ready_at
            .insert((character_id, ability_id.to_string()), ready);
        ready
    }
}
