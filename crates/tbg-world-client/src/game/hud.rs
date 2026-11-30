//! Shared connection, view status and persistent gameplay attribution.

use std::fmt::Write;

use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::{RegionId, preview_region_key};
use tbg_world_protocol::{EntityLife, ResultCode, RewardPhase, TransferPhase};

use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};

use super::{ClientStatus, GameCatalog, GameFrame};

const ATTRIBUTION: &str = "Tupi Battle Grounds (TBG) | Alexandre Zanata (@AlexandreZanata)\n\
Creator: https://github.com/AlexandreZanata\n\
Original repository: https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds";

#[derive(Component)]
pub(super) struct StatusText;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        StatusText,
        RelativeCursorPosition::default(),
        Text::new("Connecting"),
        TextFont::from_font_size(18.0),
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            top: px(16),
            padding: UiRect::all(px(12)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.09, 0.90)),
    ));
    // Full reference URLs remain readable on the persistent native/web HUD.
    commands.spawn((
        RelativeCursorPosition::default(),
        Text::new(ATTRIBUTION),
        TextFont::from_font_size(13.0),
        TextColor(Color::srgb(0.93, 0.95, 0.91)),
        Node {
            position_type: PositionType::Absolute,
            left: px(16),
            bottom: px(16),
            max_width: percent(90),
            padding: UiRect::all(px(10)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.09, 0.90)),
    ));
}

pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<AssetCatalog>,
    gameplay: Res<GameCatalog>,
    instances: Query<&AssetInstance>,
    panel: Single<&mut Text, With<StatusText>>,
) {
    let mut text = String::from(frame.status.label());
    if let Some(region) = frame.region_id.and_then(region_name) {
        let _ = write!(text, "  |  {region}");
    }
    if let Some(notice) = frame.passage {
        match notice.phase {
            TransferPhase::Pending => {
                let destination = RegionId::new(notice.destination_region_id)
                    .and_then(region_name)
                    .unwrap_or("destination");
                let _ = write!(text, "\nTravelling to {destination}");
            }
            TransferPhase::Rejected => text.push_str("\nPassage unavailable"),
            TransferPhase::Aborted => text.push_str("\nPassage interrupted"),
        }
    }
    if let Some(tick) = frame.server_tick {
        let nearby = frame.entities.iter().filter(|entity| !entity.local).count();
        let _ = write!(text, "\n{nearby} nearby  |  Server tick {tick}");
    }
    combat_status(&frame, &mut text);
    match frame.status {
        ClientStatus::Active
            if frame
                .passage
                .is_none_or(|notice| notice.phase != TransferPhase::Pending) =>
        {
            passage_status(&frame, &gameplay, &mut text);
            text.push_str("\nWASD or arrows move | Click or Tab targets | Space strikes");
        }
        ClientStatus::Closed(_) => text.push_str("\nPress R to reconnect"),
        _ => {}
    }
    match catalog.state() {
        CatalogState::Loading => text.push_str("\nLoading presentation assets"),
        CatalogState::Failed => text.push_str("\nPresentation registry unavailable"),
        CatalogState::Ready
            if instances
                .iter()
                .any(|instance| matches!(instance.state, InstanceState::Fallback(_))) =>
        {
            text.push_str("\nAn asset is using the fallback model");
        }
        CatalogState::Ready => {}
    }
    let mut panel = panel.into_inner();
    if panel.0 != text {
        panel.0 = text;
    }
}

fn passage_status(frame: &GameFrame, gameplay: &GameCatalog, text: &mut String) {
    let Some(player) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let Some(passage) = frame
        .region_id
        .and_then(preview_region_key)
        .and_then(|key| gameplay.0.region(key))
        .and_then(|region| region.passages().first())
    else {
        return;
    };
    let Some(destination) = region_label(passage.destination_region()) else {
        return;
    };
    let bounds = passage.trigger();
    let offset = Vec2::new(
        (bounds.min().x_cm as f32 + bounds.max().x_cm as f32) * 0.5 - player.x_cm,
        (bounds.min().z_cm as f32 + bounds.max().z_cm as f32) * 0.5 - player.z_cm,
    );
    let heading = [
        "east",
        "southeast",
        "south",
        "southwest",
        "west",
        "northwest",
        "north",
        "northeast",
    ];
    let direction = (offset.y.atan2(offset.x).to_degrees() / 45.0).round() as i32;
    let distance = offset.length() / 100.0;
    let _ = write!(
        text,
        "\nPassage to {destination} | {distance:.0} m {}",
        heading[direction.rem_euclid(8) as usize]
    );
}

fn combat_status(frame: &GameFrame, text: &mut String) {
    if let Some(player) = frame.entities.iter().find(|entity| entity.local) {
        let _ = write!(text, "\nHP {}/{}", player.hp, player.max_hp);
        if player.life == EntityLife::Defeated {
            text.push_str(" | Awaiting respawn");
        } else if let Some(tick) = frame.server_tick {
            let remaining = frame.attack_ready_tick.saturating_sub(tick);
            if remaining == 0 {
                text.push_str(" | Strike ready");
            } else {
                let _ = write!(text, " | Strike cooldown {remaining} ticks");
            }
        }
    }
    if let Some(target) = frame
        .entities
        .iter()
        .find(|entity| frame.target == Some((entity.id, entity.generation)))
    {
        let _ = write!(text, "\nForest creature HP {}/{}", target.hp, target.max_hp);
    }
    if let Some(result) = frame.attack_result {
        text.push_str(match result {
            ResultCode::Accepted => "\nStrike landed",
            ResultCode::StaleView | ResultCode::UnknownTarget => "\nTarget changed",
            ResultCode::Busy => "\nStrike deferred",
            _ => "\nStrike unavailable",
        });
    }
    if let Some(balance) = frame.wallet_balance {
        let _ = write!(text, "\nReward tokens {balance}");
    }
    if let Some(reward) = frame.reward {
        match reward.phase {
            RewardPhase::Pending => text.push_str(" | Reward pending"),
            RewardPhase::Unavailable => text.push_str(" | Reward unconfirmed"),
            RewardPhase::Committed(receipt) => {
                let _ = write!(text, " | Confirmed +{}", receipt.delta);
            }
        }
    }
}

fn region_name(region: RegionId) -> Option<&'static str> {
    region_label(preview_region_key(region)?)
}

fn region_label(key: &str) -> Option<&'static str> {
    match key {
        "capital" => Some("Capital"),
        "outer-forest" => Some("Outer Forest"),
        _ => None,
    }
}
