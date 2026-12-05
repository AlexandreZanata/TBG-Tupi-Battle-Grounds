//! A full private bag and a crowded local drop list must survive a single bounded round trip.
use tbg_world_protocol::{
    ForageView, GroundDrop, InventoryStack, InventoryView, MAX_SNAPSHOT_FRAME, MAX_VISIBLE_DROPS,
    ServerMsg, decode_server, encode_server,
};

mod fixtures;

#[test]
fn empty_ground_and_bag_match_the_initial_epoch_frame() {
    let bytes = fixtures::section(include_str!("fixtures/v1_20.hex"), "forage_min");
    let message = ServerMsg::Forage(ForageView {
        epoch: 1,
        inventory: InventoryView {
            capacity: 30,
            carried_count: 2,
            carried_weapons: 3,
            carriage_revision: 1,
            ..Default::default()
        },
        drops: vec![],
    });
    assert_eq!(encode_server(&message), Ok(bytes.clone()));
    assert_eq!(decode_server(&bytes), Ok(message));
}

#[test]
fn crowded_ground_and_inventory_share_an_epoch_without_exceeding_frame_budget() {
    let item = "h".repeat(63);
    let inventory = InventoryView {
        capacity: 60,
        carried_count: 2,
        carried_weapons: 3,
        carriage_revision: 1,
        used_slots: 60,
        stacks: vec![
            InventoryStack {
                item_id: item.clone(),
                quantity: 999
            };
            60
        ],
    };
    let drops = (1..=MAX_VISIBLE_DROPS as u64)
        .map(|id| GroundDrop {
            id,
            item_id: item.clone(),
            quantity: 20,
            x_cm: -4000,
            z_cm: 3200,
            rarity: 2,
        })
        .collect();
    let mut view = ForageView {
        epoch: 4,
        inventory,
        drops,
    };
    let message = ServerMsg::Forage(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() < MAX_SNAPSHOT_FRAME);
    assert_eq!(decode_server(&bytes), Ok(message));
    view.drops.push(view.drops[0].clone());
    assert!(encode_server(&ServerMsg::Forage(view)).is_err());
}
