//! ECO04 wire 1.17: individual weapons. The largest armoury and bank views fit one frame, a
//! weapon card is bounded and unique per instance, the belt carries at most two weapons and
//! arming names a belt position, and services name one instance at the view's revision.
use tbg_world_protocol::*;

fn good(quantity: u16) -> CraftGood {
    CraftGood {
        item_id: "g".repeat(63),
        quantity,
    }
}

fn card(n: u8, place: u8) -> WeaponCard {
    WeaponCard {
        instance: [n; 16],
        weapon_id: MAX_WEAPON_ID,
        item_id: "w".repeat(63),
        place,
        slot: u16::from(n),
        upgrade: 15,
        durability: u16::MAX - 1,
        max_durability: u16::MAX,
        repairs: u32::MAX,
        stats: WeaponStats {
            damage: u16::MAX,
            range_cm: u32::MAX,
            cooldown_ticks: u16::MAX,
            reload_ticks: u16::MAX,
        },
        bound: true,
        origin: 3,
        maker: "m".repeat(MAX_MAKER_NAME),
        made_unix: u64::MAX,
    }
}

fn quote() -> ServiceQuote {
    ServiceQuote {
        inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(99)).collect(),
        cost: 1_000_000,
        result: u16::MAX,
    }
}

fn receipt(revision: u64) -> CraftReceipt {
    CraftReceipt {
        revision,
        station: "s".repeat(63),
        batch: 1,
        output: good(1),
        consumed: (0..MAX_WORKSHOP_INPUTS).map(|_| good(150)).collect(),
        coins: 9_000,
        unix_seconds: u64::MAX,
        operation: UPGRADE_OPERATION,
        weapon: Some(card(revision as u8, WEAPON_IN_BAG)),
        gear: None,
        wear: None,
    }
}

#[test]
fn eco04_largest_armory_view_round_trips_within_one_frame() {
    assert!(VERSION_MINOR >= 17, "weapon cards exist from 1.17 on");
    let view = CraftView {
        epoch: 1,
        station: "capital_armory".into(),
        catalog: 8,
        revision: 4,
        wallet: 12,
        wallet_revision: 3,
        free_slots: 9,
        max_batch: 1,
        max_upgrade: 15,
        recipes: (0..MAX_WORKSHOP_RECIPES)
            .map(|_| CraftRecipe {
                category: 3,
                status: 1,
                output: good(1),
                cost: 30,
                inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(3)).collect(),
                stats: Some(card(0, 0).stats),
                max_durability: 160,
                gear: None,
                wear: None,
            })
            .collect(),
        services: (0..MAX_ARMED_WEAPONS as u8)
            .map(|n| WeaponOffer {
                weapon: card(n, WEAPON_IN_BAG),
                upgrade: Some(quote()),
                repair: Some(quote()),
            })
            .collect(),
        gear_services: Vec::new(),
        wear_services: Vec::new(),
        stock: (0..MAX_WORKSHOP_STOCK).map(|_| good(0)).collect(),
        result: CraftResult::Applied,
        receipt: Some(receipt(3)),
        page: 2,
        more: true,
        history: (1..=MAX_WORKSHOP_HISTORY as u64).map(receipt).collect(),
    };
    let message = ServerMsg::Workshop(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));

    // A repair can need no materials. A receipt shows its weapon while the player owns it.
    let mut free = receipt(4);
    free.operation = REPAIR_OPERATION;
    free.consumed.clear();
    free.weapon = None;
    let repaired = CraftView {
        receipt: Some(free.clone()),
        ..view.clone()
    };
    assert!(encode_server(&ServerMsg::Workshop(repaired)).is_ok());
    free.operation = 3;
    let unknown = CraftView {
        receipt: Some(free),
        ..view.clone()
    };
    assert!(encode_server(&ServerMsg::Workshop(unknown)).is_err());

    // A weapon recipe carries its profile; a refinement recipe never does.
    let mut odd = view.clone();
    odd.recipes[0].category = 1;
    assert!(encode_server(&ServerMsg::Workshop(odd)).is_err());
    // Away from a station there are no services.
    let away = CraftView {
        station: String::new(),
        recipes: Vec::new(),
        ..view
    };
    assert!(encode_server(&ServerMsg::Workshop(away)).is_err());
}

#[test]
fn eco04_largest_bank_view_details_weapons_within_one_frame() {
    let slots = |count: u16| -> Vec<VaultSlot> {
        (0..count)
            .map(|slot| VaultSlot {
                slot,
                item_id: "i".repeat(63),
                quantity: u16::MAX,
            })
            .collect()
    };
    let view = VaultView {
        epoch: 1,
        revision: 7,
        carried_count: 2,
        carried_weapons: 3,
        stored_weapons: 0,
        wallet: 3,
        wallet_revision: 9,
        stored_coins: 20,
        bag: slots(MAX_BAG_SLOTS),
        storage: slots(MAX_VAULT_SLOTS),
        result: VaultResult::Ready,
        weapons: (0..MAX_WEAPON_CARDS as u8)
            .map(|n| card(n, WEAPON_IN_VAULT))
            .collect(),
    };
    let message = ServerMsg::Vault(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));

    // One instance is one card: two weapons of a model differ by their instance.
    let mut twice = view.clone();
    twice.weapons[1].instance = twice.weapons[0].instance;
    assert!(encode_server(&ServerMsg::Vault(twice)).is_err());
    let mut unsigned = view;
    unsigned.weapons[0].maker.clear();
    assert!(encode_server(&ServerMsg::Vault(unsigned)).is_err());
}

#[test]
fn eco04_the_belt_holds_two_weapons_and_arming_names_a_position() {
    let belt = ArsenalView {
        armed: 1,
        weapons: vec![card(1, WEAPON_IN_BAG), card(2, WEAPON_IN_BAG)],
    };
    let message = ServerMsg::Arsenal(belt.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_CONTROL_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));
    assert!(encode_server(&ServerMsg::Arsenal(ArsenalView::default())).is_ok());
    let mut stored = belt.clone();
    stored.weapons[0].place = WEAPON_IN_VAULT;
    assert!(encode_server(&ServerMsg::Arsenal(stored)).is_err());
    let mut third = belt.clone();
    third.weapons.push(card(3, WEAPON_IN_BAG));
    assert!(encode_server(&ServerMsg::Arsenal(third)).is_err());
    let beyond = ArsenalView { armed: 2, ..belt };
    assert!(encode_server(&ServerMsg::Arsenal(beyond)).is_err());

    let intent = |kind| {
        ClientMsg::Intent(Intent {
            client_seq: 5,
            region_epoch: 3,
            kind,
        })
    };
    let arm = intent(IntentKind::ArmWeapon { slot: 1 });
    assert_eq!(decode_client(&encode_client(&arm).unwrap()), Ok(arm));
    assert!(encode_client(&intent(IntentKind::ArmWeapon { slot: 2 })).is_err());

    let service = |revision, catalog, action| {
        intent(IntentKind::Craft {
            revision,
            catalog,
            action,
        })
    };
    for action in [
        CraftAction::Upgrade { instance: [7; 16] },
        CraftAction::Repair { instance: [7; 16] },
    ] {
        let message = service(2, 8, action);
        assert_eq!(
            decode_client(&encode_client(&message).unwrap()),
            Ok(message)
        );
        assert!(encode_client(&service(0, 8, action)).is_err());
        assert!(encode_client(&service(2, 0, action)).is_err());
    }
}
