// Cinematic sky dome (ENV04, ENV05), shared by the native Linux and Windows renderers.
// Gradient, haze band, regional distant landforms (ADR-0068) and two cloud layers from one
// tiling noise texture.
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
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sky: array<vec4<f32>, 20>;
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

// ---- Distant silhouettes (ADR-0068) -------------------------------------------------
// Each tier is a ring of landforms at a fixed radius around the region centre. The eye's
// offset from that centre gives true parallax: the nearer ring shifts more as the player
// walks. A feature family is drawn only when its weight is set (uniform branches), and every
// cell count is an integer number of features around the ring, so the azimuth wraps seamlessly.

const TAU: f32 = 6.28318531;
const DUNE_SPACING_M: f32 = 260.0;
const MESA_SPACING_M: f32 = 520.0;
const CONE_SPACING_M: f32 = 900.0;
const CROWN_SPACING_M: f32 = 16.0;
const FORT_SPACING_M: f32 = 300.0;

struct Ring {
    // Unit direction of the hit point from the region centre.
    dir: vec2<f32>,
    // Its bearing as a fraction of a full turn, in [0, 1).
    turn: f32,
    // Distance from the eye to the hit point.
    distance: f32,
}

fn ring(flat: vec2<f32>, radius: f32) -> Ring {
    let eye = sky[16].xy;
    let b = dot(eye, flat);
    let c = dot(eye, eye) - radius * radius;
    let s = -b + sqrt(max(b * b - c, 0.0));
    var r: Ring;
    r.dir = (eye + flat * s) / radius;
    r.turn = fract(atan2(r.dir.y, r.dir.x) / TAU + 1.0);
    r.distance = max(s, 1.0);
    return r;
}

fn salt(cell: f32, tag: u32) -> f32 {
    var h = (u32(cell) * 0x9e3779b1u) ^ (tag * 0x85ebca77u) ^ (u32(sky[16].w) * 0xc2b2ae3du);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h & 0xffffu) / 65535.0;
}

// Integer number of features of `spacing` metres around a ring of `radius` metres.
fn features(radius: f32, spacing: f32) -> f32 {
    return max(floor(TAU * radius / spacing * sky[6].w), 3.0);
}

fn tap(r: Ring, scale: f32, tier: u32) -> vec4<f32> {
    let seed = vec2<f32>(0.13 + 0.31 * f32(tier), 0.71 - 0.23 * f32(tier)) + sky[16].w * vec2<f32>(0.0137, 0.0071);
    return textureSampleLevel(noise_map, noise_sampler, r.dir * scale + seed, 0.0);
}

// Every family returns (height as a share of the tier height, horizontal facing): the facing
// is the tangential part of the visible face's normal, -1 for a face rising with the bearing.
fn hills(r: Ring, scale: f32, tier: u32) -> vec2<f32> {
    let n = tap(r, scale, tier);
    return vec2<f32>(0.25 + 0.75 * smoothstep(0.12, 0.88, n.r * 0.8 + n.b * 0.2), 0.0);
}

fn crest(t: f32, k: f32) -> f32 {
    return pow(clamp(min(t / k, (1.0 - t) / (1.0 - k)), 0.0, 1.0), 0.8);
}

fn dunes(r: Ring, radius: f32, tier: u32) -> vec2<f32> {
    let count = features(radius, DUNE_SPACING_M);
    let x = r.turn * count;
    let id = floor(x);
    let t = fract(x);
    // A long windward ramp and a short steep slip face.
    let k = 0.68 + 0.14 * salt(id, tier + 7u);
    let primary = crest(t, k) * (0.45 + 0.55 * salt(id, tier));
    let x2 = r.turn * count * 2.0;
    let t2 = fract(x2);
    let minor = crest(t2, 0.74) * (0.2 + 0.35 * salt(floor(x2), tier + 3u));
    if primary >= minor {
        return vec2<f32>(primary, select(1.0, -1.0, t < k));
    }
    return vec2<f32>(minor, select(1.0, -1.0, t2 < 0.74));
}

