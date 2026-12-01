//! Dual-slot drain/commit fencing, crash recovery, generation monotonicity, and snapshot tamper checks (`BE018`, `BE019`, `BE020`).

use tbg_world_backend::error::BackendError;
use tbg_world_backend::ids::{Uuid128, sha256_bytes};
use tbg_world_backend::rolling_deploy::{
    DeploymentPhase, RegionOwnershipState, ReleaseCompatibility, RollingDeployController,
    WorkerSlot,
};
use tbg_world_backend::snapshots::{REGION_SNAPSHOT_SCHEMA_VERSION, RegionSnapshot};

use crate::support::{deploy_with_two_regions, headroom, owner, snapshot};

#[test]
fn draining_source_is_fenced_against_writes() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    assert!(matches!(
        ctl.verify_owner_generation("capital", WorkerSlot::A, g),
        Err(BackendError::StaleOwnerGeneration { .. })
    ));
    let sealed = snapshot("capital", g).seal().unwrap();
    assert!(ctl.persist_checkpoint(WorkerSlot::A, sealed).is_err());
    assert!(!ctl.checkpoints.contains_key("capital"));
    // The region that is not draining still accepts its owner's writes.
    ctl.verify_owner_generation("outer-forest", WorkerSlot::A, 1)
        .unwrap();
}

#[test]
fn drain_requires_active_deployment_member_region_owned_by_source() {
    let (mut ctl, dep) = deploy_with_two_regions();
    ctl.register_region("late_region", WorkerSlot::A, 15);
    assert!(ctl.start_region_drain(dep, "late_region", 20).is_err());
    assert!(
        ctl.start_region_drain(Uuid128::from_u128(99), "capital", 20)
            .is_err()
    );
    ctl.rollback_region_forward("capital", WorkerSlot::B, 20)
        .unwrap();
    assert!(ctl.start_region_drain(dep, "capital", 21).is_err());
    assert_eq!(owner(&ctl, "capital").2, RegionOwnershipState::Active);
    ctl.start_region_drain(dep, "outer-forest", 22).unwrap();
    assert!(ctl.start_region_drain(dep, "outer-forest", 23).is_err());
}

#[test]
fn recovery_never_undoes_a_committed_cutover_or_a_finished_deployment() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "outer-forest", 20).unwrap();
    ctl.commit_region_handoff(dep, snapshot("outer-forest", g), 30)
        .unwrap();
    let g_cap = ctl.start_region_drain(dep, "capital", 40).unwrap();

    let recovered = ctl.recover_interrupted_deploy(dep, 50).unwrap();
    assert_eq!(recovered.len(), 2);
    assert_eq!(
        owner(&ctl, "outer-forest"),
        (WorkerSlot::B, g + 1, RegionOwnershipState::Active)
    );
    assert_eq!(
        owner(&ctl, "capital"),
        (WorkerSlot::A, g_cap + 1, RegionOwnershipState::Active)
    );
    assert_eq!(ctl.journal[&dep].phase, DeploymentPhase::Aborted);

    // A second recovery of the same (now aborted) deployment changes nothing.
    assert!(ctl.recover_interrupted_deploy(dep, 60).is_err());
    assert_eq!(owner(&ctl, "capital").1, g_cap + 1);

    // A completed deployment is never rewritten, and an old id never clears the active one.
    let mut ctl = RollingDeployController::default();
    ctl.register_region("capital", WorkerSlot::A, 0);
    let first = ctl
        .begin_rolling_deploy(
            WorkerSlot::A,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            1,
        )
        .unwrap();
    let g = ctl.start_region_drain(first, "capital", 2).unwrap();
    ctl.commit_region_handoff(first, snapshot("capital", g), 3)
        .unwrap();
    ctl.finish_rolling_deploy(first, 4).unwrap();
    let second = ctl
        .begin_rolling_deploy(
            WorkerSlot::B,
            ReleaseCompatibility::CompatibleRolling,
            headroom(),
            5,
        )
        .unwrap();
    ctl.start_region_drain(second, "capital", 6).unwrap();
    assert!(ctl.recover_interrupted_deploy(first, 7).is_err());
    assert_eq!(ctl.journal[&first].phase, DeploymentPhase::Completed);
    assert_eq!(ctl.active_deployment, Some(second));
    assert_eq!(
        owner(&ctl, "capital"),
        (WorkerSlot::B, g + 1, RegionOwnershipState::Draining)
    );
}

