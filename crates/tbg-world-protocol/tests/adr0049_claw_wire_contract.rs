//! ADR-0049 wire 1.22: the claw slot. Arming may name the unarmed position, and the belt view
//! may show an explorer holding no weapon; any other position past the belt stays invalid.
use tbg_world_protocol::*;

fn card(n: u8) -> WeaponCard {
    WeaponCard {
        instance: [n; 16],
        weapon_id: 0,
        item_id: "besta_aprendiz".into(),
        place: WEAPON_IN_BAG,
        slot: u16::from(n),
        upgrade: 0,
        durability: 0,
        max_durability: 1200,
        repairs: 0,
        stats: WeaponStats {
            damage: 10,
            range_cm: 1100,
            cooldown_ticks: 30,
            reload_ticks: 20,
        },
        bound: true,
        origin: 0,
        maker: String::new(),
        made_unix: 0,
    }
}

#[test]
fn adr0049_arming_and_the_belt_name_the_claw_slot() {
    assert!(VERSION_MINOR >= 22, "the claw slot exists from 1.22 on");
    let arm = ClientMsg::Intent(Intent {
        client_seq: 7,
        region_epoch: 2,
        kind: IntentKind::ArmWeapon { slot: UNARMED_SLOT },
    });
    assert_eq!(decode_client(&encode_client(&arm).unwrap()), Ok(arm));
    // A broken weapon stays on the belt while the explorer holds nothing.
    let belt = ServerMsg::Arsenal(ArsenalView {
        armed: UNARMED_SLOT,
        weapons: vec![card(1), card(2)],
    });
    assert_eq!(decode_server(&encode_server(&belt).unwrap()), Ok(belt));
    let past = ServerMsg::Arsenal(ArsenalView {
        armed: 7,
        weapons: vec![card(1)],
    });
    assert!(encode_server(&past).is_err());
}
