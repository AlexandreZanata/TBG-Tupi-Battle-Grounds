// Analytical prehistoric forest lagoon & wallow water (ENV07):
// Beer-Lambert depth absorption, sunlit shallow underwater caustics, 3-wave
// capillary & swell ripples, overhanging emerald canopy + sky Fresnel reflection,
// and organic shore meniscus. Zero extra textures or passes; identical across
// Linux, Windows and Desktop WebGL2.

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
    // Shared celestial directions and transmitted normalized strengths.
    sun: vec4<f32>,
    moon: vec4<f32>,
    moon_color: vec4<f32>,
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

    // Three crossing wave octaves: two gentle wind swells + crisp fine capillary shimmer.
    let a = vec2<f32>(0.82, 0.5724);
    let b = vec2<f32>(-0.41, 0.9121);
    let c = vec2<f32>(0.24, -0.9708);
    let phase = noise2(world * 0.36) * 2.8;
    let first = dot(world, a) * 4.5 + t * 1.15 + phase;
    let second = dot(world, b) * 7.4 - t * 1.52 + phase * 0.65;
    let third = dot(world, c) * 14.5 + t * 2.18 - phase * 0.42;
    let slope = a * cos(first) * 0.056 + b * cos(second) * 0.036 + c * cos(third) * 0.018;
    let ripple = water.deep_color.a * (0.42 + depth * 0.58);
    let n = normalize(vec3<f32>(-slope.x * ripple, 1.0, -slope.y * ripple));
    pbr_input.N = n;

    // Beer-Lambert depth absorption: warm olive-amber clear shallows -> rich Amazonian emerald-teal deep center!
    let absorb = exp(-depth * vec3<f32>(3.3, 1.48, 1.92));
    var body = mix(water.deep_color.rgb, water.shallow_color.rgb, absorb);

    // Subtle sunlit underwater caustics shimmering across the shallow silt floor!
    let c_uv = world * 1.65 + slope * 1.8;
    let ca = sin(c_uv.x * 2.6 + sin(c_uv.y * 2.1 + t * 0.85) * 1.4 + t * 0.65);
    let cb = cos(c_uv.y * 2.9 - cos(c_uv.x * 2.3 - t * 0.72) * 1.3 - t * 0.52);
    let caustic_web = pow(clamp(1.0 - abs(ca + cb) * 0.52, 0.0, 1.0), 4.5);
    let shallow_vis = smoothstep(0.02, 0.14, depth) * (1.0 - smoothstep(0.18, 0.66, depth));
    body += vec3<f32>(0.24, 0.27, 0.13) * caustic_web * shallow_vis * (0.45 * water.sun.w);

    // Fresnel sky + warm sunlit cumulus reflection + deep lush overhanging canopy reflection near shore.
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

    // Soft shore feathering so the lagoon merges organically into wet_soil mud & reeds.
    let alpha = smoothstep(0.0, 0.14, depth) * mix(0.76, 0.96, depth);

    let bank_light = 0.70 + 0.30 * shoreline;
    let daylight = smoothstep(-0.15, 0.16, water.sun.y);
    let water_fill = mix(0.23 + 0.16 * water.moon.w, 1.0, daylight);
    var radiance = surface_color * bank_light * water_fill;
    if water.sun.w > 0.0 {
        let glint = pow(max(dot(refl_dir, water.sun.xyz), 0.0), 86.0);
        radiance += vec3<f32>(1.0, 0.80, 0.46) * glint * (0.22 + depth * 0.32) * water.sun.w;
    }
    if water.moon.w > 0.0 {
        let glint = pow(max(dot(refl_dir, water.moon.xyz), 0.0), 52.0);
        radiance += water.moon_color.rgb * glint * (0.12 + depth * 0.19) * water.moon.w;
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(radiance, alpha));
    return out;
}
