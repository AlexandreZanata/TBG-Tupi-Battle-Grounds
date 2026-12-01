//! Shared connection and view status for the online preview.

use std::fmt::Write;

use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::{RegionId, preview_region_key};
use tbg_world_protocol::{EntityLife, ResultCode, RewardPhase, TransferPhase};

use crate::assets::{AssetCatalog, AssetInstance, CatalogState, InstanceState};

use super::{ClientStatus, GameCatalog, GameFrame};

#[derive(Component)]
pub(super) struct StatusText;

/// The experience bar toward the next Evolution form (ADR-0024).
#[derive(Component)]
pub(super) struct ProgressLabel;

#[derive(Component)]
pub(super) struct ProgressFill;

const FORM_NAMES: [&str; 4] = ["Juvenile", "Adult", "Alpha", "Elder"];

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
    let panel = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(22),
                left: percent(50),
                margin: UiRect::left(px(-210)),
                width: px(420),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                padding: UiRect::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.08, 0.09, 0.86)),
        ))
        .id();
    commands.spawn((
        ProgressLabel,
        Text::new(""),
        TextFont::from_font_size(16.0),
        TextColor(Color::srgb(0.96, 0.90, 0.74)),
        ChildOf(panel),
    ));
    let track = commands
        .spawn((
            Node {
                width: percent(100),
                height: px(10),
                ..default()
            },
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ChildOf(panel),
        ))
        .id();
    commands.spawn((
        ProgressFill,
        Node {
            width: percent(0),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb(0.98, 0.72, 0.30)),
        ChildOf(track),
    ));
}

/// Form name, experience and the bar toward the next form.
pub(super) fn progress(
    frame: Res<GameFrame>,
    gameplay: Res<GameCatalog>,
    mut label: Single<&mut Text, With<ProgressLabel>>,
    mut fill: Single<&mut Node, With<ProgressFill>>,
) {
    let Some(local) = frame.entities.iter().find(|entity| entity.local) else {
        return;
    };
    let catalog = &gameplay.0;
    let stages = catalog.mount().evolution();
    // On foot (ADR-0027) the form waits on the parked mount; experience names it.
    let on_foot = catalog
        .definition_id(local.content_ref)
        .is_some_and(|id| id.kind == tbg_world_core::content::DefinitionKind::Rider);
    let form = super::catalog::form_index(catalog, local.content_ref).unwrap_or_else(|| {
        stages
            .iter()
            .take_while(|stage| stage.experience() <= frame.experience)
            .count()
    });
    let floor = form
        .checked_sub(1)
        .and_then(|index| stages.get(index))
        .map_or(0, |stage| stage.experience());
    let form_name = FORM_NAMES.get(form).copied().unwrap_or("Elder");
    let name = if on_foot {
        format!("On foot ({form_name} waits)")
    } else {
        form_name.to_owned()
    };
    let (text, share) = match stages.get(form) {
        Some(next) => {
            let span = next.experience().saturating_sub(floor).max(1);
            let into = frame.experience.saturating_sub(floor).min(span);
            let next_name = FORM_NAMES.get(form + 1).copied().unwrap_or("next form");
            (
                format!(
                    "{name}  |  XP {} / {}  |  next: {next_name}",
                    frame.experience,
                    next.experience()
                ),
                into as f32 / span as f32,
            )
        }
        None => (
            format!("{name}  |  XP {}  |  Final form", frame.experience),
            1.0,
        ),
    };
    if label.0 != text {
        label.0 = text;
    }
    let width = percent(share * 100.0);
    if fill.width != width {
        fill.width = width;
    }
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
    combat_status(&frame, &gameplay.0, &mut text);
    match frame.status {
        ClientStatus::Active
            if frame
                .passage
                .is_none_or(|notice| notice.phase != TransferPhase::Pending) =>
        {
            passage_status(&frame, &gameplay, &mut text);
            text.push_str(
                "\nRight click moves | Left click targets or follows | WASD moves\nTab targets | Space shoots | E bites | F rides or dismounts | Esc stops | F11 fullscreen",
            );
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

/// "forest-creature" reads as "Forest creature".
/// Player-facing names of public definitions; other keys read as words.
const NAMES: &[(&str, &str)] = &[
    ("forest-creature", "Forest creature"),
    ("capybara", "Capybara"),
    ("capybara-juvenile", "Young Capybara"),
    ("capybara-elder", "Capybara Elder"),
    ("toxodon", "Toxodon"),
    ("toxodon-ancestral", "Ancestral Toxodon"),
];

pub(super) fn display_name(key: &str) -> String {
    if let Some((_, name)) = NAMES.iter().find(|(known, _)| *known == key) {
        return (*name).to_owned();
    }
    let words = key.replace('-', " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn combat_status(frame: &GameFrame, catalog: &tbg_world_core::content::Catalog, text: &mut String) {
    if let Some(player) = frame.entities.iter().find(|entity| entity.local) {
        let _ = write!(text, "\nHP {}/{}", player.hp, player.max_hp);
        if player.life == EntityLife::Defeated {
            text.push_str(" | Awaiting respawn");
        } else if let Some(tick) = frame.server_tick {
            let remaining = frame.attack_ready_tick.saturating_sub(tick);
            if player.action == super::sync::ACTION_RELOAD {
                let _ = write!(text, " | Reloading Besta Tupi ({remaining} ticks)");
            } else if remaining == 0 {
                text.push_str(" | Besta Tupi ready");
            } else {
                let _ = write!(text, " | Cooldown {remaining} ticks");
            }
        }
    }
    if let Some(target) = frame
        .entities
        .iter()
        .find(|entity| frame.target == Some((entity.id, entity.generation)))
    {
        let name = catalog
            .definition_id(target.content_ref)
            .map_or_else(|| "Target".to_owned(), |id| display_name(id.key));
        let _ = write!(text, "\n{name} HP {}/{}", target.hp, target.max_hp);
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
        "capital" => Some("Explorer Outpost"),
        "outer-forest" => Some("Outer Forest"),
        _ => None,
    }
}
