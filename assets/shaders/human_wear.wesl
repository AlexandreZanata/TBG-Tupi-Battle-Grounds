// Human wear (ADR-0056, ART-017): recolours a wear module where its dye mask is set. The mask is
// the metallicRoughness texture's R channel, which glTF leaves unused; masked texels take the dye,
// keeping their painted detail as a luminance ratio, and the rest keeps the authored colour.
// Prepass and shadow passes use the standard material unchanged; the transit variant
// (`appearance/transit.rs`) adds the ancestral dissolve and takes its prepass from
// `transit_dissolve.wesl`.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@if(TRANSIT)
import bevy_pbr::render::mesh_bindings::mesh;

struct WearDye {
    // Linear dye colour; `w` is 1 for a dye, 0 for the natural colour.
    color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> dye: WearDye;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var mask_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var mask_sampler: sampler;

// Linear luminance of the light neutral albedo dyeable areas are painted in (ART-017).
const NEUTRAL: f32 = 0.5;

// Ancestral dissolve (ADR-0061), compiled only into the transit variant of this material
// (`appearance/transit.rs`); the same noise, palette and tag layout as `transit_dissolve.wesl`.
@if(TRANSIT) {
fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn value_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash31(i), hash31(i + vec3<f32>(1.0, 0.0, 0.0)), u.x),
                mix(hash31(i + vec3<f32>(0.0, 1.0, 0.0)), hash31(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash31(i + vec3<f32>(0.0, 0.0, 1.0)), hash31(i + vec3<f32>(1.0, 0.0, 1.0)), u.x),
                mix(hash31(i + vec3<f32>(0.0, 1.0, 1.0)), hash31(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

fn palette(index: u32) -> vec3<f32> {
    switch index {
        case 1u: { return vec3<f32>(0.34, 0.96, 0.90); }
        case 2u: { return vec3<f32>(0.32, 0.98, 0.80); }
        case 3u: { return vec3<f32>(0.36, 0.86, 1.00); }
        case 4u: { return vec3<f32>(0.68, 0.96, 1.00); }
        default: { return vec3<f32>(0.36, 0.92, 1.00); }
    }
}

fn dissolve_survive(world: vec3<f32>, tag: u32) -> f32 {
    if ((tag >> 20u) & 1u) != 0u {
        return 2.0;
    }
    let amount = f32(tag & 0xffu) / 255.0;
    if amount <= 0.0 { return 2.0; }
    let seed = f32((tag >> 8u) & 0xffu);
    let feet = f32(tag >> 21u) * 0.05 - 20.0;
    let height = clamp((world.y - feet) / 3.0, 0.0, 1.2);
    let p = world * 3.1 + vec3<f32>(seed * 1.71, seed * 0.37, seed * 2.93);
    let grain = 0.55 * value_noise(p) + 0.30 * value_noise(p * 2.13 + 7.1) + 0.15 * value_noise(p * 4.31 - 3.3);
    let sweep = (0.52 - height) * 0.28;
    return grain + sweep - mix(-0.08, 1.08, amount);
}

fn transit_emissive(world: vec3<f32>, tag: u32, survive: f32) -> vec3<f32> {
    let col = palette((tag >> 16u) & 0xfu);
    let feet = f32(tag >> 21u) * 0.05 - 20.0;
    let height = clamp((world.y - feet) / 2.8, 0.0, 1.25);
    if ((tag >> 20u) & 1u) != 0u {
        let charge = f32(tag & 0xffu) / 255.0;
        let band = exp(-pow((height - charge * 1.18) * 5.0, 2.0));
        let shimmer = 0.25 + 0.75 * value_noise(world * 5.2 + vec3<f32>(0.0, charge * 4.0, 0.0));
        return col * (0.26 * charge + 2.35 * band * (0.55 + 0.45 * shimmer));
    }
    let amount = f32(tag & 0xffu) / 255.0;
    if amount <= 0.0 { return vec3<f32>(0.0); }
    let aura = 1.0 - smoothstep(0.0, 0.18, survive);
    let hot = 1.0 - smoothstep(0.0, 0.058, survive);
    let body_charge = smoothstep(0.05, 0.85, amount) * 0.42;
    return col * (body_charge + aura * 1.9 + hot * hot * 4.2) + vec3<f32>(0.62, 0.94, 1.0) * (hot * hot * hot * 2.6);
}
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER) { visibility_range_dither(in.position, in.visibility_range_dither); }
    var transit_glow = vec3<f32>(0.0);
@if(TRANSIT) {
    let tag = mesh[in.instance_index].tag;
    let survive = dissolve_survive(in.world_position.xyz, tag);
    if survive < 0.0 { discard; }
    transit_glow = transit_emissive(in.world_position.xyz, tag, survive);
}
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let mask = textureSample(mask_texture, mask_sampler, in.uv).r * dye.color.w;
    let base = pbr.material.base_color.rgb;
    let detail = clamp(luma(base) / NEUTRAL, 0.0, 1.8);
    pbr.material.base_color = vec4<f32>(mix(base, dye.color.rgb * detail, mask), pbr.material.base_color.a);
    var lit = apply_pbr_lighting(pbr);
    lit = vec4<f32>(lit.rgb + transit_glow, lit.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, lit);
    return out;
}
