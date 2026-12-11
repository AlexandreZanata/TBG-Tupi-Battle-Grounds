//! ADR-0052 wire 1.24: an owned individual is chosen by its MountInstanceId; a ranch purchase
//! names its revision, the individual, the quoted price and a payment mode; the public board
//! and the private view refuse impossible stock and receipts.
use tbg_world_protocol::*;

fn intent(kind: IntentKind) -> ClientMsg {
    ClientMsg::Intent(Intent {
        client_seq: 9,
        region_epoch: 3,
        kind,
    })
}

fn offer(instance: u64) -> RanchOffer {
    RanchOffer {
        instance,
        family: 1,
        coat: "carnotaurus-crimson".into(),
        slot: "carnotaurus-1".into(),
        level: 2,
        genes: [71, 44, 90, 12],
        quality_bps: 5_425,
        rarity: 0,
        max_hp: 151,
        damage: 9,
        defense: 4,
        step_cm: 14,
        price: 605,
        units: 21,
        mixed_units: 10,
        mixed_coins: 305,
        listed_unix: 1_796_515_200,
    }
}

fn board() -> RanchBoard {
    RanchBoard {
        revision: 7,
        ranch: "grand_ranch".into(),
        bundle: vec![
            BarterGood {
                item_id: "wood".into(),
                quantity: 4,
            },
            BarterGood {
                item_id: "capybara_pelt".into(),
                quantity: 4,
            },
        ],
        unit_value: 30,
        families: vec![
            RanchFamily {
                key: "raptor".into(),
                base_price: 300,
                open: true,
                capacity: 6,
                restock_in_s: 900,
                saddle_included: false,
            },
            RanchFamily {
                key: "carnotaurus".into(),
                base_price: 550,
                open: true,
                capacity: 4,
                restock_in_s: 0,
                saddle_included: false,
            },
        ],
        offers: vec![offer(41), offer(57)],
    }
}

fn view() -> RanchView {
    RanchView {
        epoch: 2,
        revision: 4,
        result: RanchResult::Applied,
        wallet: 95,
        wallet_revision: 12,
        owned: vec![60, 3],
        roster: 2,
        roster_capacity: 16,
        receipt: Some(RanchReceipt {
            revision: 3,
            instance: 41,
            coat: "carnotaurus-crimson".into(),
            payment: RanchPayment::Mixed,
            price: 605,
            coins: 305,
            units: 10,
            unix_seconds: 1_796_515_260,
        }),
    }
}

fn roundtrip(message: ServerMsg) -> ServerMsg {
    decode_server(&encode_server(&message).unwrap()).unwrap()
}

#[test]
fn adr0052_selection_and_purchase_name_an_individual_revision_and_quote() {
    assert!(VERSION_MINOR >= 24, "ranch commerce exists from 1.24 on");
    for kind in [
        IntentKind::SelectIndividual { instance_id: 41 },
        IntentKind::Ranch {
            revision: 0,
            action: RanchAction::Inspect,
        },
        IntentKind::Ranch {
            revision: 4,
            action: RanchAction::Buy {
                instance: 41,
                price: 605,
                payment: RanchPayment::Materials,
            },
        },
    ] {
        let message = intent(kind);
        assert_eq!(
            decode_client(&encode_client(&message).unwrap()).unwrap(),
            message
        );
    }
    for kind in [
        IntentKind::SelectIndividual { instance_id: 0 },
        IntentKind::Ranch {
            revision: 0,
            action: RanchAction::Buy {
                instance: 41,
                price: 605,
                payment: RanchPayment::Coins,
            },
        },
        IntentKind::Ranch {
            revision: 4,
            action: RanchAction::Buy {
                instance: 41,
                price: 0,
                payment: RanchPayment::Coins,
            },
        },
    ] {
        assert!(encode_client(&intent(kind)).is_err());
    }
}

#[test]
fn adr0052_board_and_view_round_trip_and_refuse_impossible_stock() {
    assert_eq!(
        roundtrip(ServerMsg::RanchBoard(board())),
        ServerMsg::RanchBoard(board())
    );
    assert_eq!(
        roundtrip(ServerMsg::Ranch(view())),
        ServerMsg::Ranch(view())
    );

    let mut unordered = board();
    unordered.offers.reverse();
    let mut genes = board();
    genes.offers[0].genes[2] = 101;
    let mut family = board();
    family.offers[0].family = 2;
    let mut mixed = board();
    mixed.offers[0].mixed_units = 22;
    let mut crowded = board();
    crowded.offers = (1..=25).map(offer).collect();
    for bad in [unordered, genes, family, mixed, crowded] {
        assert!(encode_server(&ServerMsg::RanchBoard(bad)).is_err());
    }
    let mut overpaid = view();
    if let Some(receipt) = overpaid.receipt.as_mut() {
        receipt.coins = 700;
    }
    assert!(encode_server(&ServerMsg::Ranch(overpaid)).is_err());
}

#[test]
fn c007_i01_full_capital_ranch_board_uses_the_server_frame_limit() {
    let mut stocked = board();
    stocked.families.clear();
    stocked.offers.clear();
    stocked.bundle.push(BarterGood {
        item_id: "animal_bone".into(),
        quantity: 2,
    });
    // The authored Capital ranch can fill seven families up to 24 offers,
    // with the remaining stock waiting in the paddock after the exhibits fill.
    for (index, (family, coat, capacity, exhibits, base_price)) in [
        ("raptor", "starter-mount", 6, 3, 300),
        ("carnotaurus", "carnotaurus-crimson", 4, 2, 550),
        ("ankylosaurus", "ankylosaurus-moss", 4, 2, 650),
        ("parasaurolophus", "parasaurolophus", 3, 2, 300),
        ("triceratops", "triceratops", 3, 2, 300),
        ("tyrannosaurus", "tyrannosaurus-forest", 2, 2, 1500),
        ("brontosaurus", "brontosaurus-fern", 2, 2, 1800),
    ]
    .into_iter()
    .enumerate()
    {
        stocked.families.push(RanchFamily {
            key: family.into(),
            base_price,
            open: true,
            capacity,
            restock_in_s: 0,
            saddle_included: false,
        });
        for number in 1..=capacity {
            let mut animal = offer(1_000 + stocked.offers.len() as u64);
            animal.family = index as u8;
            animal.coat = coat.into();
            animal.slot = if number <= exhibits {
                format!("{family}-{number}")
            } else {
                String::new()
            };
            animal.price = base_price + base_price / 10;
            animal.units = animal.price.div_ceil(stocked.unit_value) as u16;
            animal.mixed_units = animal.units / 2;
            animal.mixed_coins = animal.price - u32::from(animal.mixed_units) * stocked.unit_value;
            stocked.offers.push(animal);
        }
    }
    assert_eq!(stocked.offers.len(), MAX_RANCH_OFFERS);
    let message = ServerMsg::RanchBoard(stocked);
    let mut bytes = encode_server(&message).unwrap();
    assert!(bytes.len() > MAX_CONTROL_FRAME);
    assert_eq!(decode_server(&bytes), Ok(message));

    bytes.resize(MAX_SERVER_FRAME + 1, 0);
    assert_eq!(decode_server(&bytes), Err(WireError::Oversized));
}
