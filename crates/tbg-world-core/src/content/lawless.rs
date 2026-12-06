//! Declarative Lawless Frontier feature flags, risk zone policies, and system limits (`ADR-0057`, `C021`).

use serde::{Deserialize, Serialize};

use super::{CatalogError, CatalogErrorClass as Error, SCHEMA_VERSION, valid_key};

/// Canonical territorial risk classification shared by server combat, justice, loot,
/// rewards, world events, caravans, HUD, minimap, and full map (`ADR-0057`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum RiskTier {
    /// Civilization: PvP disabled, commerce/bank/mounts protected.
    Green = 0,
    /// Frontier: PvP allowed, criminality active, moderate loot, higher rewards.
    #[default]
    Yellow = 1,
    /// Lawless Territory: free PvP without new crimes, high loot, best rewards & exclusive events.
    Red = 2,
}

impl RiskTier {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Red => "red",
        }
    }

    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Green),
            1 => Some(Self::Yellow),
            2 => Some(Self::Red),
            _ => None,
        }
    }
}

/// Explicit policy applied when an unclaimed physical PvP loot bag expires.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpiryPolicy {
    /// Return remaining unclaimed items to the defeated player (or 7-day reclaim escrow if bag full).
    #[default]
    ReturnToVictim,
    /// Permanently remove unclaimed items from circulation on expiry.
    DestroyOnExpiry,
}

impl ExpiryPolicy {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReturnToVictim => "return_to_victim",
            Self::DestroyOnExpiry => "destroy_on_expiry",
        }
    }
}

/// Declarative per-feature toggles enabling safe rollout or rebalancing without recompilation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawlessFlags {
    pub red_zones_enabled: bool,
    pub pvp_loot_enabled: bool,
    pub world_events_enabled: bool,
    pub ancestral_treasure_enabled: bool,
    pub ancestral_vein_enabled: bool,
    pub caravans_enabled: bool,
    pub transport_contracts_enabled: bool,
    pub cargo_looting_enabled: bool,
    pub clans_enabled: bool,
    pub alliances_enabled: bool,
    pub local_chat_enabled: bool,
}

impl Default for LawlessFlags {
    fn default() -> Self {
        Self {
            red_zones_enabled: true,
            pvp_loot_enabled: true,
            world_events_enabled: true,
            ancestral_treasure_enabled: true,
            ancestral_vein_enabled: true,
            caravans_enabled: true,
            transport_contracts_enabled: true,
            cargo_looting_enabled: true,
            clans_enabled: true,
            alliances_enabled: true,
            local_chat_enabled: true,
        }
    }
}

/// Risk-tier combat, loot, reward, and expiry parameters (all configurable).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiskPolicy {
    pub pvp_allowed: bool,
    pub crime_active: bool,
    pub material_loot_pct: u8,
    pub material_loot_cap: u16,
    pub common_gear_loot_cap: u8,
    pub cargo_loot_pct: u8,
    /// PvE reward multiplier in basis points (`10_000` = 1.0x, `15_000` = 1.5x, `25_000` = 2.5x).
    pub pve_reward_bps: u16,
    /// Seconds the winner holds exclusive loot rights before third parties may contest (0 in Green).
    pub winner_priority_s: u16,
    /// Total lifetime in seconds of a physical loot bag before expiry policy runs.
    pub loot_expiry_s: u16,
    /// Anti-farm loot protection cooldown in minutes after a looted death.
    pub protection_min: u16,
    pub expiry_policy: ExpiryPolicy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiskPolicies {
    pub green: RiskPolicy,
    pub yellow: RiskPolicy,
    pub red: RiskPolicy,
}

impl Default for RiskPolicies {
    fn default() -> Self {
        Self {
            green: RiskPolicy {
                pvp_allowed: false,
                crime_active: false,
                material_loot_pct: 0,
                material_loot_cap: 0,
                common_gear_loot_cap: 0,
                cargo_loot_pct: 0,
                pve_reward_bps: 10_000,
                winner_priority_s: 0,
                loot_expiry_s: 0,
                protection_min: 10,
                expiry_policy: ExpiryPolicy::ReturnToVictim,
            },
            yellow: RiskPolicy {
                pvp_allowed: true,
                crime_active: true,
                material_loot_pct: 25,
                material_loot_cap: 40,
                common_gear_loot_cap: 0,
                cargo_loot_pct: 25,
                pve_reward_bps: 15_000,
                winner_priority_s: 45,
                loot_expiry_s: 120,
                protection_min: 10,
                expiry_policy: ExpiryPolicy::ReturnToVictim,
            },
            red: RiskPolicy {
                pvp_allowed: true,
                crime_active: false,
                material_loot_pct: 100,
                material_loot_cap: 200,
                common_gear_loot_cap: 1,
                cargo_loot_pct: 100,
                pve_reward_bps: 25_000,
                winner_priority_s: 15,
                loot_expiry_s: 180,
                protection_min: 3,
                expiry_policy: ExpiryPolicy::DestroyOnExpiry,
            },
        }
    }
}

