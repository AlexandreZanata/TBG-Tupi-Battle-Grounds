//! Opt-in local camera evidence sampled at ten Hz. Never includes credentials or session tickets.

use super::{Look, body::FirstPersonSkin};
use crate::{
    game::{GameFrame, scene::WorldCamera},
    scenery::canopy::CanopyGroup,
};
use bevy::prelude::*;
use std::{
    fs::File,
    io::{BufWriter, Write},
};

pub(super) fn install(app: &mut App) {
    let Some(path) = std::env::var_os("TBG_CAMERA_TRACE") else {
        return;
    };
    let Ok(file) = File::create(path) else { return };
    app.insert_resource(Trace {
        file: BufWriter::new(file),
        next: 0.,
    })
    .add_systems(
        PostUpdate,
        write.after(bevy::transform::TransformSystems::Propagate),
    );
}
#[derive(Resource)]
struct Trace {
    file: BufWriter<File>,
    next: f32,
}
fn write(
    time: Res<Time>,
    frame: Res<GameFrame>,
    look: Res<Look>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    rigs: Query<&crate::assets::AimBones>,
    equipped: Query<(
        &crate::game::avatar::AvatarTarget,
        &crate::game::riders::Equipped,
    )>,
    sockets: Query<&crate::assets::ResolvedSockets>,
    nodes: Query<&GlobalTransform>,
    crowns: Query<&CanopyGroup>,
    woody: Query<
        (),
        (
            With<Mesh3d>,
            Without<MeshMaterial3d<crate::scenery::wind::Foliage>>,
        ),
    >,
    skin: Query<&FirstPersonSkin>,
    mut trace: ResMut<Trace>,
) {
    let now = time.elapsed_secs();
    if now < trace.next {
        return;
    }
    trace.next = now + 0.1;
    let faded = crowns.iter().filter(|c| c.fade() > 0.05).count();
    let faded_primitives: usize = crowns
        .iter()
        .filter(|c| c.fade() > 0.05)
        .map(|c| c.members())
        .sum();
    let local = frame.entities.iter().find(|e| e.local);
    let canopy = crowns
        .iter()
        .filter_map(|c| c.trunk.map(|t| t.base))
        .min_by(|a, b| {
            a.distance_squared(camera.1.translation())
                .total_cmp(&b.distance_squared(camera.1.translation()))
        });
    let project = |id: Entity| {
        let p = nodes.get(id).ok()?.translation();
        camera
            .0
            .world_to_viewport(camera.1, p)
            .ok()
            .map(|v| v.to_array())
    };
    let palms = look
        .human
        .and_then(|e| rigs.get(e).ok())
        .map(|b| [project(b.hand_l), project(b.hand_r)]);
    let muzzle = equipped
        .iter()
        .find(|(a, _)| a.local)
        .and_then(|(_, e)| e.weapon)
        .and_then(|e| sockets.get(e).ok())
        .and_then(|s| s.entities.get("projectile_origin"))
        .and_then(|id| project(*id));
    let climate = frame.climate.map(|sample| {
        serde_json::json!({
            "virtual_time_ms": sample.virtual_time_ms,
            "lunar_phase_offset_turns": sample.lunar_phase_offset_turns,
            "weather": sample.weather,
        })
    });
    let row = serde_json::json!({
        "seconds":now,"tick":frame.server_tick, "region":frame.region_id.map(|r|r.get()),
        "climate":climate,
        "first":look.first,"captured":look.captured,"yaw":look.yaw,"pitch":look.pitch,
        "orbit":{"yaw":look.orbit.yaw,"pitch":look.orbit.pitch,"distance":look.orbit.distance,"base":look.orbit.base_yaw(),"view_yaw":look.orbit.view_yaw()},
        "eye":look.eye.to_array(),"view":camera.1.translation().to_array(),"actor":local.map(|v|[v.x_cm,v.z_cm]),
        "masked_local_skin":!skin.is_empty(),"palms_px":palms,"muzzle_px":muzzle,
        "crowns":crowns.iter().len(),"faded":faded,"faded_primitives":faded_primitives,"opaque_meshes":woody.iter().len(),"nearest_trunk":canopy.map(|c|c.to_array()),"target":frame.target
    });
    let _ = writeln!(trace.file, "{row}");
    let _ = trace.file.flush();
}
