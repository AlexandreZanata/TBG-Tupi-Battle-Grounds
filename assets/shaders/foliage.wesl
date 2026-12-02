// Grounded herbs share their source PBR material. Two waves advect through a stand;
// local height keeps the basal stem fixed while leaves and seed heads bend together.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions, mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> flex: vec4<f32>;

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let v = decompress_vertex(input, input.instance_index);
    let model = mesh_functions::get_world_from_local(input.instance_index);
    var out: VertexOutput;
    var p = mesh_functions::mesh_position_local_to_world(model, vec4<f32>(v.position, 1.0));
    let gust = sin(globals.time * 1.57 + dot(model[3].xz, vec2<f32>(0.37, 0.23)));
    let ripple = sin(globals.time * 3.31 + dot(p.xz, vec2<f32>(1.64, 2.12)));
    let height = max(p.y - model[3].y, 0.0);
    let bend = smoothstep(flex.z, flex.w, height) * (gust + 0.32 * ripple);
    p.x += flex.x * bend;
    p.z += flex.y * bend;
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
@if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, input.instance_index);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_UVS_B)
    out.uv_b = v.uv_b;
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(model, v.tangent, input.instance_index);
@if(VERTEX_COLORS)
    out.color = v.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = input.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(input.instance_index, model[3]);
    return out;
}