/// World event pacing, channeling, finite vein stock, and strict monetary coin budgets.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldEventConfig {
    pub max_concurrent: u8,
    pub min_interval_s: u32,
    pub max_interval_s: u32,
    pub treasure_channel_s: u16,
    pub treasure_duration_s: u32,
    pub treasure_coin_budget: u32,
    pub vein_stock: u16,
    pub vein_duration_s: u32,
    pub vein_coin_budget: u32,
}

impl Default for WorldEventConfig {
    fn default() -> Self {
        Self {
            max_concurrent: 2,
            min_interval_s: 180,
            max_interval_s: 420,
            treasure_channel_s: 6,
            treasure_duration_s: 600,
            treasure_coin_budget: 250,
            vein_stock: 16,
            vein_duration_s: 600,
            vein_coin_budget: 160,
        }
    }
}

/// Per-mount-family relative cargo capacities and transport contract bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaravanFamilyPct {
    pub raptor: u16,
    pub carnotaurus: u16,
    pub triceratops: u16,
    pub parasaurolophus: u16,
    pub ankylosaurus: u16,
}

impl Default for CaravanFamilyPct {
    fn default() -> Self {
        Self {
            raptor: 40,
            carnotaurus: 50,
            triceratops: 80,
            parasaurolophus: 100,
            ankylosaurus: 120,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaravanConfig {
    pub base_capacity_units: u16,
    pub family_capacity_pct: CaravanFamilyPct,
    pub contract_deadline_s: u32,
    pub max_active_contracts_per_character: u8,
}

impl Default for CaravanConfig {
    fn default() -> Self {
        Self {
            base_capacity_units: 50,
            family_capacity_pct: CaravanFamilyPct::default(),
            contract_deadline_s: 900,
            max_active_contracts_per_character: 1,
        }
    }
}

impl CaravanConfig {
    /// Effective cargo unit capacity for a mount species key (`raptor`, `parasaurolophus`, etc.).
    pub fn capacity_for_mount_key(&self, mount_key: &str) -> u16 {
        let lower = mount_key.to_ascii_lowercase();
        let pct = if lower.contains("ankylosaurus") {
            self.family_capacity_pct.ankylosaurus
        } else if lower.contains("parasaurolophus") {
            self.family_capacity_pct.parasaurolophus
        } else if lower.contains("triceratops") {
            self.family_capacity_pct.triceratops
        } else if lower.contains("carnotaurus") {
            self.family_capacity_pct.carnotaurus
        } else {
            self.family_capacity_pct.raptor
        };
        let units = (u32::from(self.base_capacity_units) * u32::from(pct) + 50) / 100;
        u16::try_from(units.max(1)).unwrap_or(u16::MAX)
    }

    /// 2-bit visual cargo fill tier packed into `EntityRow.standing` bits 6..7 (`0..=3`).
    pub fn cargo_visual_tier(loaded_units: u16, capacity_units: u16) -> u8 {
        if loaded_units == 0 || capacity_units == 0 {
            return 0;
        }
        let pct = (u32::from(loaded_units) * 100) / u32::from(capacity_units);
        if pct >= 70 {
            3
        } else if pct >= 35 {
            2
        } else {
            1
        }
    }
}

/// Scoped chat radius and anti-spam limits.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatConfig {
    pub local_radius_cm: i32,
    pub max_message_bytes: u16,
    pub rate_limit_count: u8,
    pub rate_limit_window_s: u16,
}

impl Default for ChatConfig {
    fn default() -> Self {
        Self {
            local_radius_cm: 3_600,
            max_message_bytes: 200,
            rate_limit_count: 5,
            rate_limit_window_s: 10,
        }
    }
}

/// Root declarative configuration loaded from `content/lawless/config.json`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawlessConfig {
    pub schema_version: u16,
    pub id: String,
    pub flags: LawlessFlags,
    pub risk_policies: RiskPolicies,
    pub world_events: WorldEventConfig,
    pub caravans: CaravanConfig,
    pub chat: ChatConfig,
}

impl Default for LawlessConfig {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id: "lawless-frontier".to_owned(),
            flags: LawlessFlags::default(),
            risk_policies: RiskPolicies::default(),
            world_events: WorldEventConfig::default(),
            caravans: CaravanConfig::default(),
            chat: ChatConfig::default(),
        }
    }
}

