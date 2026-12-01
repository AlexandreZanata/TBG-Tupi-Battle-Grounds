//! TBG Origins persistent MMORPG backend foundation (`BE00-BE23`, Single VPS, 1000 CCU target).
#![forbid(unsafe_code)]

pub mod accounts;
pub mod admin;
pub mod auth_pool;
pub mod capacity;
pub mod combat_rules;
pub mod content;
pub mod crafting;
pub mod engine;
pub mod equipment;
pub mod error;
pub mod gateway;
pub mod ids;
pub mod inventory;
pub mod items;
pub mod ledger;
pub mod live_content;
pub mod loot;
pub mod maintenance;
pub mod marketplace;
pub mod npc_shop;
pub mod observability;
pub mod persistence;
pub mod pg_store;
pub mod progression;
pub mod protocol;
pub mod quests;
pub mod reconciliation;
pub mod rolling_deploy;
pub mod snapshots;
pub mod social;
pub mod storage;
pub mod territories;
pub mod trade;
pub mod transactions;
pub mod world_events;
