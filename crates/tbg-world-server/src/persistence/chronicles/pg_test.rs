//! ADR-0067 Chronicles persistence on disposable PostgreSQL: claims pay once under races and
//! replays (C-R01), a full bag rolls a claim back, deliveries are atomic, the write-behind flush
//! never lowers counters or resurrects a claim, existing explorers stay optional and new ones
//! start pending in the beginners' city (C-E01), and the migration is idempotent.
//! Run with:
//! `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --lib chronicles::pg_test -- --ignored --test-threads=1`

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use tbg_world_backend::quests::{CampaignState, QuestProgress, QuestStatus};
use tbg_world_core::content::Catalog;
use tbg_world_protocol::ChronicleResult;
use tokio_postgres::Client;

use super::{
    ClaimRequest, DeliverRequest, DeliveryLine, FlushBatch, PeriodCap, claim, deliver, flush, load,
};
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};

const ACCEPTED_MS: u64 = 1_800_000_000_000;

fn config(var: &str, role: DatabasePurpose) -> DatabaseConfig {
    let value = std::env::var(var).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&value, role).expect("disposable test database required")
}

struct Setup {
    db: Database,
    migrator: DatabaseConfig,
    runtime: DatabaseConfig,
    admin: Client,
    catalog: Catalog,
}

async fn setup() -> Setup {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let catalog = Catalog::shipped().unwrap();
    Database::migrate(&migrator, &catalog).await.unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let db = Database::open_authority(&runtime, &catalog).await.unwrap();
    let admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    Setup {
        db,
        migrator,
        runtime,
        admin,
        catalog,
    }
}

async fn explorer(s: &Setup) -> i64 {
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    s.db.issue_credential(&token, Duration::from_secs(90))
        .await
        .unwrap()
        .character
        .get() as i64
}

async fn client(s: &Setup) -> Client {
    s.runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap()
}

fn progress(quest: &str, status: QuestStatus, counts: &[(&str, u32)]) -> QuestProgress {
    QuestProgress {
        quest_id: quest.into(),
        occurrence: 0,
        revision: 1,
        status,
        counts: counts
            .iter()
            .map(|(k, v)| (k.to_string(), *v))
            .collect::<BTreeMap<_, _>>(),
        accepted_at_ms: ACCEPTED_MS,
        completed_at_ms: (status == QuestStatus::Ready).then_some(ACCEPTED_MS + 1),
        claimed_at_ms: None,
    }
}

fn welcome_claim(who: i64) -> ClaimRequest {
    ClaimRequest {
        character: who,
        progress: progress("ch01_q01_welcome", QuestStatus::Ready, &[("o_talk", 1)]),
        coins: 5,
        coins_clipped: false,
        items: Vec::new(),
        trust: vec![("resident-aruan".into(), 5)],
        titles: Vec::new(),
        charts: Vec::new(),
        cap: None,
        campaign_after: CampaignState::Started,
        catalog_revision: 16,
        claimed_at_ms: ACCEPTED_MS + 2,
    }
}

async fn wallet(admin: &Client, who: i64) -> i64 {
    admin
        .query_opt(
            "SELECT available FROM tbg_origins.wallet_accounts
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .unwrap()
        .map_or(0, |row| row.get(0))
}

async fn bag(admin: &Client, who: i64, item: &str) -> i64 {
    admin
        .query_one(
            "SELECT COALESCE(sum(quantity), 0)::bigint FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND item_id = $2",
            &[&who, &item],
        )
        .await
        .unwrap()
        .get(0)
}

async fn give(admin: &Client, who: i64, item: &str, qty: i32) {
    admin
        .execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
             SELECT 1, $1, COALESCE(max(slot_index) + 1, 0), $2, $3
             FROM tbg_origins.inventory_slots WHERE world_id = 1 AND character_id = $1",
            &[&who, &item, &qty],
        )
        .await
        .unwrap();
}

