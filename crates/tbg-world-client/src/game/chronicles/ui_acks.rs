//! Interface acknowledgements (`ADR-0067` C-O04): the bag, journal, map, mount inspection, controls
//! help, camera toggle, target selection and reload are reported from the real actions, and only
//! while an open quest still waits for that acknowledgement. Otherwise the system does not run.

use bevy::prelude::*;
use tbg_world_protocol::{ChronicleAction, ChronicleUiAction};

use super::{
    catalog::catalog,
    journal::JournalUi,
    outbox::ChronicleOutbox,
    state::{Chronicles, query},
};
use crate::game::{
    GameFrame, camera_mode::CameraMode, hud, hunter_bag::HunterBagState, map::TacticalMap,
    mount_status::MountStatusState, settings::SettingsState, sync::ACTION_RELOAD,
};

/// Which acknowledgements an open quest's shown step still waits for, as a bit set.
#[derive(Resource, Default)]
pub(in crate::game) struct WantedAcks {
    epoch: Option<u32>,
    bits: u16,
}

fn bit(action: ChronicleUiAction) -> u16 {
    1 << (action as u16)
}

/// Recompute the wanted set when the journal changes.
pub(super) fn refresh(journal: Res<Chronicles>, mut wanted: ResMut<WantedAcks>) {
    if wanted.epoch == Some(journal.journal_epoch) {
        return;
    }
    let mut bits = 0;
    for row in &journal.active {
        let Some(quest) = catalog().quest(&row.quest) else {
            continue;
        };
        let step = query::shown_step(quest, Some(row));
        for (s, objective, count) in query::counts(quest, Some(row)) {
            if s != step || objective.kind != "ui_action" || count >= objective.count {
                continue;
            }
            if let Some(action) = ChronicleUiAction::ALL
                .into_iter()
                .find(|a| a.target() == objective.target)
            {
                bits |= bit(action);
            }
        }
    }
    let wanted = &mut *wanted;
    wanted.epoch = Some(journal.journal_epoch);
    wanted.bits = bits;
}

pub(super) fn wanted(wanted: Res<WantedAcks>) -> bool {
    wanted.bits != 0
}

/// The edges seen last frame.
#[derive(Default)]
pub(super) struct Seen {
    bag: bool,
    journal: bool,
    map: bool,
    mount: bool,
    help: bool,
    camera: Option<CameraMode>,
    target: Option<(u64, u64)>,
    reload: bool,
    /// The wanted set these edges were sampled under; a stale sample reports nothing.
    epoch: Option<u32>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn report(
    wanted: Res<WantedAcks>,
    frame: Res<GameFrame>,
    bag: Res<HunterBagState>,
    journal_ui: Res<JournalUi>,
    map: Res<TacticalMap>,
    mount: Res<MountStatusState>,
    help: Res<hud::ControlsHelpOpen>,
    settings: Res<SettingsState>,
    mut outbox: ResMut<ChronicleOutbox>,
    mut seen: Local<Seen>,
) {
    let reload = frame
        .entities
        .iter()
        .find(|e| e.local)
        .is_some_and(|e| e.action == ACTION_RELOAD);
    let camera = settings.camera.mode;
    let edges = [
        (ChronicleUiAction::BagOpened, bag.open && !seen.bag),
        (
            ChronicleUiAction::JournalOpened,
            journal_ui.open && !seen.journal,
        ),
        (ChronicleUiAction::MapOpened, map.open && !seen.map),
        (ChronicleUiAction::MountInspected, mount.open && !seen.mount),
        (ChronicleUiAction::ControlsRead, help.0 && !seen.help),
        (
            ChronicleUiAction::CameraToggled,
            seen.camera.is_some_and(|c| c != camera),
        ),
        (
            ChronicleUiAction::TargetSelected,
            frame.target.is_some() && frame.target != seen.target,
        ),
        (ChronicleUiAction::WeaponReloaded, reload && !seen.reload),
    ];
    let fresh = seen.epoch.is_some() && seen.epoch == wanted.epoch;
    for (action, happened) in edges {
        if fresh && happened && wanted.bits & bit(action) != 0 {
            outbox.push(ChronicleAction::Ui { action });
        }
    }
    *seen = Seen {
        bag: bag.open,
        journal: journal_ui.open,
        map: map.open,
        mount: mount.open,
        help: help.0,
        camera: Some(camera),
        target: frame.target,
        reload,
        epoch: wanted.epoch,
    };
}
