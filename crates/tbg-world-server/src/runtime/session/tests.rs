//! Unit tests for bounded session ingress, overload resolution, and epoch resets.

use super::*;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tbg_world_core::{
    CharacterId, CharacterRevision, Position, RegionActivation, RegionId, RegionRunId, Tick,
    WorldId, WorldState, content::Catalog,
};
use tbg_world_protocol::{ClientMsg, Intent, IntentKind, IntentResult, Resync, ServerMsg};

fn connection(
    now: Instant,
    gate: &Arc<AdmissionGate>,
) -> (Catalog, SessionState, Session, mpsc::Receiver<QueuedInput>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = crate::load_catalog(&root).unwrap();
    let capital = RegionId::FIRST;
    let forest = RegionId::new(2).unwrap();
    let mut world = WorldState::new(
        WorldId::FIRST,
        &catalog,
        [
            RegionActivation {
                region: capital,
                catalog_key: "capital",
                run: RegionRunId::new(1).unwrap(),
            },
            RegionActivation {
                region: forest,
                catalog_key: "outer-forest",
                run: RegionRunId::new(2).unwrap(),
            },
        ],
        0,
    )
    .unwrap();
    let entity = world
        .spawn_character(
            capital,
            CharacterId::FIRST,
            CharacterRevision::FIRST,
            Position::new(0, 0),
        )
        .unwrap();
    let lease = world.attach_control(entity).unwrap();
    let (sender, receiver) = mpsc::channel(MAX_PENDING);
    let ttl = Duration::from_secs(60);
    let expiry = CredentialExpiry {
        wall: SystemTime::now() + ttl,
        monotonic: now + ttl,
    };
    let (state, session) = SessionState::open(
        lease,
        crate::persistence::Wallet {
            balance: 0,
            revision: 1,
        },
        expiry,
        Tick::ZERO,
        Arc::clone(gate),
        sender,
    );
    (catalog, state, session, receiver)
}

#[test]
fn overload_preserves_admitted_work_and_resolves_new_requests_in_order() {
    let now = Instant::now();
    let gate = Arc::new(AdmissionGate::default());
    let (catalog, mut state, mut session, mut receiver) = connection(now, &gate);
    let submit = |client_seq| {
        session.input.submit(ClientMsg::Intent(Intent {
            client_seq,
            region_epoch: RegionEpoch::FIRST.get(),
            kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
        }))
    };
    assert_eq!(submit(1), Ok(()));
    gate.set_overloaded(true);
    assert_eq!(submit(2), Ok(()));
    gate.set_overloaded(false);
    assert_eq!(submit(3), Ok(()));
    gate.set_draining(true);
    assert_eq!(submit(4), Err(SubmitError::Closing(CloseReason::Draining)));

    for (client_seq, result_code) in [
        (1, ResultCode::Accepted),
        (2, ResultCode::Busy),
        (3, ResultCode::Accepted),
    ] {
        let input = receiver.try_recv().unwrap();
        let operation = state
            .prepare(&input, &catalog, Tick::new(1), false)
            .unwrap();
        match result_code {
            ResultCode::Busy => {
                assert!(matches!(operation, Operation::Resolve(ResultCode::Busy)))
            }
            _ => assert!(matches!(operation, Operation::Move { .. })),
        }
        assert!(state.resolve(input, operation, result_code, now));
        assert_eq!(
            session.reliable.try_recv().unwrap().message,
            ServerMsg::IntentResult(IntentResult {
                client_seq,
                result_code
            })
        );
    }
    assert_eq!(state.last_applied, 3);
    assert_eq!(state.last_resolved, 3);
}

#[test]
fn c003_i04_connection_sequence_survives_epoch_reset_but_old_view_does_not() {
    let now = Instant::now();
    let gate = Arc::new(AdmissionGate::default());
    let (catalog, mut state, mut session, mut receiver) = connection(now, &gate);
    assert_eq!(
        session.input.submit(ClientMsg::Resync(Resync {
            client_seq: 1,
            known_region_epoch: 1,
            known_view_seq: 0,
        })),
        Ok(())
    );
    assert_eq!(
        session.input.submit(ClientMsg::Intent(Intent {
            client_seq: 2,
            region_epoch: 1,
            kind: IntentKind::Move { dir_x: 1, dir_z: 0 },
        })),
        Ok(())
    );

    let request = receiver.try_recv().unwrap();
    let operation = state
        .prepare(&request, &catalog, Tick::new(1), false)
        .unwrap();
    assert!(matches!(operation, Operation::Resync(_)));
    assert!(state.resolve(request, operation, ResultCode::Accepted, now));
    let request = receiver.try_recv().unwrap();
    assert_eq!(request.session, state.lease.binding());
    let operation = state
        .prepare(&request, &catalog, Tick::new(1), false)
        .unwrap();
    assert!(matches!(
        operation,
        Operation::Resolve(ResultCode::StaleView)
    ));
    assert!(state.resolve(request, operation, ResultCode::StaleView, now));

    assert!(matches!(
        session.reliable.try_recv().unwrap().message,
        ServerMsg::IntentResult(IntentResult {
            client_seq: 1,
            result_code: ResultCode::Accepted
        })
    ));
    assert!(matches!(
        session.reliable.try_recv().unwrap().message,
        ServerMsg::RegionBegin(RegionBegin {
            region_epoch: 2,
            ..
        })
    ));
    assert!(matches!(
        session.reliable.try_recv().unwrap().message,
        ServerMsg::IntentResult(IntentResult {
            client_seq: 2,
            result_code: ResultCode::StaleView
        })
    ));
}
