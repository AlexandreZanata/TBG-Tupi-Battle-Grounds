// Cinematic sky dome (ENV04, ENV05), shared by the native Linux and Windows renderers.
// Gradient, haze band, distant ridgelines and two cloud layers from one tiling noise texture.
// Solar and lunar disks use independent directions shared with the celestial shadow key.
// No ray marching: a cumulus layer is shaded
// from its own density (thicker cores get darker bases) plus, on the high tier, one extra tap
// towards the sun for lit tops; a thin cirrus layer streaks above it.
import bevy_pbr::render::{
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
    forward_io::{VertexOutput, FragmentOutput},
};

// See `SkyDome::params` in game/scene/sky.rs for the layout.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sky: array<vec4<f32>, 14>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var noise_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var noise_sampler: sampler;

const CIRRUS_AXIS: vec2<f32> = vec2<f32>(0.955, 0.297);
const LUNAR_RADIUS: f32 = 0.0115;

// The direction field has no azimuth seam or singularity at the zenith.
fn stars(ray: vec3<f32>) -> f32 {
    let grid = ray * 208.0;
    let cell = vec3<i32>(floor(grid));
    var hash = (bitcast<u32>(cell.x) * 0x8da6b343u)
        ^ (bitcast<u32>(cell.y) * 0xd8163841u) ^ (bitcast<u32>(cell.z) * 0xcb1ab31fu);
    hash = (hash ^ (hash >> 13u)) * 0x5bd1e995u;
    hash = hash ^ (hash >> 15u);
    let offset = vec3<f32>(f32(hash & 31u), f32((hash >> 5u) & 31u), f32((hash >> 10u) & 31u));
    let center = vec3<f32>(0.37) + offset * 0.008;
    let pixel = min(length(fwidth(grid)) * 0.35, 0.12);
    let radius = 0.065 + f32((hash >> 15u) & 31u) * 0.001;
    let point = 1.0 - smoothstep(radius, radius + pixel + 0.02, length(fract(grid) - center));
    return point * step(0.82, f32(hash >> 24u) / 255.0);
}

fn moon_disk(ray: vec3<f32>, moon: vec3<f32>, right: vec3<f32>, sun: vec3<f32>) -> vec2<f32> {
    let up = cross(moon, right);
    let uv = vec2<f32>(dot(ray, right), dot(ray, up)) / LUNAR_RADIUS;
    let radius_squared = dot(uv, uv);
    let disk = 1.0 - smoothstep(0.85, 1.05, radius_squared);
    let normal = right * uv.x + up * uv.y - moon * sqrt(max(0.0, 1.0 - radius_squared));
    let incidence = dot(normal, sun);
    let terminator = smoothstep(-0.045, 0.090, incidence);
    // The sky image's unused alpha channel carries the moon albedo at every mip level.
    let surface_uv = vec2<f32>(0.5) + vec2<f32>(uv.x, -uv.y) * 0.40;
    let albedo = textureSampleLevel(noise_map, noise_sampler, surface_uv, 1.5).a;
    let diffuse = 0.40 + 0.60 * max(incidence, 0.0);
    return vec2<f32>(albedo * diffuse, disk * terminator);
}

