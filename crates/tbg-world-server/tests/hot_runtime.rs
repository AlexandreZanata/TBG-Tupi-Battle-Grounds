//! Exercise the private checkpoint ABI against real PostgreSQL and two independent server lifetimes.

#![cfg(unix)]
use std::{
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::Duration,
};
use tbg_world_protocol::{
    ClientMsg, Hello, Intent, IntentKind, ServerMsg, Snapshot, decode_server, encode_client,
};
use tbg_world_server::{
    ServerConfig,
    edge_wire::{FromRuntime as Out, ToRuntime as In, read_response, write_request},
    load_catalog,
    persistence::{Database, DatabaseConfig, DatabasePurpose},
    start,
};
use tokio::{io::AsyncWriteExt, net::UnixStream, time::timeout};

struct PrivateDir(PathBuf);
impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn catalog() -> tbg_world_core::content::Catalog {
    load_catalog(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content"
    )))
    .unwrap()
}
fn db_config(var: &str, kind: DatabasePurpose) -> DatabaseConfig {
    DatabaseConfig::parse_test(
        &std::env::var(var).expect("use scripts/origins-db-fixture.sh"),
        kind,
    )
    .unwrap()
}
fn config(socket: &Path, image: &Path, restore: bool) -> ServerConfig {
    let local = "127.0.0.1:0".parse().unwrap();
    ServerConfig::new(local, local, true, None)
        .unwrap()
        .with_handoff(socket.into(), image.into(), restore)
        .unwrap()
}
async fn response(s: &mut UnixStream) -> Out {
    timeout(Duration::from_secs(7), read_response(s))
        .await
        .expect("authority response timeout")
        .unwrap()
}
async fn control(p: &Path, m: In) -> Out {
    let mut s = UnixStream::connect(p).await.unwrap();
    write_request(&mut s, &m).await.unwrap();
    response(&mut s).await
}
async fn intent(s: &mut UnixStream, seq: u64, epoch: u64, kind: IntentKind) {
    let payload = encode_client(&ClientMsg::Intent(Intent {
        client_seq: seq,
        region_epoch: epoch,
        kind,
    }))
    .unwrap();
    write_request(s, &In::Client(payload)).await.unwrap();
}
async fn snapshot(s: &mut UnixStream) -> Snapshot {
    loop {
        match response(s).await {
            Out::Server(bytes) => match decode_server(&bytes).unwrap() {
                ServerMsg::Snapshot(view) => return view,
                ServerMsg::Welcome(_) | ServerMsg::RegionBegin(_) => {
                    panic!("duplicate public bootstrap")
                }
                _ => {}
            },
            Out::Committed(_) => {}
            _ => panic!("unexpected state"),
        }
    }
}
async fn acknowledged(s: &mut UnixStream, seq: u64) {
    let mut receipt = false;
    loop {
        match response(s).await {
            Out::Server(bytes) => {
                if let ServerMsg::IntentResult(result) = decode_server(&bytes).unwrap() {
                    assert_eq!(result.client_seq, seq);
                    receipt = true;
                }
            }
            Out::Committed(watermark) => {
                assert!(receipt);
                assert_eq!(watermark, seq);
                return;
            }
            _ => panic!("incorrect committed prefix"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sealed_actor_restores_weapon_identity_timers_and_exact_sequence_without_an_external_login()
{
    timeout(Duration::from_secs(35), exercise_handoff())
        .await
        .expect("bounded live handoff");
}

async fn exercise_handoff() {
    let dir = PrivateDir(
        std::env::temp_dir().join(format!("tbg-hot-test-{:016x}", getrandom::u64().unwrap())),
    );
    fs::DirBuilder::new().mode(0o700).create(&dir.0).unwrap();
    let (b, g, path) = (
        dir.0.join("blue.sock"),
        dir.0.join("green.sock"),
        dir.0.join("authority.handoff"),
    );
    let runtime = db_config("TBG_ORIGINS_TEST_RUNTIME_URL", DatabasePurpose::Runtime);
    let migration = db_config("TBG_ORIGINS_TEST_MIGRATOR_URL", DatabasePurpose::Migrate);
    let cat = catalog();
    Database::migrate(&migration, &cat).await.unwrap();
    let store = Database::open(&runtime, &cat).await.unwrap();
    let mut token = [0; 32];
    getrandom::fill(&mut token).unwrap();
    store
        .issue_credential(&token, Duration::from_secs(180))
        .await
        .unwrap();
    let hello = encode_client(&ClientMsg::Hello(Hello {
        catalog_digest: cat.digest(),
        dev_credential: token,
    }))
    .unwrap();
    let blue = start(config(&b, &path, false), &runtime, cat)
        .await
        .unwrap();
    let mut upstream = UnixStream::connect(&b).await.unwrap();
    write_request(
        &mut upstream,
        &In::Open {
            ip: "127.0.0.1".parse().unwrap(),
            hello,
        },
    )
    .await
    .unwrap();
    let (ticket, generation) = match response(&mut upstream).await {
        Out::Attached {
            ticket,
            generation,
            processed: 0,
        } => (ticket, generation),
        _ => panic!("admit"),
    };
    assert!(
        matches!(response(&mut upstream).await,Out::Server(bytes) if matches!(decode_server(&bytes),Ok(ServerMsg::Welcome(_))))
    );
    let begin = match response(&mut upstream).await {
        Out::Server(bytes) => match decode_server(&bytes).unwrap() {
            ServerMsg::RegionBegin(b) => b,
            _ => panic!("begin"),
        },
        _ => panic!("begin"),
    };
    intent(
        &mut upstream,
        1,
        begin.region_epoch,
        IntentKind::SelectWeapon { weapon_id: 2 },
    )
    .await;
    acknowledged(&mut upstream, 1).await;
    intent(
        &mut upstream,
        2,
        begin.region_epoch,
        IntentKind::Steer { dir_x: 1, dir_z: 0 },
    )
    .await;
    acknowledged(&mut upstream, 2).await;
    let previous = loop {
        let v = snapshot(&mut upstream).await;
        if v.last_resolved_client_seq == 2 {
            break v;
        }
    };
    assert!(matches!(control(&b, In::Freeze).await, Out::Sealed));
    assert!(matches!(control(&b, In::Freeze).await, Out::Sealed));
    loop {
        match response(&mut upstream).await {
            Out::Frozen { processed: 2 } => break,
            Out::Server(_) => {}
            _ => panic!("seal watermark"),
        }
    }
    assert!(matches!(control(&b, In::Status).await, Out::Sealed));
    // The aborted source reattaches its original generation and committed prefix before resuming.
    assert!(matches!(control(&b, In::Abort).await, Out::Running));
    assert!(matches!(control(&b, In::Status).await, Out::RestorePending));
    drop(upstream);
    let mut upstream = UnixStream::connect(&b).await.unwrap();
    write_request(&mut upstream, &In::Resume { ticket, generation })
        .await
        .unwrap();
    assert!(matches!(
        response(&mut upstream).await,
        Out::Attached { processed: 2, .. }
    ));
    assert!(matches!(control(&b, In::Activate).await, Out::Running));
    let resumed_view = snapshot(&mut upstream).await;
    assert!(resumed_view.view_seq > previous.view_seq);
    assert!(matches!(control(&b, In::Freeze).await, Out::Sealed));
    loop {
        match response(&mut upstream).await {
            Out::Frozen { processed: 2 } => break,
            Out::Server(_) => {}
            _ => panic!("second seal"),
        }
    }
    assert!(
        start(config(&g, &path, true), &runtime, catalog())
            .await
            .is_err()
    );
    assert!(blue.shutdown().await.unwrap().clean);
    assert!(path.exists());
    drop(upstream);
    // The operating system retains an orphaned Unix directory entry after a process crash.
    drop(std::os::unix::net::UnixListener::bind(&g).unwrap());
    let green = start(config(&g, &path, true), &runtime, catalog())
        .await
        .unwrap();
    assert!(matches!(control(&g, In::Activate).await, Out::Rejected(3)));
    assert!(matches!(
        control(
            &g,
            In::Resume {
                ticket: [0; 32],
                generation
            }
        )
        .await,
        Out::Rejected(_)
    ));
    let mut resumed = UnixStream::connect(&g).await.unwrap();
    write_request(&mut resumed, &In::Resume { ticket, generation })
        .await
        .unwrap();
    assert!(
        matches!(response(&mut resumed).await,Out::Attached{generation:g,processed:2,..} if g==generation)
    );
    assert!(matches!(
        control(&g, In::Resume { ticket, generation }).await,
        Out::Rejected(_)
    ));
    // A lost private Unix stream must never consume a live identity or unblock activation.
    resumed.shutdown().await.unwrap();
    assert!(
        timeout(Duration::from_secs(3), read_response(&mut resumed))
            .await
            .unwrap()
            .is_err()
    );
    assert!(matches!(control(&g, In::Activate).await, Out::Rejected(3)));
    let mut resumed = UnixStream::connect(&g).await.unwrap();
    write_request(&mut resumed, &In::Resume { ticket, generation })
        .await
        .unwrap();
    assert!(
        matches!(response(&mut resumed).await, Out::Attached {generation:g, processed:2,..} if g == generation)
    );
    assert!(matches!(control(&g, In::Activate).await, Out::Running));
    assert!(!path.exists());
    assert!(matches!(control(&g, In::Activate).await, Out::Running));
    assert!(matches!(control(&g, In::Status).await, Out::Running));
    assert_eq!(
        fs::read(dir.0.join("authority.handoff.activated"))
            .unwrap()
            .len(),
        32
    );
    let first = snapshot(&mut resumed).await;
    assert!(first.server_tick > previous.server_tick && first.view_seq > previous.view_seq);
    assert_eq!(
        (first.region_epoch, first.last_resolved_client_seq),
        (begin.region_epoch, 2)
    );
    let own = first
        .rows
        .iter()
        .find(|e| {
            e.entity_id == begin.self_entity_id
                && e.entity_generation == begin.self_entity_generation
        })
        .unwrap();
    assert_eq!(own.weapon_id, 2);
    let prev = previous
        .rows
        .iter()
        .find(|e| e.entity_id == begin.self_entity_id)
        .unwrap();
    assert!(own.x_cm >= prev.x_cm);
    intent(
        &mut resumed,
        3,
        begin.region_epoch,
        IntentKind::Steer { dir_x: 0, dir_z: 0 },
    )
    .await;
    acknowledged(&mut resumed, 3).await;
    drop(resumed);
    assert!(green.shutdown().await.unwrap().clean);
    assert!(matches!(fs::metadata(path),Err(e) if e.kind()==io::ErrorKind::NotFound));
}
