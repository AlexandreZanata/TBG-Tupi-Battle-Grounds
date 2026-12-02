// Eroding curls of powder vapor, shared by the forward Linux, Windows and WebGL2 renderers.
import bevy_pbr::render::{
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> timing: vec4<f32>;

fn hash2(p: vec2<f32>) -> f32 {
    let n = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let h = n + dot(n, n.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    let dt = globals.time - timing.x;
    let age = clamp(select(dt + timing.w, dt, dt >= 0.0) / timing.y, 0.0, 1.0);
    var q = vec2<f32>(0.0);
@if(VERTEX_UVS_A) { q = in.uv * 2.0 - 1.0; }
    let p = q * 2.5 + vec2<f32>(timing.z, age * 0.83);
    let curl = vec2<f32>(noise(p), noise(p + vec2<f32>(4.1, 9.2)));
    let w = p + curl * 1.5;
    let grain = 0.58 * noise(w) + 0.30 * noise(w * 2.1) + 0.12 * noise(w * 4.4);
    let edge = (1.0 - smoothstep(0.24, 1.0, length(q))) * smoothstep(0.15 + age * 0.37, 0.74, grain);
    let density = edge * (1.0 - age) * (1.0 - age) * 0.38;
    let color = mix(vec3<f32>(0.22, 0.245, 0.23), vec3<f32>(0.84, 0.76, 0.60), grain);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in, front), vec4<f32>(color, density));
    return out;
}
