// Vegetation surface (ENV02, ENV07, ENV12): alpha cutout, camera-corridor canopy fade, and
// leaf lighting. Thin leaves transmit the actual sun (from the scene's directional light, so
// back-lighting always agrees with the visible sun and the shadows), with a soft sky/ground
// bounce so shaded crowns stay readable without lighting trunks.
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

import bevy_pbr::render::mesh_view_bindings::view;
import bevy_pbr::render::mesh_bindings::mesh;
import bevy_pbr::render::view_transformations::{frag_coord_to_uv, position_world_to_view};

@if(!PREPASS_PIPELINE)
import bevy_pbr::render::mesh_view_bindings::lights;

// The canopy fade lives in the mesh tag (scenery/canopy.rs `fade_tag`): fade level in the low
// byte, focus depth in metres in the next. These match `LEVELS` there and the hole of a faded
// crown, in screen heights, centred slightly above the focus.
const FADE_LEVELS: f32 = 12.0;
const HOLE_RADIUS: f32 = 0.20;
const HOLE_RISE: f32 = 0.05;

// A faded crown opens a dithered hole only where it covers the rider on screen and only in
// front of the rider; the rest of the crown keeps its silhouette. The pattern is identical in
// the depth prepass and the main pass, and the shadow pass never calls this.
fn discard_camera_cover(pixel: vec2<f32>, world: vec3<f32>, instance_index: u32) {
    let tag = mesh[instance_index].tag;
    let amount = f32(tag & 0xffu) / FADE_LEVELS;
    if amount <= 0.0 { return; }
    let focus = f32((tag >> 8u) & 0xffu);
    let depth = -position_world_to_view(world).z;
    let behind = smoothstep(focus - 0.6, focus + 0.6, depth);
    var offset = frag_coord_to_uv(pixel) - vec2<f32>(0.5, 0.5 - HOLE_RISE);
    offset.x *= view.viewport.z / max(view.viewport.w, 1.0);
    let reach = length(offset * vec2<f32>(1.0, 0.82));
    let hole = 1.0 - smoothstep(HOLE_RADIUS, HOLE_RADIUS * 1.9, reach);
    let threshold = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))));
    if threshold < amount * hole * (1.0 - behind) { discard; }
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER) { visibility_range_dither(in.position, in.visibility_range_dither); }
    discard_camera_cover(in.position.xy, in.world_position.xyz, in.instance_index);
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let color = pbr.material.base_color.rgb;
    let chlorophyll = smoothstep(0.008, 0.068, color.g - 0.76 * color.r);
    var sun = normalize(vec3<f32>(-0.48, 0.73, 0.49));
    var sun_color = vec3<f32>(1.0, 0.93, 0.80);
    if lights.n_directional_lights > 0u {
        sun = lights.directional_lights[0].direction_to_light;
        sun_color = normalize(lights.directional_lights[0].color.rgb + vec3<f32>(1e-4)) * 1.732;
    }
    // Light through thin leaves seen against the sun, strongest at grazing rims.
    let rim = 1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
    let back_view = smoothstep(-0.35, 0.85, dot(-pbr.V, sun));
    let sun_wrap = smoothstep(-0.45, 0.65, -dot(pbr.N, sun)) * 0.45 + 0.55;
    let transmit = (back_view * (0.28 + 0.72 * rim * rim) + 0.14 * sun_wrap) * chlorophyll;
    var lit = apply_pbr_lighting(pbr);
    // Transmitted light keeps the leaf's own hue (warmed by the sun), never a flat yellow glow.
    let sss = color * mix(vec3<f32>(0.70, 0.78, 0.30), sun_color * vec3<f32>(0.62, 0.66, 0.30), 0.5) * transmit * 0.68;
    let bounce = color * vec3<f32>(0.08, 0.13, 0.07) * chlorophyll * (0.5 - 0.5 * pbr.N.y);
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
    discard_camera_cover(in.position.xy, in.world_position.xyz, in.instance_index);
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
