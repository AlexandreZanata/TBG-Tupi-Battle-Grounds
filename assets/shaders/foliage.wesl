// Grounded herbs share their source PBR material. Two waves advect through a stand;
// local height keeps the basal stem fixed while leaves and seed heads bend together.
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@if(!PREPASS_PIPELINE)
import bevy_pbr::render::mesh_view_bindings::globals as wind_clock;
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> wind_clock: bevy_render::globals::Globals;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> flex: vec4<f32>;

fn bent_position(model: mat4x4<f32>, local: vec3<f32>, time: f32) -> vec4<f32> {
    var p = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(local, 1.0));
    // Whole cycles per hour keep the two waves continuous when Bevy wraps its clock.
    let gust = sin(time * (6.283185307 * 900.0 / 3600.0) + dot(model[3].xz, vec2<f32>(0.37, 0.23)));
    let ripple = sin(time * (6.283185307 * 1896.0 / 3600.0) + dot(p.xz, vec2<f32>(1.64, 2.12)));
    let height = max(p.y - model[3].y, 0.0);
    let bend = smoothstep(flex.z, flex.w, height) * (gust + 0.32 * ripple);
    p.x += flex.x * bend;
    p.z += flex.y * bend;
    return p;
}

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let v = decompress_vertex(input, input.instance_index);
    let model = mesh_functions::get_world_from_local(input.instance_index);
    var out: VertexOutput;
    out.world_position = bent_position(model, v.position, wind_clock.time);
    out.position = position_world_to_clip(out.world_position.xyz);
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) {
    let previous_model = mesh_functions::get_previous_world_from_local(input.instance_index);
    out.previous_world_position = bent_position(previous_model, v.position, wind_clock.time - wind_clock.delta_time);
}
@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, input.instance_index);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
@if(VERTEX_TANGENTS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(model, v.tangent, input.instance_index);
@if(VERTEX_COLORS)
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = input.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(input.instance_index, model[3]);
    return out;
}
