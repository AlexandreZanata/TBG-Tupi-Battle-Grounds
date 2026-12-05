//! Exercise the shared public ID namespace against a disposable PostgreSQL database.

use tbg_world_core::{PlayerIdentity, content::Catalog};

use super::{Reply, Request};
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};

fn config(variable: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    let url = std::env::var(variable).expect("start scripts/origins-db-fixture.sh");
    DatabaseConfig::parse_test(&url, purpose).expect("disposable test database required")
}

async fn enroll_key(db: &Database, identity: PlayerIdentity) -> Reply {
    db.account(Request::KeyRegister {
        appearance: "human_base".into(),
        key: [41; 32],
        session: [42; 32],
        identity: Some(identity),
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL 19 fixture"]
async fn email_and_key_registration_share_one_public_id_namespace() {
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let catalog = Catalog::shipped().unwrap();
    Database::migrate(&migrator, &catalog).await.unwrap();
    let db = Database::open_authority(&runtime, &catalog).await.unwrap();
    let identity = PlayerIdentity::new("João da Mata", "Joao-Da-Mata").unwrap();
    let collision = PlayerIdentity::new("Outro Explorador", "JOAO-DA-MATA").unwrap();
    let email = "public-identity@example.invalid".to_owned();
    let phc = "$argon2id$storage-contract-placeholder-hash-only".to_owned();
    let proof = [43; 32];
    assert!(matches!(
        db.account(Request::Register {
            appearance: "human_base".into(),
            email: email.clone(),
            phc: phc.clone(),
            proof,
            identity: Some(identity.clone()),
        })
        .await
        .unwrap(),
        Reply::Mail(true)
    ));
    assert!(matches!(
        enroll_key(&db, collision.clone()).await,
        Reply::PlayerIdTaken
    ));
    assert!(matches!(
        db.account(Request::Confirm { proof }).await.unwrap(),
        Reply::Done
    ));
    assert!(matches!(
        enroll_key(&db, collision).await,
        Reply::PlayerIdTaken
    ));

    // Failed claims did not consume the explorer key or provision another account.
    assert!(matches!(
        enroll_key(
            &db,
            PlayerIdentity::new("Outro Explorador", "outro").unwrap()
        )
        .await,
        Reply::SignedIn { .. }
    ));

    let session = [44; 32];
    let Reply::SignedIn { character, .. } = db
        .account(Request::Login {
            email,
            phc,
            session,
        })
        .await
        .unwrap()
    else {
        panic!("confirmed account should be able to sign in");
    };
    assert!(matches!(
        db.account(Request::SetIdentity {
            session,
            character: Some(character),
            identity: PlayerIdentity::new("Nome alterado", "outro").unwrap(),
        })
        .await
        .unwrap(),
        Reply::PlayerIdTaken
    ));
    assert!(matches!(
        db.account(Request::GetIdentity {
            session,
            character: Some(character),
        })
        .await
        .unwrap(),
        Reply::Identity {
            identity: Some(stored), character: owner, revision: 1,
        } if stored == identity && owner == character
    ));
    let renamed = PlayerIdentity::new("Nome alterado", "novo-id").unwrap();
    assert!(matches!(
        db.account(Request::SetIdentity {
            session,
            character: Some(character),
            identity: renamed.clone(),
        })
        .await
        .unwrap(),
        Reply::Identity {
            identity: Some(stored), character: owner, revision: 2,
        } if stored == renamed && owner == character
    ));
}
