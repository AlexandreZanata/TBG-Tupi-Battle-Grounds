//! Exercise C029 clock and climate scope across real sockets and a disposable database.

use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tbg_world_core::{
    Position, WorldId,
    climate::{ClockAnchor, lunar_phase_offset_turns},
    content::{CLIMATE_REVISION, Catalog, SHIPPED_DEFINITIONS, SHIPPED_MANIFEST},
};
use tbg_world_protocol::{ClientMsg, ClimateSync, Intent, IntentKind, ServerMsg};
use tbg_world_server::{ServerConfig, load_catalog, persistence::Database, start};
use tokio::time::{Instant, sleep, timeout};
use tokio_postgres::Client;

mod city_support;
use city_support::{
    DEADLINE, Fixture, LIFETIME, WireClient, content, number, receive, send, serve, token,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c029_climate_survives_restart_and_follows_the_established_region() {
    let catalog = load_catalog(content()).unwrap();
    let predecessor = edited_catalog(Some(CLIMATE_REVISION), |world| {
        world["revision"] = json!(1);
        world.as_object_mut().unwrap().remove("lunar");
    });
    let fixture = Fixture::open(&predecessor).await;
    let precedent = climate_record(&fixture.sql).await;
    Database::rebind_catalog(&fixture.migrator, predecessor.digest(), &catalog)
        .await
        .unwrap();
    let before = climate_record(&fixture.sql).await;
    assert!(precedent.0 == before.0, "rebind replaced the private seed");
    assert_eq!(
        (precedent.1, precedent.2, precedent.3),
        (before.1, before.2, before.3)
    );
    assert_eq!(before.6, precedent.6 + 1);
    assert_eq!(before.4, 5_400_000);
    let seed = u64::from_le_bytes(before.0.as_slice().try_into().unwrap());
    let lunar_offset = lunar_phase_offset_turns(seed, WorldId::FIRST);

    let issuer = Database::open(&fixture.runtime, &catalog).await.unwrap();
    let traveller_token = token();
    let observer_token = token();
    let traveller = issuer
        .issue_credential(&traveller_token, LIFETIME)
        .await
        .unwrap();
    issuer
        .issue_credential(&observer_token, LIFETIME)
        .await
        .unwrap();
    drop(issuer);

    let capital = catalog.region("capital").unwrap();
    let road = capital.road_seam_goal(&capital.passages()[0]).unwrap();
    fixture
        .place(
            number(traveller.character),
            Position::new(road.x_cm - catalog.mount().step_cm(), road.z_cm),
        )
        .await;

    let server = serve(&fixture).await;
    let mut traveller = WireClient::enter(server.gameplay_addr, traveller_token, &catalog).await;
    let initial = next_climate(&mut traveller).await;
    let mut observer = WireClient::enter(server.gameplay_addr, observer_token, &catalog).await;
    let observation = next_climate(&mut observer).await;
    assert_eq!(initial.region_id, 1);
    assert_eq!(observation.current, initial.current);
    assert_eq!(observation.target, initial.target);
    assert_eq!(initial.lunar_phase_offset_turns, lunar_offset);
    assert_eq!(observation.lunar_phase_offset_turns, lunar_offset);
    assert!(observation.virtual_time_ms >= initial.virtual_time_ms);

    let source_epoch = traveller.begin.region_epoch;
    send(
        &mut traveller.socket,
        &ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: source_epoch,
            kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
        }),
    )
    .await;
    let destination = timeout(DEADLINE, async {
        loop {
            let climate = next_climate(&mut traveller).await;
            if climate.region_epoch > source_epoch {
                return climate;
            }
        }
    })
    .await
    .expect("destination climate follows the region barrier");
    assert_eq!(destination.world_id, initial.world_id);
    assert_eq!(destination.region_id, 2);
    assert_eq!(destination.region_epoch, source_epoch + 1);
    assert!(destination.revision > initial.revision);
    assert!(destination.virtual_time_ms >= observation.virtual_time_ms);
    assert_eq!(destination.lunar_phase_offset_turns, lunar_offset);

    drop(traveller);
    drop(observer);
    assert!(server.shutdown().await.unwrap().clean);
    let stopped = Instant::now();
    sleep(Duration::from_millis(250)).await;
    Database::migrate(&fixture.migrator, &catalog)
        .await
        .unwrap();
    let restarted = serve(&fixture).await;
    let mut traveller = WireClient::enter(restarted.gameplay_addr, traveller_token, &catalog).await;
    let resumed = next_climate(&mut traveller).await;
    assert_eq!(resumed.region_id, destination.region_id);
    assert_eq!(resumed.region_epoch, 1);
    assert_eq!(resumed.world_id, destination.world_id);
    assert!(stopped.elapsed() >= Duration::from_millis(250));
    assert!(resumed.virtual_time_ms >= destination.virtual_time_ms + 3_500);
    assert_eq!(resumed.lunar_phase_offset_turns, lunar_offset);
    assert!(
        before == climate_record(&fixture.sql).await,
        "climate anchor changed across restart"
    );
    drop(traveller);
    assert!(restarted.shutdown().await.unwrap().clean);

    let retimed = faster_catalog();
    Database::rebind_catalog(&fixture.migrator, catalog.digest(), &retimed)
        .await
        .unwrap();
    let adjusted = climate_record(&fixture.sql).await;
    let old_clock = ClockAnchor::new(before.2, before.3 as u64, before.4 as u64).unwrap();
    assert!(before.0 == adjusted.0, "the rate change replaced the seed");
    assert_eq!(before.1, adjusted.1);
    assert_eq!(old_clock.virtual_at(adjusted.2), adjusted.3 as u64);
    assert_eq!(adjusted.4, 2_700_000);
    assert_eq!(adjusted.6, before.6 + 1);

    let listen = "127.0.0.1:0".parse().unwrap();
    let server = start(
        ServerConfig::new(listen, listen, true, None).unwrap(),
        &fixture.runtime,
        faster_catalog(),
    )
    .await
    .unwrap();
    let mut traveller = WireClient::enter(server.gameplay_addr, traveller_token, &retimed).await;
    let sample = next_climate(&mut traveller).await;
    assert_eq!(sample.day_duration_ms, 2_700_000);
    assert!(sample.virtual_time_ms >= adjusted.3 as u64);
    assert_eq!(sample.lunar_phase_offset_turns, lunar_offset);
    drop(traveller);
    assert!(server.shutdown().await.unwrap().clean);
}

