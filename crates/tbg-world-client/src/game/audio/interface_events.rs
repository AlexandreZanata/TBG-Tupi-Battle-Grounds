//! Interface cues read from state the client already shows: bag, wallet, experience, loot, passage.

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
        && frame
            .passage
            .is_some_and(|notice| notice.phase == TransferPhase::Pending);
    memory.wallet = frame.wallet_balance.or(memory.wallet);
    memory.experience = frame.experience;
    memory.carried = carried.or(memory.carried);
    memory.passage_seq = frame.passage_notice_seq;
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
    Gains {
        experience: gained_xp,
        loot: gained_loot,
    }
}
