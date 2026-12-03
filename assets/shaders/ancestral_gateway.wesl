// Shallow carved jewels and a quiet moving surface. The transparent center leaves the trail in view.
import bevy_pbr::render::{
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tuning: vec4<f32>;

fn stroke(d: f32, thickness: f32) -> f32 {
    return 1.0 - smoothstep(thickness, thickness + 0.008, abs(d));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var uv = vec2<f32>(0.5);
    @if(VERTEX_UVS_A) { uv = in.uv; }
    let t = globals.time;
    let power = tuning.x;
    let pulse = 0.88 + 0.12 * sin(t * 1.23);
    var alpha = 0.0;
    var tint = vec3<f32>(0.022, 0.43, 0.36);
    if tuning.y > 0.5 {
        let q = (uv - 0.5) * 2.0;
        let facet = abs(q.x) + abs(q.y) * 0.86;
        alpha = (1.0 - smoothstep(0.12, 1.0, facet)) * 0.61 * pulse;
        tint = mix(vec3<f32>(0.038, 0.43, 0.31), vec3<f32>(0.46, 0.92, 0.70), pow(max(0.0, 1.0 - facet), 2.0));
    } else {
        let p = vec2<f32>((uv.x - 0.5) * 10.24, (1.0 - uv.y) * 5.80);
        let side = 5.12 - abs(p.x);
        let fringe = exp(-side * 1.30);
        let ground = exp(-p.y * 2.5);
        let shift = sin(p.y * 2.0 - t * 0.52) * 0.14 + sin(p.y * 3.6 + t * 0.31) * 0.06;
        let bands = pow(0.5 + 0.5 * sin((side + shift) * 10.0 + sin(p.y - t * 0.38)), 9.0);
        let fade = smoothstep(0.0, 0.13, side) * smoothstep(0.0, 0.10, p.y)
            * (1.0 - smoothstep(2.65 + fringe * 0.75, 5.45 + 0.25 * sin(p.x * 2.2), p.y));
        let g = vec2<f32>(side - 0.65, (fract((p.y + 0.07) / 0.74) - 0.5) * 0.74);
        let glyph = stroke(abs(g.x) + 0.65 * abs(g.y) - 0.14, 0.012) *
            smoothstep(0.45,0.85,p.y) * (1.0-smoothstep(2.8,3.7,p.y));
        let sweep = sin(p.x * 2.2 + sin(t * 0.42) - p.y * 5.0) * 0.5 + 0.5;
        alpha = fade * ((0.065 + bands * 0.58) * fringe + ground * (0.06 + 0.22 * pow(sweep, 7.0)) + glyph * 0.63 * pulse);
        tint = mix(vec3<f32>(0.022,0.34,0.43), vec3<f32>(0.38,0.97,0.86),clamp(bands * 0.52 + glyph + ground * sweep,0.0,1.0));
    }
    var output: FragmentOutput;
    output.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in,front),vec4<f32>(tint, clamp(alpha * power,0.0,0.75)));
    return output;
}