fn faster_catalog() -> Catalog {
    edited_catalog(None, |tuning| {
        tuning["day_duration_ms"] = json!(2_700_000);
        tuning["revision"] = json!(tuning["revision"].as_u64().unwrap() + 1);
    })
}

fn edited_catalog(revision: Option<u32>, edit_climate: impl FnOnce(&mut Value)) -> Catalog {
    let mut manifest: Value = serde_json::from_slice(SHIPPED_MANIFEST).unwrap();
    if let Some(revision) = revision {
        manifest["revision"] = json!(revision);
    }
    let mut files = SHIPPED_DEFINITIONS.to_vec();
    let path = "climate/world.json";
    let climate = files.iter_mut().find(|file| file.path == path).unwrap();
    let mut tuning: Value = serde_json::from_slice(climate.bytes).unwrap();
    edit_climate(&mut tuning);
    let bytes = serde_json::to_vec(&tuning).unwrap();
    climate.bytes = &bytes;
    let entry = manifest["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["path"] == path)
        .unwrap();
    entry["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
    Catalog::load(&serde_json::to_vec(&manifest).unwrap(), &files).unwrap()
}

async fn next_climate(client: &mut WireClient) -> ClimateSync {
    timeout(DEADLINE, async {
        loop {
            match receive(&mut client.socket).await {
                ServerMsg::RegionBegin(begin) => client.begin = begin,
                ServerMsg::ClimateSync(sample) => {
                    assert_eq!(sample.region_id, client.begin.region_id);
                    assert_eq!(sample.region_epoch, client.begin.region_epoch);
                    return sample;
                }
                _ => {}
            }
        }
    })
    .await
    .expect("an authoritative climate sample")
}

async fn climate_record(sql: &Client) -> (Vec<u8>, i64, i64, i64, i32, i32, i64) {
    let record = sql
        .query_one(
            "SELECT climate_seed, world_epoch_utc_ms, clock_epoch_utc_ms, clock_phase_virtual_ms,
                day_duration_ms, algorithm_version, config_revision
         FROM tbg_origins.world_climate WHERE world_id = 1",
            &[],
        )
        .await
        .unwrap();
    (
        record.get(0),
        record.get(1),
        record.get(2),
        record.get(3),
        record.get(4),
        record.get(5),
        record.get(6),
    )
}
