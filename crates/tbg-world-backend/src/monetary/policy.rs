//! Which sources may create Tupi Coins, how many per event, and whether a pre-authorized
//! budget must hold them. Clients never choose a source; the server names it.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::error::{BackendError, BackendResult};

/// The shipped policy, validated once. Editing `content/economy/tupi-coins.json` and
/// rebuilding changes it; no code change is needed.
pub static TUPI_COINS: LazyLock<BackendResult<MonetaryPolicy>> = LazyLock::new(|| {
    MonetaryPolicy::parse(include_str!("../../../../content/economy/tupi-coins.json"))
});

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IssuanceRule {
    pub enabled: bool,
    pub max_per_event: i64,
    pub requires_budget: bool,
}

pub type IssuancePolicy = BTreeMap<String, IssuanceRule>;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonetaryPolicy {
    pub schema_version: u16,
    pub currency_key: String,
    pub display_name: String,
    pub symbol: String,
    pub initial_balance: i64,
    pub issuance: IssuancePolicy,
}

impl MonetaryPolicy {
    pub fn parse(text: &str) -> BackendResult<Self> {
        let policy: Self = serde_json::from_str(text)
            .map_err(|e| BackendError::ContentValidation(format!("tupi-coins policy: {e}")))?;
        policy.validate()?;
        Ok(policy)
    }

    fn validate(&self) -> BackendResult<()> {
        let source_ok = |key: &str| {
            !key.is_empty()
                && key.len() <= 64
                && key.starts_with(|c: char| c.is_ascii_lowercase())
                && key
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        let valid = self.schema_version == 1
            // The internal key stays; Tupi Coins is the same money, never a second currency.
            && self.currency_key == "reward_token"
            && self.symbol == "TC"
            && self.initial_balance == 0
            && !self.issuance.is_empty()
            && self
                .issuance
                .iter()
                .all(|(key, rule)| source_ok(key) && rule.max_per_event > 0);
        if valid {
            Ok(())
        } else {
            Err(BackendError::ContentValidation(
                "tupi-coins policy out of bounds".into(),
            ))
        }
    }

    /// The rule a server-side issuance must satisfy, or a refusal.
    pub fn authorize(&self, source: &str, amount: i64, budgeted: bool) -> BackendResult<()> {
        let rule = self.issuance.get(source).ok_or_else(|| {
            BackendError::PermissionDenied(format!("unknown issuance source {source}"))
        })?;
        if !rule.enabled {
            return Err(BackendError::PermissionDenied(format!(
                "issuance source {source} is disabled"
            )));
        }
        if amount <= 0 || amount > rule.max_per_event {
            return Err(BackendError::OutOfRange(format!(
                "issuance of {amount} outside 1..={} for {source}",
                rule.max_per_event
            )));
        }
        if rule.requires_budget && !budgeted {
            return Err(BackendError::OutOfRange(format!(
                "{source} requires a budget"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_policy_keeps_creature_rewards_and_guards_future_sources() {
        let policy = TUPI_COINS.as_ref().unwrap();
        assert_eq!(
            (policy.display_name.as_str(), policy.symbol.as_str()),
            ("Tupi Coins", "TC")
        );
        assert!(policy.authorize("creature_rewards", 1, false).is_ok());
        assert!(policy.authorize("creature_rewards", 0, false).is_err());
        // ADR-0067: quest rewards are an enabled, capped source; the claim planner sets the amount.
        assert!(policy.authorize("quest_rewards", 1, false).is_ok());
        assert!(policy.authorize("quest_rewards", 1_001, false).is_err());
        assert!(
            policy.authorize("world_boss_rewards", 10, true).is_err(),
            "not enabled yet"
        );
        assert!(policy.authorize("player_request", 1, false).is_err());
        // ECO02: merchants are funded explicitly and within a cap; sales never mint.
        assert!(policy.authorize("merchant_funding", 20_000, false).is_ok());
        assert!(policy.authorize("merchant_funding", 20_001, false).is_err());
        assert!(policy.authorize("npc_sales", 1, false).is_err());
    }
}
