// Cinematic sky dome (ENV04, ENV05), shared by the native Linux and Windows renderers.
// Gradient, haze band, distant ridgelines and two cloud layers from one tiling noise texture.
// The sun disk, the glow and the light on the clouds come from the scene's directional light,
// so the visible sun always matches the shadows. No ray marching: a cumulus layer is shaded
// from its own density (thicker cores get darker bases) plus, on the high tier, one extra tap
// towards the sun for lit tops; a thin cirrus layer streaks above it.
import bevy_pbr::render::{
    mesh_view_bindings::{globals, lights, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

// See `SkyDome::params` in game/scene/sky.rs for the layout.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sky: array<vec4<f32>, 8>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var noise_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var noise_sampler: sampler;

const BREEZE: vec2<f32> = vec2<f32>(0.955, 0.297);

// Whole tiles per hour keep the drift continuous when Bevy wraps its clock each hour.
fn drift(speed: f32) -> vec2<f32> {
    return BREEZE * globals.time * round(speed * 3600.0) / 3600.0;
}

// One distant ridge tier: 1 where the ray passes below the ridge line at this azimuth.
fn ridge(flat: vec2<f32>, height: f32, ring: f32, seed: vec2<f32>, roughness: f32) -> f32 {
    let n = textureSampleLevel(noise_map, noise_sampler, flat * ring * roughness + seed, 0.0);
    return height * (0.45 + n.r * 0.85 + n.b * 0.18);
}

fn tier(color: vec3<f32>, h: f32, line: f32, tint: vec3<f32>, haze: vec3<f32>) -> vec3<f32> {
    let cover = 1.0 - smoothstep(line - 0.0018, line + 0.0018, h);
    // Mist pools at the foot of every range.
    let foot = 1.0 - smoothstep(-0.015, line, h);
    return mix(color, mix(tint, haze, foot * 0.45), cover);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    let ray = normalize(in.world_position.xyz - view.world_position);
    let h = ray.y;
    let flat = normalize(ray.xz + vec2<f32>(1e-5, 0.0));
    var sun = normalize(vec3<f32>(-0.47, 0.717, 0.515));
    var sun_hue = vec3<f32>(1.0, 0.93, 0.80);
    if lights.n_directional_lights > 0u {
        sun = lights.directional_lights[0].direction_to_light;
        sun_hue = normalize(lights.directional_lights[0].color.rgb + vec3<f32>(1e-4)) * 1.732;
    }
    let mu = dot(ray, sun);
    let sun_side = pow(max(dot(flat, normalize(sun.xz + vec2<f32>(1e-5, 0.0))), 0.0), 3.0);
    let zenith = sky[0].rgb;
    let haze = sky[2].rgb;
    let horizon = mix(sky[1].rgb, sky[1].rgb * vec3<f32>(1.12, 1.0, 0.84), sun_side * sky[1].w);
    var color = mix(horizon, zenith, pow(clamp(h, 0.0, 1.0), 0.48));

    // Clouds on a plane overhead; sampled everywhere (uniform control flow), masked below.
    let quality = sky[5].z;
    let plane = ray.xz / (max(h, 0.0) + 0.12) * sky[5].w;
    let wind = drift(sky[5].x);
    let uv = plane * 0.42 + wind;
    let broad = textureSample(noise_map, noise_sampler, uv).r;
    let billow = textureSample(noise_map, noise_sampler, uv * 2.3 + wind * 0.6 + vec2<f32>(0.37, 0.11)).g;
    let grain = textureSample(noise_map, noise_sampler, uv * 4.7 + wind * 1.3 + vec2<f32>(0.71, 0.53)).b;
    let density = broad * 0.58 + billow * 0.29 + grain * 0.13;
    let threshold = 1.0 - sky[3].w;
    let soft = max(sky[4].w, 0.02);
    let horizon_fade = smoothstep(0.015, 0.20, h);
    let coverage = smoothstep(threshold, threshold + soft, density) * horizon_fade;
    // Seen from below, a cumulus core is thick and grey; its thin rim stays bright.
    let thickness = smoothstep(threshold, threshold + 0.26, density);
    var lit = 1.0 - thickness * 0.68;
    if quality > 1.5 {
        // One tap towards the sun: the side facing it has less cloud ahead and stays bright.
        let towards = normalize(sun.xz + vec2<f32>(1e-5, 0.0)) * 0.05;
        let ahead = textureSample(noise_map, noise_sampler, uv + towards).r * 0.58
            + textureSample(noise_map, noise_sampler, (uv + towards) * 2.3 + wind * 0.6 + vec2<f32>(0.37, 0.11)).g * 0.29;
        lit = clamp(lit + (broad * 0.58 + billow * 0.29 - ahead) * 3.0, 0.0, 1.0);
    }
    let cloud = mix(sky[4].rgb, sky[3].rgb * mix(vec3<f32>(1.0), sun_hue, 0.35), lit);
    // Thin edges near the sun glow (silver lining).
    let lining = pow(max(mu, 0.0), 10.0) * (1.0 - thickness) * 0.65;
    color = mix(color, cloud + sun_hue * lining, coverage);

    // High cirrus streaks drift faster in the same breeze.
    let streak_uv = vec2<f32>(dot(plane, BREEZE), dot(plane, vec2<f32>(-BREEZE.y, BREEZE.x))) * vec2<f32>(0.09, 0.55);
    let streak = textureSample(noise_map, noise_sampler, streak_uv + wind * 1.7 + vec2<f32>(0.61, 0.23)).g;
    let cirrus = smoothstep(0.66, 0.93, streak) * 0.6 * sky[5].y * smoothstep(0.06, 0.40, h) * (1.0 - coverage);
    color = mix(color, sky[3].rgb * 1.04, cirrus);

    // Sun glow and disk, dimmed where cloud covers them.
    let veil = 1.0 - coverage * 0.75;
    let glow = pow(max(mu, 0.0), 6.0) * 0.16 + pow(max(mu, 0.0), 64.0) * 0.38;
    color += sun_hue * vec3<f32>(1.0, 0.88, 0.70) * glow * veil;
    let disk = smoothstep(0.99989, 0.99995, mu) * (1.0 - coverage * 0.92);
    color = mix(color, sun_hue * 3.2, disk);

    // Layered distant ranges, far to near, each lighter with distance (aerial perspective).
    let roughness = sky[6].w;
    let tint = sky[7].rgb;
    let mist = sky[7].w;
    color = tier(color, h, ridge(flat, sky[6].x, 0.9, vec2<f32>(0.13, 0.71), roughness), mix(tint, haze, 0.62 + 0.25 * mist), haze);
    color = tier(color, h, ridge(flat, sky[6].y, 1.6, vec2<f32>(0.53, 0.29), roughness), mix(tint, haze, 0.38 + 0.25 * mist), haze);
    color = tier(color, h, ridge(flat, sky[6].z, 2.7, vec2<f32>(0.83, 0.47), roughness), mix(tint, haze, 0.12 * mist), haze);

    // Below and at the horizon the sky becomes the fog colour, so far terrain melts into it.
    let low = 1.0 - smoothstep(-0.03, max(sky[2].w, 0.005), h);
    color = mix(color, haze, low);

    let shaded = vec4<f32>(color * sky[0].w, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in, front), shaded);
    return out;
}
