//! ECO06 synchronization: the life view and the wanted board are kept, a life request is
//! recorded with its receipt, and a citizen target is recognised from the row's standing.

use std::time::Duration;

use tbg_world_core::{Position, RegionId, Reputation, content::DefinitionKind};
use tbg_world_protocol::{
    ClientMsg, Intent, IntentKind, IntentResult, LifeAction, LifeResult, LifeView, Record,
    ResultCode, STANDING_INITIATOR, STANDING_OUTSIDER, STANDING_VIGILANTE, ServerMsg, WantedView,
};

use super::tests::{fixture_catalog, ms, row, snapshot, start};

fn life(reputation: u8) -> LifeView {
    LifeView {
        epoch: 1,
        revision: 4,
        result: LifeResult::Ready,
        human_hp: 80,
        human_max: 120,
        life: 2,
        active_mount: 0,
        mounts: Vec::new(),
        human_ready_s: 0,
        mount_ready_s: 0,
        protected_s: 0,
        record: Record {
            reputation,
            ..Record::default()
        },
        loot: Vec::new(),
        death: None,
    }
}

#[test]
fn adr0041_the_life_view_and_the_board_are_kept_and_a_life_request_gets_its_receipt() {
    let catalog = fixture_catalog();
    let mut sync = start(&catalog, &[row(1, 1, 0)]);
    sync.receive(
        &catalog,
        ServerMsg::Life(life(Reputation::Outsider.wire_code())),
        Duration::ZERO,
    )
    .unwrap();
    let board = WantedView {
        epoch: 1,
        page: 0,
        pages: 1,
        rows: Vec::new(),
    };
    sync.receive(&catalog, ServerMsg::Wanted(board), Duration::ZERO)
        .unwrap();
    let frame = sync.frame(ms(1));
    assert_eq!(frame.life.as_deref().map(|v| v.revision), Some(4));
    assert_eq!(frame.wanted.as_deref().map(|v| v.pages), Some(1));
    assert_eq!(sync.own_reputation(), Reputation::Outsider);

    let action = LifeAction::Consume { slot: 2, mount: 0 };
    let message = sync.prepare_life(4, action, ms(10)).unwrap();
    assert!(matches!(
        message,
        ClientMsg::Intent(Intent {
            client_seq: 1,
            kind: IntentKind::Life { revision: 4, .. },
            ..
        })
    ));
    // Recording it must succeed, or the connection drops on the counter's first click.
    sync.record_sent(&catalog, &message, ms(10)).unwrap();
    assert_eq!(
        sync.life_receipt(),
        None,
        "a new request clears the old receipt"
    );
    let receipt = IntentResult {
        client_seq: 1,
        result_code: ResultCode::RuleRejected,
    };
    sync.receive(&catalog, ServerMsg::IntentResult(receipt), ms(20))
        .unwrap();
    assert_eq!(sync.life_receipt(), Some(ResultCode::RuleRejected));
}

#[test]
fn adr0041_only_a_citizen_explorer_in_the_frontier_is_a_citizen_target() {
    let catalog = fixture_catalog();
    // ADR-0057: Explorer City (region 1) is 100% Green safe territory.
    let capital = catalog.region_by_id(RegionId::new(1).unwrap()).unwrap();
    let (cmin, cmax) = (capital.bounds().min(), capital.bounds().max());
    assert!(
        (cmin.x_cm..cmax.x_cm)
            .step_by(500)
            .all(|x| (cmin.z_cm..cmax.z_cm).step_by(500).all(|z| {
                let p = Position::new(x, z);
                !capital.is_walkable(p, 300) || capital.is_protected_zone(p)
            })),
        "Explorer City must be 100% Green safe territory"
    );

    // Yellow frontier ground in Outer Forest (region 2): walkable and RiskTier::Yellow.
    let region = catalog.region_by_id(RegionId::new(2).unwrap()).unwrap();
    let (min, max) = (region.bounds().min(), region.bounds().max());
    let (x, z) = (min.x_cm..max.x_cm)
        .step_by(500)
        .flat_map(|x| (min.z_cm..max.z_cm).step_by(500).map(move |z| (x, z)))
        .find(|&(x, z)| {
            let p = Position::new(x, z);
            region.is_walkable(p, 300)
                && region.risk_tier(p) == tbg_world_core::content::RiskTier::Yellow
        })
        .expect("Outer Forest has Yellow frontier ground");
    // Content 9 is the explorer on foot (as in the riding tests).
    assert_eq!(
        catalog.definition_id(9).map(|id| id.kind),
        Some(DefinitionKind::Rider)
    );
    let mut local = row(1, 1, x);
    local.z_cm = z;
    let mut other = row(2, 1, x);
    other.z_cm = z;
    other.content_ref = 9;
    let mut sync = start(&catalog, &[local, other]);
    sync.receive(
        &catalog,
        ServerMsg::RegionBegin(tbg_world_protocol::RegionBegin {
            region_epoch: 2,
            region_id: 2,
            self_entity_id: 1,
            self_entity_generation: 1,
            begin_tick: 0,
        }),
        ms(1),
    )
    .unwrap();
    sync.receive(
        &catalog,
        ServerMsg::Snapshot(snapshot(2, 1, 0, &[local, other])),
        ms(2),
    )
    .unwrap();
    let mut life0 = life(0);
    life0.epoch = 2;
    sync.receive(&catalog, ServerMsg::Life(life0), ms(3))
        .unwrap();
    sync.target = Some((2, 1));
    assert_eq!(sync.citizen_target(&catalog), Some((2, 1)));

    // ADR-0063: a Vigilante is lawful too, so striking one unprovoked still warns.
    let mut vigilante = other;
    vigilante.standing = STANDING_VIGILANTE;
    let view = snapshot(2, 2, 1, &[local, vigilante]);
    sync.receive(&catalog, ServerMsg::Snapshot(view), ms(40))
        .unwrap();
    assert_eq!(sync.citizen_target(&catalog), Some((2, 1)));

    // An outsider (here one who struck first) is lawful prey: no warning.
    let mut outsider = other;
    outsider.standing = STANDING_OUTSIDER | STANDING_INITIATOR;
    let view = snapshot(2, 3, 2, &[local, outsider]);
    sync.receive(&catalog, ServerMsg::Snapshot(view), ms(50))
        .unwrap();
    assert_eq!(sync.citizen_target(&catalog), None);

    // An owner already outside the law is not warned either.
    let view = snapshot(2, 4, 3, &[local, other]);
    sync.receive(&catalog, ServerMsg::Snapshot(view), ms(100))
        .unwrap();
    assert_eq!(sync.citizen_target(&catalog), Some((2, 1)));
    let mut life_bandit = life(Reputation::Bandit.wire_code());
    life_bandit.epoch = 2;
    sync.receive(&catalog, ServerMsg::Life(life_bandit), ms(100))
        .unwrap();
    assert_eq!(sync.citizen_target(&catalog), None);
}
