//! Localized, atlas-backed lettering painted onto the physical destination plaque.

use crate::game::{
    GameCatalog,
    i18n::{Locale, region_name},
    settings::SettingsState,
};
use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use tbg_world_core::RegionId;

pub(super) const PLAQUE: Vec3 = Vec3::new(5.66, 1.39, 1.30);

#[derive(Resource)]
pub(super) struct Ink(Handle<StandardMaterial>);
#[derive(Component)]
pub(super) struct Inscription {
    destination: RegionId,
    locale: Option<Locale>,
}

pub(super) fn prepare(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Ink(materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.88, 0.65),
        base_color_texture: Some(server.load("ui/fonts/passage-lettering.png")),
        perceptual_roughness: 0.93,
        alpha_mode: AlphaMode::Mask(0.43),
        ..default()
    })));
}
pub(super) fn spawn(commands: &mut Commands, parent: Entity, destination: RegionId) {
    commands.spawn((
        Inscription {
            destination,
            locale: None,
        },
        Name::new("Painted passage destination"),
        Transform::from_translation(PLAQUE + Vec3::Z * 0.012),
        NotShadowCaster,
        ChildOf(parent),
    ));
}
pub(super) fn localize(
    mut commands: Commands,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut signs: Query<(Entity, &mut Inscription, Option<&Mesh3d>)>,
) {
    let locale = settings.active_locale();
    for (id, mut sign, mesh) in &mut signs {
        if sign.locale == Some(locale) {
            continue;
        }
        let Some(region) = catalog.0.region_by_id(sign.destination) else {
            continue;
        };
        let caption = region_name(locale, region);
        let letters = painted_letters(caption);
        if let Some(mut mesh) = mesh.and_then(|m| meshes.get_mut(&m.0)) {
            *mesh = letters;
        } else {
            commands
                .entity(id)
                .insert((Mesh3d(meshes.add(letters)), MeshMaterial3d(ink.0.clone())));
        }
        sign.locale = Some(locale);
    }
}

fn painted_letters(name: &str) -> Mesh {
    // Printable Latin-1 covers the bundled Portuguese and English catalog. Each atlas cell
    // contains one OFL Liberation Sans glyph centered in a 48x56 cell. UVs keep clear gutters.
    let letters: Vec<_> = name.to_uppercase().chars().take(64).collect();
    let advance = (2.26 / letters.len().max(1) as f32).min(0.172);
    let height: f32 = 0.34;
    let mut pos = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut idx = Vec::new();
    for (i, c) in letters.iter().copied().enumerate() {
        if c == ' ' {
            continue;
        }
        let code = u32::from(c);
        let glyph = if (32..=255).contains(&code) {
            code - 32
        } else {
            u32::from('?') - 32
        };
        let row = glyph / 16;
        let col = glyph % 16;
        let x = (i as f32 - letters.len() as f32 * 0.5) * advance;
        let left = x;
        let right = x + advance;
        let b = pos.len() as u32;
        pos.extend([
            [left, -height * 0.5, 0.],
            [right, -height * 0.5, 0.],
            [right, height * 0.5, 0.],
            [left, height * 0.5, 0.],
        ]);
        normals.extend([[0., 0., 1.]; 4]);
        let u = col as f32 / 16.;
        let v = row as f32 / 14.;
        uvs.extend([
            [u, v + 1. / 14.],
            [u + 1. / 16., v + 1. / 14.],
            [u + 1. / 16., v],
            [u, v],
        ]);
        idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(idx))
}
