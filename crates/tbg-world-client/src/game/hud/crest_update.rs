//! Runtime updates for the top-left crest, TP-1/FP-3 adaptation, controls drawer, and alerts.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{RegionId, content::DefinitionKind};
use tbg_world_protocol::{EntityLife, ResultCode, RewardPhase, TransferPhase};

use super::ControlsHelpOpen;
use super::crest::{ControlsDrawer, CrestNodes, CrestPart, HelpToggleButton};
use super::theme::status_label;
use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};
use crate::frontier_ui::{HEALTH, MOUNT_HEALTH};
use crate::game::{ClientStatus, GameCatalog, GameFrame, camera_mode::Look, i18n};

/// Adapt the top-left HUD compactly between Third-Person (TP-1) and First-Person (FP-3)
/// strictly on perspective transitions (rules F2/F3).
pub(in crate::game) fn sync_perspective(
    look: Res<Look>,
    mut last_first: Local<Option<bool>>,
    mut parts: Query<(&CrestPart, &mut Node)>,
) {
    let first_person = look.first;
    if *last_first == Some(first_person) {
        return;
    }
    *last_first = Some(first_person);

    let root_w = if first_person { 304. } else { 346. };
    let portrait = if first_person { 48. } else { 60. };
    for (part, mut node) in &mut parts {
        match part {
            CrestPart::Root => {
                node.width = px(root_w);
                node.row_gap = px(if first_person { 4. } else { 6. });
            }
            CrestPart::HeaderBar => {
                node.padding = UiRect::axes(
                    px(if first_person { 7. } else { 9. }),
                    px(if first_person { 3. } else { 4. }),
                );
            }
            CrestPart::BrandCluster => {
                node.display = if first_person {
                    Display::None
                } else {
                    Display::Flex
                };
            }
            CrestPart::MountCard => {
                node.column_gap = px(if first_person { 8. } else { 10. });
                node.padding = UiRect::axes(
                    px(if first_person { 8. } else { 9. }),
                    px(if first_person { 5. } else { 7. }),
                );
            }
            CrestPart::MountPortrait => {
                node.width = px(portrait);
                node.height = px(portrait);
            }
            CrestPart::ExplorerPortrait => {
                node.display = if first_person {
                    Display::None
                } else {
                    Display::Flex
                };
            }
            CrestPart::ProgressTrack => {
                node.height = px(if first_person { 13. } else { 15. });
            }
        }
    }
}

/// Toggle the collapsible `[H]` controls reference card via button or `H` key.
pub(in crate::game) fn toggle_help(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut open: ResMut<ControlsHelpOpen>,
    buttons: Query<&RelativeCursorPosition, With<HelpToggleButton>>,
    mut drawer: Single<&mut Node, With<ControlsDrawer>>,
) {
    let focused = window.single().is_ok_and(|w| w.focused);
    if focused && keys.just_pressed(KeyCode::KeyH) {
        open.0 = !open.0;
    }
    if focused && mouse.just_pressed(MouseButton::Left) {
        for cursor in &buttons {
            if cursor.cursor_over() {
                open.0 = !open.0;
            }
        }
    }
    let desired = if open.0 { Display::Flex } else { Display::None };
    if drawer.display != desired {
        drawer.display = desired;
    }
}

