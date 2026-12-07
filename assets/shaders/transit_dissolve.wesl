// Ancestral dissolve (ADR-0061): a traveller, mount and gear break into light and come back.
//
// Everything per instance lives in the mesh tag (`transit/dissolve.rs` `pack`), so the shared
// material is never written and every traveller keeps its own progress, noise seed and palette:
//   bits 0-7   dissolve amount (0 whole .. 255 gone), or charge wave progress when bit 20 is set
//   bits 8-15  seed of this effect
//   bits 16-19 palette (0 default, 1 city, 2 forest, 3 basin, 4 highlands)
//   bit 20     1 while Preparing (cyan activation sweep, no discard), 0 while Dissolving/Materializing
//   bits 21-31 height of the feet above -20 m, in 5 cm steps
// The same discard runs in the main pass, the depth/motion/normal prepass and the shadow pass,
// so the silhouette, the shadow and the temporal history agree. Cut-out fragments burn along
// a vivid two-tier glowing cyan rim in the portal's own palette.
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@if(PREPASS_PIPELINE)
import bevy_pbr::{prepass::io as prepass_io, render::pbr_prepass_functions};

import bevy_pbr::render::mesh_bindings::mesh;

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

// Survive margin in [0, 1.5] for a kept fragment, or < 0 for one that is discarded.
// When bit 20 (charging) is set, never discards; returns > 1.0 so the main pass renders the scan wave.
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
    // Organic 3-octave FBM noise; the upper silhouette dissolves first and feet condense first.
    let grain = 0.55 * value_noise(p) + 0.30 * value_noise(p * 2.13 + 7.1) + 0.15 * value_noise(p * 4.31 - 3.3);
    let sweep = (0.52 - height) * 0.28;
    return grain + sweep - mix(-0.08, 1.08, amount);
}

@if(!PREPASS_PIPELINE)
fn transit_emissive(world: vec3<f32>, tag: u32, survive: f32) -> vec3<f32> {
    let col = palette((tag >> 16u) & 0xfu);
    let feet = f32(tag >> 21u) * 0.05 - 20.0;
    let height = clamp((world.y - feet) / 2.8, 0.0, 1.25);
    if ((tag >> 20u) & 1u) != 0u {
        // Phase 1 activation sweep: a luminous cyan band climbs the silhouette.
        let charge = f32(tag & 0xffu) / 255.0;
        let band = exp(-pow((height - charge * 1.18) * 5.0, 2.0));
        let shimmer = 0.25 + 0.75 * value_noise(world * 5.2 + vec3<f32>(0.0, charge * 4.0, 0.0));
        return col * (0.26 * charge + 2.35 * band * (0.55 + 0.45 * shimmer));
    }
    let amount = f32(tag & 0xffu) / 255.0;
    if amount <= 0.0 { return vec3<f32>(0.0); }
    // Two-tier glowing dissolution frontier: broad saturated cyan aura + white-hot burning cut edge.
    let aura = 1.0 - smoothstep(0.0, 0.18, survive);
    let hot = 1.0 - smoothstep(0.0, 0.058, survive);
    let body_charge = smoothstep(0.05, 0.85, amount) * 0.42;
    return col * (body_charge + aura * 1.9 + hot * hot * 4.2) + vec3<f32>(0.62, 0.94, 1.0) * (hot * hot * hot * 2.6);
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER) { visibility_range_dither(in.position, in.visibility_range_dither); }
    let tag = mesh[in.instance_index].tag;
    let survive = dissolve_survive(in.world_position.xyz, tag);
    if survive < 0.0 { discard; }
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    var lit = apply_pbr_lighting(pbr);
    let glow = transit_emissive(in.world_position.xyz, tag, survive);
    lit = vec4<f32>(lit.rgb + glow, lit.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, lit);
    return out;
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: prepass_io::VertexOutput) -> prepass_io::FragmentOutput {
    var out: prepass_io::FragmentOutput;
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    pbr_prepass_functions::prepass_sample_color_and_alpha_discard(in);
    if dissolve_survive(in.world_position.xyz, mesh[in.instance_index].tag) < 0.0 { discard; }
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(in.world_position, in.previous_world_position);
@if(NORMAL_PREPASS)
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: prepass_io::VertexOutput) {
    pbr_prepass_functions::prepass_sample_color_and_alpha_discard(in);
    if dissolve_survive(in.world_position.xyz, mesh[in.instance_index].tag) < 0.0 { discard; }
}
