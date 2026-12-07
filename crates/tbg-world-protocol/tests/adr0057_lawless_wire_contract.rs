//! Wire 1.29 contract tests for ADR-0057 Lawless Frontier messages and standing cargo_tier bits.

use tbg_world_protocol::{
    ActiveContract, CLAN_ROLE_LEADER, CLAN_ROLE_OFFICER, CaravanAction, CaravanResult, CaravanView,
    CargoStack, ChatAction, ChatChannel, ChatNotice, ChatStatus, ClanAction, ClanAllianceRow,
    ClanInfo, ClanInviteRow, ClanLogRow, ClanMemberRow, ClanResult, ClanView, ClientMsg,
    EntityLife, EntityRow, HEADER_LEN, Intent, IntentKind, LootBagAction, LootBagDetail,
    LootBagInstance, LootBagMarker, LootBagResult, LootBagsView, LootGood, MAX_CHAT_BYTES,
    PartyAction, PartyInviteRow, PartyMemberRow, PartyResult, PartyView, STANDING_CARGO_SHIFT,
    ServerMsg, Snapshot, TransportOffer, VERSION_MINOR, WireError, WorldEventAction,
    WorldEventKind, WorldEventResult, WorldEventRow, WorldEventsView, decode_client, decode_server,
    encode_client, encode_server,
};

fn round_trip_client(kind: IntentKind) {
    let msg = ClientMsg::Intent(Intent {
        client_seq: 7,
        region_epoch: 3,
        kind,
    });
    let bytes = encode_client(&msg).expect("client message must encode");
    assert_eq!(&bytes[..6], &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR]);
    assert_eq!(decode_client(&bytes).expect("must decode"), msg);
}

fn round_trip_server(msg: ServerMsg, expected_opcode: u8) {
    let bytes = encode_server(&msg).expect("server message must encode");
    assert_eq!(
        &bytes[..HEADER_LEN],
        &[b'T', b'B', b'G', b'O', 1, VERSION_MINOR, expected_opcode, 0]
    );
    assert_eq!(decode_server(&bytes).expect("must decode"), msg);
}

#[test]
fn adr0057_client_intents_round_trip_and_reject_malformed() {
    round_trip_client(IntentKind::WorldEvent {
        action: WorldEventAction::Interact { occurrence_id: 42 },
    });
    round_trip_client(IntentKind::Caravan {
        revision: 4,
        action: CaravanAction::LoadCargo {
            item_id: "hardwood_log".to_owned(),
            qty: 20,
        },
    });
    round_trip_client(IntentKind::Clan {
        revision: 1,
        action: ClanAction::Create {
            name: "Guardiões da Fronteira".to_owned(),
            tag: "GDF".to_owned(),
            emblem: 3,
            description: "Clã focado em caravanas e eventos.".to_owned(),
        },
    });
    round_trip_client(IntentKind::Chat {
        action: ChatAction::Send {
            channel: ChatChannel::Local,
            text: "Alguém viu o Tesouro Ancestral na Bacia?".to_owned(),
        },
    });
    round_trip_client(IntentKind::LootBag {
        action: LootBagAction::TakeAll { loot_id: 99 },
    });
    round_trip_client(IntentKind::Party {
        revision: 2,
        action: PartyAction::Invite {
            target_name: "Explorador 7".to_owned(),
        },
    });

    // Oversized chat message must be rejected at wire boundary.
    let too_long = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Chat {
            action: ChatAction::Send {
                channel: ChatChannel::Local,
                text: "a".repeat(MAX_CHAT_BYTES + 1),
            },
        },
    });
    assert_eq!(encode_client(&too_long), Err(WireError::Malformed));

    // Sending to System channel from client is rejected.
    let forged_sys = ClientMsg::Intent(Intent {
        client_seq: 1,
        region_epoch: 1,
        kind: IntentKind::Chat {
            action: ChatAction::Send {
                channel: ChatChannel::System,
                text: "fake".to_owned(),
            },
        },
    });
    assert_eq!(encode_client(&forged_sys), Err(WireError::Malformed));
}