fn mesas(r: Ring, radius: f32, scale: f32, tier: u32, aa: f32) -> vec2<f32> {
    let count = features(radius, MESA_SPACING_M);
    let x = r.turn * count;
    let id = floor(x);
    let t = fract(x);
    let span = 0.12 + 0.2 * salt(id, tier + 12u);
    let centre = 0.5 + (salt(id, tier + 13u) - 0.5) * max(0.76 - 2.0 * span, 0.0);
    let e = max(aa * count * 1.5, 0.008);
    let d = abs(t - centre);
    let top = 1.0 - smoothstep(span, span + e, d);
    let talus = clamp(1.0 - (d - span) / 0.11, 0.0, 1.0);
    let butte = max(top, talus * talus * 0.4) * (0.55 + 0.45 * salt(id, tier + 14u))
        * step(salt(id, tier + 11u), 0.74);
    // Canyon walls between the buttes: flat-topped steps of the shared noise.
    let n = tap(r, scale * 0.7, tier).g;
    let wall = smoothstep(0.5, 0.53, n) * 0.42 + smoothstep(0.62, 0.64, n) * 0.2;
    return vec2<f32>(max(butte, wall), select(-1.0, 1.0, t > centre) * step(wall, butte));
}

fn peaks(r: Ring, scale: f32, tier: u32) -> vec2<f32> {
    let a = tap(r, scale, tier);
    let ahead = Ring(normalize(r.dir + vec2<f32>(-r.dir.y, r.dir.x) * 0.004), r.turn, r.distance);
    let b = tap(ahead, scale, tier);
    let ridge_a = 1.0 - abs(2.0 * a.r - 1.0);
    let ridge_b = 1.0 - abs(2.0 * b.r - 1.0);
    let fine = 1.0 - abs(2.0 * a.g - 1.0);
    let height = ridge_a * ridge_a * 0.8 + fine * fine * fine * 0.25;
    return vec2<f32>(height, -clamp((ridge_b - ridge_a) * 40.0, -1.0, 1.0));
}

fn cones(r: Ring, radius: f32, scale: f32, tier: u32) -> vec2<f32> {
    let count = features(radius, CONE_SPACING_M);
    let x = r.turn * count;
    let id = floor(x);
    let t = fract(x);
    let span = 0.22 + 0.14 * salt(id, tier + 22u);
    let centre = 0.5 + (salt(id, tier + 23u) - 0.5) * 0.12;
    let d = abs(t - centre) / span;
    let flank = pow(clamp(1.0 - d, 0.0, 1.0), 1.2) - (1.0 - smoothstep(0.0, 0.1, d)) * 0.07;
    let cone = flank * (0.62 + 0.38 * salt(id, tier + 24u)) * step(salt(id, tier + 21u), 0.6);
    // Dark basalt shelves between the cones.
    let n = tap(r, scale * 0.8, tier).g;
    let shelf = 0.12 + smoothstep(0.5, 0.53, n) * 0.16;
    return vec2<f32>(max(cone, shelf), select(-1.0, 1.0, t > centre) * step(shelf, cone));
}

fn canopy(r: Ring, radius: f32, scale: f32, tier: u32, aa: f32) -> vec2<f32> {
    let n = tap(r, scale * 0.6, tier);
    let rolling = 0.4 + 0.45 * smoothstep(0.2, 0.85, n.r);
    let count = features(radius, CROWN_SPACING_M);
    let x = r.turn * count;
    let id = floor(x);
    let t = fract(x);
    let across = 2.0 * t - 1.0;
    let dome = sqrt(max(1.0 - across * across, 0.0)) * (0.03 + 0.04 * salt(id, tier + 32u));
    let spire = pow(1.0 - abs(across), 2.4) * (0.08 + 0.07 * salt(id, tier + 33u))
        * step(salt(id, tier + 31u), 0.22);
    // Crowns fade into a soft fringe once they are smaller than a pixel.
    let resolved = 1.0 - smoothstep(0.25, 0.6, aa * count);
    let crown = max(dome, spire) * resolved + (n.b - 0.5) * 0.04 * (1.0 - resolved);
    return vec2<f32>(rolling + crown, across * resolved);
}

