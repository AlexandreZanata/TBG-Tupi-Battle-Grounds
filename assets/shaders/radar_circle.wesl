import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct RadarParams {
    uv_rect: vec4<f32>,
    rim_color: vec4<f32>,
    tint_color: vec4<f32>,
    flags: vec4<f32>, // x: mode (0=circle, 1=rounded rect), y: ring_thick, z: corner_uv, w: vignette
}

@group(1) @binding(0)
var<uniform> material: RadarParams;
@group(1) @binding(1)
var map_texture: texture_2d<f32>;
@group(1) @binding(2)
var map_sampler: sampler;

fn rounded_box_sdf(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = mix(material.uv_rect.xy, material.uv_rect.zw, in.uv);
    var map_col = textureSample(map_texture, map_sampler, uv);

    let p = in.uv - vec2<f32>(0.5);
    let dist = length(p);
    let sdf = select(
        dist - 0.492,
        rounded_box_sdf(p, vec2<f32>(0.488, 0.488), material.flags.z),
        material.flags.x > 0.5,
    );

    let aa = max(fwidth(sdf), 0.0025);
    let outer_alpha = 1.0 - smoothstep(-aa, aa, sdf);
    if outer_alpha <= 0.001 {
        discard;
    }

    let border_w = material.flags.y;
    let inner_mask = 1.0 - smoothstep(-border_w - aa, -border_w + aa, sdf);
    let rim_band = saturate(outer_alpha - inner_mask);

    // Subtle metallic sheen along the bezel from top-left highlight to bottom-right shadow
    let light_dir = normalize(vec2<f32>(-0.7, -0.7));
    let sheen = 0.85 + 0.30 * dot(normalize(p + vec2<f32>(1e-4)), light_dir);
    let rim_rgb = material.rim_color.rgb * sheen;

    // Subtle radar ring + hairline crosshair inside the circle
    var inner_rgb = map_col.rgb * material.tint_color.rgb;
    if material.flags.x < 0.5 {
        let mid_ring = 1.0 - smoothstep(0.0, 0.004, abs(dist - 0.245));
        let cross_x = (1.0 - smoothstep(0.0, 0.0025, abs(p.x))) * step(abs(p.y), 0.45);
        let cross_y = (1.0 - smoothstep(0.0, 0.0025, abs(p.y))) * step(abs(p.x), 0.45);
        let grid = clamp(mid_ring * 0.20 + max(cross_x, cross_y) * 0.12, 0.0, 0.25);
        inner_rgb = mix(inner_rgb, material.rim_color.rgb, grid);
    }

    // Soft inner edge vignette
    let vignette = mix(1.0, 1.0 - smoothstep(-0.14, -border_w, sdf) * material.flags.w, 1.0);
    inner_rgb *= vignette;

    let final_rgb = mix(inner_rgb, rim_rgb, rim_band);
    return vec4<f32>(final_rgb, outer_alpha * material.tint_color.a);
}
