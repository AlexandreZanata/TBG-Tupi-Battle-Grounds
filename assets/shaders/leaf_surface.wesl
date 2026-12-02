// Broad leaf tissue transmits a little warm daylight at grazing back-lit angles.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    pbr.material.base_color = alpha_discard(pbr.material.flags, pbr.material.alpha_cutoff, pbr.material.base_color);
    let color = pbr.material.base_color.rgb;
    let chlorophyll = smoothstep(0.012, 0.085, color.g - 0.80 * color.r);
    let sun = vec3<f32>(-0.48, 0.73, 0.49);
    let rim = 1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
    let transmit = smoothstep(-0.40, 0.86, dot(-pbr.V, sun)) * rim * rim;
    var lit = apply_pbr_lighting(pbr);
    lit = vec4<f32>(lit.rgb + color * vec3<f32>(0.70, 0.55, 0.18) * transmit * chlorophyll, lit.a);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, lit);
    return out;
}
