//! Interface cues read from state the client already shows: bag, wallet, experience, loot,
//! passage and confirmed crafts.

use tbg_world_protocol::TransferPhase;

use super::emit::Emitter;
use crate::game::{ClientStatus, GameFrame, hunter_bag::HunterBagState};

/// The last values heard. A value is primed silently when a session becomes active, so a login
/// or reconnect never plays the reward for progress earned earlier.
#[derive(Default)]
pub(super) struct InterfaceMemory {
    primed: bool,
    bag_open: Option<bool>,
    wallet: Option<u64>,
    experience: u32,
    carried: Option<u32>,
    passage_seq: u64,
    /// ECO03: the last workshop receipt heard; a craft sounds only once its receipt arrives.
    craft: Option<u64>,
}

/// What the character may remark on after this frame's interface cues.
#[derive(Clone, Copy, Default)]
pub(super) struct Gains {
    pub experience: bool,
    pub loot: bool,
}

/// Play the interface cues of this frame and report what was gained.
pub(super) fn scan(
    frame: &GameFrame,
    catalog: &crate::game::GameCatalog,
    bag: Option<&HunterBagState>,
    memory: &mut InterfaceMemory,
    emitter: &mut Emitter<'_, '_>,
) -> Gains {
    let bag_open = bag.map(|bag| bag.open);
    if let (Some(was), Some(open)) = (memory.bag_open, bag_open)
        && was != open
    {
        emitter.interface(if open { "bag_open" } else { "bag_close" });
    }
    memory.bag_open = bag_open;

    let carried = frame.inventory.as_ref().map(|inventory| {
        inventory
            .stacks
            .iter()
            .map(|stack| u32::from(stack.quantity))
            .sum::<u32>()
    });
    if frame.status != ClientStatus::Active {
        memory.primed = false;
        return Gains::default();
    }
    let primed = std::mem::replace(&mut memory.primed, true);
    let gained_coin = matches!((memory.wallet, frame.wallet_balance), (Some(a), Some(b)) if b > a);
    let gained_xp = frame.experience > memory.experience;
    let gained_loot = matches!((memory.carried, carried), (Some(a), Some(b)) if b > a);
    let passage = frame.passage_notice_seq != memory.passage_seq
        && frame.passage.is_some_and(|notice| {
            notice.phase == TransferPhase::Pending
                && tbg_world_core::RegionId::new(notice.destination_region_id).is_some_and(|to| {
                    crate::game::transit::is_portal(&catalog.0, frame.region_id, to)
                })
        });
    memory.wallet = frame.wallet_balance.or(memory.wallet);
    memory.experience = frame.experience;
    memory.carried = carried.or(memory.carried);
    memory.passage_seq = frame.passage_notice_seq;
    let applied = frame.workshop.as_ref().and_then(|view| {
        (view.result == tbg_world_protocol::CraftResult::Applied)
            .then(|| view.receipt.as_ref().map(|r| (r.revision, r.operation)))
            .flatten()
    });
    let receipt = applied.map(|(revision, _)| revision);
    let crafted = receipt.is_some() && receipt != memory.craft;
    memory.craft = receipt.or(memory.craft);
    // ECO04: an upgrade rings the discreet level-up cue; crafts and repairs strike the anvil.
    let upgraded =
        crafted && applied.is_some_and(|(_, op)| op == tbg_world_protocol::UPGRADE_OPERATION);
    if !primed {
        return Gains::default();
    }
    if gained_loot {
        emitter.interface("loot");
    }
    if gained_coin {
        emitter.interface("coin");
    }
    if gained_xp {
        emitter.interface("xp");
    }
    if passage {
        emitter.interface("portal");
    }
    if upgraded {
        emitter.interface("xp");
    } else if crafted {
        emitter.interface("craft");
    }
    Gains {
        experience: gained_xp,
        loot: gained_loot,
    }
}
