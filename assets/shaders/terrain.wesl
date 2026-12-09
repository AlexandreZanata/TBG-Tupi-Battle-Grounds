// Splat-mapped terrain (ADR-0025 + AAA Visual Polish): six tiled layers
// (grass, forest soil, dirt path, wet soil, bedrock, gravel) from three texture arrays,
// height-blended per pixel so grass naturally overgrows path edges and thins to
// tussocks at a worn route rim. Multi-scale world-space macro tonal variation,
// texture-scale occlusion in direct light, trodden route treads, subtle canopy-edge
// dappled shade and wet shoreline roughness add no texture binding or render pass.

import bevy_pbr::render::{
    mesh_view_bindings::{globals, view},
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
    // Linear color of each surface layer's 1x1 mip, read once on the CPU.
    means: array<vec4<f32>, 4>,
    // ADR-0065: optional biome ground tint (rgb linear target, w blend factor; 0 = untouched Frontier).
    biome_tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var albedo_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var terrain_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var orm_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var orm_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<uniform> terrain: TerrainParams;

// Continuous inexpensive cell field, used only for the small moving canopy shadows.
fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    let h = q + dot(q, q.yzx + 33.33);
    return fract((h.x + h.y) * h.z);
}

fn leaf_field(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), t.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + 1.0), t.x), t.y);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xz;

    var weights = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    var route_distance = 3.0;
@if(VERTEX_COLORS) {
    weights = vec4<f32>(in.color.rgb, max(0.0, 1.0 - dot(in.color.rgb, vec3<f32>(1.0))));
    route_distance = in.color.a * 3.0;
}

    // Broad variation is interpolated from the continuous one-metre ground lattice.
    var field = vec2<f32>(0.5);
