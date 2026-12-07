//! The crest's vitals block (ADR-0041 §1–§7): the explorer's own health bar, the selected
//! dinosaur's (empty with its recovery timer when it fell), the reputation badge with its
//! criminal time, the combat timer, the explorer's weight and the healing cooldowns. Every
//! value is the life view's, except the weight, which is the catalog's physics profile mass.

use bevy::prelude::*;
use tbg_world_core::{
    Reputation,
    content::{Catalog, DefinitionKind},
};
use tbg_world_protocol::{LifeView, MountLife};

use super::{standing, text};
use crate::frontier_ui::{self, DANGER, DEEP, GOLD_BRIGHT, HEALTH, MOUNT_HEALTH};
use crate::game::{
    GameCatalog, GameFrame, body_weight,
    hud::{VitalsSlot, gauge, theme::TEXT_MUTED},
    hunter_bag::tr,
    i18n::{self, Locale, TextKey},
    settings::SettingsState,
};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fill {
    Explorer,
    Mount,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    ExplorerLabel,
    Explorer,
    MountLabel,
    Mount,
    Badge,
    Combat,
    Weight,
    Hints,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    MountRow,
    Badge,
}

fn labelled_gauge(
    commands: &mut Commands,
    slot: Entity,
    part: Option<Part>,
    rows: (Line, Line, Fill),
    font: &Handle<Font>,
) {
    let (label, caption, fill) = rows;
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                row_gap: px(3),
                ..default()
            },
            ChildOf(slot),
        ))
        .id();
    if let Some(part) = part {
        commands.entity(row).insert(part);
    }
    commands.spawn((
        label,
        Text::new(""),
        TextFont::from_font_size(19.).with_font(font.clone()),
        TextColor(frontier_ui::IVORY),
        TextLayout::default().with_no_wrap(),
        ChildOf(row),
    ));
    let tint = match fill {
        Fill::Explorer => HEALTH,
        Fill::Mount => MOUNT_HEALTH,
    };
    gauge(
        commands,
        row,
        20.,
        DEEP,
        (fill, BackgroundColor(tint)),
        caption,
        13.,
    );
}

