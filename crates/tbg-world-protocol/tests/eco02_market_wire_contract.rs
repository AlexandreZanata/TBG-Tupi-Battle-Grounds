//! ECO02 wire 1.15: a merchant view at its largest fits one server frame, and every trade
//! names its operation revision, price list and a bounded quantity.
use tbg_world_protocol::*;

fn receipt(revision: u64) -> MarketReceipt {
    MarketReceipt {
        revision,
        kind: 2,
        merchant: "m".repeat(63),
        item_id: "i".repeat(63),
        quantity: MAX_TRADE_QUANTITY,
        coins: -9_000,
        unix_seconds: u64::MAX,
    }
}

fn goods() -> Vec<BarterGood> {
    (0..MAX_BARTER_GOODS)
        .map(|_| BarterGood {
            item_id: "g".repeat(63),
            quantity: 99,
        })
        .collect()
}

fn largest_order() -> MarketOrder {
    MarketOrder {
        request: BarterGood {
            item_id: "r".repeat(63),
            quantity: 99,
        },
        reward_coins: u32::MAX,
        rewards: goods().into_iter().take(MAX_ORDER_REWARDS).collect(),
        lots_left: u16::MAX,
        lots_per_cycle: u16::MAX,
        mine: u16::MAX,
        mine_limit: u16::MAX,
        ends_in: u32::MAX,
        owned: u16::MAX,
    }
}

#[test]
fn eco02_largest_market_view_round_trips_within_one_frame() {
    assert!(VERSION_MINOR >= 15, "merchant views exist from 1.15 on");
    let view = MarketView {
        epoch: 1,
        merchant: "resource_trader".into(),
        prices: 1,
        revision: 12,
        wallet: 40,
        wallet_revision: 9,
        treasury: 5_000,
        free_slots: 3,
        offers: (0..MAX_MARKET_OFFERS)
            .map(|_| MarketOffer {
                item_id: "o".repeat(63),
                stock: 9_999,
                maximum: 9_999,
                buy_price: 2,
                sell_price: 0,
                owned: u16::MAX,
                // ECO07 (wire 1.23): the largest view also carries production and orders.
                per_hour: -10_000,
                capacity: 0,
            })
            .collect(),
        barters: (0..MAX_MARKET_BARTERS)
            .map(|_| MarketBarter {
                inputs: goods(),
                outputs: goods(),
            })
            .collect(),
        orders: (0..MAX_MARKET_ORDERS).map(|_| largest_order()).collect(),
        result: MarketResult::Applied,
        receipt: Some(receipt(11)),
        page: 3,
        more: true,
        history: (1..=MAX_MARKET_HISTORY as u64).map(receipt).collect(),
    };
    let message = ServerMsg::Market(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME);
    assert_eq!(decode_server(&bytes), Ok(message));

    let refused = |view: MarketView| encode_server(&ServerMsg::Market(view)).is_err();
    assert!(refused(MarketView {
        offers: vec![MarketOffer {
            stock: 10,
            maximum: 9,
            ..view.offers[0].clone()
        }],
        ..view.clone()
    }));
    assert!(refused(MarketView {
        history: (0..=MAX_MARKET_HISTORY as u64)
            .map(|r| receipt(r + 1))
            .collect(),
        ..view
    }));
}

#[test]
fn eco02_trades_name_their_revision_prices_and_bounded_quantities() {
    let intent = |revision, prices, action| {
        ClientMsg::Intent(Intent {
            client_seq: 4,
            region_epoch: 2,
            kind: IntentKind::Market {
                revision,
                prices,
                action,
            },
        })
    };
    let buy = MarketAction::Buy {
        offer: 3,
        quantity: 4,
        unit_price: 6,
    };
    let message = intent(7, 1, buy);
    assert_eq!(
        decode_client(&encode_client(&message).unwrap()),
        Ok(message)
    );
    // Inspecting needs neither identity; trading needs both.
    assert!(encode_client(&intent(0, 0, MarketAction::Inspect)).is_ok());
    assert!(encode_client(&intent(0, 1, buy)).is_err());
    assert!(encode_client(&intent(7, 0, buy)).is_err());
    for refused in [
        MarketAction::Sell {
            offer: 3,
            quantity: MAX_TRADE_QUANTITY + 1,
            unit_price: 2,
        },
        MarketAction::Buy {
            offer: MAX_MARKET_OFFERS as u8,
            quantity: 1,
            unit_price: 2,
        },
        MarketAction::Buy {
            offer: 0,
            quantity: 1,
            unit_price: 0,
        },
        MarketAction::Barter {
            offer: 0,
            times: MAX_BARTER_TIMES + 1,
        },
    ] {
        assert!(
            encode_client(&intent(7, 1, refused)).is_err(),
            "{refused:?}"
        );
    }
}
