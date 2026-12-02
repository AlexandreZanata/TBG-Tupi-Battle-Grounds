// Analytical forest pond water (AAA Visual Polish): sky + soft cloud Fresnel
// reflection, shallow-bank to deep-center water tint, calm dual-wave normal
// ripples and soft bank feathering. Zero extra textures or render passes;
// identical on Linux, Windows and WebGL2.

import bevy_pbr::render::{
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

struct WaterParams {
    // Deep pond center linear color (rgb) + ripple strength (a).
    deep_color: vec4<f32>,
    // Shallow muddy shore linear color (rgb) + wave speed (a).
    shallow_color: vec4<f32>,
    // Reflected zenith sky tint (rgb) + cloud reflection strength (a).
    sky_color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: WaterParams;

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    let h = q + dot(q, q.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xz;
    let t = globals.time * water.shallow_color.a;

    // Vertex color red encodes normalized depth from the organic shore (0 -> 1).
    var depth = 0.65;
@if(VERTEX_COLORS) {
    depth = clamp(in.color.r, 0.0, 1.0);
}

    // Dual crossing capillary ripples in world space.
    let a = vec2<f32>(0.82, 0.5724);
    let b = vec2<f32>(-0.41, 0.9121);
    let phase = noise2(world * 0.34) * 2.6;
    let first = dot(world, a) * 4.7 + t * 1.12 + phase;
    let second = dot(world, b) * 7.1 - t * 1.46 + phase * 0.61;
    let slope = a * cos(first) * 0.062 + b * cos(second) * 0.038;
    let ripple = water.deep_color.a * (0.45 + depth * 0.55);
    let n = normalize(vec3<f32>(-slope.x * ripple, 1.0, -slope.y * ripple));
    pbr_input.N = n;

    // Fresnel sky + soft sunlit cloud reflection + dark bank-foliage reflection near shore.
    let v = normalize(pbr_input.V);
    let ndotv = max(dot(n, v), 0.0);
    let f = 1.0 - ndotv;
    let fresnel = 0.022 + 0.978 * f * f * f * f * f;
    let refl_dir = reflect(-v, n);
    // Distant clouds remain on the reflected sky as the viewer crosses the bank.
    let sky_uv = refl_dir.xz * 2.9 / (0.28 + max(refl_dir.y, 0.0)) + vec2<f32>(t * 0.014, 0.0);
    let clouds = smoothstep(0.42, 0.78, noise2(sky_uv));
    let sky_refl = mix(water.sky_color.rgb, vec3<f32>(0.84, 0.90, 0.96), clouds * water.sky_color.a);
    let canopy_refl = vec3<f32>(0.04, 0.10, 0.06);
    let shoreline = smoothstep(-0.03, 0.41, depth + 0.12 * noise2(world * 0.41 + refl_dir.xz));
    let env_refl = mix(canopy_refl, sky_refl, shoreline);

    // Shallow brown-clear margin blending into rich blue-teal pond center.
    let body = mix(water.shallow_color.rgb, water.deep_color.rgb, smoothstep(0.06, 0.62, depth));
    let edge = noise2(world * 2.6 + vec2<f32>(t * 0.09, -t * 0.055));
    let swash = 0.11 + 0.035 * sin(first * 0.37 - t * 0.42) + (edge - 0.5) * 0.09;
    let band = 1.0 - smoothstep(0.009, 0.040, abs(depth - swash));
    let foam = band * smoothstep(0.36, 0.65, edge);
    // Sand furrows and a few submerged pebble edges fade with optical depth.
    let shoal = (1.0 - smoothstep(0.06, 0.52, depth)) * (1.0 - fresnel);
    let sand_ridges = 0.5 + 0.5 * sin(dot(world, b) * 19.0 + phase * 1.7 + slope.x * 4.5);
    let cobble = smoothstep(0.63, 0.78, edge) * smoothstep(0.23, 0.65, sand_ridges);
    let bed = body * (1.0 + shoal * (0.18 * sand_ridges - 0.09))
                  + vec3<f32>(0.090, 0.079, 0.049) * cobble * shoal;
    let surface_color = mix(mix(bed, env_refl, fresnel * 0.78), vec3<f32>(0.44, 0.49, 0.37), foam * 0.47);

    // Soft shore feathering so the pond merges naturally into the muddy wet_soil bank.
    let alpha = smoothstep(0.0, 0.15, depth) * mix(0.82, 0.97, depth);

    // Local water absorption and a finite sun lobe avoid the white dielectric highlight
    // that covers small ponds at camera grazing angles. The shared pass applies aerial fog.
    let sun = normalize(vec3<f32>(-0.48, 0.73, 0.49));
    let glint = pow(max(dot(refl_dir, sun), 0.0), 62.0) * (0.18 + depth * 0.24);
    let bank_light = 0.66 + 0.31 * shoreline;
    let radiance = surface_color * bank_light + vec3<f32>(1.0, 0.77, 0.43) * glint;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(radiance, alpha));
    return out;
}
