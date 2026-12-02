//! A compatible authority must continue the same inputs, identities and simulation stream.

use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, Direction, LoadoutCommand, RegionActivation,
    RegionRunId, RideCommand, Tick, WorldId, WorldState, content::Catalog,
};

fn activate(catalog: &Catalog, prefix: u128, seed: u64) -> WorldState {
    let slots: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .map(|definition| {
            let region = catalog.region_id(definition.key()).unwrap();
            RegionActivation {
                region,
                catalog_key: definition.key(),
                run: RegionRunId::new(prefix + u128::from(region.get())).unwrap(),
            }
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &slots, seed).unwrap()
}

#[test]
fn live_seats_and_pending_inputs_continue_at_the_next_tick() {
    let catalog = Catalog::shipped().unwrap();
    let mut source = activate(&catalog, u128::MAX / 2, 53);
    let mut candidate = activate(&catalog, 10, 104);
    let regions: Vec<_> = source.regions().map(|r| r.id()).collect();
    let mut seats = Vec::new();
    for (n, name) in ["capital", "outer-forest"].iter().enumerate() {
        let region = catalog.region_id(name).unwrap();
        let point = catalog.region(name).unwrap().arrival_positions()[0];
        let id = CharacterId::new(501 + n as u64).unwrap();
        let h = source
            .spawn_experienced_character(region, id, CharacterRevision::FIRST, point, 190)
            .unwrap();
        let lease = source.attach_control(h).unwrap();
        source
            .enqueue_movement(lease, ClientSeq::FIRST, Direction::new(1, 0).unwrap())
            .unwrap();
        seats.push((id, h, lease));
    }
    for n in 1..=8 {
        for &r in &regions {
            source.step(r, Tick::new(n)).unwrap();
        }
    }
    for &(_, _, lease) in &seats {
        source
            .enqueue_loadout(
                lease,
                ClientSeq::new(2).unwrap(),
                LoadoutCommand::SelectWeapon(1),
            )
            .unwrap();
        source
            .enqueue_ride(lease, ClientSeq::new(3).unwrap(), RideCommand::Dismount)
            .unwrap();
    }
    let bytes = source.checkpoint_image().unwrap();
    candidate.restore_checkpoint_image(&bytes).unwrap();
    assert_eq!(bytes, candidate.checkpoint_image().unwrap());
    for &(id, h, lease) in &seats {
        assert_eq!(candidate.resident_handle(id), Some(h));
        let owner = candidate.region(h.region).unwrap();
        assert_eq!(owner.character_control(h).unwrap(), Some(lease));
        assert_eq!(
            source
                .region(h.region)
                .unwrap()
                .project_view(h, &[], &[])
                .unwrap(),
            owner.project_view(h, &[], &[]).unwrap()
        );
    }
    for n in 9..=60 {
        if n == 20 {
            for world in [&mut source, &mut candidate] {
                world
                    .enqueue_movement(
                        seats[1].2,
                        ClientSeq::new(4).unwrap(),
                        Direction::new(0, 1).unwrap(),
                    )
                    .unwrap();
            }
        }
        for &region in &regions {
            assert_eq!(
                source.step(region, Tick::new(n)).unwrap(),
                candidate.step(region, Tick::new(n)).unwrap()
            );
        }
    }
    assert_eq!(
        source.checkpoint_image().unwrap(),
        candidate.checkpoint_image().unwrap()
    );
    let replacement = candidate.attach_control(seats[0].1).unwrap();
    assert!(replacement.generation() > seats[1].2.generation());
    assert!(candidate.detach_control(seats[0].2).is_err());
}

#[test]
fn invalid_or_torn_checkpoint_leaves_the_candidate_intact() {
    use sha2::{Digest, Sha256};
    let catalog = Catalog::shipped().unwrap();
    let source = activate(&catalog, 50, 3);
    let bytes = source.checkpoint_image().unwrap();
    let mut candidate = activate(&catalog, 200, 9);
    let original = candidate.checkpoint_image().unwrap();
    let mut corrupt = bytes.clone();
    *corrupt.last_mut().unwrap() ^= 7;
    let mut future = bytes.clone();
    future[7] = b'9';
    let mut region_mismatch = bytes.clone();
    let index = bytes.windows(7).position(|s| s == br#""id":4,"#).unwrap();
    region_mismatch[index + 5] = b'3';
    let digest = Sha256::digest(&region_mismatch[40..]);
    region_mismatch[8..40].copy_from_slice(&digest);
    for bad in [&bytes[..8], &corrupt, &future, &region_mismatch] {
        assert!(candidate.restore_checkpoint_image(bad).is_err());
        assert_eq!(candidate.checkpoint_image().unwrap(), original);
    }
}
