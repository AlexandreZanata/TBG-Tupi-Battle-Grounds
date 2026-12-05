//! ADR-0048 wire 1.21: the explorer's equipment travels as a private outfit view and request,
//! the public attire of an entity as a bounded notice outside snapshots, and the outfitter's
//! wear recipes and offers inside the workshop view. Every largest message fits its frame.

mod fixtures;

use tbg_world_protocol::{
    AttireNotice, AttirePiece, ClientMsg, CraftGood, CraftRecipe, CraftResult, CraftView,
    HEADER_LEN, Intent, IntentKind, MAX_CONTROL_FRAME, MAX_SERVER_FRAME, MAX_WEAR_CARDS,
    MAX_WEAR_OFFERS, MAX_WEAR_SLOTS, MAX_WORKSHOP_INPUTS, MAX_WORKSHOP_RECIPES, MAX_WORKSHOP_STOCK,
    OutfitAction, OutfitResult, OutfitView, ServerMsg, ServiceQuote, VERSION_MINOR, WEAR_IN_BAG,
    WEAR_WORN, WearCard, WearMods, WearOffer, WireError, decode_client, decode_server,
    encode_client, encode_server,
};

fn fixture(name: &str) -> Vec<u8> {
    fixtures::section(include_str!("fixtures/v1_21.hex"), name)
}

fn attire(id: u64, generation: u64, revision: u32, pieces: Vec<AttirePiece>) -> ServerMsg {
    ServerMsg::Attire(AttireNotice {
        entity_id: id,
        entity_generation: generation,
        revision,
        pieces,
    })
}

fn piece(slot: u8, visual: u16, dye: u8) -> AttirePiece {
    AttirePiece {
        slot,
        visual,
        dye,
        pattern: 0,
    }
}

fn mods() -> WearMods {
    WearMods {
        hp: i16::MAX,
        defense: i16::MAX,
        speed_bps: i16::MIN,
        bag: 12,
    }
}

fn card(n: u8, place: u8) -> WearCard {
    WearCard {
        instance: [n; 16],
        item_id: "i".repeat(63),
        slot: n % MAX_WEAR_SLOTS as u8,
        place,
        upgrade: 15,
        durability: u16::MAX,
        max_durability: u16::MAX,
        repairs: u32::MAX,
        mods: mods(),
        dye: 63,
        bound: true,
        origin: 3,
        maker: "m".repeat(32),
        made_unix: u64::MAX,
    }
}

fn good(quantity: u16) -> CraftGood {
    CraftGood {
        item_id: "g".repeat(63),
        quantity,
    }
}

fn quote() -> ServiceQuote {
    ServiceQuote {
        inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(u16::MAX)).collect(),
        cost: 1_000_000,
        result: u16::MAX,
    }
}

#[test]
fn adr0048_outfit_request_and_attire_match_exact_fixtures() {
    assert!(VERSION_MINOR >= 21, "the outfit exists from 1.21 on");
    let wear = ClientMsg::Intent(Intent {
        client_seq: 7,
        region_epoch: 3,
        kind: IntentKind::Outfit {
            revision: 5,
            action: OutfitAction::Wear {
                item: [0xab; 16],
                slot: 11,
            },
        },
    });
    assert_eq!(encode_client(&wear), Ok(fixture("outfit_wear")));
    assert_eq!(decode_client(&fixture("outfit_wear")), Ok(wear));
    let samples = [
        ("attire_notice_empty", attire(1, 1, 1, Vec::new())),
        (
            "attire_notice_max",
            attire(
                u64::MAX,
                u64::MAX,
                u32::MAX,
                (0..MAX_WEAR_SLOTS as u8)
                    .map(|slot| piece(slot, u16::MAX, 63))
                    .collect(),
            ),
        ),
    ];
    for (name, message) in samples {
        let bytes = fixture(name);
        assert!(bytes.len() <= MAX_CONTROL_FRAME);
        assert_eq!(
            &bytes[..HEADER_LEN],
            &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, 0x95, 0]
        );
        assert_eq!(encode_server(&message), Ok(bytes.clone()), "{name}");
        assert_eq!(decode_server(&bytes), Ok(message), "{name}");
    }
}

