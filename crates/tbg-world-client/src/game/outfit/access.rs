//! ADR-0056 whether the explorer may change pieces now, read from the frame by the authority's
//! own rule (on foot, alive, out of player combat), so the screen never offers a change the
//! authority would refuse. The authority still checks every request.
use crate::game::{GameCatalog, GameFrame};
use tbg_world_core::content::DefinitionKind;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Access {
    #[default]
    Free,
    Mounted,
    Fighting,
    Down,
}

/// The local explorer's access to its outfit this frame.
pub(super) fn access(frame: &GameFrame, game: &GameCatalog) -> Access {
    let Some(me) = frame.entities.iter().find(|entity| entity.local) else {
        return Access::Down;
    };
    if me.hp == 0 {
        return Access::Down;
    }
    let on_foot = game
        .0
        .definition_id(me.content_ref)
        .is_some_and(|id| id.kind == DefinitionKind::Rider);
    if !on_foot {
        return Access::Mounted;
    }
    // Bit 0 of the row's flags is the authority's player-combat mark.
    if me.pvp_flags & 1 != 0 {
        return Access::Fighting;
    }
    Access::Free
}
