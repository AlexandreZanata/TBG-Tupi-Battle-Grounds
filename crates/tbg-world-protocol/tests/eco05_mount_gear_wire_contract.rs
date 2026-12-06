//! ECO05 wire 1.18: mount gear. The largest stable gear view and mount artisan view fit one
//! frame, a gear card is bounded and unique per instance, equip and unequip name a revision,
//! and other players learn only the saddle and armor visuals through a row's flags.
use tbg_world_protocol::*;

fn good(quantity: u16) -> CraftGood {
    CraftGood {
        item_id: "g".repeat(63),
        quantity,
    }
}

fn mods() -> GearMods {
    GearMods {
        hp: i16::MAX,
        damage: i16::MIN,
        defense: i16::MAX,
        speed_bps: i16::MIN,
    }
}

fn card(n: u8, place: u8, mount: u64) -> GearCard {
    GearCard {
        instance: [n; 16],
        item_id: "s".repeat(63),
        slot: n % MAX_GEAR_SLOTS as u8,
        visual: 7,
        place,
        mount,
        upgrade: 15,
        durability: u16::MAX - 1,
        max_durability: u16::MAX,
        repairs: u32::MAX,
        mods: mods(),
        bound: true,
        origin: 3,
        maker: "m".repeat(MAX_MAKER_NAME),
        made_unix: u64::MAX,
        fits: u32::MAX,
    }
}

fn quote() -> ServiceQuote {
    ServiceQuote {
        inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(99)).collect(),
        cost: 1_000_000,
        result: u16::MAX,
    }
}

fn largest_gear_view() -> GearView {
    let mut n = 0u8;
    let mut next = || {
        n += 1;
        n
    };
    GearView {
        epoch: u64::MAX,
        revision: i64::MAX as u64,
        result: GearResult::Applied,
        mounts: (1..=MAX_STABLE_ROWS as u64)
            .map(|m| MountLoadout {
                instance: u64::MAX - m,
                mount_ref: u16::MAX,
                natural: NaturalStats {
                    max_hp: u16::MAX,
                    damage: u16::MAX,
                    defense: u16::MAX,
                    step_cm: u8::MAX,
                },
                pieces: (0..MAX_GEAR_SLOTS)
                    .map(|_| card(next(), GEAR_INSTALLED, u64::MAX - m))
                    .collect(),
            })
            .collect(),
        bag: (0..MAX_GEAR_CARDS)
            .map(|_| card(next(), GEAR_IN_BAG, 0))
            .collect(),
    }
}

#[test]
fn eco05_largest_stable_gear_view_round_trips_within_one_frame() {
    assert!(VERSION_MINOR >= 18, "mount gear exists from 1.18 on");
    let message = ServerMsg::Gear(largest_gear_view());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));
}

#[test]
fn eco05_gear_view_rejects_duplicates_and_misplaced_pieces() {
    let mut twice = largest_gear_view();
    twice.bag[1].instance = twice.bag[0].instance;
    assert!(encode_server(&ServerMsg::Gear(twice)).is_err());
    let mut loose = largest_gear_view();
    loose.mounts[0].pieces[0].mount = 0;
    assert!(encode_server(&ServerMsg::Gear(loose)).is_err());
    let mut borrowed = largest_gear_view();
    borrowed.mounts[0].pieces[0].mount = borrowed.mounts[1].instance;
    assert!(encode_server(&ServerMsg::Gear(borrowed)).is_err());
    let mut installed_in_bag = largest_gear_view();
    installed_in_bag.bag[0].place = GEAR_INSTALLED;
    assert!(encode_server(&ServerMsg::Gear(installed_in_bag)).is_err());
}

