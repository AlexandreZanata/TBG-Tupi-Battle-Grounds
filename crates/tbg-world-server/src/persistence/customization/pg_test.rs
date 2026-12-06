//! Verify ADR-0055 per-individual cosmetic styles, skin unlock idempotency, and custody-transfer reset on PostgreSQL.

use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use tbg_world_backend::ids::Uuid128;
use tokio_postgres::Client;

use super::{Action, Change, Reply, Request, Status, execute, load_all};
use crate::{
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
};

fn config(variable: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    let url = std::env::var(variable).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&url, purpose).expect("disposable PostgreSQL required")
}

async fn seed_character_and_mounts(admin: &mut Client) -> (i64, i64, i64, i64) {
    let tx = admin.transaction().await.unwrap();
    let actor: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id, mount_content_id)
             VALUES (1, 'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let buyer: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.characters(world_id, mount_content_id)
             VALUES (1, 'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    for who in [actor, buyer] {
        tx.execute(
            "INSERT INTO tbg_origins.character_locations
                 (world_id, character_id, region_id, x_cm, z_cm, character_revision)
             VALUES (1, $1, 1, 0, 0, 1)",
            &[&who],
        )
        .await
        .unwrap();
        super::super::ground::goods::lock(&tx, who).await.unwrap();
    }
    let seed = [7u8; 32];
    let mount_a: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.mount_instances
                 (world_id, owner_character_id, mount_content_id, origin, generation_version,
                  vitality, strength, resistance, agility, seed)
             VALUES (1, $1, 'starter-mount', 'starter', 1, 50, 50, 50, 50, $2)
             RETURNING instance_id",
            &[&actor, &&seed[..]],
        )
        .await
        .unwrap()
        .get(0);
    let mount_b: i64 = tx
        .query_one(
            "INSERT INTO tbg_origins.mount_instances
                 (world_id, owner_character_id, mount_content_id, origin, generation_version,
                  vitality, strength, resistance, agility, seed)
             VALUES (1, $1, 'starter-mount', 'ranch', 1, 60, 60, 60, 60, $2)
             RETURNING instance_id",
            &[&actor, &&seed[..]],
        )
        .await
        .unwrap()
        .get(0);
    tx.execute(
        "INSERT INTO tbg_origins.inventory_slots
             (world_id, character_id, slot_index, item_id, quantity)
         VALUES (1, $1, 0, 'raptor_ember_skin', 2),
                (1, $1, 1, 'raptor_saddle_sun_skin', 1)",
        &[&actor],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    (actor, buyer, mount_a, mount_b)
}

fn operation() -> u128 {
    let milliseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    u128::from_be_bytes(Uuid128::v7_at(milliseconds).unwrap().0)
}

