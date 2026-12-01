//! Runtime updates for the top-left crest, controls drawer, compass, and transient alerts.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{RegionId, preview_region_key};
use tbg_world_protocol::{EntityLife, ResultCode, RewardPhase, TransferPhase};

use super::crest::{ControlsDrawer, CrestNodes, HelpToggleButton};
use super::theme::{READY_FILL, RELOAD_FILL, region_name};
use super::{ControlsHelpOpen, HudWeaponIcons};
use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};
use crate::game::{ClientStatus, GameCatalog, GameFrame, mount_profile::weapon_profile};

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
    crest: &mut CrestNodes,
) {
    let region_str = match frame.status {
        ClientStatus::Active => frame
            .region_id
            .and_then(region_name)
            .unwrap_or("TBG Origins")
            .to_owned(),
        other => other.label().to_owned(),
    };
    if crest.region_label.0 != region_str {
        crest.region_label.0 = region_str;
    }

    let compass = compact_compass(frame, gameplay).unwrap_or_default();
    if crest.compass_label.0 != compass {
        crest.compass_label.0 = compass;
    }

    if let Some(player) = frame.entities.iter().find(|e| e.local) {
        let ratio = if player.max_hp > 0 {
            (player.hp as f32 / player.max_hp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        crest.hp_fill.width = percent(ratio * 100.0);
        let hp_str = if player.life == EntityLife::Defeated {
            "Derrotado - Renascendo...".to_owned()
        } else {
            format!("HP {} / {}", player.hp, player.max_hp)
        };
        if crest.hp_text.0 != hp_str {
            crest.hp_text.0 = hp_str;
        }

        let wp = weapon_profile(player.weapon_id);
        let w_idx = usize::from(wp.id).min(icons.0.len().saturating_sub(1));
        if crest.weapon_icon.image != icons.0[w_idx] {
            crest.weapon_icon.image = icons.0[w_idx].clone();
        }
        let cd_ticks = gameplay
            .0
            .mount()
            .weapon_by_id(player.weapon_id)
            .map_or(28, |w| w.cooldown_ticks())
            .max(1);
        let remaining = frame
            .server_tick
            .map_or(0, |tick| frame.attack_ready_tick.saturating_sub(tick));
        let ready_ratio = if remaining == 0 {
            1.0
        } else {
            (1.0 - remaining as f32 / f32::from(cd_ticks)).clamp(0.05, 1.0)
        };
        crest.cd_fill.0.width = percent(ready_ratio * 100.0);
        let is_reloading = player.action == crate::game::sync::ACTION_RELOAD || remaining > 0;
        crest.cd_fill.1.0 = if is_reloading {
            RELOAD_FILL
        } else {
            READY_FILL
        };
        let label_str = if player.action == crate::game::sync::ACTION_RELOAD {
            format!("{} | Recarregando", wp.display_name)
        } else {
            wp.display_name.to_owned()
        };
        if crest.weapon_name.0 != label_str {
            crest.weapon_name.0 = label_str;
        }
    }

    let mut tok = format!("T$ {}", frame.wallet_balance.unwrap_or(0));
    if let Some(reward) = frame.reward
        && let RewardPhase::Committed(receipt) = reward.phase
    {
        tok.push_str(&format!(" (+{})", receipt.delta));
    }
    if crest.tokens_label.0 != tok {
        crest.tokens_label.0 = tok;
    }

    let banner_msg = alert_message(frame, catalog, instances);
    if let Some(msg) = banner_msg {
        if crest.alert.0.0 != msg {
            crest.alert.0.0 = msg;
        }
        crest.alert.1.display = Display::Flex;
    } else if crest.alert.1.display != Display::None {
        crest.alert.1.display = Display::None;
    }
}

fn compact_compass(frame: &GameFrame, gameplay: &GameCatalog) -> Option<String> {
    if !matches!(frame.status, ClientStatus::Active) {
        return None;
    }
    let player = frame.entities.iter().find(|e| e.local)?;
    let passage = frame
        .region_id
        .and_then(preview_region_key)
        .and_then(|key| gameplay.0.region(key))
        .and_then(|region| region.passages().first())?;
    let dest_short = match passage.destination_region() {
        "outer-forest" => "Floresta",
        "capital" => "Outpost",
        _ => return None,
    };
    let b = passage.trigger();
    let offset = Vec2::new(
        (b.min().x_cm as f32 + b.max().x_cm as f32) * 0.5 - player.x_cm,
        (b.min().z_cm as f32 + b.max().z_cm as f32) * 0.5 - player.z_cm,
    );
    let dirs = ["L", "SE", "S", "SO", "O", "NO", "N", "NE"];
    let dir = (offset.y.atan2(offset.x).to_degrees() / 45.0).round() as i32;
    let dist_m = offset.length() * 0.01;
    Some(format!(
        "{dest_short} {dist_m:.0}m {}",
        dirs[dir.rem_euclid(8) as usize]
    ))
}

fn alert_message(
    frame: &GameFrame,
    catalog: &AssetCatalog,
    instances: &Query<&AssetInstance>,
) -> Option<String> {
    if let Some(notice) = frame.passage {
        return Some(match notice.phase {
            TransferPhase::Pending => {
                let dest = RegionId::new(notice.destination_region_id)
                    .and_then(region_name)
                    .unwrap_or("destino");
                format!("Viajando para {dest}...")
            }
            TransferPhase::Rejected => "Passagem indisponivel".to_owned(),
            TransferPhase::Aborted => "Passagem interrompida".to_owned(),
        });
    }
    if matches!(frame.status, ClientStatus::Closed(_)) {
        return Some("Pressione R para reconectar".to_owned());
    }
    if let Some(ResultCode::StaleView | ResultCode::UnknownTarget) = frame.attack_result {
        return Some("Alvo fora de alcance".to_owned());
    }
    match catalog.state() {
        CatalogState::Loading => Some("Carregando modelos 3D...".to_owned()),
        CatalogState::Failed => Some("Registro de assets indisponivel".to_owned()),
        CatalogState::Ready
            if instances
                .iter()
                .any(|i| matches!(i.state, InstanceState::Fallback(_))) =>
        {
            Some("Aviso: modelo substituto ativo".to_owned())
        }
        CatalogState::Ready => None,
    }
}
