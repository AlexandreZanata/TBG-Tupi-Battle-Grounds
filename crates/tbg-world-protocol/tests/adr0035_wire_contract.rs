//! ADR-0035 wire 1.14: every row carries a public level, and the owner's stable ledger
//! carries each dinosaur as an individual with authority-computed values only.

use tbg_world_protocol::{
    INSTANCE_ACTIVE, MountExperience, MountInstanceRow, ServerMsg, StableView, VERSION_MINOR,
    WireError, decode_server, encode_server,
};

fn raptor() -> MountInstanceRow {
    MountInstanceRow {
        instance_id: 1_042,
        mount_ref: 2,
        level: 37,
        earned: 120,
        to_next: 600,
        genes: [74, 58, 82, 65],
        quality_bps: 6_975,
        rarity: 1,
        max_hp: 207,
        damage: 17,
        defense: 7,
        step_cm: 15,
        flags: INSTANCE_ACTIVE,
    }
}

#[test]
fn adr0035_individual_rows_round_trip_without_any_seed() {
    assert!(VERSION_MINOR >= 14, "rows carry a level from 1.14 on");
    let second = MountInstanceRow {
        instance_id: 2_001,
        mount_ref: 11,
        flags: 0,
        ..raptor()
    };
    let message = ServerMsg::Stable(StableView {
        mounts: vec![MountExperience {
            mount_ref: 2,
            experience: 9_000,
        }],
        individuals: vec![raptor(), second],
    });
    let bytes = encode_server(&message).unwrap();
    assert_eq!(decode_server(&bytes), Ok(message));
}

#[test]
fn adr0035_out_of_range_individuals_are_refused() {
    let refused = |row: MountInstanceRow| {
        let message = ServerMsg::Stable(StableView {
            mounts: Vec::new(),
            individuals: vec![row],
        });
        encode_server(&message)
    };
    assert_eq!(
        refused(MountInstanceRow {
            genes: [101, 0, 0, 0],
            ..raptor()
        }),
        Err(WireError::InvalidOrdinal)
    );
    assert_eq!(
        refused(MountInstanceRow {
            rarity: 5,
            ..raptor()
        }),
        Err(WireError::InvalidOrdinal)
    );
    assert_eq!(
        refused(MountInstanceRow {
            max_hp: 10_001,
            ..raptor()
        }),
        Err(WireError::InvalidOrdinal)
    );
    let duplicate = ServerMsg::Stable(StableView {
        mounts: Vec::new(),
        individuals: vec![raptor(), raptor()],
    });
    assert_eq!(encode_server(&duplicate), Err(WireError::InvalidOrdinal));
}