@if(VERTEX_UVS_B) { field = in.uv_b; }
    let macro_warm = field.x;
    let macro_patch = field.y;
    let warped = world + (field - 0.5) * vec2<f32>(3.7, 3.1);
    let dx = dpdx(warped);
    let dy = dpdy(warped);
    let axes = array<vec2<f32>, 4>(vec2<f32>(0.8, 0.6), vec2<f32>(0.6, -0.8),
                                   vec2<f32>(0.96, -0.28), vec2<f32>(0.28, 0.96));
    var uvs = array<vec2<f32>, 4>();
    var us = array<vec2<f32>, 4>();
    var vs = array<vec2<f32>, 4>();
    var albedo = array<vec4<f32>, 4>();
    var height = vec4<f32>(-1.0);
    let leading = max(max(weights.x, weights.y), max(weights.z, weights.w));
    var dominant = 0u;
    // Sub-metre organic boundary breakup hides the 1 m vertex lattice along dirt paths
    // and plaza rims while preserving pure layer interiors.
    let meander = (leaf_field(world * 0.90 + vec2<f32>(3.1, 7.7)) - 0.5) * 0.30
                + (leaf_field(world * 2.30) - 0.5) * 0.16
                + (leaf_field(world * 5.50 + vec2<f32>(11.0, 5.0)) - 0.5) * 0.12;
    // The worn rim where turf meets a route: 1 where both hold the same vertex weight.
    let rim = clamp(4.0 * weights.x * weights.z, 0.0, 1.0);
    for (var layer = 0u; layer < 4u; layer = layer + 1u) {
        if weights[layer] < 0.004 { continue; }
        if weights[layer] == leading { dominant = layer; }
        let axis = axes[layer] / terrain.tiling[layer];
        let basis = mat2x2<f32>(vec2<f32>(axis.x, -axis.y), vec2<f32>(axis.y, axis.x));
        uvs[layer] = basis * warped;
        us[layer] = basis * dx;
        vs[layer] = basis * dy;
        albedo[layer] = textureSampleGrad(albedo_array, terrain_sampler, uvs[layer], layer, us[layer], vs[layer]);
        let boundary = weights[layer] * (1.0 - weights[layer]) * 4.0;
        let layer_jit = (leaf_field(world * 1.65 + vec2<f32>(f32(layer) * 17.3, f32(layer) * 9.1)) - 0.5) * 0.18;
        var relief = albedo[layer].a * terrain.settings.w;
        if layer == 0u {
            // The turf edge meanders below the lattice scale, and toward a route the
            // turf thins to its tallest tussocks, which stay as separate tufts on bare
            // earth instead of fading into it. The other layers share one score, so only
            // a turf-only offset moves the boundary.
            relief += meander * boundary + (albedo[layer].a - 0.72) * 0.9 * rim;
        }
        height[layer] = relief + weights[layer] + layer_jit * boundary * 0.42;
    }

    // Height blending: crisp organic grass-over-path and pebble-over-mud edges.
    let peak = max(max(height.x, height.y), max(height.z, height.w)) - terrain.settings.x;
    var blend = max(height - vec4<f32>(peak), vec4<f32>(0.0));
    blend = blend / max(blend.x + blend.y + blend.z + blend.w, 1e-4);

    // Contrast gain per layer: grass, forest soil, dirt path, wet soil.
    let detail_gain = array<f32, 4>(1.4, 1.2, 1.4, 1.0);
    var color = vec3<f32>(0.0);
    var tangent_normal = vec3<f32>(0.0);
    var surface = vec3<f32>(0.0);
    var pixel_height = 0.0;
    for (var layer = 0u; layer < 4u; layer = layer + 1u) {
        if blend[layer] < 0.003 { continue; }
        let n = textureSampleGrad(normal_array, normal_sampler, uvs[layer], layer, us[layer], vs[layer]).xyz * 2.0 - 1.0;
        let axis = axes[layer];
        let detail = vec3<f32>(axis.x * n.x - axis.y * n.y, axis.y * n.x + axis.x * n.y, n.z);
        // Distance filters the fine texture toward its mean. A gain around the layer's own
        // mean colour (its last mip, decoded once on the CPU) keeps blades, clumps and
        // pebbles readable from the gameplay camera without touching the mip selection.
        let mean = terrain.means[layer].rgb;
        let relative = albedo[layer].rgb / max(mean, vec3<f32>(0.02));
        color += mean * pow(relative, vec3<f32>(detail_gain[layer])) * blend[layer];
        tangent_normal += detail * blend[layer];
        surface += textureSampleGrad(orm_array, orm_sampler, uvs[layer], layer, us[layer], vs[layer]).xyz * blend[layer];
        pixel_height += albedo[layer].a * blend[layer];
    }
    // Texture-scale occlusion also shades direct sun, so tussock gaps, pebble rims and
    // leaf edges keep their relief in full light; ambient occlusion alone goes flat there.
    color *= mix(1.0, surface.r, 0.55);

    // A counter-rotated, eight-metre colour layer breaks repeated grass tufts and trail stones.
    let broad_basis = mat2x2<f32>(vec2<f32>(0.094, -0.071), vec2<f32>(0.071, 0.094));
    let broad = textureSampleGrad(albedo_array, terrain_sampler, broad_basis * world + field * 0.28,
                                  dominant, broad_basis * dx, broad_basis * dy).rgb;
    let luminance_axis = vec3<f32>(0.24, 0.64, 0.12);
    let broad_value = dot(broad, luminance_axis);
    let fine_value = dot(albedo[dominant].rgb, luminance_axis);
    color *= clamp((0.19 + broad_value) / (0.19 + fine_value), 0.76, 1.24);
    let sunlit_tint = mix(vec3<f32>(0.78, 0.89, 0.86), vec3<f32>(1.15, 1.07, 0.88), macro_warm);
    let patch_value = 0.80 + 0.40 * macro_patch;
    let biome_drift = leaf_field(world * 0.055 + vec2<f32>(13.4, 7.1));
    let macro_drift = mix(vec3<f32>(0.91, 0.96, 0.94), vec3<f32>(1.08, 1.03, 0.93), biome_drift);
    color *= mix(vec3<f32>(1.0), sunlit_tint * patch_value * macro_drift, terrain.settings.z);
    let canopy = smoothstep(0.14, 0.79, weights.y + 0.14 * (1.0 - macro_patch));
    if canopy > 0.015 {
        let sway = vec2<f32>(sin(globals.time * 0.48 + world.y * 0.21), cos(globals.time * 0.38 + world.x * 0.16));
        let freckle = leaf_field(world * vec2<f32>(0.95, 1.41) + sway * 0.11 + field * 2.6);
        let shafts = smoothstep(0.45, 0.72, freckle);
        color *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.76, 0.83, 0.85), vec3<f32>(1.13, 1.055, 0.92), shafts), canopy);
    }
    let turf_luma = dot(color, vec3<f32>(0.27, 0.62, 0.11));
    color = mix(color, vec3<f32>(turf_luma * 1.05, turf_luma, turf_luma * 0.94), 0.10 * blend.x);
    // Frontier turf reads as living leaf green in full sun instead of dry straw. The turf
    // texture is already leaf green, so only a light pull remains; the warm patches take
    // most of it, so the meadow keeps its cool and warm drift.
    color *= mix(vec3<f32>(1.0), vec3<f32>(0.84, 1.015, 0.82), blend.x * (0.40 + 0.60 * macro_warm));
    // Lawn patchiness between the texture repeat and the one-metre lattice: cooler,
    // denser turf alternates with warmer, sun-dried patches.
    let lawn = leaf_field(world * 0.85 + field * 1.7);
    color *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.88, 0.94, 0.96), vec3<f32>(1.10, 1.05, 0.90), lawn), blend.x * 0.8);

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
    // Trodden routes: feet pack a smoother, darker tread along the centre line, loose
    // grit gathers on the shoulders and at the rim, and the earth just inside the turf
    // stays damp and dark.
    if blend.z > 0.025 {
        let scuff = leaf_field(world * 0.68 + field * 0.49);
        let tread = (1.0 - smoothstep(0.10, 1.10, route_distance + (scuff - 0.5) * 0.60)) * blend.z;
        let gravel_scale = 0.49;
        let grit = textureSampleGrad(albedo_array, terrain_sampler, warped * gravel_scale, 5,
                                     dx * gravel_scale, dy * gravel_scale);
        let pockets = max(rim, smoothstep(0.45, 0.70, macro_patch));
        let loose = smoothstep(0.52, 0.80, grit.a) * (blend.z - tread) * (0.35 + 0.65 * pockets);
        color = mix(color, grit.rgb * vec3<f32>(1.10, 1.0, 0.86), loose * 0.42);
        let damp = rim * blend.z;
        // Loose dry dust drifts over packed earth in patches finer than the texture repeat.
        let dust = leaf_field(world * 1.30 + field * 2.1) * 0.6 + leaf_field(world * 3.10) * 0.4;
        let dusty = smoothstep(0.48, 0.80, dust) * (blend.z - tread);
        let packed = (1.0 - smoothstep(0.22, 0.50, dust)) * blend.z;
        color *= mix(vec3<f32>(1.0), vec3<f32>(1.15, 1.11, 1.05), dusty);
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.90, 0.90, 0.91), packed);
        surface.g += 0.06 * dusty - 0.05 * packed;
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.84, 0.85, 0.86), tread);
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.74, 0.72, 0.70), damp * 0.80);
        tangent_normal = vec3<f32>(tangent_normal.xy * (1.0 - 0.45 * tread), tangent_normal.z);
        surface.g -= 0.10 * tread + 0.10 * damp;
    }
    // Soil immediately below a trunk, stone, fence or building retains a soft contact foot.
    color *= 1.0 - 0.23 * contact;

    // Damp shoreline darkening and genuine flat mirror-wet standing puddles in wet_soil basins.
    let wetness = blend.w;
    let puddle = smoothstep(0.28, 0.14, surface.g) * smoothstep(0.10, 0.45, wetness);
    color = color * mix(1.0, 0.64, wetness * 0.82);
    tangent_normal = mix(tangent_normal, vec3<f32>(0.0, 0.0, 1.0), puddle * 0.88);
    let base_rough = clamp(surface.g - (pixel_height - 0.5) * 0.06 - wetness * 0.22, 0.18, 0.97);
    let micro_rough = mix(base_rough, 0.08, puddle);

    // ADR-0065 biome tint, compiled only into tinted biome materials (`TERRAIN_BIOME_TINT`,
    // set by `terrain.rs` when the tint's blend factor is above zero). Untinted ground (the
    // Frontier, Explorer City) therefore compiles the same fragment as Origins 0.9.3: the
    // runtime branch this block replaced changed the compiled shape, and an Intel Gen12 laptop
    // whose GPU hung on 0.9.4.2 had drawn 0.9.3 (C022-I01, ORIGINS-INTEL-IGPU-CRASH evidence).