#[test]
fn adr0057_server_messages_and_standing_cargo_bits_round_trip() {
    round_trip_server(
        ServerMsg::WorldEvents(WorldEventsView {
            epoch: 2,
            result: WorldEventResult::ChannelStarted,
            channeling_occurrence: 12,
            channel_remaining_ms: 4500,
            reward_summary: "150 Tupi Coins + Minério Ancestral".to_owned(),
            events: vec![WorldEventRow {
                occurrence_id: 12,
                kind: WorldEventKind::AncestralTreasure,
                region_id: 4,
                risk_tier: 2,
                x_cm: 1200,
                z_cm: 1400,
                state: 2,
                remaining_stock: 1,
                max_stock: 1,
                ends_in_s: 360,
                channel_s: 6,
                reward_coins: 150,
            }],
        }),
        0x9d,
    );

    round_trip_server(
        ServerMsg::Caravan(CaravanView {
            epoch: 2,
            revision: 5,
            result: CaravanResult::Applied,
            mount_instance: 700,
            mount_family: "ankylosaurus".to_owned(),
            cargo_used: 35,
            cargo_capacity: 60,
            cargo_tier: 2,
            in_combat: false,
            cargo: vec![CargoStack {
                item_id: "iron_ore".to_owned(),
                qty: 35,
                contract_locked: true,
            }],
            active_contract: Some(ActiveContract {
                contract_id: 15,
                origin_merchant: "highland_mine".to_owned(),
                destination_merchant: "frontier_forge".to_owned(),
                destination_region: 1,
                item_id: "iron_ore".to_owned(),
                qty: 35,
                reward_coins: 90,
                expires_in_s: 1200,
                status: 1,
            }),
            offers: vec![TransportOffer {
                offer_index: 0,
                origin_merchant: "forest_sawmill".to_owned(),
                destination_merchant: "resource_market".to_owned(),
                origin_region: 2,
                destination_region: 1,
                risk_tier: 1,
                item_id: "hardwood_log".to_owned(),
                qty: 15,
                reward_coins: 35,
                duration_s: 1200,
            }],
        }),
        0x9e,
    );

    round_trip_server(
        ServerMsg::Clan(ClanView {
            epoch: 2,
            revision: 3,
            result: ClanResult::Ready,
            clan: Some(ClanInfo {
                guild_id: 10,
                name: "Pioneiros".to_owned(),
                tag: "PIO".to_owned(),
                emblem: 2,
                description: "Exploradores das terras altas.".to_owned(),
                self_role: CLAN_ROLE_LEADER,
                members: vec![ClanMemberRow {
                    character_id: 1,
                    name: "Raul".to_owned(),
                    role: CLAN_ROLE_OFFICER,
                    online: true,
                    region_id: 1,
                }],
                alliances: vec![ClanAllianceRow {
                    other_guild_id: 11,
                    other_name: "Caravaneiros".to_owned(),
                    other_tag: "CAR".to_owned(),
                    status: 3,
                }],
                log: vec![ClanLogRow {
                    action: "create".to_owned(),
                    actor: "Raul".to_owned(),
                    detail: "Clã fundado".to_owned(),
                    age_s: 12,
                }],
            }),
            invites: vec![ClanInviteRow {
                guild_id: 14,
                guild_name: "Sentinelas".to_owned(),
                guild_tag: "SNT".to_owned(),
                inviter_name: "Sol".to_owned(),
                expires_in_s: 3600,
            }],
        }),
        0x9f,
    );

    round_trip_server(
        ServerMsg::Chat(ChatNotice {
            epoch: 2,
            status: ChatStatus::Delivered,
            channel: ChatChannel::Clan,
            sender_character_id: 4,
            sender_name: "Tupi".to_owned(),
            clan_tag: "PIO".to_owned(),
            text: "Caravana saindo da Mina!".to_owned(),
        }),
        0xa0,
    );

    round_trip_server(
        ServerMsg::LootBags(LootBagsView {
            epoch: 2,
            bags: vec![LootBagMarker {
                loot_id: 88,
                x_cm: 1450,
                z_cm: -600,
                risk_tier: 2,
                priority_for_self: true,
                open_to_all: false,
                expires_in_s: 290,
                item_count: 42,
            }],
        }),
        0xa1,
    );

    round_trip_server(
        ServerMsg::LootBagDetail(LootBagDetail {
            epoch: 2,
            loot_id: 88,
            result: LootBagResult::Ready,
            risk_tier: 2,
            victim_name: "Bandido".to_owned(),
            priority_s: 12,
            expires_in_s: 280,
            open_to_all: false,
            can_take: true,
            goods: vec![LootGood {
                item_id: "iron_ore".to_owned(),
                qty: 40,
            }],
            instances: vec![LootBagInstance {
                instance_id: 501,
                item_id: "hunting_tunic".to_owned(),
                name: "Túnica de Caça".to_owned(),
                upgrade_level: 0,
                durability: 90,
                max_durability: 100,
            }],
        }),
        0xa2,
    );

    round_trip_server(
        ServerMsg::Party(PartyView {
            epoch: 2,
            result: PartyResult::Ready,
            party_id: 5,
            self_leader: true,
            members: vec![PartyMemberRow {
                character_id: 1,
                name: "Explorador 1".to_owned(),
                leader: true,
                online: true,
                region_id: 4,
                hp_pct: 95,
            }],
            invites: vec![PartyInviteRow {
                party_id: 8,
                inviter_name: "Explorador 9".to_owned(),
                expires_in_s: 120,
            }],
        }),
        0xa3,
    );

    // Standing bits 6..7 carry 2-bit cargo_tier (0..=3) at zero extra snapshot bytes.
    for tier in 0u8..=3 {
        let snap = ServerMsg::Snapshot(Snapshot {
            region_epoch: 1,
            view_seq: 1,
            server_tick: 1,
            last_applied_move_seq: 0,
            last_resolved_client_seq: 0,
            self_attack_ready_tick: 0,
            self_experience: 0,
            self_stamina: 0,
            rows: vec![EntityRow {
                entity_id: 1,
                entity_generation: 1,
                content_ref: 2,
                x_cm: 0,
                z_cm: 0,
                facing: 0,
                hp: 100,
                max_hp: 100,
                life: EntityLife::Live,
                action: 0,
                weapon_id: 0,
                action_seq: 0,
                rider: None,
                pvp_flags: 0,
                appearance: 0,
                level: 1,
                standing: (tier << STANDING_CARGO_SHIFT) | 1,
            }],
        });
        let encoded = encode_server(&snap).expect("cargo_tier standing bits must encode");
        assert_eq!(decode_server(&encoded).expect("must decode"), snap);
    }
}