#[test]
fn eco05_largest_mount_artisan_view_round_trips_within_one_frame() {
    let receipt = |revision: u64| CraftReceipt {
        revision,
        station: "s".repeat(63),
        batch: 1,
        output: good(1),
        consumed: (0..MAX_WORKSHOP_INPUTS).map(|_| good(150)).collect(),
        coins: 9_000,
        unix_seconds: u64::MAX,
        operation: REPAIR_OPERATION,
        weapon: None,
        gear: Some(card(revision as u8, GEAR_IN_BAG, 0)),
        wear: None,
    };
    let view = CraftView {
        epoch: 1,
        station: "capital_saddlery".into(),
        catalog: 9,
        revision: 4,
        wallet: 12,
        wallet_revision: 3,
        free_slots: 9,
        max_batch: 1,
        max_upgrade: 15,
        recipes: (0..MAX_WORKSHOP_RECIPES)
            .map(|n| CraftRecipe {
                category: 4 + (n % 2) as u8,
                status: 1,
                output: good(1),
                cost: 30,
                inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(3)).collect(),
                stats: None,
                max_durability: u16::MAX,
                gear: Some(GearRecipe {
                    slot: 4,
                    mods: mods(),
                    fits: vec![u16::MAX; MAX_GEAR_FITS],
                }),
                wear: None,
            })
            .collect(),
        services: Vec::new(),
        gear_services: (0..MAX_GEAR_OFFERS as u8)
            .map(|n| GearOffer {
                card: card(n, GEAR_INSTALLED, 7),
                upgrade: Some(quote()),
                upgraded: Some(mods()),
                repair: Some(quote()),
            })
            .collect(),
        wear_services: Vec::new(),
        stock: (0..MAX_WORKSHOP_STOCK).map(|_| good(0)).collect(),
        result: CraftResult::Applied,
        receipt: Some(receipt(3)),
        page: 0,
        more: false,
        history: Vec::new(),
    };
    let message = ServerMsg::Workshop(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));
    // A history page of gear receipts fits too, and carries no offers.
    let mut page = view.clone();
    page.gear_services.clear();
    page.history = (1..=MAX_WORKSHOP_HISTORY as u64).map(receipt).collect();
    let bytes = encode_server(&ServerMsg::Workshop(page.clone())).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    page.gear_services = view.gear_services.clone();
    assert!(encode_server(&ServerMsg::Workshop(page)).is_err());
    // A gear recipe must describe its piece, and weapon and gear services never share a view.
    let mut bare = view.clone();
    bare.recipes[0].gear = None;
    assert!(encode_server(&ServerMsg::Workshop(bare)).is_err());
    let mut both = view;
    both.services = vec![WeaponOffer {
        weapon: WeaponCard {
            instance: [9; 16],
            weapon_id: 1,
            item_id: "bow".into(),
            place: WEAPON_IN_BAG,
            slot: 0,
            upgrade: 0,
            durability: 1,
            max_durability: 1,
            repairs: 0,
            stats: WeaponStats {
                damage: 1,
                range_cm: 1,
                cooldown_ticks: 1,
                reload_ticks: 1,
            },
            bound: false,
            origin: 0,
            maker: String::new(),
            made_unix: 0,
        },
        upgrade: None,
        repair: None,
    }];
    assert!(encode_server(&ServerMsg::Workshop(both)).is_err());
}

#[test]
fn eco05_gear_requests_name_a_revision_and_a_real_slot() {
    let intent = |revision, action| {
        ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::MountGear { revision, action },
        })
    };
    for action in [
        GearAction::Inspect,
        GearAction::Equip {
            mount: u64::MAX,
            item: [0xff; 16],
        },
        GearAction::Unequip {
            mount: 3,
            slot: MAX_GEAR_SLOTS as u8 - 1,
        },
    ] {
        let message = intent(i64::MAX as u64, action);
        let bytes = encode_client(&message).unwrap();
        assert!(bytes.len() <= MAX_CLIENT_FRAME);
        assert_eq!(decode_client(&bytes), Ok(message));
    }
    let item = [1; 16];
    assert!(encode_client(&intent(0, GearAction::Equip { mount: 3, item })).is_err());
    assert!(encode_client(&intent(1, GearAction::Equip { mount: 0, item })).is_err());
    let slot = MAX_GEAR_SLOTS as u8;
    assert!(encode_client(&intent(1, GearAction::Unequip { mount: 3, slot })).is_err());
    assert!(encode_client(&intent(1 << 63, GearAction::Inspect)).is_err());
}

#[test]
fn eco05_row_flags_carry_gear_visuals_beside_the_pvp_state() {
    let saddle = 5u8;
    let armor = 3u8;
    let flags = 0b01 | (saddle << GEAR_SADDLE_SHIFT) | (armor << GEAR_ARMOR_SHIFT);
    assert_eq!(flags & PVP_FLAG_MASK, 0b01, "the PvP bits are untouched");
    assert_eq!((flags >> GEAR_SADDLE_SHIFT) & 7, saddle);
    assert_eq!(flags >> GEAR_ARMOR_SHIFT, armor);
}