@if(TERRAIN_BIOME_TINT) {
    let luma = clamp(dot(color, vec3<f32>(0.299, 0.587, 0.114)) * 2.35, 0.28, 1.45);
    let path_pull = mix(vec3<f32>(1.0), vec3<f32>(0.82, 0.79, 0.76), blend.z * 0.55);
    let remapped = terrain.biome_tint.rgb * luma * path_pull * (0.86 + 0.28 * macro_patch);
    color = mix(color, remapped, terrain.biome_tint.w);
}

    pbr_input.material.base_color = vec4<f32>(color, 1.0);
    pbr_input.material.perceptual_roughness = micro_rough;
    pbr_input.material.metallic = 0.0;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * mix(0.30, 1.0, surface.r) * (1.0 - 0.28 * contact);

    // World-aligned tangent frame (OpenGL normal convention), slightly boosted for crisp 1024 px micro-relief.
    let n = normalize(pbr_input.world_normal);
    let t = normalize(vec3<f32>(1.0, 0.0, 0.0) - n * n.x);
    let b = cross(n, t);
    let strength = terrain.settings.y * 1.15;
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
    let lowland = 1.0 - smoothstep(0.0, 2.8, in.world_position.y);
    let valley_air = smoothstep(20.0, 90.0, distance(view.world_position, in.world_position.xyz));
    out.color = vec4<f32>(mix(out.color.rgb, vec3<f32>(0.28, 0.37, 0.38),
                              lowland * valley_air * (0.026 + 0.045 * blend.w)), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
