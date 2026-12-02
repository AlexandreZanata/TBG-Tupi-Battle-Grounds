// Splat-mapped terrain (ADR-0025 + AAA Visual Polish): six tiled layers
// (grass, forest soil, dirt path, wet soil, bedrock, gravel) from three texture arrays,
// height-blended per pixel so grass naturally overgrows path edges. Multi-scale
// world-space macro tonal variation, subtle canopy-edge dappled shade and wet
// shoreline roughness keep performance identical with rich organic realism.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct TerrainParams {
    // Meters per texture repeat for each layer.
    tiling: vec4<f32>,
    // x: height-blend depth, y: normal strength, z: macro tint strength,
    // w: height factor of the blend score.
    settings: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var albedo_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var terrain_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var orm_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var orm_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<uniform> terrain: TerrainParams;

fn hash(cell: vec2<f32>) -> f32 {
    return fract(sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn value_noise(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let f = fract(at);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash(cell);
    let b = hash(cell + vec2<f32>(1.0, 0.0));
    let c = hash(cell + vec2<f32>(0.0, 1.0));
    let d = hash(cell + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm3(at: vec2<f32>) -> f32 {
    return value_noise(at) * 0.55
        + value_noise(at * 2.13 + vec2<f32>(17.3, 9.1)) * 0.30
        + value_noise(at * 4.41 + vec2<f32>(5.7, 23.8)) * 0.15;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xz;

    var weights = vec4<f32>(1.0, 0.0, 0.0, 0.0);
@if(VERTEX_COLORS) {
    weights = in.color;
}

    let drift = vec2<f32>(value_noise(world * 0.13), value_noise(world * 0.096 + 51.0));
    let warped = world + (drift - 0.5) * 2.4;
    var albedo = array<vec4<f32>, 4>();
    var normal = array<vec3<f32>, 4>();
    var orm = array<vec3<f32>, 4>();
    var height = vec4<f32>(0.0);
    for (var layer = 0u; layer < 4u; layer = layer + 1u) {
        // A distinct grain direction for each substrate and continuous macro warping
        // break the square repeat while keeping adjacent chunks seamless.
        let axes = array<vec2<f32>, 4>(vec2<f32>(0.8, 0.6), vec2<f32>(0.6, -0.8),
                                       vec2<f32>(0.96, -0.28), vec2<f32>(0.28, 0.96));
        let axis = axes[layer];
        let rotated = vec2<f32>(dot(warped, axis), dot(warped, vec2<f32>(-axis.y, axis.x)));
        let uv = rotated / terrain.tiling[layer];
        albedo[layer] = textureSample(albedo_array, terrain_sampler, uv, layer);
        let detail_n = textureSample(normal_array, normal_sampler, uv, layer).xyz * 2.0 - 1.0;
        normal[layer] = vec3<f32>(axis.x * detail_n.x + axis.y * detail_n.y,
                                  -axis.y * detail_n.x + axis.x * detail_n.y, detail_n.z);
        orm[layer] = textureSample(orm_array, orm_sampler, uv, layer).xyz;
        height[layer] = select(-1.0, albedo[layer].a * terrain.settings.w + weights[layer], weights[layer] > 0.0);
    }

    // Height blending: crisp organic grass-over-path and pebble-over-mud edges.
    let peak = max(max(height.x, height.y), max(height.z, height.w)) - terrain.settings.x;
    var blend = max(height - vec4<f32>(peak), vec4<f32>(0.0));
    blend = blend / max(blend.x + blend.y + blend.z + blend.w, 1e-4);

    var color = vec3<f32>(0.0);
    var tangent_normal = vec3<f32>(0.0);
    var surface = vec3<f32>(0.0);
    var pixel_height = 0.0;
    for (var layer = 0u; layer < 4u; layer = layer + 1u) {
        color = color + albedo[layer].rgb * blend[layer];
        tangent_normal = tangent_normal + normal[layer] * blend[layer];
        surface = surface + orm[layer] * blend[layer];
        pixel_height = pixel_height + albedo[layer].a * blend[layer];
    }

    // Multi-scale world-space color variation (warm sunlit meadow patches vs cool mossy patches).
    let macro_warm = fbm3(world * 0.042);
    let macro_patch = fbm3(world * 0.14 + vec2<f32>(41.2, 13.6));
    let sunlit_tint = mix(vec3<f32>(0.80, 0.89, 0.80), vec3<f32>(1.14, 1.08, 0.90), macro_warm);
    let patch_value = 0.86 + 0.28 * macro_patch;
    color = color * mix(vec3<f32>(1.0), sunlit_tint * patch_value, terrain.settings.z);

    // Subtle dappled canopy shadow near forest soil and grove borders (zero extra lights).
    let canopy_zone = smoothstep(0.15, 0.80, weights.y + smoothstep(0.62, 0.85, macro_warm) * 0.18);
    let leaf_dapple = smoothstep(0.32, 0.68, fbm3(world * 0.55 + vec2<f32>(7.1, 3.4)));
    let dapple_shade = mix(1.0, 0.72 + 0.28 * leaf_dapple, canopy_zone * 0.65);
    color = color * dapple_shade;
    let turf_luma = dot(color, vec3<f32>(0.27, 0.62, 0.11));
    color = mix(color, vec3<f32>(turf_luma * 1.07, turf_luma, turf_luma * 0.93), 0.24 * blend.x);

    var rock_field = 0.0;
    var contact = 0.0;
@if(VERTEX_UVS_A) {
    rock_field = in.uv.x;
    contact = in.uv.y;
}
    // Broad exposed stone beds alternate with roost gravel; the same strata become
    // mineral-dark basalt beneath the den. A raised pebble survives at the transition.
    let stone_uv = warped / 2.75;
    let du = dpdx(stone_uv);
    let dv = dpdy(stone_uv);
    if abs(rock_field) > 0.01 {
        let gravel = smoothstep(0.37, 0.64, macro_patch + (pixel_height - 0.5) * 0.22)
            * smoothstep(0.0, 0.44, rock_field);
        let bed_color = textureSampleGrad(albedo_array, terrain_sampler, stone_uv, 4, du, dv);
        let bed_n = textureSampleGrad(normal_array, normal_sampler, stone_uv, 4, du, dv).xyz;
        let bed_surface = textureSampleGrad(orm_array, orm_sampler, stone_uv, 4, du, dv).xyz;
        let gravel_color = textureSampleGrad(albedo_array, terrain_sampler, stone_uv, 5, du, dv);
        let gravel_n = textureSampleGrad(normal_array, normal_sampler, stone_uv, 5, du, dv).xyz;
        let gravel_surface = textureSampleGrad(orm_array, orm_sampler, stone_uv, 5, du, dv).xyz;
        let geological = mix(bed_color, gravel_color, gravel);
        let relief = mix(bed_n, gravel_n, gravel) * 2.0 - 1.0;
        let exposure = abs(rock_field) * (0.55 + 0.65 * macro_patch);
        let stone = smoothstep(0.16, 0.77, exposure + (geological.a - pixel_height) * 0.28)
            * smoothstep(0.0, 0.17, abs(rock_field));
        let patina = select(vec3<f32>(0.32, 0.38, 0.38), vec3<f32>(0.92, 0.98, 0.95), rock_field > 0.0);
        color = mix(color, geological.rgb * patina * patch_value, stone * 0.84);
        tangent_normal = mix(tangent_normal, vec3<f32>(relief.xy * 0.55, relief.z), stone);
        surface = mix(surface, mix(bed_surface, gravel_surface, gravel), stone);
    }
    // Soil immediately below a trunk, stone, fence or building retains a soft contact foot.
    color *= 1.0 - 0.15 * contact;

    // Damp shoreline darkening and sheen along wet soil banks.
    let wetness = blend.w;
    color = color * mix(1.0, 0.82, wetness * 0.65);
    let micro_rough = clamp(surface.g - (pixel_height - 0.5) * 0.06 - wetness * 0.26, 0.18, 0.98);

    pbr_input.material.base_color = vec4<f32>(color, 1.0);
    pbr_input.material.perceptual_roughness = micro_rough;
    pbr_input.material.metallic = 0.0;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * mix(0.32, 1.0, surface.r) * (1.0 - 0.25 * contact);

    // World-aligned tangent frame (OpenGL normal convention).
    let n = normalize(pbr_input.world_normal);
    let t = normalize(vec3<f32>(1.0, 0.0, 0.0) - n * n.x);
    let b = cross(n, t);
    let strength = terrain.settings.y;
    pbr_input.N = normalize(t * tangent_normal.x * strength + b * tangent_normal.y * strength + n * max(tangent_normal.z, 0.12));

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
