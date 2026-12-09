//! Encode and decode client intentions, handshake and heartbeat DTOs.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    MAX_CLIENT_FRAME, WireError,
    codec::{Direction, Reader, Writer, envelope, require_nonzero},
};

pub(crate) const HELLO: u8 = 0x01;
pub(crate) const INTENT: u8 = 0x02;
pub(crate) const RESYNC: u8 = 0x03;
pub(crate) const PONG: u8 = 0x04;

const MOVE: u8 = 0x01;
const ATTACK_TARGET: u8 = 0x02;
const STEER: u8 = 0x03;
/// ADR-0027: climb down from, or onto, the character's mount.
const DISMOUNT: u8 = 0x04;
const MOUNT: u8 = 0x05;
/// ADR-0028: fire the equipped ranged weapon at a target.
const SHOOT_TARGET: u8 = 0x06;
/// ADR-0030: equip one ranged weapon from the Hunter's Bag (0..=MAX_WEAPON_ID).
const SELECT_WEAPON: u8 = 0x07;
/// ADR-0030: swap the active mount at Casa da Montaria by public mount ordinal.
const SELECT_MOUNT: u8 = 0x08;
const AIM: u8 = 0x09;
const VAULT: u8 = 0x0c;
/// ECO02 wire 1.15: a request at the merchant counter the player stands at.
const MARKET: u8 = 0x0d;
/// ECO03 wire 1.16: a request at the workshop counter the player stands at.
const CRAFT: u8 = 0x0e;
/// ECO04: arm the carried weapon instance at a belt position.
const ARM_WEAPON: u8 = 0x0f;
/// ECO05 wire 1.18: inspect, install or remove mount gear at Casa da Montaria.
const MOUNT_GEAR: u8 = 0x10;
/// ECO06 wire 1.19: recover a fallen dinosaur, use a consumable, claim loot, read the board.
const LIFE: u8 = 0x11;
const FARM: u8 = 0x0b;
const SELECT_APPEARANCE: u8 = 0x0a;
/// ADR-0052 wire 1.24: choose an owned individual; trade at the ranch counter.
const SELECT_INDIVIDUAL: u8 = 0x12;
const RANCH: u8 = 0x13;
/// ADR-0055 wire 1.27: browse, unlock or apply per-individual cosmetic mount skins.
const MOUNT_CUSTOMIZE: u8 = 0x14;
/// ADR-0056 wire 1.28: inspect, wear, remove or dye the explorer's equipment.
const OUTFIT: u8 = 0x15;
/// ADR-0057 wire 1.29: Lawless Frontier world events, caravans, clans, chat, loot bags, parties.
const WORLD_EVENT: u8 = 0x16;
const CARAVAN: u8 = 0x17;
const CLAN: u8 = 0x18;
const CHAT: u8 = 0x19;
const LOOT_BAG: u8 = 0x1a;
const PARTY: u8 = 0x1b;
/// ADR-0062 wire 1.30: hold a heading at a running pace.
const SPRINT: u8 = 0x1c;
/// ADR-0064 wire 1.32: inspect discovery grids or buy a region survey chart at Explorer City.
const DISCOVERY: u8 = 0x1d;
/// ADR-0067 wire 1.33: Chronicles of the Frontier quest journal actions.
const CHRONICLES: u8 = 0x1e;
/// ADR-0070 wire 1.34: Ancestral Arena requests (enter, leave, challenge, accept, refuse).
const ARENA: u8 = 0x1f;
/// Largest weapon slot ID admitted on the wire before checking catalog membership.
pub const MAX_WEAPON_ID: u8 = 15;
/// The largest analog steering component (ADR-0024).
const STEER_LIMIT: i8 = 127;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClientMsg {
    Hello(Hello),
    Intent(Intent),
    Resync(Resync),
    Pong { nonce: u64 },
}

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub catalog_digest: [u8; 32],
    pub dev_credential: [u8; 32],
}

