// Ancestral portal energy (ADR-0061): shallow carved jewels and a quiet moving veil. Every
// biome look moves the same blue/cyan light its own way (curtain, tendrils, ripples, shafts)
// through the palette and size in the material, so one shader serves every passage. The
// transparent centre leaves the road in view.
import bevy_pbr::render::{
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

// Strength, surface kind (0 veil, 1 jewel), veil shape code, reserved.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> tuning: vec4<f32>;
// Veil width and height in metres, mote density, mote rise in metres per second.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> size: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> deep: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> bright: vec4<f32>;

fn stroke(d: f32, thickness: f32) -> f32 {
    return 1.0 - smoothstep(thickness, thickness + 0.008, abs(d));
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

// Soft motes that drift up through the veil: a jittered grid scrolled with time, so there is
// nothing to upload and every client draws the same ones.
fn motes(p: vec2<f32>, t: f32, density: f32, rise: f32) -> f32 {
    var total = 0.0;
    for (var layer = 0; layer < 2; layer++) {
        let scale = 0.62 + 0.38 * f32(layer);
        let q = vec2<f32>(p.x, p.y - t * rise * (0.6 + 0.5 * f32(layer))) / scale;
        let cell = floor(q);
        let local = fract(q) - 0.5;
        let seed = hash21(cell + f32(layer) * 17.0);
        if seed < density {
            let jitter = vec2<f32>(hash21(cell + 3.1), hash21(cell + 7.7)) - 0.5;
            let twinkle = 0.55 + 0.45 * sin(t * (1.1 + 2.3 * seed) + seed * 40.0);
            total += (1.0 - smoothstep(0.02, 0.11, distance(local, jitter * 0.7))) * twinkle;
        }
    }
    return total;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var uv = vec2<f32>(0.5);
    @if(VERTEX_UVS_A) { uv = in.uv; }
    let t = globals.time;
    let power = tuning.x;
    let shape = tuning.z;
    let pulse = 0.88 + 0.12 * sin(t * 1.23);
    var alpha = 0.0;
    var tint = deep.rgb;
    if tuning.y > 0.5 {
        let q = (uv - 0.5) * 2.0;
        let facet = abs(q.x) + abs(q.y) * 0.86;
        alpha = (1.0 - smoothstep(0.12, 1.0, facet)) * 0.61 * pulse;
        tint = mix(deep.rgb * 1.15, bright.rgb, pow(max(0.0, 1.0 - facet), 2.0));
    } else {
        let half_width = size.x * 0.5;
        let p = vec2<f32>((uv.x - 0.5) * size.x, (1.0 - uv.y) * size.y);
        let side = half_width - abs(p.x);
        let fringe = exp(-side * 1.30);
        let ground = exp(-p.y * 2.5);
        let shift = sin(p.y * 2.0 - t * 0.52) * 0.14 + sin(p.y * 3.6 + t * 0.31) * 0.06;
        let bands = pow(0.5 + 0.5 * sin((side + shift) * 10.0 + sin(p.y - t * 0.38)), 9.0);
        let height = p.y / size.y;
        // Break up the upper edge as the light rises into open air.
        let wisps = p.x * 2.2 + 0.44 * sin(t * 0.4 + p.x);
        var top = 0.89 + 0.07 * sin(wisps);
        // Biome silhouettes: where the light hangs, ripples or streaks.
        var extra = 0.0;
        var mist = 1.0;
        if shape > 2.5 {
            // Highlands: vertical shafts rising off the ground with a slow shimmer.
            let shaft = pow(0.5 + 0.5 * sin(p.x * 6.2 + sin(p.y * 0.8 + t * 0.2) * 0.9), 22.0);
            extra = shaft * (0.30 + 0.25 * sin(t * 0.7 + p.x * 1.3)) * (1.0 - smoothstep(0.8, 4.6, p.y));
            top = top - 0.04;
        } else if shape > 1.5 {
            // Basin: water-like horizontal ripples and a heavier ground mist.
            let ring = pow(0.5 + 0.5 * sin(p.y * 7.0 - t * 0.9 + sin(p.x * 1.3) * 2.0), 14.0);
            extra = ring * 0.34 * (1.0 - smoothstep(0.5, 4.2, p.y));
            mist = 1.9;
        } else if shape > 0.5 {
            // Forest: tendrils separate as they rise.
            let vine = pow(0.5 + 0.5 * sin(p.x * 5.3 + sin(p.y * 1.7 - t * 0.3) * 1.2), 12.0);
            extra = vine * 0.30 * smoothstep(1.2, 4.6, p.y);
            top = min(0.98, top + 0.06 * vine);
        }
        let fade = smoothstep(0.0, 0.13, side) * smoothstep(0.0, 0.10, p.y)
            * (1.0 - smoothstep(0.35 + fringe * 0.12, top, height));
        let g = vec2<f32>(side - 0.65, (fract((p.y + 0.07) / 0.74) - 0.5) * 0.74);
        let glyph = stroke(abs(g.x) + 0.65 * abs(g.y) - 0.14, 0.012) *
            smoothstep(0.45,0.85,p.y) * (1.0-smoothstep(2.8,3.7,p.y));
        let sweep = sin(p.x * 2.2 + sin(t * 0.42) - p.y * 5.0) * 0.5 + 0.5;
        let spark = motes(p, t, size.z, size.w) * (1.0 - smoothstep(0.35, 0.9, abs(p.x) / half_width));
        alpha = fade * ((0.065 + bands * 0.58) * fringe + ground * mist * (0.06 + 0.22 * pow(sweep, 7.0)) + glyph * 0.63 * pulse + extra * (0.4 + 0.6 * fringe) + spark * 0.55);
        tint = mix(deep.rgb, bright.rgb, clamp(bands * 0.52 + glyph + ground * sweep + extra * 0.8 + spark,0.0,1.0));
    }
    var output: FragmentOutput;
    let boost = 1.0 + max(0.0, power - 1.0) * 1.45;
    output.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in,front),vec4<f32>(tint * boost, clamp(alpha * power,0.0,0.92)));
    return output;
}
