// Prehistoric botanical foliage lighting (ENV04/ENV09): alpha-cutout discard,
// warm sunlit golden-emerald subsurface backlight transmission, and soft sky/ground
// canopy bounce so shaded foliage crowns stay lush and never crush to dark gray.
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

@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> camera_fade: vec4<f32>;

fn discard_camera_cover(pixel: vec2<f32>) {
    if camera_fade.x > 0.0 {
        let threshold = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))));
        if threshold < camera_fade.x { discard; }
    }
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER) { visibility_range_dither(in.position, in.visibility_range_dither); }
    discard_camera_cover(in.position.xy);
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let color = pbr.material.base_color.rgb;
    let chlorophyll = smoothstep(0.008, 0.068, color.g - 0.76 * color.r);
    let sun = normalize(vec3<f32>(-0.48, 0.73, 0.49));
    // Warm translucent sunlight streaming through thin backlit leaves + grazing rim glow!
    let rim = 1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
    let back_view = smoothstep(-0.35, 0.85, dot(-pbr.V, sun));
    let sun_wrap = smoothstep(-0.45, 0.65, -dot(pbr.N, sun)) * 0.45 + 0.55;
    let transmit = (back_view * (0.28 + 0.72 * rim * rim) + 0.14 * sun_wrap) * chlorophyll;
    var lit = apply_pbr_lighting(pbr);
    // Subtle sunlit golden-emerald subsurface scattering + soft upward canopy bounce
    let sss = color * vec3<f32>(0.82, 0.72, 0.22) * transmit * 0.72;
    let bounce = color * vec3<f32>(0.10, 0.16, 0.08) * chlorophyll * (0.5 - 0.5 * pbr.N.y);
    lit = vec4<f32>(lit.rgb + sss + bounce, lit.a);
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
    // The visibility corridor is local to the player's camera. Keep the full tree shadow.
@if(MOTION_VECTOR_PREPASS || NORMAL_PREPASS)
    discard_camera_cover(in.position.xy);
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
}
