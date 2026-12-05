//! Draw the attributes panel from the ridden individual's ledger row.

use bevy::prelude::*;
use tbg_world_core::content::ContentId;
use tbg_world_protocol::{INSTANCE_ACTIVE, INSTANCE_SADDLED, MountInstanceRow};

use super::MountStatusState;
use crate::game::{GameCatalog, GameFrame, body_weight, i18n, settings::SettingsState};

const PANEL: Color = Color::srgba(0.07, 0.06, 0.05, 0.92);
const BORDER: Color = Color::srgb(0.55, 0.43, 0.25);
const IVORY: Color = Color::srgb(0.93, 0.89, 0.80);
const MUTED: Color = Color::srgb(0.70, 0.65, 0.56);
const GENE_BG: Color = Color::srgb(0.18, 0.15, 0.12);
const GENE_FILL: Color = Color::srgb(0.50, 0.74, 0.56);

#[derive(Component)]
pub(super) struct StatusPanel;

#[derive(Component)]
pub(super) struct StatusTitle;

#[derive(Component)]
pub(super) struct StatusLine(usize);

#[derive(Component)]
pub(super) struct GeneBar(usize);

#[derive(Component)]
pub(super) struct GeneLabel(usize);

const LINES: usize = 6;

pub(super) fn setup(mut commands: Commands) {
    let panel = commands
        .spawn((
            StatusPanel,
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                top: px(96),
                right: px(18),
                width: px(300),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                padding: UiRect::axes(px(14), px(12)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(BORDER),
        ))
        .id();
    commands.spawn((
        StatusTitle,
        Text::new(""),
        TextFont::from_font_size(15.0),
        TextColor(IVORY),
        ChildOf(panel),
    ));
    for line in 0..LINES {
        commands.spawn((
            StatusLine(line),
            Text::new(""),
            TextFont::from_font_size(12.5),
            TextColor(if line == 0 { MUTED } else { IVORY }),
            ChildOf(panel),
        ));
    }
    for gene in 0..4 {
        commands.spawn((
            GeneLabel(gene),
            Text::new(""),
            TextFont::from_font_size(11.5),
            TextColor(MUTED),
            ChildOf(panel),
        ));
        let track = commands
            .spawn((
                Node {
                    width: percent(100),
                    height: px(6),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(GENE_BG),
                ChildOf(panel),
            ))
            .id();
        commands.spawn((
            GeneBar(gene),
            Node {
                width: percent(0),
                height: percent(100),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(GENE_FILL),
            ChildOf(track),
        ));
    }
}

fn rarity_name(pt: bool, rarity: u8) -> &'static str {
    match (pt, rarity) {
        (true, 1) => "Incomum",
        (false, 1) => "Uncommon",
        (true, 2) => "Rara",
        (false, 2) => "Rare",
        (true, 3) => "Lendária",
        (false, 3) => "Legendary",
        (true, 4) => "Mítica",
        (false, 4) => "Mythic",
        (true, _) => "Comum",
        (false, _) => "Common",
    }
}

pub(super) fn rarity_color(rarity: u8) -> Color {
    match rarity {
        1 => Color::srgb(0.45, 0.80, 0.42),
        2 => Color::srgb(0.38, 0.62, 0.95),
        3 => Color::srgb(0.72, 0.45, 0.92),
        4 => Color::srgb(0.98, 0.80, 0.30),
        _ => Color::srgb(0.78, 0.76, 0.72),
    }
}

fn ridden(frame: &GameFrame) -> Option<MountInstanceRow> {
    frame
        .mount_individuals
        .iter()
        .find(|row| row.flags & INSTANCE_ACTIVE != 0)
        .or(frame.mount_individuals.first())
        .copied()
}

/// The text of the panel; genes are 0..=100 and every stat is the authority's.
fn lines(
    frame: &GameFrame,
    catalog: &GameCatalog,
    pt: bool,
    row: &MountInstanceRow,
) -> [String; LINES] {
    let species = catalog
        .0
        .definition_id(row.mount_ref)
        .map_or_else(String::new, |id: ContentId<'_>| {
            i18n::display_name(i18n_locale(pt), id.key)
        });
    let hp = frame
        .entities
        .iter()
        .find(|entity| entity.local && row.flags & INSTANCE_ACTIVE != 0)
        .map_or(row.max_hp, |entity| entity.hp.min(row.max_hp));
    let speed = f32::from(row.step_cm) * 20.0 / 100.0;
    let quality = f32::from(row.quality_bps) / 100.0;
    let (level, hp_word, damage, armor, saddle) = if pt {
        ("Nível", "Vida", "Dano natural", "Armadura", "Sela")
    } else {
        ("Level", "Health", "Natural damage", "Armor", "Saddle")
    };
    [
        format!("{species}  ·  #{}", row.instance_id),
        format!(
            "{level} {}  ·  XP {} / {}",
            row.level, row.earned, row.to_next
        ),
        format!(
            "{hp_word} {hp} / {}  ·  {damage} {}",
            row.max_hp, row.damage
        ),
        format!("{armor} {}  ·  {speed:.1} m/s", row.defense),
        format!(
            "{} {quality:.1}%  ·  {}{}",
            if pt {
                "Qualidade genética"
            } else {
                "Genetic quality"
            },
            rarity_name(pt, row.rarity),
            if row.flags & INSTANCE_SADDLED != 0 {
                format!("  ·  {saddle}")
            } else {
                String::new()
            }
        ),
        weight(catalog, pt, row),
    ]
}

/// "Peso 380 kg  ·  com explorador 460 kg": the form's mass and the ridden set's (ADR-0044).
fn weight(catalog: &GameCatalog, pt: bool, row: &MountInstanceRow) -> String {
    let locale = i18n_locale(pt);
    let Some(own) = catalog
        .0
        .definition_id(row.mount_ref)
        .and_then(|id| body_weight::profile_kg(&catalog.0, id.key))
    else {
        return String::new();
    };
    let set = own.saturating_add(body_weight::rider_kg(&catalog.0).unwrap_or(0));
    format!(
        "{}  ·  {} {}",
        body_weight::labelled(locale, own),
        i18n::tr(locale, i18n::TextKey::WeightWithRider),
        body_weight::kg(locale, set)
    )
}

fn i18n_locale(pt: bool) -> i18n::Locale {
    if pt {
        i18n::Locale::PtBr
    } else {
        i18n::Locale::EnUs
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn update(
    state: Res<MountStatusState>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut panel: Query<(&mut Node, &mut BorderColor), With<StatusPanel>>,
    mut title: Query<
        (&mut Text, &mut TextColor),
        (With<StatusTitle>, Without<StatusLine>, Without<GeneLabel>),
    >,
    mut lines_ui: Query<(&StatusLine, &mut Text), (Without<StatusTitle>, Without<GeneLabel>)>,
    mut labels: Query<(&GeneLabel, &mut Text), (Without<StatusTitle>, Without<StatusLine>)>,
    mut bars: Query<(&GeneBar, &mut Node), Without<StatusPanel>>,
) {
    let Ok((mut node, mut border)) = panel.single_mut() else {
        return;
    };
    let row = ridden(&frame).filter(|_| state.open);
    node.display = if row.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    let Some(row) = row else {
        return;
    };
    let pt = settings.active_locale() == i18n::Locale::PtBr;
    *border = BorderColor::all(rarity_color(row.rarity));
    if let Ok((mut text, mut color)) = title.single_mut() {
        let heading = if pt {
            "Atributos do dinossauro"
        } else {
            "Dinosaur attributes"
        };
        if text.0 != heading {
            text.0 = heading.to_owned();
        }
        color.0 = rarity_color(row.rarity);
    }
    let texts = lines(&frame, &catalog, pt, &row);
    for (line, mut text) in &mut lines_ui {
        if text.0 != texts[line.0] {
            text.0 = texts[line.0].clone();
        }
    }
    let names = if pt {
        ["Vitalidade", "Força", "Resistência", "Agilidade"]
    } else {
        ["Vitality", "Strength", "Resistance", "Agility"]
    };
    for (label, mut text) in &mut labels {
        let value = format!("{}  {}/100", names[label.0], row.genes[label.0]);
        if text.0 != value {
            text.0 = value;
        }
    }
    for (bar, mut node) in &mut bars {
        node.width = percent(f32::from(row.genes[bar.0]));
    }
}
