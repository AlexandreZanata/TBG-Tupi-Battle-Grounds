//! Display the synchronized world time and moon phase on the field minimap.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use tbg_world_core::climate::{LunarPhase, WorldTime};

use crate::game::{
    GameCatalog, GameFrame,
    hud::theme::{TEXT_GOLD, TEXT_MUTED},
    i18n::{self, Locale, TextKey},
    settings::SettingsState,
};

const ICON_EDGE: u32 = 32;
const PHASE_COUNT: usize = 8;

#[derive(Component)]
pub(in crate::game) struct Readout {
    images: [Handle<Image>; PHASE_COUNT],
    icon: Entity,
    text: Entity,
}

pub(in crate::game) fn spawn(commands: &mut Commands, map: Entity, images: &mut Assets<Image>) {
    let parent = commands
        .spawn((
            Node {
                display: Display::None,
                align_items: AlignItems::Center,
                column_gap: px(4),
                min_height: px(16),
                min_width: px(0),
                flex_shrink: 1.,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(map),
        ))
        .id();
    let phases = std::array::from_fn(|index| images.add(phase_image(index)));
    let icon = commands
        .spawn((
            ImageNode::new(phases[0].clone()),
            Node {
                width: px(14),
                height: px(14),
                flex_shrink: 0.0,
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let text = commands
        .spawn((
            Text::new(""),
            TextFont::from_font_size(10.5),
            TextColor(TEXT_MUTED),
            TextLayout::default().with_no_wrap(),
            ChildOf(parent),
        ))
        .id();
    commands.entity(parent).insert(Readout {
        images: phases,
        icon,
        text,
    });
}

pub(in crate::game) fn update(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    readout: Single<(&Readout, &mut Node)>,
    mut icons: Query<&mut ImageNode>,
    mut labels: Query<(&mut Text, &mut TextColor)>,
    mut last: Local<Option<(u32, LunarPhase, Locale)>>,
) {
    let (readout, mut node) = readout.into_inner();
    let Some(sample) = frame.climate else {
        if last.take().is_some() {
            node.display = Display::None;
        }
        return;
    };
    let time = WorldTime::at(sample.virtual_time_ms);
    let days = catalog
        .0
        .climate()
        .map_or(8, |climate| climate.lunar_cycle_days());
    let phase =
        LunarPhase::from_turns(time.lunar_phase_with_offset(days, sample.lunar_phase_offset_turns));
    let locale = settings.active_locale();
    let minute = time.ms_of_day / 60_000;
    let key = (minute, phase, locale);
    if *last == Some(key) {
        return;
    }
    let (index, label) = phase_caption(phase);
    if last.is_none_or(|(_, previous, _)| previous != phase)
        && let Ok(mut icon) = icons.get_mut(readout.icon)
    {
        icon.image = readout.images[index].clone();
    }
    if let Ok((mut text, mut color)) = labels.get_mut(readout.text) {
        text.0 = format!(
            "{:02}:{:02} · {}",
            minute / 60,
            minute % 60,
            i18n::tr(locale, label)
        );
        color.0 = if phase == LunarPhase::Full {
            TEXT_GOLD
        } else {
            TEXT_MUTED
        };
    }
    if node.display == Display::None {
        node.display = Display::Flex;
    }
    *last = Some(key);
}

fn phase_caption(phase: LunarPhase) -> (usize, TextKey) {
    match phase {
        LunarPhase::New => (0, TextKey::MoonNew),
        LunarPhase::WaxingCrescent => (1, TextKey::MoonWaxingCrescent),
        LunarPhase::FirstQuarter => (2, TextKey::MoonFirstQuarter),
        LunarPhase::WaxingGibbous => (3, TextKey::MoonWaxingGibbous),
        LunarPhase::Full => (4, TextKey::MoonFull),
        LunarPhase::WaningGibbous => (5, TextKey::MoonWaningGibbous),
        LunarPhase::LastQuarter => (6, TextKey::MoonLastQuarter),
        LunarPhase::WaningCrescent => (7, TextKey::MoonWaningCrescent),
    }
}

fn phase_image(index: usize) -> Image {
    let (s, c) = (std::f32::consts::TAU * index as f32 / PHASE_COUNT as f32).sin_cos();
    let mut bytes = Vec::with_capacity((ICON_EDGE * ICON_EDGE * 4) as usize);
    for i in 0..ICON_EDGE * ICON_EDGE {
        let center = Vec2::new((i % ICON_EDGE) as f32 + 0.5, (i / ICON_EDGE) as f32 + 0.5);
        let point = (center - Vec2::splat(ICON_EDGE as f32 * 0.5)) / 14.5;
        let distance = point.length_squared();
        let depth = (1.0 - distance).max(0.0).sqrt();
        let limb = ((1.0 - distance) * 9.0).clamp(0.0, 1.0);
        let terminator = ((-s * point.x - c * depth) * 11.0 + 0.5).clamp(0.0, 1.0);
        let shade = 0.18 + 0.82 * terminator;
        bytes.extend([230_u8, 213, 175].map(|value| (f32::from(value) * shade) as u8));
        bytes.push((limb * 255.0) as u8);
    }
    Image::new(
        Extent3d {
            width: ICON_EDGE,
            height: ICON_EDGE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c030_i06_phase_icons_retain_the_southern_terminator() {
        let brightness = |index, x, y| {
            let texture = phase_image(index);
            texture.data.unwrap()[((y * ICON_EDGE + x) * 4) as usize]
        };
        assert!(brightness(2, 8, 16) > brightness(2, 24, 16));
        assert!(brightness(6, 8, 16) < brightness(6, 24, 16));
        assert!(brightness(0, 16, 16) < brightness(4, 16, 16));
    }
}
