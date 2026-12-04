// Vegetation sway (ENV07). Labelled assets carry a `wind` UV channel: U is the bend weight
// (0 on roots and the lower trunk, so wood never leaves its collision; 1 at crown or frond
// extremities) and V the leaf/frond flutter weight. Unlabelled assets fall back to a height
// ramp. A slow gust sways the whole plant, a faster ripple travels through stands, and leaf
// tips flutter; per-instance and per-vertex phases keep neighbours out of step.
// The sway parameters live in the bindless `Breeze` array (one shared bind group for every
// foliage material), or in one uniform per material where bindless is unavailable.
@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@if(!PREPASS_PIPELINE)
import bevy_pbr::render::mesh_view_bindings::globals as wind_clock;
import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};
import bevy_pbr::render::mesh_bindings::mesh;

@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> wind_clock: bevy_render::globals::Globals;

// Matches `BreezeUniform` in scenery/wind.rs.
struct Breeze {
    flex: vec4<f32>,
    motion: vec4<f32>,
}

@if(BINDLESS) {
struct BreezeIndices {
    material: u32,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> breeze_indices: array<BreezeIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> breeze_array: array<Breeze>;
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> breeze_uniform: Breeze;
}

fn breeze(instance_index: u32) -> Breeze {
@if(BINDLESS)
    return breeze_array[breeze_indices[mesh[instance_index].material_and_lightmap_bind_group_slot & 0xffffu].material];
@else
    return breeze_uniform;
}

const TAU: f32 = 6.283185307;

// Whole cycles per hour keep every wave continuous when Bevy wraps its clock each hour.
fn cycles(hz: f32) -> f32 {
    return TAU * round(hz * 3600.0) / 3600.0;
}

fn bent_position(model: mat4x4<f32>, local: vec3<f32>, weights: vec2<f32>, time: f32, wind: Breeze) -> vec4<f32> {
    let flex = wind.flex;
    let motion = wind.motion;
    var p = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(local, 1.0));
    let scale = length(model[1].xyz);
    let phase = dot(model[3].xz, vec2<f32>(0.37, 0.23));
    let gust_hz = select(0.25, motion.x, motion.x > 0.0);
    let gust = sin(time * cycles(gust_hz) + phase) * 0.8 + sin(time * cycles(gust_hz * 2.17) + phase * 1.7) * 0.2;
    let ripple = sin(time * cycles(gust_hz * 2.1) + dot(p.xz, vec2<f32>(1.64, 2.12)));
    let height = max(p.y - model[3].y, 0.0);
    var bend = smoothstep(flex.z, flex.w, height / max(scale, 0.001));
    var flutter = bend;
@if(VERTEX_UVS_B) {
    bend = weights.x * weights.x;
    flutter = weights.y;
}
    let share = select(0.32, motion.w, motion.w > 0.0);
    let sway = bend * (gust + share * ripple) * scale;
    p.x += flex.x * sway;
    p.z += flex.y * sway;
    // Leaf tips flutter mostly up and down, out of phase with their neighbours.
    let tremble = sin(time * cycles(motion.z) + dot(p.xyz, vec3<f32>(3.1, 1.7, 2.3)));
    p.y += motion.y * flutter * tremble * scale;
    p.x += motion.y * 0.5 * flutter * tremble * scale;
    return p;
}

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let v = decompress_vertex(input, input.instance_index);
    let model = mesh_functions::get_world_from_local(input.instance_index);
    var weights = vec2<f32>(0.0, 0.0);
@if(VERTEX_UVS_B)
    weights = v.uv_b;
    let wind = breeze(input.instance_index);
    var out: VertexOutput;
    out.world_position = bent_position(model, v.position, weights, wind_clock.time, wind);
    out.position = position_world_to_clip(out.world_position.xyz);
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) {
    let previous_model = mesh_functions::get_previous_world_from_local(input.instance_index);
    out.previous_world_position = bent_position(previous_model, v.position, weights, wind_clock.time - wind_clock.delta_time, wind);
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
