// Low-cost flame, sparks, smoke and window glow for shared city fire materials.
import bevy_pbr::render::{
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> light: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> weather: vec4<f32>;

fn random(cell: f32) -> f32 {
    return fract(sin(cell * 12.9898 + 78.233) * 43758.5453);
}

fn tongue(p: vec2<f32>, time: f32, wind: f32, height: f32, seed: f32) -> f32 {
    let age = clamp(p.y / height, 0.0, 1.0);
    let bend = age * age * (wind * 0.22 + 0.10 * sin(time * 3.7 + age * 3.1 + seed));
    let edge = (1.0 - age) * (0.30 + 0.09 * sin(age * 5.0));
    let side = 1.0 - smoothstep(edge * 0.73, edge + 0.06, abs(p.x - bend));
    return side * smoothstep(0.0, 0.055, p.y) * (1.0 - smoothstep(height * 0.81, height, p.y));
}

fn fire(p: vec2<f32>, side: vec2<f32>, time: f32) -> vec4<f32> {
    let exposed = select(1.0, 0.32, light.y < 0.5);
    let wind = dot(side, weather.xy) * exposed;
    let height = (0.55 + 0.043 * sin(time * 4.1) + 0.032 * sin(time * 7.3))
        * (1.0 - 0.22 * weather.z * exposed);
    let body = tongue(p, time, wind, height, light.z);
    let side_tongue = tongue(vec2<f32>(p.x * 1.58 + 0.17 * sin(time * 3.1), p.y),
        -time, wind, height * 0.81, light.z + 1.2);
    let flame = max(body, side_tongue * 0.84);
    let core = tongue(vec2<f32>(p.x * 1.54, p.y), time, wind * 0.52, height * 0.58, light.z);
    let heat = clamp(core * 0.80 + flame * (0.20 - p.y * 0.14), 0.0, 1.0);
    let flame_color = mix(vec3<f32>(2.10, 0.32, 0.038), vec3<f32>(5.4, 3.0, 0.85), heat);

    var smoke = 0.0;
    var ember = 0.0;
    if light.y > 0.5 && light.w >= 1.0 {
        let lift = clamp((p.y - 0.28) / 0.69, 0.0, 1.0);
        let plume_center = wind * lift * 0.31 + sin(lift * 10.0 - time * 1.15) * (0.06 + 0.13 * lift);
        let edge = (1.0 - smoothstep(0.07, 0.19 + lift * 0.18, abs(p.x - plume_center)));
        smoke = edge * smoothstep(0.28, 0.49, p.y) * (1.0 - smoothstep(0.58, 0.97, p.y));
        smoke *= (0.09 + 0.02 * weather.z) * (0.66 + 0.34 * sin(time * 1.6 - lift * 20.0));
        if light.w >= 2.0 {
            let sparks = select(2, 4, light.w >= 3.0);
            for (var i = 0; i < sparks; i += 1) {
                let tick = time * 0.95 + f32(i) * 0.337;
                let age = fract(tick);
                let seed = random(floor(tick) + f32(i) * 37.0 + light.z * 13.0);
                let spark = vec2<f32>((seed - 0.5) * 0.37 + wind * age * 0.35, 0.30 + age * 0.62);
                ember = max(ember, (1.0 - smoothstep(0.006, 0.024, length(p - spark))) * (1.0 - age));
            }
        }
    }

    let alpha = max(flame * 0.87, ember * 0.76);
    let opacity = (alpha + smoke * (1.0 - alpha)) * light.x;
    let spark_color = mix(flame_color, vec3<f32>(4.5, 1.2, 0.08), ember);
    let color = (spark_color * alpha + vec3<f32>(0.14, 0.107, 0.096) * smoke * (1.0 - alpha))
        / max(alpha + smoke * (1.0 - alpha), 0.001);
    return vec4<f32>(color, opacity * (1.0 - 0.10 * weather.w));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var uv = vec2<f32>(0.5);
    @if(VERTEX_UVS_A) { uv = in.uv; }
    let time = globals.time + light.z * 1.07;
    let p = vec2<f32>((uv.x - 0.5) * 2.0, 1.0 - uv.y);
    var rgba = vec4<f32>(0.0);
    if light.y > 2.5 {
        // This sheet covers the backing of an authored shuttered window. The mullions remain in front.
        let frame = 1.0 - smoothstep(0.88, 1.0, max(abs(p.x), abs(p.y * 2.0 - 1.0)));
        let center = 1.0 - smoothstep(0.0, 1.3, length(vec2<f32>(p.x, (p.y - 0.40) * 1.35)));
        let flicker = 0.96 + 0.04 * sin(time * 2.3);
        rgba = vec4<f32>(vec3<f32>(1.80, 0.64, 0.12) * (0.4 + center * 0.6) * flicker, frame * light.x);
    } else {
        let side = vec2<f32>(in.world_normal.z, -in.world_normal.x);
        rgba = fire(p, side, time);
    }
    let pbr = pbr_input_from_standard_material(in, front);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, rgba);
    return out;
}