fn forts(r: Ring, radius: f32, scale: f32, tier: u32, aa: f32) -> vec2<f32> {
    let n = tap(r, scale * 0.8, tier);
    let ground = 0.2 + 0.4 * smoothstep(0.2, 0.9, n.r);
    let count = features(radius, FORT_SPACING_M);
    let x = r.turn * count;
    let id = floor(x);
    let t = fract(x);
    let tower = salt(id, tier + 42u) < 0.45;
    let span = select(0.16 + 0.16 * salt(id, tier + 43u), 0.035 + 0.03 * salt(id, tier + 43u), tower);
    let centre = 0.5 + (salt(id, tier + 44u) - 0.5) * max(0.8 - 2.0 * span, 0.0);
    let e = max(aa * count * 1.5, 0.003);
    let body = 1.0 - smoothstep(span, span + e, abs(t - centre));
    let tall = select(0.08 + 0.07 * salt(id, tier + 45u), 0.2 + 0.16 * salt(id, tier + 45u), tower);
    // Merlons along the top; a ruin has lost stretches of its wall.
    let teeth = select(30.0, 8.0, tower) / max(span, 0.02);
    let merlon = step(0.5, fract(t * teeth)) * 0.02 * (1.0 - smoothstep(0.2, 0.5, aa * count * teeth));
    let segment = floor(t * 7.0);
    let ruin = step(0.66, salt(id * 7.0 + segment, tier + 46u)) * step(salt(id, tier + 47u), 0.5);
    let present = step(salt(id, tier + 41u), 0.42);
    let structure = body * present * (tall + merlon) * (1.0 - ruin * 0.55);
    return vec2<f32>(ground + structure, select(-1.0, 1.0, t > centre) * step(0.001, structure));
}

fn gaps(r: Ring) -> f32 {
    let g = sky[19];
    let angle = atan2(r.dir.y, r.dir.x);
    var cut = 0.0;
    if g.y > 0.0 {
        let d = angle - g.x - TAU * round((angle - g.x) / TAU);
        cut = max(cut, exp(-d * d / (g.y * g.y)));
    }
    if g.w > 0.0 {
        let d = angle - g.z - TAU * round((angle - g.z) / TAU);
        cut = max(cut, exp(-d * d / (g.w * g.w)));
    }
    return 1.0 - sky[18].w * cut;
}

// The silhouette of one tier at this ring point: (height share, mean facing).
fn silhouette(r: Ring, tier: u32, aa: f32) -> vec2<f32> {
    let radius = sky[17][tier];
    let scale = (0.9 + 0.9 * f32(2u - tier)) * sky[6].w;
    let a = sky[14];
    let b = sky[15];
    var line = 0.0;
    var facing = 0.0;
    if a.x > 0.0 { let f = hills(r, scale, tier); line += a.x * f.x; facing += a.x * f.y; }
    if a.y > 0.0 { let f = dunes(r, radius, tier); line += a.y * f.x; facing += a.y * f.y; }
    if a.z > 0.0 { let f = mesas(r, radius, scale, tier, aa); line += a.z * f.x; facing += a.z * f.y; }
    if a.w > 0.0 { let f = peaks(r, scale, tier); line += a.w * f.x; facing += a.w * f.y; }
    if b.x > 0.0 { let f = cones(r, radius, scale, tier); line += b.x * f.x; facing += b.x * f.y; }
    if b.y > 0.0 { let f = canopy(r, radius, scale, tier, aa); line += b.y * f.x; facing += b.y * f.y; }
    if b.z > 0.0 { let f = forts(r, radius, scale, tier, aa); line += b.z * f.x; facing += b.z * f.y; }
    let total = max(a.x + a.y + a.z + a.w + b.x + b.y + b.z, 0.001);
    return vec2<f32>(line * gaps(r), clamp(facing / total, -1.0, 1.0));
}

// Haze over a ring grows with its distance, matching the fog's aerial perspective.
fn veil_at(radius: f32) -> f32 {
    return clamp(0.30 + 0.18 * log2(radius / 300.0), 0.25, 0.88);
}

