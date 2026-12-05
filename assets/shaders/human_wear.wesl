// Human wear (ADR-0048, ART-017): recolours a wear module where its dye mask is set. The mask is
// the metallicRoughness texture's R channel, which glTF leaves unused; masked texels take the dye,
// keeping their painted detail as a luminance ratio, and the rest keeps the authored colour.
// Prepass and shadow passes use the standard material unchanged.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct WearDye {
    // Linear dye colour; `w` is 1 for a dye, 0 for the natural colour.
    color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> dye: WearDye;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var mask_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var mask_sampler: sampler;

// Linear luminance of the light neutral albedo dyeable areas are painted in (ART-017).
const NEUTRAL: f32 = 0.5;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER) { visibility_range_dither(in.position, in.visibility_range_dither); }
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let mask = textureSample(mask_texture, mask_sampler, in.uv).r * dye.color.w;
    let base = pbr.material.base_color.rgb;
    let detail = clamp(luma(base) / NEUTRAL, 0.0, 1.8);
    pbr.material.base_color = vec4<f32>(mix(base, dye.color.rgb * detail, mask), pbr.material.base_color.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
