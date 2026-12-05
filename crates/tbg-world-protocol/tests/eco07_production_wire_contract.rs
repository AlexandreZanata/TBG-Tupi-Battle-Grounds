//! ECO07 wire 1.23: a supply-order delivery names its operation revision, price list and a
//! bounded lot count, and a market view refuses impossible production or order figures.
use tbg_world_protocol::*;

fn intent(revision: u64, prices: u32, action: MarketAction) -> ClientMsg {
    ClientMsg::Intent(Intent {
        client_seq: 9,
        region_epoch: 3,
        kind: IntentKind::Market {
            revision,
            prices,
            action,
        },
    })
}

fn order() -> MarketOrder {
    MarketOrder {
        request: BarterGood {
            item_id: "hardwood".into(),
            quantity: 4,
        },
        reward_coins: 50,
        rewards: vec![BarterGood {
            item_id: "iron_ore".into(),
            quantity: 2,
        }],
        lots_left: 18,
        lots_per_cycle: 30,
        mine: 2,
        mine_limit: 10,
        ends_in: 3_600,
        owned: 9,
    }
}

fn view() -> MarketView {
    MarketView {
        epoch: 1,
        merchant: "highland_miner".into(),
        prices: 1,
        revision: 3,
        wallet: 120,
        wallet_revision: 4,
        treasury: 4_000,
        free_slots: 6,
        offers: vec![MarketOffer {
            item_id: "iron_ore".into(),
            stock: 140,
            maximum: 400,
            buy_price: 3,
            sell_price: 8,
            owned: 0,
            per_hour: 60,
            capacity: 300,
        }],
        barters: Vec::new(),
        orders: vec![order()],
        result: MarketResult::OrderLimit,
        receipt: None,
        page: 0,
        more: false,
        history: Vec::new(),
    }
}

#[test]
fn eco07_delivery_names_revision_prices_and_bounded_lots() {
    assert!(VERSION_MINOR >= 23, "supply orders exist from 1.23 on");
    let deliver = MarketAction::Deliver { order: 2, lots: 5 };
    let message = intent(7, 1, deliver);
    assert_eq!(
        decode_client(&encode_client(&message).unwrap()),
        Ok(message)
    );
    assert!(encode_client(&intent(0, 1, deliver)).is_err());
    assert!(encode_client(&intent(7, 0, deliver)).is_err());
    for refused in [
        MarketAction::Deliver { order: 0, lots: 0 },
        MarketAction::Deliver {
            order: 0,
            lots: MAX_ORDER_LOTS + 1,
        },
        MarketAction::Deliver {
            order: MAX_MARKET_ORDERS as u8,
            lots: 1,
        },
    ] {
        assert!(
            encode_client(&intent(7, 1, refused)).is_err(),
            "{refused:?}"
        );
    }
}

#[test]
fn eco07_view_round_trips_and_refuses_impossible_figures() {
    let message = ServerMsg::Market(view());
    let bytes = encode_server(&message).unwrap();
    assert_eq!(decode_server(&bytes), Ok(message));

    let refused = |view: MarketView| encode_server(&ServerMsg::Market(view)).is_err();
    let offer = view().offers[0].clone();
    // Production cannot refill past the buying maximum, nor run beyond the catalog bound.
    assert!(refused(MarketView {
        offers: vec![MarketOffer {
            capacity: 401,
            ..offer.clone()
        }],
        ..view()
    }));
    assert!(refused(MarketView {
        offers: vec![MarketOffer {
            per_hour: i16::MIN,
            ..offer
        }],
        ..view()
    }));
    // An order always pays something, never has more left than a cycle holds, and a
    // character never delivered past its own limit.
    for broken in [
        MarketOrder {
            reward_coins: 0,
            rewards: Vec::new(),
            ..order()
        },
        MarketOrder {
            lots_left: 31,
            ..order()
        },
        MarketOrder {
            mine: 11,
            ..order()
        },
    ] {
        assert!(refused(MarketView {
            orders: vec![broken],
            ..view()
        }));
    }
    assert!(refused(MarketView {
        orders: vec![order(); MAX_MARKET_ORDERS + 1],
        ..view()
    }));
}

#[test]
fn eco07_order_receipts_are_kind_four() {
    let receipt = MarketReceipt {
        revision: 5,
        kind: 4,
        merchant: "highland_miner".into(),
        item_id: "hardwood".into(),
        quantity: 3,
        coins: 150,
        unix_seconds: 1_800_000_000,
    };
    let message = ServerMsg::Market(MarketView {
        receipt: Some(receipt.clone()),
        result: MarketResult::Applied,
        ..view()
    });
    assert_eq!(
        decode_server(&encode_server(&message).unwrap()),
        Ok(message)
    );
    assert!(
        encode_server(&ServerMsg::Market(MarketView {
            receipt: Some(MarketReceipt { kind: 5, ..receipt }),
            ..view()
        }))
        .is_err()
    );
}