#[test]
fn recovery_skips_a_row_that_moved_after_drain() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    // An operator already moved the region forward; recovery must not move it back.
    let moved = ctl
        .rollback_region_forward("capital", WorkerSlot::B, 25)
        .unwrap();
    assert_eq!(moved, g + 1);
    ctl.recover_interrupted_deploy(dep, 30).unwrap();
    assert_eq!(
        owner(&ctl, "capital"),
        (WorkerSlot::B, g + 1, RegionOwnershipState::Active)
    );
}

#[test]
fn commit_after_abort_is_refused() {
    let (mut ctl, dep) = deploy_with_two_regions();
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    ctl.recover_interrupted_deploy(dep, 30).unwrap();
    let before = owner(&ctl, "capital");
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", g), 40)
            .is_err()
    );
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", g + 1), 40)
            .is_err()
    );
    assert_eq!(owner(&ctl, "capital"), before);
    assert_eq!(before.0, WorkerSlot::A);
}

#[test]
fn commit_requires_a_draining_region() {
    let (mut ctl, dep) = deploy_with_two_regions();
    // Pending (never drained) region cannot be cut over.
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", 1), 20)
            .is_err()
    );
    let g = ctl.start_region_drain(dep, "capital", 20).unwrap();
    ctl.commit_region_handoff(dep, snapshot("capital", g), 30)
        .unwrap();
    // A second commit of the same region is refused (no generation G + 2 from one drain).
    assert!(
        ctl.commit_region_handoff(dep, snapshot("capital", g + 1), 31)
            .is_err()
    );
    assert_eq!(owner(&ctl, "capital").1, g + 1);
}

#[test]
fn re_registering_a_region_never_reuses_a_generation() {
    let mut ctl = RollingDeployController::default();
    ctl.register_region("capital", WorkerSlot::A, 0);
    ctl.rollback_region_forward("capital", WorkerSlot::B, 1)
        .unwrap();
    ctl.register_region("capital", WorkerSlot::A, 2);
    assert_eq!(owner(&ctl, "capital").1, 3);
}

#[test]
fn snapshot_unseal_rejects_tamper_schema_header_and_trailing_bytes() {
    let snap = snapshot("outer-forest", 4);
    let sealed = snap.seal().unwrap();
    assert_eq!(RegionSnapshot::unseal(&sealed).unwrap(), snap);

    let mut tampered = sealed.clone();
    let last = tampered.payload_bytes.len() - 1;
    tampered.payload_bytes[last] ^= 0x01;
    assert!(RegionSnapshot::unseal(&tampered).is_err());

    let mut bad_digest = sealed.clone();
    bad_digest.sha256[0] ^= 0xff;
    assert!(RegionSnapshot::unseal(&bad_digest).is_err());

    let mut wrong_schema = sealed.clone();
    wrong_schema.schema_version = REGION_SNAPSHOT_SCHEMA_VERSION + 1;
    assert!(RegionSnapshot::unseal(&wrong_schema).is_err());
    let mut future = snap.clone();
    future.schema_version = REGION_SNAPSHOT_SCHEMA_VERSION + 1;
    assert!(future.seal().is_err());

    let mut wrong_region = sealed.clone();
    wrong_region.region_id = "capital".into();
    assert!(RegionSnapshot::unseal(&wrong_region).is_err());
    let mut wrong_generation = sealed.clone();
    wrong_generation.owner_generation = 5;
    assert!(RegionSnapshot::unseal(&wrong_generation).is_err());

    let mut trailing = sealed;
    trailing.payload_bytes.push(0);
    trailing.sha256 = sha256_bytes(&trailing.payload_bytes);
    let err = RegionSnapshot::unseal(&trailing).expect_err("trailing bytes rejected");
    assert!(matches!(err, BackendError::Protocol(m) if m.contains("trailing")));
}

// ---------------------------------------------------------------- content validation