async fn apply(
    client: &mut Client,
    actor: i64,
    mount_instance_id: i64,
    operation: u128,
    revision: u64,
    change: Change,
) -> Reply {
    execute(
        client,
        Request {
            character: actor,
            mount_instance_id,
            action: Action::Change {
                operation,
                revision,
                change,
                denial: None,
            },
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL via scripts/origins-db-fixture.sh"]
async fn adr0055_individual_styles_unlock_replay_and_custody_transfer_reset() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = load_catalog(&content).unwrap();
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    Database::migrate(&migrator, &catalog).await.unwrap();
    Database::prepare_hunting(&migrator, &content)
        .await
        .unwrap();
    let mut admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();

    let (actor, buyer, mount_a, mount_b) = seed_character_and_mounts(&mut admin).await;
    let mut client = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();

    // Locked skin cannot be applied.
    let denied = apply(
        &mut client,
        actor,
        mount_a,
        operation(),
        1,
        Change::Skin {
            skin: Some("raptor_ember".into()),
        },
    )
    .await;
    assert_eq!(denied.status, Status::SkinLocked);
    assert_eq!(denied.state.revision, 1);

    // Unlock burns exactly 1 token; exact replay does not burn a second token; conflict rejects changed payload.
    let unlock_op = operation();
    let unlocked = apply(
        &mut client,
        actor,
        mount_a,
        unlock_op,
        1,
        Change::Unlock {
            skin: "raptor_ember".into(),
            item: "raptor_ember_skin".into(),
        },
    )
    .await;
    assert_eq!(unlocked.status, Status::Applied);
    assert!(unlocked.skins.contains(&"raptor_ember".to_string()));
    assert_eq!(
        unlocked
            .bag
            .iter()
            .find(|item| item.item == "raptor_ember_skin")
            .map(|item| item.quantity),
        Some(1)
    );

    let replayed = apply(
        &mut client,
        actor,
        mount_a,
        unlock_op,
        1,
        Change::Unlock {
            skin: "raptor_ember".into(),
            item: "raptor_ember_skin".into(),
        },
    )
    .await;
    assert_eq!(replayed.status, Status::Applied);
    assert_eq!(
        replayed
            .bag
            .iter()
            .find(|item| item.item == "raptor_ember_skin")
            .map(|item| item.quantity),
        Some(1)
    );

    let conflict = apply(
        &mut client,
        actor,
        mount_a,
        unlock_op,
        1,
        Change::Skin {
            skin: Some("raptor_ember".into()),
        },
    )
    .await;
    assert_eq!(conflict.status, Status::Conflict);

    let already = apply(
        &mut client,
        actor,
        mount_a,
        operation(),
        1,
        Change::Unlock {
            skin: "raptor_ember".into(),
            item: "raptor_ember_skin".into(),
        },
    )
    .await;
    assert_eq!(already.status, Status::AlreadyUnlocked);
    assert_eq!(
        already
            .bag
            .iter()
            .find(|item| item.item == "raptor_ember_skin")
            .map(|item| item.quantity),
        Some(1)
    );

    // Apply skin to mount_a only; mount_b remains unpainted (per-individual state).
    let styled_a = apply(
        &mut client,
        actor,
        mount_a,
        operation(),
        1,
        Change::Skin {
            skin: Some("raptor_ember".into()),
        },
    )
    .await;
    assert_eq!(styled_a.status, Status::Applied);
    assert_eq!(styled_a.state.skin.as_deref(), Some("raptor_ember"));
    assert_eq!(styled_a.state.revision, 2);

    // Stale revision rejected.
    let stale = apply(&mut client, actor, mount_a, operation(), 1, Change::Restore).await;
    assert_eq!(stale.status, Status::Stale);

    // Buyer cannot style actor's mount_a.
    let foreign = apply(&mut client, buyer, mount_a, operation(), 2, Change::Restore).await;
    assert_eq!(foreign.status, Status::Unavailable);

    // Load all shows only mount_a styled, not mount_b.
    let loaded = load_all(&client, actor).await.unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].mount_instance_id, mount_a as u64);
    assert_eq!(loaded[0].skin.as_deref(), Some("raptor_ember"));

    // Unlock and apply saddle skin on mount_a.
    let saddle_unlock = apply(
        &mut client,
        actor,
        mount_a,
        operation(),
        2,
        Change::Unlock {
            skin: "raptor_saddle_sun".into(),
            item: "raptor_saddle_sun_skin".into(),
        },
    )
    .await;
    assert_eq!(saddle_unlock.status, Status::Applied);
    let saddle_applied = apply(
        &mut client,
        actor,
        mount_a,
        operation(),
        2,
        Change::SaddleSkin {
            skin: Some("raptor_saddle_sun".into()),
        },
    )
    .await;
    assert_eq!(saddle_applied.status, Status::Applied);
    assert_eq!(
        saddle_applied.state.saddle_skin.as_deref(),
        Some("raptor_saddle_sun")
    );
    assert_eq!(saddle_applied.state.revision, 3);

    // Custody transfer clears applied style row automatically while preserving actor's unlocked skins.
    client
        .execute(
            "UPDATE tbg_origins.mount_instances SET owner_character_id = $2 WHERE instance_id = $1",
            &[&mount_a, &buyer],
        )
        .await
        .unwrap();
    let buyer_styles = load_all(&client, buyer).await.unwrap();
    assert!(buyer_styles.is_empty());
    let actor_styles = load_all(&client, actor).await.unwrap();
    assert!(actor_styles.is_empty());
    // Actor still owns the unlocked skin and can apply it to mount_b!
    let styled_b = apply(
        &mut client,
        actor,
        mount_b,
        operation(),
        1,
        Change::Skin {
            skin: Some("raptor_ember".into()),
        },
    )
    .await;
    assert_eq!(styled_b.status, Status::Applied);
    assert_eq!(styled_b.state.skin.as_deref(), Some("raptor_ember"));

    // Restore defaults clears skin and bumps revision.
    let restored = apply(&mut client, actor, mount_b, operation(), 2, Change::Restore).await;
    assert_eq!(restored.status, Status::Applied);
    assert_eq!(restored.state.skin, None);
    assert_eq!(restored.state.saddle_skin, None);
    assert_eq!(restored.state.revision, 3);
}
