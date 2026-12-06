// Ancestral wisps & volumetric energy mass (ADR-0061): a traveller and mount break into glowing
// cyan plasma, coalesce into a luminous energy core and stream into the gateway veil — and reverse
// smoothly on arrival or abort. Purely GPU-procedural: zero CPU simulation, zero wire bytes.
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    view_transformations::position_world_to_clip,
};

// Progress (0 whole .. 1 gone), live particle count, effect seed, particle size scale.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> state: vec4<f32>;
// Half extents of the traveller's body and mount in metres; w is 1.0 while Preparing.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> body: vec4<f32>;
// Offset of the body's centre from the traveller's feet; w is energy-core boost.
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> centre: vec4<f32>;
// Offset from the feet to where the gateway absorbs the light; w is 1 when a gateway is known.
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> pull: vec4<f32>;
// The biome's bright colour of the blue/cyan ramp.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> tint: vec4<f32>;

const CORE_COUNT: u32 = 20u;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn rand(k: u32, salt: u32, seed: u32) -> f32 {
    return f32(pcg(k * 16u + salt + seed * 4099u)) / 4294967295.0;
}

@vertex
fn vertex(input: Vertex) -> VertexOutput {
    let v = decompress_vertex(input, input.instance_index);
    let model = mesh_functions::get_world_from_local(input.instance_index);
    let feet = model[3].xyz;
    let k = u32(round(v.uv_b.x));
    let seed = u32(state.z);
    let amount = state.x;
    let charging = body.w > 0.5;
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    let core_pos = feet + centre.xyz;
    let portal_goal = select(core_pos + vec3<f32>(0.0, 1.4, 0.0), feet + pull.xyz, pull.w > 0.5);

    var world = core_pos;
    var alpha = 0.0;
    var hotness = 0.5;
    var live = false;

    if k < CORE_COUNT {
        // Volumetric luminous energy core & silhouette mass (Phase 2-3 conversion + Phase 5 bloom).
        let is_core = k < 8u;
        let angle = rand(k, 1u, seed) * 6.2831853 + globals.time * (1.8 + 1.4 * rand(k, 2u, seed));
        let elev = (rand(k, 3u, seed) * 2.0 - 1.0);
        let shell_offset = vec3<f32>(cos(angle) * body.x, elev * body.y, sin(angle) * body.z)
            * select(0.55, 0.24, is_core);
        if charging {
            // Subtle rising energy aura during Preparing.
            let rise = vec3<f32>(0.0, (amount - 0.5) * body.y * 1.4, 0.0);
            let pos = core_pos + shell_offset * 0.85 + rise;
            let radius = (0.28 + 0.24 * rand(k, 4u, seed)) * (0.4 + 0.6 * amount);
            world = pos + (right * v.position.x + up * v.position.y) * radius;
            alpha = smoothstep(0.0, 0.5, amount) * select(0.18, 0.28, is_core) * centre.w;
            hotness = 0.35;
            live = alpha > 0.004;
        } else {
            // Silhouette collapses into a dense glowing blue energy core, then streaks into the portal.
            let form = smoothstep(0.14, 0.58, amount);
            let collapse = smoothstep(0.32, 0.78, amount);
            let absorb = smoothstep(0.68, 0.99, amount);
            let absorb_ease = absorb * absorb * (3.0 - 2.0 * absorb);
            let tight = mix(shell_offset, shell_offset * 0.22, collapse);
            let orbit = vec3<f32>(cos(angle * 2.1), sin(angle * 1.7) * 0.4, sin(angle * 2.1))
                * (0.12 + 0.22 * (1.0 - absorb_ease));
            let pos = mix(core_pos + tight + orbit, portal_goal + tight * 0.35, absorb_ease);
            let base_r = max(body.x, body.y * 0.72) * select(0.75, 0.58, is_core);
            let radius = clamp(base_r * (0.52 + 0.48 * rand(k, 4u, seed)), 0.24, 1.35)
                * (1.0 - 0.48 * collapse) * (1.0 - 0.35 * absorb_ease);
            let fade_out = 1.0 - smoothstep(0.90, 1.0, amount);
            let pulse = 0.84 + 0.16 * sin(globals.time * 7.5 + f32(k) * 1.3);
            alpha = form * fade_out * pulse * select(0.28, 0.52, is_core) * centre.w;
            hotness = select(0.45, 0.85, is_core) * (0.65 + 0.35 * collapse);
            world = pos + (right * v.position.x + up * v.position.y) * radius;
            live = alpha > 0.004;
        }
    } else if f32(k) < state.y {
        let sphere = vec3<f32>(rand(k, 1u, seed), rand(k, 2u, seed), rand(k, 3u, seed)) * 2.0 - 1.0;
        let start = core_pos + normalize(sphere + vec3<f32>(0.0, 0.0001, 0.0)) * body.xyz * (0.35 + 0.65 * rand(k, 4u, seed));
        if charging {
            // Phase 1: sparks awaken around the silhouette and drift upward.
            let t = clamp(amount * (0.7 + 0.6 * rand(k, 8u, seed)), 0.0, 1.0);
            let pos = start + vec3<f32>(0.0, t * 0.75, 0.0);
            let size = (0.036 + 0.042 * rand(k, 11u, seed)) * state.w;
            world = pos + (right * v.position.x + up * v.position.y) * size;
            alpha = smoothstep(0.0, 0.25, t) * (1.0 - smoothstep(0.75, 1.0, t)) * 0.75;
            hotness = 0.6;
            live = (k % 3u == 0u) && alpha > 0.004;
        } else {
            // Phase 2-3: motes peel off the dissolving silhouette, spiral into the luminous core,
            // and stream along curved blue ribbons into the gateway veil.
            let tall = clamp((start.y - feet.y) / max(2.0 * body.y, 0.5), 0.0, 1.0);
            let birth = (1.0 - tall) * 0.38 + rand(k, 8u, seed) * 0.16;
            let progress = clamp((amount - birth) / 0.46, 0.0, 1.0);
            let ease = progress * progress * (3.0 - 2.0 * progress);

            // Two-stage curve: first converge toward the central energy core, then streak into the portal.
            let swirl_ang = progress * 5.2 * (select(-1.0, 1.0, rand(k, 10u, seed) > 0.5)) + rand(k, 9u, seed) * 6.28318;
            let mid_r = (0.20 + 0.55 * rand(k, 12u, seed)) * sin(3.14159265 * progress);
            let core_knot = core_pos + vec3<f32>(cos(swirl_ang) * mid_r, (rand(k, 5u, seed) - 0.35) * 0.75, sin(swirl_ang) * mid_r);
            let scatter = (vec3<f32>(rand(k, 5u, seed), rand(k, 6u, seed), rand(k, 7u, seed)) - 0.5) * 1.4;
            let goal = portal_goal + scatter;

            let leg1 = mix(start, core_knot, clamp(ease * 1.7, 0.0, 1.0));
            let pos = mix(leg1, goal, smoothstep(0.32, 1.0, ease));

            // Stretch motes slightly along their screen-space flight direction for energetic trails.
            let size = (0.046 + 0.068 * rand(k, 11u, seed)) * state.w * (1.05 - 0.42 * ease);
            let stretch = 1.0 + 0.9 * sin(3.14159265 * progress);
            let dir = normalize(goal - start + vec3<f32>(0.0, 0.01, 0.0));
            let along = normalize(right * dot(dir, right) + up * dot(dir, up) + up * 0.001);
            let across = normalize(cross(view.world_from_view[2].xyz, along) + right * 0.001);
            world = pos + (across * v.position.x + along * (v.position.y * stretch)) * size;

            let shimmer = 0.74 + 0.26 * sin(globals.time * 11.0 + f32(k) * 1.7);
            alpha = smoothstep(0.0, 0.14, progress) * (1.0 - smoothstep(0.82, 1.0, progress)) * shimmer * 0.95;
            hotness = 0.35 + 0.65 * (1.0 - ease);
            live = alpha > 0.003;
        }
    }

    var out: VertexOutput;
    out.world_position = vec4<f32>(world, 1.0);
    out.position = select(vec4<f32>(2.0, 2.0, 2.0, 1.0), position_world_to_clip(world), live);
@if(VERTEX_NORMALS)
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
@if(VERTEX_UVS_A)
    out.uv = v.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vec2<f32>(alpha, hotness);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = input.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(input.instance_index, model[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var q = vec2<f32>(0.0);
@if(VERTEX_UVS_A) { q = in.uv * 2.0 - 1.0; }
    var life = vec2<f32>(0.0);
@if(VERTEX_UVS_B) { life = in.uv_b; }
    let d = dot(q, q);
    let soft = exp(-d * 3.0) * (1.0 - smoothstep(0.72, 1.0, d));
    let hot_core = exp(-d * 9.5);
    // Rich azure/cyan plasma body with an incandescent cyan-white heart for crisp bloom.
    let deep_cyan = tint.rgb * vec3<f32>(0.55, 0.92, 1.15);
    let colour = mix(deep_cyan, vec3<f32>(0.82, 0.98, 1.0), clamp(0.18 + 0.52 * hot_core * life.y, 0.0, 1.0))
        * (1.8 + 2.4 * life.y);
    var output: FragmentOutput;
    output.color = main_pass_post_lighting_processing(
        pbr_input_from_standard_material(in, front),
        vec4<f32>(colour, clamp(soft * life.x, 0.0, 1.0)),
    );
    return output;
}