impl LawlessConfig {
    pub fn policy_for(&self, tier: RiskTier) -> RiskPolicy {
        match tier {
            RiskTier::Green => self.risk_policies.green,
            RiskTier::Yellow => self.risk_policies.yellow,
            RiskTier::Red => {
                if self.flags.red_zones_enabled {
                    self.risk_policies.red
                } else {
                    self.risk_policies.yellow
                }
            }
        }
    }

    pub fn validate(&self) -> Result<(), CatalogError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(CatalogError::for_definition(
                Error::UnsupportedSchema,
                "schema_version",
                &self.id,
            ));
        }
        if !valid_key(&self.id) {
            return Err(CatalogError::for_definition(
                Error::InvalidKey,
                "id",
                &self.id,
            ));
        }
        let g = &self.risk_policies.green;
        let y = &self.risk_policies.yellow;
        let r = &self.risk_policies.red;
        if g.pvp_allowed || g.material_loot_pct > 0 || g.cargo_loot_pct > 0 {
            return Err(CatalogError::for_definition(
                Error::InvalidTuning,
                "risk_policies.green",
                &self.id,
            ));
        }
        for (field, p) in [("risk_policies.yellow", y), ("risk_policies.red", r)] {
            if p.material_loot_pct > 100
                || p.cargo_loot_pct > 100
                || p.pve_reward_bps < 10_000
                || p.pve_reward_bps > 50_000
                || (p.loot_expiry_s > 0 && p.winner_priority_s > p.loot_expiry_s)
            {
                return Err(CatalogError::for_definition(
                    Error::InvalidTuning,
                    field,
                    &self.id,
                ));
            }
        }
        if self.world_events.max_concurrent == 0
            || self.world_events.max_concurrent > 8
            || self.world_events.min_interval_s == 0
            || self.world_events.max_interval_s < self.world_events.min_interval_s
            || self.world_events.treasure_channel_s == 0
            || self.world_events.vein_stock == 0
        {
            return Err(CatalogError::for_definition(
                Error::InvalidTuning,
                "world_events",
                &self.id,
            ));
        }
        if self.caravans.base_capacity_units == 0
            || self.caravans.contract_deadline_s < 60
            || self.caravans.max_active_contracts_per_character == 0
        {
            return Err(CatalogError::for_definition(
                Error::InvalidTuning,
                "caravans",
                &self.id,
            ));
        }
        if self.chat.local_radius_cm <= 0
            || self.chat.max_message_bytes == 0
            || self.chat.max_message_bytes > 256
            || self.chat.rate_limit_count == 0
            || self.chat.rate_limit_window_s == 0
        {
            return Err(CatalogError::for_definition(
                Error::InvalidTuning,
                "chat",
                &self.id,
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr0057_default_lawless_config_validates_and_scales_mount_capacities() {
        let cfg = LawlessConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.caravans.capacity_for_mount_key("starter-mount"), 20);
        assert_eq!(cfg.caravans.capacity_for_mount_key("carnotaurus"), 25);
        assert_eq!(cfg.caravans.capacity_for_mount_key("triceratops-adult"), 40);
        assert_eq!(cfg.caravans.capacity_for_mount_key("parasaurolophus"), 50);
        assert_eq!(cfg.caravans.capacity_for_mount_key("ankylosaurus"), 60);
        assert_eq!(CaravanConfig::cargo_visual_tier(0, 50), 0);
        assert_eq!(CaravanConfig::cargo_visual_tier(5, 50), 1);
        assert_eq!(CaravanConfig::cargo_visual_tier(20, 50), 2);
        assert_eq!(CaravanConfig::cargo_visual_tier(40, 50), 3);
    }

    #[test]
    fn adr0057_green_zone_never_permits_pvp_or_loot() {
        let mut cfg = LawlessConfig::default();
        cfg.risk_policies.green.pvp_allowed = true;
        assert_eq!(cfg.validate().unwrap_err().field, "risk_policies.green");
    }
}
