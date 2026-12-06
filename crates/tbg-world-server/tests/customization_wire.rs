//! End-to-end wire contract for ADR-0055 per-individual cosmetic mount customization on
//! disposable PostgreSQL: token unlock, per-individual body & saddle skins, AOI `MountStyles`
//! broadcast on apply and individual switch, stable-zone enforcement, and restart durability.

mod city_support;

use std::time::{SystemTime, UNIX_EPOCH};

use city_support::{
    DEADLINE, Fixture, LIFETIME, WireClient, content, number, place, restart, serve, token,
};
use tbg_world_backend::ids::Uuid128;
use tbg_world_protocol::{
    IntentKind, MountAction, MountCustomizationView, MountIntent, MountResult, MountStyles,
    ResultCode, ServerMsg,
};
use tbg_world_server::{load_catalog, persistence::Database};
use tokio::time::timeout;

fn operation() -> [u8; 16] {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    Uuid128::v7_at(ms).unwrap().0
}

async fn customize(client: &mut WireClient, intent: MountIntent) -> MountCustomizationView {
    match client.request(IntentKind::MountCustomize(intent)).await {
        (ResultCode::Accepted, Some(ServerMsg::MountCustomization(view))) => view,
        other => panic!("expected accepted MountCustomization, got {:?}", other.0),
    }
}

async fn wait_stable(client: &mut WireClient) -> Vec<u64> {
    timeout(DEADLINE, async {
        loop {
            if let Some(stable) = &client.stable
                && !stable.individuals.is_empty()
            {
                return stable
                    .individuals
                    .iter()
                    .map(|row| row.instance_id)
                    .collect();
            }
            if let ServerMsg::Stable(view) = city_support::receive(&mut client.socket).await {
                client.stable = Some(view);
            }
        }
    })
    .await
    .expect("initial stable ledger with individuals")
}