async fn claims(admin: &Client, who: i64, quest: &str) -> i64 {
    admin
        .query_one(
            "SELECT count(*) FROM tbg_origins.chronicle_claims
             WHERE character_id = $1 AND quest_id = $2",
            &[&who, &quest],
        )
        .await
        .unwrap()
        .get(0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c_r01_claims_pay_once_under_races_and_replays() {
    let s = setup().await;
    let who = explorer(&s).await;
    let before = wallet(&s.admin, who).await;
    let (mut blue, mut green) = (client(&s).await, client(&s).await);
    let one = tokio::spawn(async move { claim(&mut blue, welcome_claim(who)).await.unwrap() });
    let two = tokio::spawn(async move { claim(&mut green, welcome_claim(who)).await.unwrap() });
    let mut results = [one.await.unwrap().result, two.await.unwrap().result];
    results.sort_by_key(|r| *r as u8);
    assert_eq!(
        results,
        [ChronicleResult::Applied, ChronicleResult::AlreadyDone]
    );
    assert_eq!(wallet(&s.admin, who).await, before + 5);
    assert_eq!(claims(&s.admin, who, "ch01_q01_welcome").await, 1);
    // A replay after reconnect pays nothing more.
    let mut again = client(&s).await;
    let replay = claim(&mut again, welcome_claim(who)).await.unwrap();
    assert_eq!(replay.result, ChronicleResult::AlreadyDone);
    assert_eq!(wallet(&s.admin, who).await, before + 5);
    // Reconnect: the journal shows the claim, the trust and the started campaign.
    let stored = load(&again, who).await.unwrap().unwrap();
    assert!(stored.claimed.contains(&("ch01_q01_welcome".into(), 0)));
    assert_eq!(stored.trust.get("resident-aruan"), Some(&5));
    assert_eq!(stored.campaign, CampaignState::Started);
    assert!(stored.open.iter().all(|p| p.quest_id != "ch01_q01_welcome"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c_r01_a_full_bag_rolls_the_whole_claim_back() {
    let s = setup().await;
    let who = explorer(&s).await;
    let mut c = client(&s).await;
    s.admin
        .execute(
            "INSERT INTO tbg_origins.character_progression
                 (world_id, character_id, active_mount_id, respawn_region_content_id)
             SELECT 1, $1, c.mount_content_id, r.region_content_id
             FROM tbg_origins.characters c
             JOIN tbg_origins.character_locations l USING (world_id, character_id)
             JOIN tbg_origins.regions r USING (world_id, region_id)
             WHERE c.world_id = 1 AND c.character_id = $1
             ON CONFLICT DO NOTHING",
            &[&who],
        )
        .await
        .unwrap();
    let narrowed = s
        .admin
        .execute(
            "UPDATE tbg_origins.character_progression SET inventory_capacity = 10
             WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .unwrap();
    assert_eq!(narrowed, 1);
    s.admin
        .execute(
            "DELETE FROM tbg_origins.inventory_slots WHERE world_id = 1 AND character_id = $1",
            &[&who],
        )
        .await
        .unwrap();
    s.admin
        .execute(
            "INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
             SELECT 1, $1, idx::smallint, 'wood', 100 FROM generate_series(0, 9) idx",
            &[&who],
        )
        .await
        .unwrap();
    let before = wallet(&s.admin, who).await;
    let request = ClaimRequest {
        progress: progress(
            "ch01_q02_gear_and_map",
            QuestStatus::Ready,
            &[("o_bag", 1), ("o_map", 1), ("o_equip", 1)],
        ),
        coins: 8,
        items: vec![("healing_herb".into(), 2)],
        ..welcome_claim(who)
    };
    let full = claim(&mut c, request.clone()).await.unwrap();
    assert_eq!(full.result, ChronicleResult::InventoryFull);
    assert_eq!(
        wallet(&s.admin, who).await,
        before,
        "no coins without the items"
    );
    assert_eq!(claims(&s.admin, who, "ch01_q02_gear_and_map").await, 0);
    assert_eq!(bag(&s.admin, who, "healing_herb").await, 0);
    // With room, the same claim settles once.
    s.admin
        .execute(
            "DELETE FROM tbg_origins.inventory_slots
             WHERE world_id = 1 AND character_id = $1 AND slot_index = 9",
            &[&who],
        )
        .await
        .unwrap();
    let paid = claim(&mut c, request).await.unwrap();
    assert_eq!(paid.result, ChronicleResult::Applied);
    assert_eq!(wallet(&s.admin, who).await, before + 8);
    assert_eq!(bag(&s.admin, who, "healing_herb").await, 2);
    assert_eq!(
        paid.wallet.map(|w| w.balance as i64),
        Some(before + 8),
        "the reply carries the committed wallet"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn deliveries_hand_over_only_what_the_bag_holds_atomically() {
    let s = setup().await;
    let who = explorer(&s).await;
    let mut c = client(&s).await;
    let open = progress(
        "ch01_q04_capybara_pen",
        QuestStatus::Active,
        &[("o_kill", 3), ("o_pelt", 3)],
    );
    let line = |p: &QuestProgress| DeliverRequest {
        character: who,
        lines: vec![DeliveryLine {
            progress: p.clone(),
            objective: "o_deliver".into(),
            item: "capybara_pelt".into(),
            required: 3,
        }],
    };
    let nothing = deliver(&mut c, line(&open)).await.unwrap();
    assert_eq!(nothing.result, ChronicleResult::MissingItems);
    give(&s.admin, who, "capybara_pelt", 2).await;
    let some = deliver(&mut c, line(&open)).await.unwrap();
    assert_eq!(some.result, ChronicleResult::Applied);
    assert_eq!(
        some.delivered,
        vec![(
            "ch01_q04_capybara_pen".into(),
            "o_deliver".into(),
            "capybara_pelt".into(),
            2,
            2
        )]
    );
    assert_eq!(bag(&s.admin, who, "capybara_pelt").await, 0);
    // The runtime still holds the old counts: the stored count wins, only 1 more is taken.
    give(&s.admin, who, "capybara_pelt", 5).await;
    let rest = deliver(&mut c, line(&open)).await.unwrap();
    assert_eq!(rest.result, ChronicleResult::Applied);
    assert_eq!(rest.delivered[0].3, 1);
    assert_eq!(rest.delivered[0].4, 3);
    assert_eq!(bag(&s.admin, who, "capybara_pelt").await, 4);
    let stored = load(&c, who).await.unwrap().unwrap();
    let row = stored
        .open
        .iter()
        .find(|p| p.quest_id == "ch01_q04_capybara_pen")
        .expect("the delivery persisted its occurrence");
    assert_eq!(row.counts.get("o_deliver"), Some(&3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn flush_merges_counts_and_never_resurrects_a_claim() {
    let s = setup().await;
    let who = explorer(&s).await;
    let mut c = client(&s).await;
    let batch = |counts: &[(&str, u32)], status| FlushBatch {
        character: who,
        campaign: CampaignState::Optional,
        tracked: Some("ch01_q04_capybara_pen".into()),
        revision: 4,
        progress: vec![progress("ch01_q04_capybara_pen", status, counts)],
    };
    flush(
        &mut c,
        batch(&[("o_kill", 2), ("o_pelt", 1)], QuestStatus::Active),
    )
    .await
    .unwrap();
    // A stale batch (an older snapshot of the same occurrence) never lowers a counter.
    flush(
        &mut c,
        batch(&[("o_kill", 1), ("o_pelt", 2)], QuestStatus::Active),
    )
    .await
    .unwrap();
    let stored = load(&c, who).await.unwrap().unwrap();
    let row = &stored.open[0];
    assert_eq!(row.counts.get("o_kill"), Some(&2));
    assert_eq!(row.counts.get("o_pelt"), Some(&2));
    assert_eq!(stored.tracked.as_deref(), Some("ch01_q04_capybara_pen"));
    assert_eq!(stored.revision, 4, "the revision survives reconnects");

    // Claim it; a late flush of the open row leaves it claimed.
    let ready = progress(
        "ch01_q04_capybara_pen",
        QuestStatus::Ready,
        &[("o_kill", 3), ("o_pelt", 3), ("o_deliver", 3)],
    );
    let settled = claim(
        &mut c,
        ClaimRequest {
            progress: ready,
            coins: 15,
            items: vec![("healing_herb".into(), 3)],
            trust: vec![("resident-aruan".into(), 10)],
            titles: vec!["title_apprentice".into()],
            cap: None,
            ..welcome_claim(who)
        },
    )
    .await
    .unwrap();
    assert_eq!(settled.result, ChronicleResult::Applied);
    flush(&mut c, batch(&[("o_kill", 3)], QuestStatus::Active))
        .await
        .unwrap();
    let status: String = s
        .admin
        .query_one(
            "SELECT status FROM tbg_origins.chronicle_progress
             WHERE character_id = $1 AND quest_id = 'ch01_q04_capybara_pen'",
            &[&who],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(status, "claimed");
    let stored = load(&c, who).await.unwrap().unwrap();
    assert!(stored.titles.contains("title_apprentice"));
    assert!(stored.open.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn p_04_contract_claims_fill_their_period_cap() {
    let s = setup().await;
    let who = explorer(&s).await;
    let mut c = client(&s).await;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
    let backend = tbg_world_backend::content::BackendCatalog::load_from_dir(&root).unwrap();
    let contract = backend
        .quests
        .values()
        .find(|q| q.repeat == tbg_world_backend::content::RepeatPolicy::Daily)
        .map(|q| q.id.clone());
    let Some(contract) = contract else {
        eprintln!("no daily contract in the shipped catalog; cap covered by unit tests");
        return;
    };
    let mut occurrence = progress(&contract, QuestStatus::Ready, &[]);
    occurrence.occurrence = 20_000;
    let request = ClaimRequest {
        progress: occurrence.clone(),
        coins: 30,
        cap: Some(PeriodCap::Daily(20_000)),
        campaign_after: CampaignState::Optional,
        trust: Vec::new(),
        ..welcome_claim(who)
    };
    assert_eq!(
        claim(&mut c, request.clone()).await.unwrap().result,
        ChronicleResult::Applied
    );
    let stored = load(&c, who).await.unwrap().unwrap();
    assert_eq!(stored.daily, (20_000, 30));
    // Another occurrence of the same day adds to the same counter; the next day starts over.
    let mut next = occurrence.clone();
    next.occurrence = 20_001;
    let request = ClaimRequest {
        progress: next,
        coins: 10,
        cap: Some(PeriodCap::Daily(20_001)),
        ..request
    };
    claim(&mut c, request).await.unwrap();
    let stored = load(&c, who).await.unwrap().unwrap();
    assert_eq!(stored.daily, (20_001, 10));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn c_e01_existing_explorers_stay_optional_and_new_ones_start_pending() {
    let s = setup().await;
    let existing = explorer(&s).await;
    let c = client(&s).await;
    let stored = load(&c, existing).await.unwrap().unwrap();
    assert_eq!(stored.campaign, CampaignState::Optional);

    // A character created by the account flow starts pending in the beginners' city.
    let binding = crate::persistence::schema::CatalogBinding::new(&s.catalog).unwrap();
    let mut admin = s
        .migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    let tx = admin.transaction().await.unwrap();
    let fresh = crate::persistence::accounts::create_character(&tx, &binding)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let campaign: String = s
        .admin
        .query_one(
            "SELECT campaign FROM tbg_origins.chronicle_state WHERE character_id = $1",
            &[&fresh],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(campaign, "pending");
    let region: String = s
        .admin
        .query_one(
            "SELECT r.region_content_id FROM tbg_origins.character_locations l
             JOIN tbg_origins.regions r ON r.world_id = l.world_id AND r.region_id = l.region_id
             WHERE l.world_id = 1 AND l.character_id = $1",
            &[&fresh],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(region, "beginners-city");
    // The existing explorer was not moved.
    let region: String = s
        .admin
        .query_one(
            "SELECT r.region_content_id FROM tbg_origins.character_locations l
             JOIN tbg_origins.regions r ON r.world_id = l.world_id AND r.region_id = l.region_id
             WHERE l.world_id = 1 AND l.character_id = $1",
            &[&existing],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(region, "capital");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn migration_1021_is_idempotent() {
    let Setup {
        db,
        migrator,
        admin,
        catalog,
        ..
    } = setup().await;
    // The authority holds the shared migration lock; release it before migrating again.
    drop(db);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Database::migrate(&migrator, &catalog).await.unwrap();
    Database::prepare_hunting(&migrator, &root).await.unwrap();
    let applied: i64 = admin
        .query_one(
            "SELECT count(*) FROM tbg_origins.backend_schema_migrations WHERE version = 1021",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(applied, 1);
}
