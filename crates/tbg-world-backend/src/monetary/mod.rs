//! Tupi Coins (ADR-0036): the currency's identity and its declarative issuance policy. The
//! transactional operations live in `pg_store::monetary`.

mod policy;

pub use policy::{IssuancePolicy, IssuanceRule, MonetaryPolicy, TUPI_COINS};
