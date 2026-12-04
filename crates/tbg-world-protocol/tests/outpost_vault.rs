//! Wire 1.13 bounds both vault inventories before allocation and rejects impossible carriage.
use tbg_world_protocol::*;
fn slots(n: u16) -> Vec<VaultSlot> {
    (0..n)
        .map(|slot| VaultSlot {
            slot,
            item_id: "x".repeat(63),
            quantity: u16::MAX,
        })
        .collect()
}
#[test]
fn private_vault_round_trips_at_full_capacity_and_rejects_a_third_carried_weapon() {
    let mut view = VaultView {
        epoch: 1,
        revision: 7,
        carried_count: 2,
        carried_weapons: 3,
        stored_weapons: 60,
        wallet: 3,
        wallet_revision: 9,
        stored_coins: 20,
        bag: slots(MAX_BAG_SLOTS),
        storage: slots(MAX_VAULT_SLOTS),
        result: VaultResult::Ready,
        weapons: Vec::new(),
    };
    let message = ServerMsg::Vault(view.clone());
    let bytes = encode_server(&message).unwrap();
    assert!(bytes.len() <= MAX_SERVER_FRAME);
    assert_eq!(decode_server(&bytes), Ok(message));
    view.carried_weapons = 7;
    assert_eq!(
        encode_server(&ServerMsg::Vault(view)),
        Err(WireError::InvalidEconomy)
    );
}
#[test]
fn mutations_require_a_revision_and_bounded_values() {
    let encode = |revision, action| {
        encode_client(&ClientMsg::Intent(Intent {
            client_seq: 2,
            region_epoch: 1,
            kind: IntentKind::Vault { revision, action },
        }))
    };
    assert!(encode(0, VaultAction::Inspect).is_ok());
    assert!(encode(0, VaultAction::DepositWeapon(1)).is_err());
    assert!(encode(1, VaultAction::WithdrawItem(MAX_VAULT_SLOTS)).is_err());
    assert!(encode(1, VaultAction::DepositCoins(0)).is_err());
    assert!(encode(1, VaultAction::WithdrawCoins(u64::MAX)).is_err());
    for action in [
        VaultAction::DepositWeapon(1),
        VaultAction::WithdrawWeapon(5),
        VaultAction::DepositItem(3),
        VaultAction::WithdrawItem(179),
        VaultAction::DepositCoins(4),
        VaultAction::WithdrawCoins(4),
    ] {
        let bytes = encode(7, action).unwrap();
        assert_eq!(
            decode_client(&bytes),
            Ok(ClientMsg::Intent(Intent {
                client_seq: 2,
                region_epoch: 1,
                kind: IntentKind::Vault {
                    revision: 7,
                    action
                }
            }))
        );
    }
}
