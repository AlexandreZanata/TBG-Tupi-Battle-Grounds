//! ADR-0064 wire 1.32 contract (`C007`, `C016`):
//! - `IntentKind::Discovery` (`0x1d`) validates revision bounds (`Inspect` allows 0, `BuyChart`
//!   requires `region_id > 0` and `revision > 0`) and round-trips cleanly.
//! - `ServerMsg::Discovery` (`0xa4`) carries bounded per-region bitsets and chart offers within
//!   `MAX_SERVER_FRAME` and rejects malformed bitset lengths or zero region ids.

use tbg_world_core::{DISCOVERY_CELL_CM, DISCOVERY_RADIUS_CM, MAX_DISCOVERY_REGIONS};
use tbg_world_protocol::*;

#[test]
fn adr0064_discovery_intents_validate_and_round_trip() {
    let intent = |revision, action| {
        ClientMsg::Intent(Intent {
            client_seq: 1,
            region_epoch: 1,
            kind: IntentKind::Discovery { revision, action },
        })
    };
    for msg in [
        intent(0, DiscoveryAction::Inspect),
        intent(
            1,
            DiscoveryAction::BuyChart {
                region_id: 2,
                payment: ChartPayment::Resources,
            },
        ),
        intent(
            i64::MAX as u64,
            DiscoveryAction::BuyChart {
                region_id: 4,
                payment: ChartPayment::Coins,
            },
        ),
    ] {
        let bytes = encode_client(&msg).unwrap();
        assert_eq!(bytes[5], VERSION_MINOR);
        assert!(bytes.len() <= MAX_CLIENT_FRAME);
        assert_eq!(decode_client(&bytes), Ok(msg));
    }
    // Invalid: BuyChart with revision 0 or region_id 0.
    assert!(
        encode_client(&intent(
            0,
            DiscoveryAction::BuyChart {
                region_id: 2,
                payment: ChartPayment::Coins,
            }
        ))
        .is_err()
    );
    assert!(
        encode_client(&intent(
            1,
            DiscoveryAction::BuyChart {
                region_id: 0,
                payment: ChartPayment::Resources,
            }
        ))
        .is_err()
    );
}

#[test]
fn adr0064_discovery_view_round_trips_and_rejects_malformed_bitsets() {
    let view = DiscoveryView {
        epoch: 1,
        revision: 2,
        result: DiscoveryResult::Applied,
        reveal_radius_cm: DISCOVERY_RADIUS_CM as u16,
        cell_size_cm: DISCOVERY_CELL_CM as u16,
        wallet_balance: Some(120),
        regions: vec![
            RegionDiscovery {
                region_id: 1,
                cols: 12,
                rows: 19,
                charted: false,
                visited_bits: vec![0x5a; (12 * 19_usize).div_ceil(8)],
            },
            RegionDiscovery {
                region_id: 2,
                cols: 15,
                rows: 15,
                charted: true,
                visited_bits: vec![0; (15 * 15_usize).div_ceil(8)],
            },
        ],
        offers: vec![
            ChartOffer {
                region_id: 1,
                tc_cost: 25,
                wood_cost: 10,
                fiber_cost: 10,
                owned: false,
            },
            ChartOffer {
                region_id: 2,
                tc_cost: 40,
                wood_cost: 15,
                fiber_cost: 10,
                owned: true,
            },
        ],
    };
    let msg = ServerMsg::Discovery(view.clone());
    let bytes = encode_server(&msg).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME);
    assert_eq!(decode_server(&bytes), Ok(msg));

    // Wrong bitset byte length must be rejected.
    let mut bad_bits = view.clone();
    bad_bits.regions[0].visited_bits.pop();
    assert!(encode_server(&ServerMsg::Discovery(bad_bits)).is_err());

    // Zero region_id or too many regions must be rejected.
    let mut bad_region = view.clone();
    bad_region.regions[0].region_id = 0;
    assert!(encode_server(&ServerMsg::Discovery(bad_region)).is_err());

    let mut too_many = view;
    too_many.offers = (1..=(MAX_DISCOVERY_REGIONS as u16 + 1))
        .map(|id| ChartOffer {
            region_id: id,
            tc_cost: 25,
            wood_cost: 10,
            fiber_cost: 10,
            owned: false,
        })
        .collect();
    assert!(encode_server(&ServerMsg::Discovery(too_many)).is_err());
}
