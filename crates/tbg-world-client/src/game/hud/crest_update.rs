//! Runtime updates for the top-left crest, controls drawer, compass, and transient alerts.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{RegionId, content::DefinitionKind};
use tbg_world_protocol::{EntityLife, ResultCode, RewardPhase, TransferPhase};

use super::crest::{ControlsDrawer, CrestNodes, HelpToggleButton};
use super::theme::{READY_FILL, RELOAD_FILL, status_label};
use super::{ControlsHelpOpen, HudWeaponIcons};
use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};
use crate::frontier_ui::{HEALTH, MOUNT_HEALTH};
use crate::game::{ClientStatus, GameCatalog, GameFrame, i18n};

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
    icons: &HudWeaponIcons,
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

    let compass = compact_compass(frame, gameplay, locale).unwrap_or_default();
    if crest.compass_label.0 != compass {
        crest.compass_label.0 = compass;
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
        // Layout runs again for every node written, so the bars are stored only on a change.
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

        let icon = icons.0.get(usize::from(player.weapon_id));
        let tint = if icon.is_some() {
            Color::WHITE
        } else {
            Color::NONE
        };
        if crest.weapon_icon.color != tint {
            crest.weapon_icon.color = tint;
        }
        if let Some(image) = icon
            && crest.weapon_icon.image != *image
        {
            crest.weapon_icon.image = image.clone();
        }
        let reload_ticks = gameplay
            .0
            .mount()
            .weapon_by_id(player.weapon_id)
            .map_or(1, |w| w.reload_ticks())
            .max(1);
        let remaining = frame
            .server_tick
            .map_or(0, |tick| frame.attack_ready_tick.saturating_sub(tick));
        let ready_ratio = if remaining == 0 {
            1.0
        } else {
            (1.0 - remaining as f32 / f32::from(reload_ticks)).clamp(0.0, 1.0)
        };
        let width = percent(ready_ratio * 100.0);
        if crest.cd_fill.0.width != width {
            crest.cd_fill.0.width = width;
        }
        let is_reloading = player.action == crate::game::sync::ACTION_RELOAD || remaining > 0;
        crest.cd_fill.1.set_if_neq(BackgroundColor(if is_reloading {
            RELOAD_FILL
        } else {
            READY_FILL
        }));
        let wp_title = i18n::weapon_name(locale, player.weapon_id);
        let label_str = if player.action == crate::game::sync::ACTION_RELOAD {
            format!(
                "{wp_title} | {}",
                i18n::tr(locale, i18n::TextKey::ReloadingSuffix)
            )
        } else {
            wp_title.to_owned()
        };
        if crest.weapon_name.0 != label_str {
            crest.weapon_name.0 = label_str;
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

fn compact_compass(
    frame: &GameFrame,
    gameplay: &GameCatalog,
    locale: i18n::Locale,
) -> Option<String> {
    if !matches!(frame.status, ClientStatus::Active) {
        return None;
    }
    let player = frame.entities.iter().find(|e| e.local)?;
    let passage = frame
        .region_id
        .and_then(|id| gameplay.0.region_by_id(id))
        .and_then(|region| region.passages().first());
    let mut parts = Vec::with_capacity(1);
    if let Some(passage) = passage {
        let dest_short = match passage.destination_region() {
            "outer-forest" => i18n::tr(locale, i18n::TextKey::CompassForest),
            "capital" => i18n::tr(locale, i18n::TextKey::CompassOutpost),
            key => gameplay
                .0
                .region(key)
                .map_or("", |region| i18n::region_name(locale, region)),
        };
        if !dest_short.is_empty() {
            let b = passage.trigger();
            let offset = Vec2::new(
                (b.min().x_cm as f32 + b.max().x_cm as f32) * 0.5 - player.x_cm,
                (b.min().z_cm as f32 + b.max().z_cm as f32) * 0.5 - player.z_cm,
            );
            let dirs = i18n::compass_dirs(locale);
            let dir = (offset.y.atan2(offset.x).to_degrees() / 45.0).round() as i32;
            let dist_m = offset.length() * 0.01;
            parts.push(format!(
                "{dest_short} {dist_m:.0}m {}",
                dirs[dir.rem_euclid(8) as usize]
            ));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn alert_message(
    frame: &GameFrame,
    gameplay: &GameCatalog,
    catalog: &AssetCatalog,
    instances: &Query<&AssetInstance>,
    locale: i18n::Locale,
) -> Option<String> {
    if let Some(notice) = frame.passage {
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
