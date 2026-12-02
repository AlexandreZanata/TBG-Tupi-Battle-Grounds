// Analytical forest pond water (AAA Visual Polish): sky + soft cloud Fresnel
// reflection, shallow-bank to deep-center water tint, calm dual-wave normal
// ripples and soft bank feathering. Zero extra textures or render passes;
// identical on Linux, Windows and WebGL2.

import bevy_pbr::render::{
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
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
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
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

fn fbm(p: vec2<f32>) -> f32 {
    return noise2(p) * 0.58 + noise2(p * 2.07 + vec2<f32>(13.4, 7.2)) * 0.28 + noise2(p * 4.31 + vec2<f32>(3.1, 19.7)) * 0.14;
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
    let fresnel = clamp(0.06 + 0.88 * pow(1.0 - ndotv, 3.2), 0.0, 0.92);
    let refl_dir = reflect(-v, n);
    let sky_uv = world * 0.16 + refl_dir.xz * 2.4 + vec2<f32>(t * 0.03, t * 0.015);
    let clouds = smoothstep(0.42, 0.78, fbm(sky_uv));
    let sky_refl = mix(water.sky_color.rgb, vec3<f32>(0.84, 0.90, 0.96), clouds * water.sky_color.a);
    let canopy_refl = vec3<f32>(0.04, 0.10, 0.06);
    let env_refl = mix(canopy_refl, sky_refl, smoothstep(0.05, 0.52, depth));

    // Shallow brown-clear margin blending into rich blue-teal pond center.
    let body = mix(water.shallow_color.rgb, water.deep_color.rgb, smoothstep(0.06, 0.62, depth));
    let edge = fbm(world * 2.6 + vec2<f32>(t * 0.09, -t * 0.055));
    let swash = 0.11 + 0.035 * sin(first * 0.37 - t * 0.42) + (edge - 0.5) * 0.09;
    let band = 1.0 - smoothstep(0.012, 0.060, abs(depth - swash));
    let foam = band * smoothstep(0.36, 0.65, edge);
    let surface_color = mix(mix(body, env_refl, fresnel * 0.78), vec3<f32>(0.64, 0.71, 0.58), foam * 0.62);

    // Soft shore feathering so the pond merges naturally into the muddy wet_soil bank.
    let alpha = smoothstep(0.0, 0.13, depth) * 0.94;

    pbr_input.material.base_color = vec4<f32>(surface_color, alpha);
    pbr_input.material.perceptual_roughness = mix(0.18, 0.055, smoothstep(0.0, 0.45, depth));
    pbr_input.material.metallic = 0.0;
    pbr_input.material.reflectance = vec3<f32>(0.65);

    var out: FragmentOutput;
    var lit = apply_pbr_lighting(pbr_input);
    // Add crisp reflected sky/cloud luminance so the pond mirrors the open clearing sky.
    lit = vec4<f32>(lit.rgb + env_refl * fresnel * 0.48 * alpha, alpha);
    out.color = main_pass_post_lighting_processing(pbr_input, lit);
    return out;
}
