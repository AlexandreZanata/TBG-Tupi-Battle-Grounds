// Splat-mapped terrain (ADR-0025): four tiled layers (grass, forest soil,
// dirt path, wet soil) from three texture arrays, blended per pixel by the
// vertex weights sharpened with each layer's height, so grass overgrows
// path edges naturally instead of fading into them. A world-space macro
// tint breaks up repetition. Lighting is Bevy's standard PBR.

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

    var albedo = array<vec4<f32>, 4>();
    var normal = array<vec3<f32>, 4>();
    var orm = array<vec3<f32>, 4>();
    var height = vec4<f32>(0.0);
    for (var layer = 0u; layer < 4u; layer = layer + 1u) {
        let uv = world / terrain.tiling[layer];
        albedo[layer] = textureSample(albedo_array, terrain_sampler, uv, layer);
        normal[layer] = textureSample(normal_array, normal_sampler, uv, layer).xyz * 2.0 - 1.0;
        orm[layer] = textureSample(orm_array, orm_sampler, uv, layer).xyz;
        // Score = height * factor + weight, for layers present at this point
        // (docs/assets/TERRAIN-TEXTURES.md).
        height[layer] = select(-1.0, albedo[layer].a * terrain.settings.w + weights[layer], weights[layer] > 0.0);
    }
    // Height blending: only layers near the highest score show.
    let peak = max(max(height.x, height.y), max(height.z, height.w)) - terrain.settings.x;
    var blend = max(height - vec4<f32>(peak), vec4<f32>(0.0));
    blend = blend / max(blend.x + blend.y + blend.z + blend.w, 1e-4);

    var color = vec3<f32>(0.0);
    var tangent_normal = vec3<f32>(0.0);
    var surface = vec3<f32>(0.0);
    for (var layer = 0u; layer < 4u; layer = layer + 1u) {
        color = color + albedo[layer].rgb * blend[layer];
        tangent_normal = tangent_normal + normal[layer] * blend[layer];
        surface = surface + orm[layer] * blend[layer];
    }
    // Macro variation: a slow world-space tint so repeats do not line up.
    let macro_tint = value_noise(world * 0.045) * 0.65 + value_noise(world * 0.17) * 0.35;
    color = color * mix(1.0, 0.82 + 0.36 * macro_tint, terrain.settings.z);

    pbr_input.material.base_color = vec4<f32>(color, 1.0);
    pbr_input.material.perceptual_roughness = clamp(surface.g, 0.04, 1.0);
    pbr_input.material.metallic = 0.0;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * surface.r;

    // World-aligned tangent frame. u follows +X; the maps' +Y is the image
    // top, which is -Z because v grows with +Z (OpenGL convention).
    let n = normalize(pbr_input.world_normal);
    let t = normalize(vec3<f32>(1.0, 0.0, 0.0) - n * n.x);
    let b = cross(n, t);
    let strength = terrain.settings.y;
    pbr_input.N = normalize(t * tangent_normal.x * strength + b * tangent_normal.y * strength + n * max(tangent_normal.z, 0.1));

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
