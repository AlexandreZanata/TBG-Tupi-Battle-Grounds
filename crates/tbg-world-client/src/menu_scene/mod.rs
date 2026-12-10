//! The launcher stage displays one registered explorer with its in-world idle clip.

mod backdrop;
#[cfg(target_arch = "wasm32")]
pub mod browser;
pub mod creator_view;
mod portrait_target;
mod steed;

pub use creator_view::{Framing, PortraitLook};
pub use steed::Steed;

use crate::{
    assets::{AssetId, AssetInstance, AssetRegistryPlugin, play_animation, spawn_asset},
    game::settings::SettingsState,
};
use bevy::{
    camera::RenderTarget, core_pipeline::tonemapping::Tonemapping, prelude::*,
    window::PrimaryWindow,
};

pub struct MenuScenePlugin;

#[derive(Resource)]
pub(crate) struct IllustratedLogin;

impl IllustratedLogin {
    pub(crate) const IMAGE: &str = "ui/main_menu/prehistoric_login_preview.png";
}

impl Plugin for MenuScenePlugin {
    fn build(&self, app: &mut App) {
        crate::game::install_preview_pose(app);
        app.add_plugins(AssetRegistryPlugin)
            .init_resource::<PortraitLook>()
            .add_systems(Startup, (backdrop::setup, stage))
            .add_systems(
                Update,
                (
                    backdrop::fit,
                    (
                        select,
                        steed::ride,
                        creator_view::wear,
                        creator_view::reveal,
                        creator_view::frame,
                    )
                        .chain(),
                    portrait_target::resize,
                ),
            );
    }
}

#[derive(Component)]
struct Portrait;

const DISTANCE: f32 = 2.40;
const FOV: f32 = 0.46;

fn stage(
    mut commands: Commands,
    window: Single<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
) {
    let target = portrait_target::create(&mut commands, &mut images, &window);
    commands.spawn((
        Camera3d::default(),
        Camera {
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
        RenderTarget::Image(target.into()),
        Projection::Perspective(PerspectiveProjection {
            fov: FOV,
            far: 18.0,
            ..default()
        }),
        Tonemapping::AcesFitted,
        Transform::from_xyz(0.0, 1.41, DISTANCE),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.84, 0.91, 1.0),
        brightness: 920.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.91, 0.79),
            illuminance: 8200.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-2.2, 3.7, 3.0).looking_at(Vec3::Y, Vec3::Y),
    ));
    // WebGL2 supports one directional light. A local rim also leaves the front naturally shaded.
    commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.83, 0.59),
            intensity: 68_000.0,
            range: 5.0,
            radius: 0.45,
            ..default()
        },
        Transform::from_xyz(1.1, 2.65, -1.15),
    ));
}

fn select(
    mut commands: Commands,
    settings: Res<SettingsState>,
    view: Res<PortraitLook>,
    illustration: Option<Res<IllustratedLogin>>,
    #[cfg(not(target_arch = "wasm32"))] form: Option<Res<crate::launcher::form::Form>>,
    portrait: Query<(Entity, &AssetInstance), With<Portrait>>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    let preview = form.as_deref().and_then(|form| form.preview_appearance());
    #[cfg(target_arch = "wasm32")]
    let preview = None;
    // The creator's draft wears the parametric family; the illustrated cover shows
    // no portrait outside registration; otherwise the roster look is shown.
    let choice = if view.look.is_some() {
        Some(crate::appearance::BODY_ASSET)
    } else if illustration.is_some() {
        preview
    } else {
        Some(preview.unwrap_or(&settings.appearance))
    };
    if let Ok((entity, current)) = portrait.single() {
        if Some(current.id.as_str()) == choice {
            return;
        }
        commands.entity(entity).despawn();
    }
    if let Some(id) = choice.and_then(AssetId::parse) {
        let entity = spawn_asset(
            &mut commands,
            id,
            Transform::from_rotation(Quat::from_rotation_y(creator_view::REST_YAW)),
        );
        commands.entity(entity).insert(Portrait);
        if view.look.is_some() {
            // A new parametric body first shows its bind pose and undressed mesh for a frame or
            // two; it appears once dressed and animated.
            commands
                .entity(entity)
                .insert((Visibility::Hidden, creator_view::Unrevealed::default()));
        }
        play_animation(&mut commands, entity, "idle");
    }
}
