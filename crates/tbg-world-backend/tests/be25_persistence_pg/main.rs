//! Durable PostgreSQL persistence, canonical lock concurrency, hydration, outbox relay, and sweepers (`BE25` F3).
//!
//! Run via `scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-backend --test be25_persistence_pg`.

mod concurrency_and_locks;
mod outbox_and_sweepers;
mod receipts_and_hydrate;
mod support;
