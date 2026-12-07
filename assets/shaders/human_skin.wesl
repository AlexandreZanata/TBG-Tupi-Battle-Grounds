// Human skin (ADR-0047, ART-016): recolours the parametric family's neutral atlas through its mask
// (R skin, G iris, B lips, A scalp) and composes overlay masks from one shared layer array in the
// overlay UV space (TEXCOORD_1): brows, beard shadow, scalp hair, scars, paint, tattoos, freckles
// and age lines. Prepass and shadow passes use the standard material unchanged.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@if(TRANSIT)
import bevy_pbr::render::mesh_bindings::mesh;

struct HumanSkin {
    skin: vec4<f32>,
    reference: vec4<f32>,
    lip_reference: vec4<f32>,
    hair: vec4<f32>,
    eye: vec4<f32>,
    lip: vec4<f32>,
    paint: vec4<f32>,
    ink: vec4<f32>,
    layers_a: vec4<i32>,
    layers_b: vec4<i32>,
    amounts: vec4<f32>,
    // x: normal-map strength, y: baked occlusion strength (soft bodies fade the lean relief).
    relief: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> look: HumanSkin;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var mask_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var mask_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var layer_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var layer_sampler: sampler;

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

fn layer(index: i32, uv: vec2<f32>) -> f32 {
    if index < 0 {
        return 0.0;
    }
    return textureSample(layer_texture, layer_sampler, uv, index).r;
}

fn overlay_uv(in: VertexOutput) -> vec2<f32> {
@if(VERTEX_UVS_B) {
    return in.uv_b;
}
@if(!VERTEX_UVS_B) {
    return in.uv;
}
}

// Keeps the painted detail (pores, flush, folds) as a ratio to the reference skin, applied to the
// chosen tone; the ratio is bounded so a dark tone never blows out and a light one never crushes.
fn recolor(base: vec3<f32>, reference: vec3<f32>, wanted: vec3<f32>) -> vec3<f32> {
    let ratio = clamp(base / max(reference, vec3<f32>(1e-3)), vec3<f32>(0.0), vec3<f32>(2.2));
    return wanted * ratio;
}

fn compose(base: vec3<f32>, mask: vec4<f32>, uv: vec2<f32>) -> vec3<f32> {
    let skin = recolor(base, look.reference.rgb, look.skin.rgb);
    var color = mix(base, skin, mask.r);
    let iris_detail = luma(base) / max(look.skin.w, 1e-3);
    color = mix(color, look.eye.rgb * clamp(iris_detail, 0.0, 2.0), mask.g);
    color = mix(color, recolor(base, look.lip_reference.rgb, look.lip.rgb), mask.b);

    let wrinkles = layer(look.layers_b.w, uv) * look.amounts.y;
    color *= 1.0 - 0.22 * wrinkles * mask.r;
    let freckles = layer(look.layers_b.z, uv) * look.amounts.x;
    color = mix(color, color * vec3<f32>(0.62, 0.52, 0.45), freckles * mask.r);
    let scar = layer(look.layers_a.w, uv);
    color = mix(color, color * vec3<f32>(1.18, 1.0, 0.98) + vec3<f32>(0.025, 0.012, 0.01), scar * mask.r);

    let hair = look.hair.rgb;
    let scalp = layer(look.layers_a.z, uv) * look.amounts.w;
    color = mix(color, mix(color, hair, 0.85), scalp * max(mask.a, mask.r));
    let stubble = layer(look.layers_a.y, uv) * look.amounts.z;
    color = mix(color, mix(color, hair * 0.9, 0.75), stubble * mask.r);
    let brow = layer(look.layers_a.x, uv);
    color = mix(color, hair * 0.92, brow * 0.92 * mask.r);

    let tattoo = layer(look.layers_b.y, uv) * look.ink.a;
    color = mix(color, color * look.ink.rgb, tattoo * mask.r);
    let paint = layer(look.layers_b.x, uv) * look.paint.a;
    color = mix(color, look.paint.rgb, paint * mask.r);
    return color;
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
    let mask = textureSample(mask_texture, mask_sampler, in.uv);
    let base = pbr.material.base_color.rgb;
    pbr.material.base_color = vec4<f32>(compose(base, mask, overlay_uv(in)), pbr.material.base_color.a);
    // The atlas bakes a lean body's relief; skin and the garment over it soften together.
    pbr.N = normalize(mix(pbr.world_normal, pbr.N, look.relief.x));
    pbr.diffuse_occlusion = mix(vec3<f32>(1.0), pbr.diffuse_occlusion, look.relief.y);
    var lit = apply_pbr_lighting(pbr);
    lit = vec4<f32>(lit.rgb + transit_glow, lit.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, lit);
    return out;
}