pub(super) fn setup(
    mut commands: Commands,
    slot: Single<Entity, With<VitalsSlot>>,
    assets: Res<AssetServer>,
) {
    let slot = *slot;
    let title = frontier_ui::title_font(&assets);
    let explorer = (Line::ExplorerLabel, Line::Explorer, Fill::Explorer);
    labelled_gauge(&mut commands, slot, None, explorer, &title);
    let mount = (Line::MountLabel, Line::Mount, Fill::Mount);
    labelled_gauge(&mut commands, slot, Some(Part::MountRow), mount, &title);
    let status = commands
        .spawn((
            Node {
                width: percent(100),
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                column_gap: px(8),
                row_gap: px(3),
                ..default()
            },
            ChildOf(slot),
        ))
        .id();
    let badge = commands
        .spawn((
            Part::Badge,
            Node {
                padding: UiRect::axes(px(6), px(1)),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(standing::plate(Reputation::Citizen)),
            BorderColor::all(standing::tint(Reputation::Citizen)),
            ChildOf(status),
        ))
        .id();
    for (line, parent, color) in [
        (Line::Badge, badge, standing::tint(Reputation::Citizen)),
        (Line::Combat, status, DANGER),
        (Line::Weight, status, TEXT_MUTED),
        (Line::Hints, status, TEXT_MUTED),
    ] {
        commands.spawn((
            line,
            Text::new(""),
            TextFont::from_font_size(12.5),
            TextColor(color),
            TextLayout::default().with_no_wrap(),
            ChildOf(parent),
        ));
    }
}

/// The selected dinosaur's bar: share, caption and whether it fell.
pub(super) fn mount_bar(l: Locale, mount: &MountLife) -> (f32, String, bool) {
    if !mount.incapacitated {
        let share = f32::from(mount.hp) / f32::from(mount.max_hp.max(1));
        return (share, format!("{} / {}", mount.hp, mount.max_hp), false);
    }
    let caption = if mount.recover_in_s > 0 {
        format!(
            "{}  ·  {} {}",
            tr(l, "Caída", "Fallen"),
            tr(l, "recuperação em", "recovery in"),
            text::clock(u32::from(mount.recover_in_s))
        )
    } else {
        tr(
            l,
            "Recupere na Casa da Montaria",
            "Recover at the Mount Stable",
        )
        .to_owned()
    };
    (0., caption, true)
}

/// The explorer's weight, "Peso 80 kg", and the set's while riding, "· com montaria 460 kg"
/// (ADR-0044: the mass the authority pushes and resists with).
pub(super) fn own_weight(l: Locale, catalog: &Catalog, frame: &GameFrame) -> String {
    let Some(rider) = body_weight::rider_kg(catalog) else {
        return String::new();
    };
    let own = body_weight::labelled(l, rider);
    let set = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .and_then(|entity| body_weight::row_kg(catalog, entity.content_ref, entity.life))
        .filter(|set| *set != rider);
    match set {
        Some(set) => format!(
            "{own}  ·  {} {}",
            i18n::tr(l, TextKey::WeightWithMount),
            body_weight::kg(l, set)
        ),
        None => own,
    }
}

/// The healing cooldowns, "Cura em 25s · Cura da montaria em 12s".
pub(super) fn hints(l: Locale, view: &LifeView) -> String {
    let mut parts = Vec::new();
    if view.human_ready_s > 0 {
        parts.push(format!(
            "{} {}s",
            tr(l, "Cura em", "Heal in"),
            view.human_ready_s
        ));
    }
    if view.mount_ready_s > 0 {
        let label = tr(l, "Cura da montaria em", "Mount heal in");
        parts.push(format!("{label} {}s", view.mount_ready_s));
    }
    parts.join("  ·  ")
}

fn badge(l: Locale, view: &LifeView) -> (String, Reputation) {
    let rep = standing::reputation(view.record.reputation);
    let mut caption = text::standing(l, rep, view.record.notoriety);
    if rep != Reputation::Citizen && view.record.remaining_s > 0 {
        caption.push_str(&format!("  {}", text::clock(view.record.remaining_s)));
    }
    (caption, rep)
}

#[allow(clippy::type_complexity)]
pub(super) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut slot: Single<&mut Node, (With<VitalsSlot>, Without<Fill>, Without<Part>)>,
    mut parts: Query<
        (
            &mut Node,
            &Part,
            Option<&mut BackgroundColor>,
            Option<&mut BorderColor>,
        ),
        (Without<VitalsSlot>, Without<Fill>),
    >,
    mut fills: Query<
        (&mut Node, &mut BackgroundColor, &Fill),
        (Without<VitalsSlot>, Without<Part>),
    >,
    mut lines: Query<(&mut Text, &mut TextColor, &Line)>,
) {
    let Some(view) = frame.life.as_deref() else {
        show(&mut slot, false);
        return;
    };
    show(&mut slot, true);
    let l = settings.active_locale();
    let mount = view.mounts.iter().find(|m| m.instance == view.active_mount);
    let (mount_share, mount_caption, fallen) =
        mount.map_or((0., String::new(), false), |m| mount_bar(l, m));
    // While mounted, the crest above already displays the ridden actor's health.
    let riding = frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .and_then(|entity| catalog.0.definition_id(entity.content_ref))
        .is_some_and(|definition| definition.kind == DefinitionKind::Mount);
    let show_mount = mount.is_some() && (!riding || fallen);

    let (badge_caption, rep) = badge(l, view);
    let palette = frame.nameplate_palette();
    let badge_tint = standing::tint_with(&palette, rep);
    let badge_plate = standing::plate_with(&palette, rep);
    let weight = own_weight(l, &catalog.0, &frame);
    for (mut node, part, background, border) in &mut parts {
        match part {
            Part::MountRow => show(&mut node, show_mount),
            Part::Badge => {
                if let Some(mut background) = background {
                    background.set_if_neq(BackgroundColor(badge_plate));
                }
                if let Some(mut border) = border {
                    border.set_if_neq(BorderColor::all(badge_tint));
                }
            }
        }
    }
    let human_share = f32::from(view.human_hp) / f32::from(view.human_max.max(1));
    for (mut node, mut color, fill) in &mut fills {
        let (share, tint) = match fill {
            Fill::Explorer => (human_share, HEALTH),
            Fill::Mount => (mount_share, MOUNT_HEALTH),
        };
        let width = percent(share.clamp(0., 1.) * 100.);
        if node.width != width {
            node.width = width;
        }
        color.set_if_neq(BackgroundColor(tint));
    }
    let combat = view.record.combat_s;
    for (mut text, mut color, line) in &mut lines {
        let (value, tint) = match line {
            Line::ExplorerLabel => (
                tr(l, "Explorador", "Explorer").to_owned(),
                frontier_ui::IVORY,
            ),
            Line::Explorer => (
                format!("{} / {}", view.human_hp, view.human_max),
                Color::WHITE,
            ),
            Line::MountLabel => (tr(l, "Montaria", "Mount").to_owned(), frontier_ui::IVORY),
            Line::Mount => (
                mount_caption.clone(),
                if fallen { GOLD_BRIGHT } else { Color::WHITE },
            ),
            Line::Badge => (badge_caption.clone(), badge_tint),
            Line::Combat if combat > 0 => (
                format!("{} {combat}s", tr(l, "Em combate", "In combat")),
                DANGER,
            ),
            Line::Combat => (String::new(), DANGER),
            Line::Weight => (weight.clone(), TEXT_MUTED),
            Line::Hints => (hints(l, view), TEXT_MUTED),
        };
        if text.0 != value {
            text.0 = value;
        }
        color.set_if_neq(TextColor(tint));
    }
}

/// A node written every frame is laid out every frame, so the display is stored on a change.
fn show(node: &mut Mut<Node>, shown: bool) {
    let display = if shown { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mount(hp: u16, incapacitated: bool, recover_in_s: u16) -> MountLife {
        MountLife {
            instance: 4,
            mount_ref: 1,
            hp,
            max_hp: 300,
            incapacitated,
            recover_in_s,
        }
    }

    #[test]
    fn adr0041_a_fallen_dinosaur_shows_an_empty_bar_with_its_recovery() {
        let l = Locale::PtBr;
        let (share, caption, fallen) = mount_bar(l, &mount(150, false, 0));
        assert_eq!((share, caption.as_str(), fallen), (0.5, "150 / 300", false));
        let (share, caption, fallen) = mount_bar(l, &mount(0, true, 95));
        assert_eq!(share, 0.);
        assert!(fallen);
        assert_eq!(caption, "Caída  ·  recuperação em 1:35");
        let (_, caption, _) = mount_bar(l, &mount(0, true, 0));
        assert_eq!(caption, "Recupere na Casa da Montaria");
    }
}