fn draw_tier(
    color: vec3<f32>, flat: vec2<f32>, h: f32, tier: u32, aa: vec2<f32>,
    sun_flat: vec2<f32>, sun_side: f32, haze: vec3<f32>,
) -> vec3<f32> {
    let radius = sky[17][tier];
    let r = ring(flat, radius);
    let shape = silhouette(r, tier, aa.x);
    let height = sky[6][tier];
    let eye_y = sky[16].z;
    let line = (height * shape.x - eye_y) / r.distance;
    let base = -eye_y / r.distance;
    let cover = 1.0 - smoothstep(line - aa.y, line + aa.y, h);
    let altitude = (h * r.distance + eye_y) / max(height, 1.0);
    var tint = sky[7].rgb;
    let accent = sky[18].rgb;
    if sky[17].w < 0.999 {
        // Snow above an absolute snowline, ragged by the noise.
        let jitter = (tap(r, 7.0, tier + 3u).b - 0.5) * 0.14;
        tint = mix(tint, accent, smoothstep(sky[17].w - 0.03, sky[17].w + 0.03, altitude + jitter));
    }
    if sky[14].z > 0.0 {
        // Sandstone strata across mesas and canyon walls.
        let band = 0.5 + 0.5 * sin(altitude * 34.0 + r.dir.x * 2.0);
        tint = mix(tint, accent, band * 0.32 * min(sky[14].z, 1.0));
    }
    if sky[15].y > 0.0 {
        // Sunlit crowns along the top of a canopy.
        let crown = smoothstep(line - 0.008, line, h) * min(sky[15].y, 1.0);
        tint = mix(tint, accent, crown * 0.45);
    }
    let daylight = sky[8].w;
    let tangent = vec2<f32>(-r.dir.y, r.dir.x);
    let front = max(-dot(flat, sun_flat), 0.0);
    let flank = shape.y * dot(tangent, sun_flat);
    let lambert = clamp(0.58 + 0.3 * front + 0.38 * flank, 0.22, 1.3);
    var shaded = tint * mix(0.6, lambert, daylight) + sky[12].rgb * (0.06 * front * daylight);
    // A thin bright rim on crests seen against the sun.
    let rim = exp(-max(line - h, 0.0) / 0.0016) * sun_side * daylight;
    shaded += sky[12].rgb * tint * rim * 0.9;
    let foot = 1.0 - smoothstep(base, base + (line - base) * 0.6, h);
    let veil = clamp(veil_at(radius) + sky[7].w * 0.12 + foot * 0.26, 0.0, 0.97);
    return mix(color, mix(shaded, haze, veil), cover);
}

// Ash rising from span of the volcanic cones, drifting with the cloud layer.
fn plume(color: vec3<f32>, flat: vec2<f32>, h: f32, tier: u32, haze: vec3<f32>) -> vec3<f32> {
    let radius = sky[17][tier];
    let r = ring(flat, radius);
    let count = features(radius, CONE_SPACING_M);
    let x = r.turn * count;
    let id = floor(x);
    let t = fract(x);
    let smoking = step(salt(id, tier + 21u), 0.6) * step(salt(id, tier + 25u), 0.55);
    let height = max(sky[6][tier], 1.0);
    let apex = (0.62 + 0.38 * salt(id, tier + 24u)) * sky[15].x * 0.93;
    let rise = (h * r.distance + sky[16].z) / height - apex;
    let centre = 0.5 + (salt(id, tier + 23u) - 0.5) * 0.12 + max(rise, 0.0) * 0.05;
    let width = 0.012 + max(rise, 0.0) * 0.07;
    let along = (t - centre) / width;
    let wisp = textureSampleLevel(noise_map, noise_sampler,
        vec2<f32>(t * 5.0, rise * 1.7) + sky[10].xy * 1.3, 0.0).r;
    let density = exp(-along * along) * smoothstep(0.0, 0.04, rise) * (1.0 - smoothstep(0.35, 1.4, rise))
        * (0.55 + 0.6 * wisp) * smoking;
    let ash = mix(vec3<f32>(0.20, 0.18, 0.17), haze, 0.3 + 0.3 * clamp(rise, 0.0, 1.0));
    return mix(color, ash, clamp(density * sky[15].w, 0.0, 0.9));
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

    // Layered distant landforms, far to near, each hazier with distance (aerial perspective).
    let sun_flat = normalize(sun.xz + vec2<f32>(1e-5, 0.0));
    let aa = vec2<f32>(length(fwidth(flat)) / TAU, max(fwidth(h) * 0.75, 0.0006));
    color = draw_tier(color, flat, h, 0u, aa, sun_flat, sun_side, haze);
    if sky[15].x > 0.0 && sky[15].w > 0.0 {
        color = plume(color, flat, h, 0u, haze);
    }
    color = draw_tier(color, flat, h, 1u, aa, sun_flat, sun_side, haze);
    if sky[15].x > 0.0 && sky[15].w > 0.0 {
        color = plume(color, flat, h, 1u, haze);
    }
    color = draw_tier(color, flat, h, 2u, aa, sun_flat, sun_side, haze);

    // Below and at the horizon the sky becomes the fog colour, so far terrain melts into it.
    let low = 1.0 - smoothstep(-0.03, max(sky[2].w, 0.005), h);
    color = mix(color, haze, low);

    let shaded = vec4<f32>(color * sky[0].w, 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input_from_standard_material(in, front), shaded);
    return out;
}
