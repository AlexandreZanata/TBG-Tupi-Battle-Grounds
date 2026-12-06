//! ECO03 wire 1.16: the largest workshop view fits one server frame, a craft names its
//! operation revision, recipe list and a bounded batch, and receipts stay readable anywhere.
use tbg_world_protocol::*;

fn good(quantity: u16) -> CraftGood {
    CraftGood {
        item_id: "g".repeat(63),
        quantity,
    }
}

fn receipt(revision: u64) -> CraftReceipt {
    CraftReceipt {
        revision,
        station: "s".repeat(63),
        batch: MAX_CRAFT_BATCH,
        output: good(100),
        consumed: (0..MAX_WORKSHOP_INPUTS).map(|_| good(150)).collect(),
        coins: 9_000,
        unix_seconds: u64::MAX,
        operation: CRAFT_OPERATION,
        weapon: None,
        gear: None,
        wear: None,
    }
}

#[test]
fn eco03_largest_workshop_view_round_trips_within_one_frame() {
    assert!(VERSION_MINOR >= 16, "workshop views exist from 1.16 on");
    let view = CraftView {
        epoch: 1,
        station: "capital_forge".into(),
        catalog: 7,
        revision: 4,
        wallet: 12,
        wallet_revision: 3,
        free_slots: 9,
        max_batch: 20,
        max_upgrade: 0,
        services: Vec::new(),
        recipes: (0..MAX_WORKSHOP_RECIPES)
            .map(|_| CraftRecipe {
                category: 1,
                status: 0,
                output: good(2),
                cost: 0,
                inputs: (0..MAX_WORKSHOP_INPUTS).map(|_| good(3)).collect(),
                stats: None,
                max_durability: 0,
                gear: None,
                wear: None,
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

    // Away from a station the view carries receipts only, never another station's recipes.
    let away = CraftView {
        station: String::new(),
        recipes: Vec::new(),
        ..view.clone()
    };
    assert!(encode_server(&ServerMsg::Workshop(away)).is_ok());
    let mismatched = CraftView {
        station: String::new(),
        ..view
    };
    assert!(encode_server(&ServerMsg::Workshop(mismatched)).is_err());
}

#[test]
fn eco03_crafts_name_their_revision_catalog_and_bounded_batch() {
    let intent = |revision, catalog, action| {
        ClientMsg::Intent(Intent {
            client_seq: 5,
            region_epoch: 3,
            kind: IntentKind::Craft {
                revision,
                catalog,
                action,
            },
        })
    };
    let craft = CraftAction::Craft {
        recipe: 3,
        batch: 5,
    };
    let message = intent(2, 7, craft);
    assert_eq!(
        decode_client(&encode_client(&message).unwrap()),
        Ok(message)
    );
    assert!(encode_client(&intent(0, 0, CraftAction::Inspect)).is_ok());
    assert!(encode_client(&intent(0, 0, CraftAction::Receipt { revision: 9 })).is_ok());
    assert!(encode_client(&intent(0, 7, craft)).is_err());
    assert!(encode_client(&intent(2, 0, craft)).is_err());
    for refused in [
        CraftAction::Craft {
            recipe: 0,
            batch: 0,
        },
        CraftAction::Craft {
            recipe: 0,
            batch: MAX_CRAFT_BATCH + 1,
        },
        CraftAction::Craft {
            recipe: MAX_WORKSHOP_RECIPES as u8,
            batch: 1,
        },
        CraftAction::Receipt { revision: 0 },
    ] {
        assert!(
            encode_client(&intent(2, 7, refused)).is_err(),
            "{refused:?}"
        );
    }
}
