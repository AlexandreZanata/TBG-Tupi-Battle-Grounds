//! Exercise concurrent clan admission and permission changes against isolated PostgreSQL.

use std::path::Path;

use serde_json::{Value, json};
use tbg_world_core::content::Catalog;
use tokio_postgres::Client;

use super::{Request, Status, perform};
use crate::persistence::{Database, DatabaseConfig, DatabasePurpose};

fn config(variable: &str, purpose: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(
        &std::env::var(variable).expect("use scripts/origins-db-fixture.sh"),
        purpose,
    )
    .expect("isolated database URL")
}

async fn actor(admin: &Client) -> i64 {
    admin
        .query_one(
            "INSERT INTO tbg_origins.characters (world_id, mount_content_id)
             VALUES (1, 'starter-mount') RETURNING character_id",
            &[],
        )
        .await
        .unwrap()
        .get(0)
}

async fn run(client: &mut Client, actor: i64, body: Value) -> super::Reply {
    perform(
        client,
        Request {
            world: 1,
            actor,
            command: serde_json::from_value(body).unwrap(),
        },
    )
    .await
    .unwrap()
}

fn change(operation: u64, revision: i64, clan: Option<&str>, change: Value) -> Value {
    json!({"action":"change","operation":operation,"revision":revision,"clan":clan,"change":change})
}

async fn create(client: &mut Client, actor: i64, name: &str, tag: &str) -> String {
    let reply = run(
        client,
        actor,
        change(1, 0, None, json!({"kind":"create","name":name,"tag":tag})),
    )
    .await;
    assert_eq!(reply.status, Status::Ok);
    reply.clan.unwrap().public.id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires the isolated Origins PostgreSQL fixture"]
async fn c019_i01_i02_concurrent_admission_permission_and_replay() {
    let migrator = config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let runtime = config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let catalog = Catalog::shipped().unwrap();
    Database::migrate(&migrator, &catalog).await.unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Database::prepare_hunting(&migrator, &content)
        .await
        .unwrap();

    let admin = migrator
        .connect(DatabasePurpose::Migrate, None)
        .await
        .unwrap();
    let mut first = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let mut second = runtime
        .connect(DatabasePurpose::Runtime, None)
        .await
        .unwrap();
    let leader = actor(&admin).await;
    let other_leader = actor(&admin).await;
    let recruit = actor(&admin).await;
    let clan = create(&mut first, leader, "Forest Guard", "FG").await;
    let other_clan = create(&mut second, other_leader, "Forest Circle", "FC").await;

    for (founder, id) in [(leader, &clan), (other_leader, &other_clan)] {
        let invited = run(
            &mut first,
            founder,
            change(2, 1, Some(id), json!({"kind":"invite","target":recruit})),
        )
        .await;
        assert_eq!(invited.status, Status::Ok);
    }
    let invites = run(&mut first, recruit, json!({"action":"invites"})).await;
    assert_eq!(invites.tickets.len(), 2);
    let first_ticket = invites
        .tickets
        .iter()
        .find(|ticket| ticket.clan == clan)
        .unwrap();
    let second_ticket = invites
        .tickets
        .iter()
        .find(|ticket| ticket.clan == other_clan)
        .unwrap();
    let attempt_one = change(
        1,
        first_ticket.revision,
        None,
        json!({"kind":"accept","ticket":first_ticket.id}),
    );
    let attempt_two = change(
        2,
        second_ticket.revision,
        None,
        json!({"kind":"accept","ticket":second_ticket.id}),
    );
    let (one, two) = tokio::join!(
        run(&mut first, recruit, attempt_one.clone()),
        run(&mut second, recruit, attempt_two.clone())
    );
    assert_ne!(one.status == Status::Ok, two.status == Status::Ok);
    let (founder, winning_id, winning_reply, accepted) = if one.status == Status::Ok {
        (leader, clan, one, attempt_one)
    } else {
        (other_leader, other_clan, two, attempt_two)
    };
    let state = winning_reply.clan.unwrap();
    assert_eq!(state.role, "recruit");
    let revision = state.public.revision;
    let denied = run(
        &mut first,
        recruit,
        change(
            3,
            revision,
            Some(&winning_id),
            json!({"kind":"set_role","target":recruit,"role":"officer"}),
        ),
    )
    .await;
    assert_eq!(denied.status, Status::Forbidden);
    let visible = run(&mut second, founder, json!({"action":"view"})).await;
    assert!(
        visible
            .members
            .iter()
            .any(|member| member.character == recruit && member.role == "recruit")
    );
    let removed = run(
        &mut first,
        founder,
        change(
            3,
            revision,
            Some(&winning_id),
            json!({"kind":"remove","target":recruit}),
        ),
    )
    .await;
    assert_eq!(removed.status, Status::Ok);
    let replay = run(&mut second, recruit, accepted).await;
    assert_eq!(replay.status, Status::Ok);
    assert!(replay.clan.is_none());
    let after = run(&mut first, recruit, json!({"action":"view"})).await;
    assert!(after.clan.is_none());
    assert!(after.members.is_empty());

    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM tbg_origins.guild_tickets
             WHERE world_id = 1 AND character_id = $1 AND state = 'Accepted'",
            &[&recruit],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1);
}