pub(super) fn update_crest(
    frame: &GameFrame,
    catalog: &AssetCatalog,
    gameplay: &GameCatalog,
    instances: &Query<&AssetInstance>,
    locale: i18n::Locale,
    delta: f32,
    crest: &mut CrestNodes,
) {
    let unit = match frame.status {
        ClientStatus::Active => super::progress::unit_name(frame, gameplay, locale),
        other => status_label(locale, other).to_owned(),
    };
    if crest.unit_label.0 != unit {
        crest.unit_label.0 = unit;
    }

    let help_body = i18n::tr(locale, i18n::TextKey::ControlsHelpBody);
    if crest.help_text.0 != help_body {
        crest.help_text.0 = help_body.to_owned();
    }

    if let Some(player) = frame.entities.iter().find(|e| e.local) {
        let ratio = if player.max_hp > 0 {
            (player.hp as f32 / player.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wanted = ratio * 100.0;
        let previous = match crest.hp_fill.0.width {
            Val::Percent(value) => value,
            _ => wanted,
        };
        let shown = if (previous - wanted).abs() < 0.1 {
            wanted
        } else {
            previous + (wanted - previous) * (1. - (-12. * delta).exp())
        };
        let width = percent(shown);
        if crest.hp_fill.0.width != width {
            crest.hp_fill.0.width = width;
        }
        let mounted = gameplay
            .0
            .definition_id(player.content_ref)
            .is_some_and(|definition| definition.kind == DefinitionKind::Mount);
        let fill = if mounted { MOUNT_HEALTH } else { HEALTH };
        crest.hp_fill.1.set_if_neq(BackgroundColor(fill));
        let hp_str = if player.life == EntityLife::Defeated {
            i18n::tr(locale, i18n::TextKey::DefeatedRespawning).to_owned()
        } else {
            format!("HP {} / {}", player.hp, player.max_hp)
        };
        if crest.hp_text.0 != hp_str {
            crest.hp_text.0 = hp_str;
        }
    }

    // ADR-0036: only the authority's confirmed balance is shown; a reward still settling is
    // marked pending and never added locally.
    let mut tok = format!("{} TC", frame.wallet_balance.unwrap_or(0));
    match frame.reward.map(|reward| reward.phase) {
        Some(RewardPhase::Committed(receipt)) => tok.push_str(&format!(" (+{})", receipt.delta)),
        Some(RewardPhase::Pending) => tok.push_str(" (+…)"),
        _ => {}
    }
    if crest.tokens_label.0 != tok {
        crest.tokens_label.0 = tok;
    }

    let banner_msg = alert_message(frame, gameplay, catalog, instances, locale);
    if let Some(msg) = banner_msg {
        if crest.alert.0.0 != msg {
            crest.alert.0.0 = msg;
        }
        if crest.alert.1.display != Display::Flex {
            crest.alert.1.display = Display::Flex;
        }
    } else if crest.alert.1.display != Display::None {
        crest.alert.1.display = Display::None;
    }
}

fn alert_message(
    frame: &GameFrame,
    gameplay: &GameCatalog,
    catalog: &AssetCatalog,
    instances: &Query<&AssetInstance>,
    locale: i18n::Locale,
) -> Option<String> {
    if let Some(notice) = frame.passage {
        if notice.phase == TransferPhase::Pending
            && frame
                .region_id
                .zip(RegionId::new(notice.destination_region_id))
                .is_some_and(|(from, to)| {
                    crate::game::road_crossing::offset(&gameplay.0, from, to).is_some()
                })
        {
            return None;
        }
        return Some(match notice.phase {
            TransferPhase::Pending => {
                let dest = RegionId::new(notice.destination_region_id)
                    .and_then(|id| gameplay.0.region_by_id(id))
                    .map(|region| i18n::region_name(locale, region))
                    .unwrap_or("...");
                format!(
                    "{} {dest}...",
                    i18n::tr(locale, i18n::TextKey::AlertTravelingPrefix)
                )
            }
            TransferPhase::Rejected => {
                i18n::tr(locale, i18n::TextKey::AlertPassageUnavailable).to_owned()
            }
            TransferPhase::Aborted => {
                i18n::tr(locale, i18n::TextKey::AlertPassageAborted).to_owned()
            }
        });
    }
    if matches!(frame.status, ClientStatus::Closed(_)) {
        return Some(i18n::tr(locale, i18n::TextKey::AlertReconnect).to_owned());
    }
    if let Some(ResultCode::StaleView | ResultCode::UnknownTarget) = frame.attack_result {
        return Some(i18n::tr(locale, i18n::TextKey::AlertOutOfRange).to_owned());
    }
    match catalog.state() {
        CatalogState::Loading => {
            Some(i18n::tr(locale, i18n::TextKey::AlertLoadingModels).to_owned())
        }
        CatalogState::Failed => {
            Some(i18n::tr(locale, i18n::TextKey::AlertRegistryFailed).to_owned())
        }
        CatalogState::Ready
            if instances
                .iter()
                .any(|i| matches!(i.state, InstanceState::Fallback(_))) =>
        {
            Some(i18n::tr(locale, i18n::TextKey::AlertFallbackActive).to_owned())
        }
        CatalogState::Ready => None,
    }
}
