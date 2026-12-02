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
    let sky_uv = world * 0.16 + refl_dir.xz * 2.4 + vec2<f32>(t * 0.03, t * 0.015);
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
    let surface_color = mix(mix(body, env_refl, fresnel * 0.78), vec3<f32>(0.44, 0.49, 0.37), foam * 0.47);

    // Soft shore feathering so the pond merges naturally into the muddy wet_soil bank.
    let alpha = smoothstep(0.0, 0.15, depth) * mix(0.82, 0.97, depth);

    pbr_input.material.base_color = vec4<f32>(surface_color, alpha);
    pbr_input.material.perceptual_roughness = mix(0.28, 0.16, smoothstep(0.0, 0.45, depth));
    pbr_input.material.metallic = 0.0;
    pbr_input.material.reflectance = vec3<f32>(0.34);

    var out: FragmentOutput;
    var lit = apply_pbr_lighting(pbr_input);
    // Add crisp reflected sky/cloud luminance so the pond mirrors the open clearing sky.
    lit = vec4<f32>(lit.rgb + env_refl * fresnel * 0.15 * alpha, alpha);
    out.color = main_pass_post_lighting_processing(pbr_input, lit);
    return out;
}