impl fmt::Debug for Hello {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hello")
            .field("catalog_digest", &self.catalog_digest)
            .field("dev_credential", &"[redacted]")
            .finish()
    }
}

impl Hello {
    pub fn check_catalog(&self, expected: &[u8; 32]) -> Result<(), WireError> {
        if &self.catalog_digest == expected {
            Ok(())
        } else {
            Err(WireError::CatalogMismatch)
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Intent {
    pub client_seq: u64,
    pub region_epoch: u64,
    pub kind: IntentKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IntentKind {
    Move {
        dir_x: i8,
        dir_z: i8,
    },
    AttackTarget {
        entity_id: u64,
        entity_generation: u64,
    },
    /// Hold any heading; the server moves one full step along the vector.
    Steer {
        dir_x: i8,
        dir_z: i8,
    },
    /// Hold any heading and ask to run it (ADR-0062). The authority decides whether the
    /// body runs: the request carries no speed.
    Sprint {
        dir_x: i8,
        dir_z: i8,
    },
    /// Climb down and walk on foot (ADR-0027).
    Dismount,
    /// Climb onto the character's own parked mount (ADR-0027).
    Mount,
    /// Fire the equipped ranged weapon at a visible target, mounted or on foot (ADR-0028).
    ShootTarget {
        entity_id: u64,
        entity_generation: u64,
    },
    /// Equip a weapon from the Hunter's Bag (ADR-0030).
    Aim {
        target: Option<(u64, u64)>,
    },
    Vault {
        revision: u64,
        action: crate::VaultAction,
    },
    /// ECO02: `revision` identifies the operation; `prices` is the quoted price list.
    Market {
        revision: u64,
        prices: u32,
        action: crate::MarketAction,
    },
    /// ECO03: `revision` identifies the operation; `catalog` is the viewed recipe list.
    Craft {
        revision: u64,
        catalog: u32,
        action: crate::CraftAction,
    },
    Farm {
        farmer: u8,
        operation: u8,
        revision: u64,
    },
    SelectAppearance {
        ordinal: u8,
    },
    SelectWeapon {
        weapon_id: u8,
    },
    /// ECO04: arm the carried weapon instance at belt position `slot` (0 or 1), or hold no
    /// weapon and fight with the dinosaur alone with `UNARMED_SLOT` (1.22, ADR-0049).
    ArmWeapon {
        slot: u8,
    },
    /// Swap dinosaur mount at Casa da Montaria (ADR-0030).
    SelectMount {
        mount_ordinal: u16,
    },
    /// ECO05: `revision` identifies an equip or unequip at the stable.
    MountGear {
        revision: u64,
        action: crate::GearAction,
    },
    /// ECO06: `revision` identifies a recovery, consumption or loot claim.
    Life {
        revision: u64,
        action: crate::LifeAction,
    },
    /// ADR-0052: ride this owned individual at Casa da Montaria.
    SelectIndividual {
        instance_id: u64,
    },
    /// ADR-0052: `revision` identifies a ranch purchase.
    Ranch {
        revision: u64,
        action: crate::RanchAction,
    },
    /// ADR-0055: browse, unlock or apply cosmetic mount body/saddle skins per individual.
    MountCustomize(crate::MountIntent),
    /// ADR-0056: `revision` identifies a wear, removal or dye.
    Outfit {
        revision: u64,
        action: crate::OutfitAction,
    },
    /// ADR-0057: disputable world events inspect/interact/cancel.
    WorldEvent {
        action: crate::WorldEventAction,
    },
    /// ADR-0057: mount caravan cargo and regional transport contracts.
    Caravan {
        revision: u64,
        action: crate::CaravanAction,
    },
    /// ADR-0057: clans, roles, invites, and bilateral alliances.
    Clan {
        revision: u64,
        action: crate::ClanAction,
    },
    /// ADR-0057: Local (AOI), Clan, and Party text chat + block/report.
    Chat {
        action: crate::ChatAction,
    },
    /// ADR-0057: physical PvP death loot bags inspect and take.
    LootBag {
        action: crate::LootBagAction,
    },
    /// ADR-0057: expedition party management.
    Party {
        revision: u64,
        action: crate::PartyAction,
    },
    /// ADR-0064: inspect map discovery or purchase a regional survey chart at Explorer City.
    Discovery {
        revision: u64,
        action: crate::DiscoveryAction,
    },
    /// ADR-0067: accept, track, talk to NPCs about, deliver for or claim a Chronicles quest.
    Chronicles {
        revision: u64,
        action: crate::ChronicleAction,
    },
    /// ADR-0070: enter or leave the arena field, challenge, accept or refuse a bout.
    Arena {
        action: crate::ArenaAction,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Resync {
    pub client_seq: u64,
    pub known_region_epoch: u64,
    pub known_view_seq: u64,
}

pub fn encode_client(message: &ClientMsg) -> Result<Vec<u8>, WireError> {
    message.validate()?;
    let opcode = match message {
        ClientMsg::Hello(_) => HELLO,
        ClientMsg::Intent(_) => INTENT,
        ClientMsg::Resync(_) => RESYNC,
        ClientMsg::Pong { .. } => PONG,
    };
    let mut writer = Writer::new(opcode, MAX_CLIENT_FRAME);
    match message {
        ClientMsg::Hello(hello) => writer.append(hello)?,
        ClientMsg::Intent(intent) => encode_intent(&mut writer, intent)?,
        ClientMsg::Resync(resync) => writer.append(resync)?,
        ClientMsg::Pong { nonce } => writer.append(nonce)?,
    }
    Ok(writer.finish())
}

pub fn decode_client(bytes: &[u8]) -> Result<ClientMsg, WireError> {
    let (opcode, mut reader) = envelope(bytes, Direction::Client)?;
    let message = match opcode {
        HELLO => ClientMsg::Hello(reader.take()?),
        INTENT => ClientMsg::Intent(decode_intent(&mut reader)?),
        RESYNC => ClientMsg::Resync(reader.take()?),
        PONG => ClientMsg::Pong {
            nonce: reader.take()?,
        },
        _ => return Err(WireError::UnknownOpcode),
    };
    reader.finish()?;
    message.validate()?;
    Ok(message)
}

/// Validate the first application frame and its catalog before binding a session.
pub fn decode_hello(bytes: &[u8], expected_catalog: &[u8; 32]) -> Result<Hello, WireError> {
    let ClientMsg::Hello(hello) = decode_client(bytes)? else {
        return Err(WireError::UnexpectedMessage);
    };
    hello.check_catalog(expected_catalog)?;
    Ok(hello)
}

impl ClientMsg {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        match self {
            Self::Hello(_) | Self::Pong { .. } => Ok(()),
            Self::Intent(intent) => intent.validate(),
            Self::Resync(resync) => resync.validate(),
        }
    }
}

impl Intent {
    fn validate(&self) -> Result<(), WireError> {
        if self.client_seq == 0 {
            return Err(WireError::Sequence);
        }
        require_nonzero(&[self.region_epoch])?;
        match &self.kind {
            IntentKind::Vault { revision, action } => action.validate(*revision),
            IntentKind::MountGear { revision, action } => action.validate(*revision),
            IntentKind::Life { revision, action } => action.validate(*revision),
            IntentKind::Ranch { revision, action } => action.validate(*revision),
            IntentKind::SelectIndividual { instance_id } => (*instance_id > 0
                && *instance_id <= i64::MAX as u64)
                .then_some(())
                .ok_or(WireError::InvalidOrdinal),
            IntentKind::Outfit { revision, action } => action.validate(*revision),
            IntentKind::WorldEvent { action } => action.validate(),
            IntentKind::Caravan { revision, action } => action.validate(*revision),
            IntentKind::Clan { revision, action } => action.validate(*revision),
            IntentKind::Chat { action } => action.validate(),
            IntentKind::LootBag { action } => action.validate(),
            IntentKind::Party { revision, action } => action.validate(*revision),
            IntentKind::Discovery { revision, action } => action.validate(*revision),
            IntentKind::Chronicles { revision, action } => action.validate(*revision),
            IntentKind::Arena { action } => action.validate(),
            IntentKind::Market {
                revision,
                prices,
                action,
            } => action.validate(*revision, *prices),
            IntentKind::Craft {
                revision,
                catalog,
                action,
            } => action.validate(*revision, *catalog),
            IntentKind::Move { dir_x, dir_z } => {
                if (-1..=1).contains(dir_x) && (-1..=1).contains(dir_z) {
                    Ok(())
                } else {
                    Err(WireError::InvalidDirection)
                }
            }
            IntentKind::AttackTarget {
                entity_id,
                entity_generation,
            }
            | IntentKind::ShootTarget {
                entity_id,
                entity_generation,
            } => require_nonzero(&[*entity_id, *entity_generation]),
            IntentKind::Steer { dir_x, dir_z } | IntentKind::Sprint { dir_x, dir_z } => {
                let range = -STEER_LIMIT..=STEER_LIMIT;
                if range.contains(dir_x) && range.contains(dir_z) {
                    Ok(())
                } else {
                    Err(WireError::InvalidDirection)
                }
            }
            IntentKind::Dismount | IntentKind::Mount => Ok(()),
            IntentKind::Aim { target } => target.map_or(Ok(()), |(id, generation)| {
                require_nonzero(&[id, generation])
            }),
            IntentKind::Farm {
                farmer,
                operation,
                revision,
            } => ((1..=3).contains(farmer) && *operation <= 2 && *revision <= i64::MAX as u64)
                .then_some(())
                .ok_or(WireError::InvalidOrdinal),
            IntentKind::SelectAppearance { ordinal } => (*ordinal <= 2)
                .then_some(())
                .ok_or(WireError::InvalidOrdinal),
            IntentKind::SelectWeapon { weapon_id } => {
                if *weapon_id <= MAX_WEAPON_ID {
                    Ok(())
                } else {
                    Err(WireError::InvalidOrdinal)
                }
            }
            IntentKind::ArmWeapon { slot } => (usize::from(*slot) < crate::MAX_ARMED_WEAPONS
                || *slot == crate::UNARMED_SLOT)
                .then_some(())
                .ok_or(WireError::InvalidOrdinal),
            IntentKind::SelectMount { mount_ordinal } => {
                if *mount_ordinal > 0 {
                    Ok(())
                } else {
                    Err(WireError::InvalidOrdinal)
                }
            }
            IntentKind::MountCustomize(intent) => intent.validate(),
        }
    }
}

impl Resync {
    fn validate(&self) -> Result<(), WireError> {
        if self.client_seq == 0 {
            return Err(WireError::Sequence);
        }
        // A client cannot know a view sequence without identifying its epoch.
        if self.known_region_epoch == 0 && self.known_view_seq != 0 {
            return Err(WireError::UnestablishedEpoch);
        }
        Ok(())
    }
}

fn encode_intent(writer: &mut Writer, intent: &Intent) -> Result<(), WireError> {
    match &intent.kind {
        IntentKind::Craft {
            revision,
            catalog,
            action,
        } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            CRAFT,
            *revision,
            *catalog,
            *action,
        )),
        IntentKind::Market {
            revision,
            prices,
            action,
        } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            MARKET,
            *revision,
            *prices,
            *action,
        )),
        IntentKind::Vault { revision, action } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            VAULT,
            *revision,
            *action,
        )),
        IntentKind::Aim { target } => {
            writer.append(&(intent.client_seq, intent.region_epoch, AIM, *target))
        }
        IntentKind::Move { dir_x, dir_z } => {
            writer.append(&(intent.client_seq, intent.region_epoch, MOVE, *dir_x, *dir_z))
        }
        IntentKind::Steer { dir_x, dir_z } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            STEER,
            *dir_x,
            *dir_z,
        )),
        IntentKind::Sprint { dir_x, dir_z } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            SPRINT,
            *dir_x,
            *dir_z,
        )),
        IntentKind::AttackTarget {
            entity_id,
            entity_generation,
        } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            ATTACK_TARGET,
            *entity_id,
            *entity_generation,
        )),
        IntentKind::Dismount => writer.append(&(intent.client_seq, intent.region_epoch, DISMOUNT)),
        IntentKind::Mount => writer.append(&(intent.client_seq, intent.region_epoch, MOUNT)),
        IntentKind::ShootTarget {
            entity_id,
            entity_generation,
        } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            SHOOT_TARGET,
            *entity_id,
            *entity_generation,
        )),
        IntentKind::Farm {
            farmer,
            operation,
            revision,
        } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            FARM,
            *farmer,
            *operation,
            *revision,
        )),
        IntentKind::SelectAppearance { ordinal } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            SELECT_APPEARANCE,
            *ordinal,
        )),
        IntentKind::SelectWeapon { weapon_id } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            SELECT_WEAPON,
            *weapon_id,
        )),
        IntentKind::ArmWeapon { slot } => {
            writer.append(&(intent.client_seq, intent.region_epoch, ARM_WEAPON, *slot))
        }
        IntentKind::SelectMount { mount_ordinal } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            SELECT_MOUNT,
            *mount_ordinal,
        )),
        IntentKind::MountGear { revision, action } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            MOUNT_GEAR,
            *revision,
            *action,
        )),
        IntentKind::Life { revision, action } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            LIFE,
            *revision,
            *action,
        )),
        IntentKind::SelectIndividual { instance_id } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            SELECT_INDIVIDUAL,
            *instance_id,
        )),
        IntentKind::Ranch { revision, action } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            RANCH,
            *revision,
            *action,
        )),
        IntentKind::MountCustomize(customize) => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            MOUNT_CUSTOMIZE,
            *customize,
        )),
        IntentKind::Outfit { revision, action } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            OUTFIT,
            *revision,
            *action,
        )),
        IntentKind::WorldEvent { action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, WORLD_EVENT, *action))
        }
        IntentKind::Caravan { revision, action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, CARAVAN, *revision))?;
            action.encode(writer)
        }
        IntentKind::Clan { revision, action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, CLAN, *revision))?;
            action.encode(writer)
        }
        IntentKind::Chat { action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, CHAT))?;
            action.encode(writer)
        }
        IntentKind::LootBag { action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, LOOT_BAG))?;
            action.encode(writer)
        }
        IntentKind::Party { revision, action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, PARTY, *revision))?;
            action.encode(writer)
        }
        IntentKind::Discovery { revision, action } => writer.append(&(
            intent.client_seq,
            intent.region_epoch,
            DISCOVERY,
            *revision,
            *action,
        )),
        IntentKind::Chronicles { revision, action } => {
            writer.append(&(
                intent.client_seq,
                intent.region_epoch,
                CHRONICLES,
                *revision,
            ))?;
            action.encode(writer)
        }
        IntentKind::Arena { action } => {
            writer.append(&(intent.client_seq, intent.region_epoch, ARENA, *action))
        }
    }
}