fn shade_moon(color: vec3<f32>, ray: vec3<f32>, moon: vec3<f32>, sun: vec3<f32>, veil: f32) -> vec3<f32> {
    let cone = dot(ray, moon);
    let visible = sky[9].w * veil;
    if visible <= 0.001 || cone < 0.9985 {
        return color;
    }
    let night = 1.0 - sky[8].w;
    let elevation = smoothstep(0.0, 0.30, moon.y);
    let tint = mix(vec3<f32>(1.0, 0.60, 0.34), vec3<f32>(0.91, 0.96, 1.0), elevation);
    let air = mix(0.50, 1.0, elevation);
    let halo = smoothstep(0.9985, 1.0, cone);
    let halo_flux = 0.055 * halo * halo * sky[13].w * (0.18 + 0.82 * night);
    let background = color + tint * halo_flux * visible * air;
    if cone < 0.99991 {
        return background;
    }
    let tangent = normalize(sky[13].xyz + vec3<f32>(1e-6));
    let lunar = moon_disk(ray, moon, tangent, sun);
    let radiance = tint * lunar.x * air * mix(0.80, 1.72, night);
    return mix(background, radiance, visible * lunar.y);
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
    let sun = normalize(sky[8].xyz + vec3<f32>(1e-6));
    let sun_hue = normalize(sky[12].xyz + vec3<f32>(1e-4)) * 1.732;
    let daylight = sky[8].w;
    let moon = normalize(sky[9].xyz + vec3<f32>(1e-6));
    let mu = dot(ray, sun);
    let sun_side = pow(max(dot(flat, normalize(sun.xz + vec2<f32>(1e-5, 0.0))), 0.0), 3.0);
    let zenith = sky[0].rgb;
    let haze = sky[2].rgb;
    let horizon = mix(sky[1].rgb, sky[1].rgb * vec3<f32>(1.12, 1.0, 0.84), sun_side * sky[1].w);
    var color = mix(horizon, zenith, pow(clamp(h, 0.0, 1.0), 0.48));

    // Clouds on a plane overhead; sampled everywhere (uniform control flow), masked below.
    let quality = sky[5].z;
    let plane = ray.xz / (max(h, 0.0) + 0.12) * sky[5].w;
    let uv = plane * 0.42 + sky[10].xy;
    let billow_uv = plane * (0.42 * 2.3) + sky[10].zw + vec2<f32>(0.37, 0.11);
    let grain_uv = plane * (0.42 * 4.7) + sky[11].xy + vec2<f32>(0.71, 0.53);
    let broad = textureSample(noise_map, noise_sampler, uv).r;
    let billow = textureSample(noise_map, noise_sampler, billow_uv).g;
    let grain = textureSample(noise_map, noise_sampler, grain_uv).b;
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
            + textureSample(noise_map, noise_sampler, billow_uv + towards * 2.3).g * 0.29;
        lit = clamp(lit + (broad * 0.58 + billow * 0.29 - ahead) * (3.0 * daylight), 0.0, 1.0);
    }
    let cloud = mix(sky[4].rgb, sky[3].rgb * mix(vec3<f32>(1.0), sun_hue, 0.35 * daylight), lit);
    // Thin edges near the sun glow (silver lining).
    let lining = pow(max(mu, 0.0), 10.0) * (1.0 - thickness) * (0.65 * daylight);
    color = mix(color, cloud + sun_hue * lining, coverage);

    // High cirrus streaks drift faster in the same breeze.
    let streak_uv = vec2<f32>(dot(plane, CIRRUS_AXIS), dot(plane, vec2<f32>(-CIRRUS_AXIS.y, CIRRUS_AXIS.x))) * vec2<f32>(0.09, 0.55);
    let streak = textureSample(noise_map, noise_sampler, streak_uv + sky[11].zw + vec2<f32>(0.61, 0.23)).g;
    let cirrus = smoothstep(0.66, 0.93, streak) * 0.6 * sky[5].y * smoothstep(0.06, 0.40, h) * (1.0 - coverage);
    color = mix(color, sky[3].rgb * 1.04, cirrus);

    // Sun glow and disk, dimmed where cloud covers them.
    let veil = 1.0 - coverage * 0.75;
    let glow = pow(max(mu, 0.0), 6.0) * 0.16 + pow(max(mu, 0.0), 64.0) * 0.38;
    color += sun_hue * vec3<f32>(1.0, 0.88, 0.70) * glow * veil * daylight;
    let disk = smoothstep(0.99989, 0.99995, mu) * (1.0 - coverage * 0.92)
        * smoothstep(-0.016, 0.025, sun.y);
    color = mix(color, sun_hue * (2.2 + sky[12].w), disk);

    let night_veil = (1.0 - coverage * 0.98) * (1.0 - cirrus * 0.64);
    // The daylight check is material-wide, so star derivatives remain uniform.
    if daylight < 0.999 {
        let star_mask = (1.0 - daylight) * smoothstep(0.04, 0.30, h) * night_veil;
        color += vec3<f32>(0.72, 0.82, 1.0) * (stars(ray) * star_mask * 0.17);
    }
    color = shade_moon(color, ray, moon, sun, night_veil);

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
