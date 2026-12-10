//! ADR-0074 dialogue presentation tests with a controllable clock and no audio device.

use super::*;
use crate::game::{i18n::LanguagePreference, map::GameplayHud};
use std::{sync::Arc, time::Duration};

#[derive(Resource, Default)]
struct AtlasOpen(bool);

fn atlas_visibility(state: Res<AtlasOpen>, mut layers: Query<&mut Visibility, With<GameplayHud>>) {
    for mut visibility in &mut layers {
        *visibility = if state.0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

#[test]
fn ambient_caption_expires_without_interaction_even_when_the_atlas_restores_the_hud() {
    let catalog = crate::game::catalog::load().unwrap();
    let directory = NpcDirectory::build(&catalog);
    let bira = directory.get("resident-player-market").unwrap();
    let actor = RenderEntity {
        id: 1,
        generation: 1,
        content_ref: 0,
        x_cm: bira.at.x_cm as f32,
        z_cm: bira.at.z_cm as f32,
        draw_x_cm: bira.at.x_cm as f32,
        draw_z_cm: bira.at.z_cm as f32,
        travel: Default::default(),
        facing_radians: 0.0,
        local: true,
        hp: 1,
        max_hp: 1,
        life: tbg_world_protocol::EntityLife::Live,
        action: 0,
        weapon_id: 0,
        action_seq: 0,
        confirmed_shot: None,
        rider: Default::default(),
        pvp_flags: 0,
        appearance: 0,
        level: 0,
        standing: 0,
    };
    let frame = GameFrame {
        region_id: Some(bira.region),
        status: ClientStatus::Active,
        entities: vec![actor],
        ..default()
    };
    let (playback, _requests) = NativePlayback::probe();
    let mut app = App::new();
    app.insert_resource(UiFont(Handle::default()))
        .insert_resource(GameCatalog(Arc::new(catalog)))
        .insert_resource(directory)
        .insert_resource(frame)
        .insert_resource(playback)
        .insert_resource(SettingsState {
            language: LanguagePreference::EnUs,
            ..default()
        })
        .init_resource::<AudioBank>()
        .init_resource::<SharedMixer>()
        .init_resource::<Time<Real>>()
        .init_resource::<DialogueUi>()
        .init_resource::<ServiceContext>()
        .init_resource::<AtlasOpen>()
        .add_systems(Startup, setup)
        .add_systems(Update, atlas_visibility)
        .add_systems(Last, update);

    app.update();
    let caption = app
        .world_mut()
        .query_filtered::<Entity, With<Caption>>()
        .single(app.world())
        .unwrap();
    let layer = app.world().get::<ChildOf>(caption).unwrap().parent();
    assert_eq!(
        app.world().get::<Visibility>(caption),
        Some(&Visibility::Inherited)
    );
    assert_eq!(
        app.world().get::<Text>(caption).unwrap().0,
        "Bira  ·  Take a lap around the plaza before you decide."
    );

    app.world_mut().resource_mut::<AtlasOpen>().0 = true;
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(layer),
        Some(&Visibility::Hidden)
    );

    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(Duration::from_secs(4));
    app.world_mut().resource_mut::<AtlasOpen>().0 = false;
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(layer),
        Some(&Visibility::Inherited)
    );
    assert_eq!(
        app.world().get::<Visibility>(caption),
        Some(&Visibility::Hidden)
    );
    assert!(app.world().get::<Text>(caption).unwrap().0.is_empty());
}