fn decode_intent(reader: &mut Reader<'_>) -> Result<Intent, WireError> {
    let (client_seq, region_epoch, opcode): (u64, u64, u8) = reader.take()?;
    let kind = match opcode {
        VAULT => {
            let (revision, action) = reader.take()?;
            IntentKind::Vault { revision, action }
        }
        CRAFT => {
            let (revision, catalog, action) = reader.take()?;
            IntentKind::Craft {
                revision,
                catalog,
                action,
            }
        }
        MARKET => {
            let (revision, prices, action) = reader.take()?;
            IntentKind::Market {
                revision,
                prices,
                action,
            }
        }
        MOVE => {
            let (dir_x, dir_z) = reader.take()?;
            IntentKind::Move { dir_x, dir_z }
        }
        ATTACK_TARGET => {
            let (entity_id, entity_generation) = reader.take()?;
            IntentKind::AttackTarget {
                entity_id,
                entity_generation,
            }
        }
        STEER => {
            let (dir_x, dir_z) = reader.take()?;
            IntentKind::Steer { dir_x, dir_z }
        }
        DISMOUNT => IntentKind::Dismount,
        MOUNT => IntentKind::Mount,
        SHOOT_TARGET => {
            let (entity_id, entity_generation) = reader.take()?;
            IntentKind::ShootTarget {
                entity_id,
                entity_generation,
            }
        }
        AIM => IntentKind::Aim {
            target: reader.take()?,
        },
        FARM => {
            let (farmer, operation, revision) = reader.take()?;
            IntentKind::Farm {
                farmer,
                operation,
                revision,
            }
        }
        SELECT_APPEARANCE => IntentKind::SelectAppearance {
            ordinal: reader.take()?,
        },
        SELECT_WEAPON => {
            let weapon_id = reader.take()?;
            IntentKind::SelectWeapon { weapon_id }
        }
        ARM_WEAPON => IntentKind::ArmWeapon {
            slot: reader.take()?,
        },
        SELECT_MOUNT => {
            let mount_ordinal = reader.take()?;
            IntentKind::SelectMount { mount_ordinal }
        }
        MOUNT_GEAR => {
            let (revision, action) = reader.take()?;
            IntentKind::MountGear { revision, action }
        }
        LIFE => {
            let (revision, action) = reader.take()?;
            IntentKind::Life { revision, action }
        }
        SELECT_INDIVIDUAL => IntentKind::SelectIndividual {
            instance_id: reader.take()?,
        },
        RANCH => {
            let (revision, action) = reader.take()?;
            IntentKind::Ranch { revision, action }
        }
        MOUNT_CUSTOMIZE => IntentKind::MountCustomize(reader.take()?),
        OUTFIT => {
            let (revision, action) = reader.take()?;
            IntentKind::Outfit { revision, action }
        }
        WORLD_EVENT => IntentKind::WorldEvent {
            action: reader.take()?,
        },
        CARAVAN => {
            let revision = reader.take()?;
            let action = crate::CaravanAction::decode(reader)?;
            IntentKind::Caravan { revision, action }
        }
        CLAN => {
            let revision = reader.take()?;
            let action = crate::ClanAction::decode(reader)?;
            IntentKind::Clan { revision, action }
        }
        CHAT => IntentKind::Chat {
            action: crate::ChatAction::decode(reader)?,
        },
        LOOT_BAG => IntentKind::LootBag {
            action: crate::LootBagAction::decode(reader)?,
        },
        PARTY => {
            let revision = reader.take()?;
            let action = crate::PartyAction::decode(reader)?;
            IntentKind::Party { revision, action }
        }
        SPRINT => {
            let (dir_x, dir_z) = reader.take()?;
            IntentKind::Sprint { dir_x, dir_z }
        }
        DISCOVERY => {
            let (revision, action) = reader.take()?;
            IntentKind::Discovery { revision, action }
        }
        CHRONICLES => {
            let revision = reader.take()?;
            let action = crate::ChronicleAction::decode(reader)?;
            IntentKind::Chronicles { revision, action }
        }
        ARENA => IntentKind::Arena {
            action: reader.take()?,
        },
        _ => return Err(WireError::UnknownOpcode),
    };
    Ok(Intent {
        client_seq,
        region_epoch,
        kind,
    })
}