async fn wait_style_row(
    observer: &mut WireClient,
    entity_id: u64,
    expected: (u16, u16),
) -> MountStyles {
    timeout(DEADLINE, async {
        loop {
            if let ServerMsg::MountStyles(styles) =
                city_support::receive(&mut observer.socket).await
                && styles.rows.iter().any(|row| {
                    row.entity_id == entity_id && (row.skin, row.saddle_skin) == expected
                })
            {
                return styles;
            }
        }
    })
    .await
    .expect("observer receives MountStyles update")
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL via scripts/origins-db-fixture.sh"]
async fn adr0055_per_individual_skins_broadcast_to_observer_and_survive_restart() {
    let catalog = load_catalog(content()).unwrap();
    let fx = Fixture::open(&catalog).await;
    let db = Database::open(&fx.runtime, &catalog).await.unwrap();
    let owner_token = token();
    let observer_token = token();
    let owner_char = db.issue_credential(&owner_token, LIFETIME).await.unwrap();
    let observer_char = db
        .issue_credential(&observer_token, LIFETIME)
        .await
        .unwrap();
    let owner_id = number(owner_char.character);
    let observer_id = number(observer_char.character);

    let stable_pos = place(&catalog, "mount-stable");
    fx.place(owner_id, stable_pos).await;
    fx.place(observer_id, stable_pos).await;
    fx.give(
        owner_id,
        &[("raptor_ember_skin", 1), ("raptor_saddle_sun_skin", 1)],
    )
    .await;

    let server = serve(&fx).await;
    let mut owner = WireClient::enter(server.gameplay_addr, owner_token, &catalog).await;
    let mut observer = WireClient::enter(server.gameplay_addr, observer_token, &catalog).await;

    // Wait for initial roster so starter individual is materialized, then add a second Raptor.
    let ids = wait_stable(&mut owner).await;
    let mount_a = ids[0];
    let seed = [5u8; 32];
    let mount_b: i64 = fx
        .sql
        .query_one(
            "INSERT INTO tbg_origins.mount_instances
                 (world_id, owner_character_id, mount_content_id, origin, generation_version,
                  vitality, strength, resistance, agility, seed)
             VALUES (1, $1, 'starter-mount', 'ranch', 1, 55, 55, 55, 55, $2)
             RETURNING instance_id",
            &[&owner_id, &&seed[..]],
        )
        .await
        .unwrap()
        .get(0);
    let mount_b = mount_b as u64;

    let customization = catalog.mount().customization();
    let ember = customization
        .skins
        .iter()
        .find(|s| s.id == "raptor_ember")
        .unwrap()
        .ordinal;
    let sun_saddle = customization
        .skins
        .iter()
        .find(|s| s.id == "raptor_saddle_sun")
        .unwrap()
        .ordinal;

    // Browse sees both skins locked with tokens available in bag.
    let browsed = customize(
        &mut owner,
        MountIntent {
            mount_instance_id: mount_a,
            action: MountAction::Browse,
            revision: 0,
            operation: [0; 16],
        },
    )
    .await;
    assert_eq!(browsed.status, MountResult::Ready);
    assert_eq!(browsed.style.revision, 1);
    assert!(
        browsed
            .skins
            .iter()
            .any(|s| s.definition == ember && !s.unlocked && s.has_token)
    );

    // Unlock and apply Ember body skin + Sun saddle finish on mount_a.
    let unlock_body = customize(
        &mut owner,
        MountIntent {
            mount_instance_id: mount_a,
            action: MountAction::UnlockSkin(ember),
            revision: 1,
            operation: operation(),
        },
    )
    .await;
    assert_eq!(unlock_body.status, MountResult::Applied);

    let apply_body = customize(
        &mut owner,
        MountIntent {
            mount_instance_id: mount_a,
            action: MountAction::ApplySkin(ember),
            revision: 1,
            operation: operation(),
        },
    )
    .await;
    assert_eq!(apply_body.status, MountResult::Applied);
    assert_eq!(apply_body.style.skin, ember);
    assert_eq!(apply_body.style.revision, 2);

    let unlock_saddle = customize(
        &mut owner,
        MountIntent {
            mount_instance_id: mount_a,
            action: MountAction::UnlockSkin(sun_saddle),
            revision: 2,
            operation: operation(),
        },
    )
    .await;
    assert_eq!(unlock_saddle.status, MountResult::Applied);

    let apply_saddle = customize(
        &mut owner,
        MountIntent {
            mount_instance_id: mount_a,
            action: MountAction::ApplySaddleSkin(sun_saddle),
            revision: 2,
            operation: operation(),
        },
    )
    .await;
    assert_eq!(apply_saddle.status, MountResult::Applied);
    assert_eq!(apply_saddle.style.saddle_skin, sun_saddle);
    assert_eq!(apply_saddle.style.revision, 3);

    // Observer in AOI receives the applied style for owner's active mount entity.
    let owner_entity = owner.begin.self_entity_id;
    wait_style_row(&mut observer, owner_entity, (ember, sun_saddle)).await;

    // Restart server (so owner loads both mount_a and mount_b), verify observer still sees mount_a's style.
    drop(owner);
    drop(observer);
    let server = restart(server, &fx, &[]).await;
    let mut owner = WireClient::enter(server.gameplay_addr, owner_token, &catalog).await;
    let mut observer = WireClient::enter(server.gameplay_addr, observer_token, &catalog).await;
    let owner_entity = owner.begin.self_entity_id;
    wait_style_row(&mut observer, owner_entity, (ember, sun_saddle)).await;

    // Switch owner to unpainted individual mount_b: observer sees style cleared to (0, 0).
    let (code, _) = owner
        .request(IntentKind::SelectIndividual {
            instance_id: mount_b,
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    wait_style_row(&mut observer, owner_entity, (0, 0)).await;

    // Switch back to mount_a: observer sees (ember, sun_saddle) again.
    let (code, _) = owner
        .request(IntentKind::SelectIndividual {
            instance_id: mount_a,
        })
        .await;
    assert_eq!(code, ResultCode::Accepted);
    wait_style_row(&mut observer, owner_entity, (ember, sun_saddle)).await;

    // Leaving stable rejects mutations with MountResult::Restricted.
    drop(owner);
    drop(observer);
    let away = place(&catalog, "outpost-vault");
    let server = restart(server, &fx, &[(owner_id, away)]).await;
    let mut owner = WireClient::enter(server.gameplay_addr, owner_token, &catalog).await;
    let rejected = customize(
        &mut owner,
        MountIntent {
            mount_instance_id: mount_a,
            action: MountAction::RestoreDefaults,
            revision: 3,
            operation: operation(),
        },
    )
    .await;
    assert_eq!(rejected.status, MountResult::Restricted);
    assert!(server.shutdown().await.unwrap().clean);
}