#[test]
fn adr0048_malformed_outfit_messages_are_refused() {
    let wrong = |pieces| encode_server(&attire(1, 1, 1, pieces)).is_err();
    assert!(
        wrong(vec![piece(0, 1, 0), piece(0, 2, 0)]),
        "one piece per slot"
    );
    assert!(wrong(vec![piece(14, 1, 0)]), "fourteen slots");
    assert!(wrong(vec![piece(0, 0, 0)]), "only visible pieces travel");
    assert!(wrong(vec![piece(0, 1, 64)]), "the dye table ends at 63");
    let mut patterned = piece(0, 1, 0);
    patterned.pattern = 1;
    assert!(wrong(vec![patterned]), "the pattern byte is reserved");
    assert!(encode_server(&attire(1, 1, 0, Vec::new())).is_err());

    let intent = |action| {
        encode_client(&ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::Outfit {
                revision: 1,
                action,
            },
        }))
    };
    assert!(intent(OutfitAction::Remove { slot: 14 }).is_err());
    assert!(intent(OutfitAction::Dye { slot: 0, dye: 64 }).is_err());
    let mut bytes = intent(OutfitAction::Remove { slot: 13 }).unwrap();
    *bytes.last_mut().unwrap() = 14;
    assert_eq!(decode_client(&bytes), Err(WireError::InvalidEconomy));
}

#[test]
fn adr0048_largest_outfit_and_outfitter_views_fit_one_frame() {
    let view = OutfitView {
        epoch: 1,
        revision: i64::MAX as u64,
        result: OutfitResult::Applied,
        worn: (0..MAX_WEAR_SLOTS as u8)
            .map(|n| card(n, WEAR_WORN))
            .collect(),
        bag: (0..MAX_WEAR_CARDS as u8)
            .map(|n| card(n + 100, WEAR_IN_BAG))
            .collect(),
        totals: mods(),
        base_hp: 120,
        base_step_cm: 11,
        step_cm: 9,
        capacity: 72,
    };
    let message = ServerMsg::Outfit(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));
    let mut twice = view.clone();
    twice.worn[1].slot = twice.worn[0].slot;
    assert!(
        encode_server(&ServerMsg::Outfit(twice)).is_err(),
        "one slot each"
    );
    let mut misplaced = view;
    misplaced.bag[0].place = WEAR_WORN;
    assert!(encode_server(&ServerMsg::Outfit(misplaced)).is_err());

    let workshop = CraftView {
        epoch: 1,
        station: "capital_outfitter".into(),
        catalog: 18,
        revision: 4,
        wallet: 12,
        wallet_revision: 3,
        free_slots: 9,
        max_batch: 1,
        max_upgrade: 15,
        recipes: (0..MAX_WORKSHOP_RECIPES)
            .map(|_| CraftRecipe {
                category: 7,
                status: 1,
                output: good(1),
                cost: u32::MAX,
                inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(3)).collect(),
                stats: None,
                max_durability: u16::MAX,
                gear: None,
                wear: Some(mods()),
            })
            .collect(),
        services: Vec::new(),
        gear_services: Vec::new(),
        wear_services: (0..MAX_WEAR_OFFERS as u8)
            .map(|n| WearOffer {
                card: card(n, WEAR_WORN),
                upgrade: Some(quote()),
                upgraded: Some(mods()),
                repair: Some(quote()),
            })
            .collect(),
        stock: (0..MAX_WORKSHOP_STOCK).map(|_| good(0)).collect(),
        result: CraftResult::Applied,
        receipt: None,
        page: 0,
        more: false,
        history: Vec::new(),
    };
    let message = ServerMsg::Workshop(workshop.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME, "{} bytes", bytes.len());
    assert_eq!(decode_server(&bytes), Ok(message));
    // A wear recipe names its piece; no other category does.
    let mut bare = workshop;
    bare.recipes[0].wear = None;
    assert!(encode_server(&ServerMsg::Workshop(bare)).is_err());
}

/// Print the fixture sections this test pins (run with `--ignored --nocapture`).
#[test]
#[ignore = "prints fixture bytes"]
fn print_fixtures() {
    let hex = |bytes: Vec<u8>| {
        bytes
            .chunks(16)
            .map(|c| {
                c.iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let wear = ClientMsg::Intent(Intent {
        client_seq: 7,
        region_epoch: 3,
        kind: IntentKind::Outfit {
            revision: 5,
            action: OutfitAction::Wear {
                item: [0xab; 16],
                slot: 11,
            },
        },
    });
    println!("[outfit_wear]\n{}\n", hex(encode_client(&wear).unwrap()));
    println!(
        "[attire_notice_empty]\n{}\n",
        hex(encode_server(&attire(1, 1, 1, Vec::new())).unwrap())
    );
    let max = attire(
        u64::MAX,
        u64::MAX,
        u32::MAX,
        (0..MAX_WEAR_SLOTS as u8)
            .map(|slot| piece(slot, u16::MAX, 63))
            .collect(),
    );
    println!("[attire_notice_max]\n{}", hex(encode_server(&max).unwrap()));
}
