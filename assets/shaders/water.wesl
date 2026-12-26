// Water: wind ripples, colour from real depth over the ground, and surf.

import bevy_pbr::render::{
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
};

struct Water {
    // margin, 1 / size x, 1 / size z, water height
    frame: vec4<f32>,
    shallow: vec4<f32>,
    deep: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var surface_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var surface_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var fog_map: texture_2d<f32>;

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
    return fract(sin(q) * 43758.547) * 2.0 - 1.0;
}

// Gradient noise returning (value, d/dx, d/dy).
fn noised(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let ga = hash2(i);
    let gb = hash2(i + vec2(1.0, 0.0));
    let gc = hash2(i + vec2(0.0, 1.0));
    let gd = hash2(i + vec2(1.0, 1.0));
    let va = dot(ga, f);
    let vb = dot(gb, f - vec2(1.0, 0.0));
    let vc = dot(gc, f - vec2(0.0, 1.0));
    let vd = dot(gd, f - vec2(1.0, 1.0));
    let k = va - vb - vc + vd;
    let g = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
        + du * (u.yx * k + vec2(vb, vc) - va);
    return vec3(va + u.x * (vb - va) + u.y * (vc - va) + u.x * u.y * k, g);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let t = globals.time;

    let uv = (p + water.frame.x) * water.frame.yz;
    let inside = all(uv > vec2(0.0)) && all(uv < vec2(1.0));
    let ground = textureSampleLevel(surface_map, surface_sampler, uv, 0.0).r;
    let depth = select(1.4, max(water.frame.w - ground, 0.0), inside);

    // Ripples at several scales, drifting on the wind. Fade the finest ones
    // before they get smaller than a pixel.
    let pixel = length(fwidth(p));
    let calm = smoothstep(0.0, 0.35, depth);
    var slope = vec2(0.0);
    slope += noised(p * 0.55 + vec2(0.16, 0.10) * t).yz * 0.035;
    slope += noised(p * 1.7 + vec2(-0.21, 0.27) * t).yz * 0.040;
    slope += noised(p * 4.3 + vec2(0.55, 0.31) * t).yz * 0.045 * (1.0 - smoothstep(0.05, 0.16, pixel));
    slope += noised(p * 10.0 + vec2(-0.8, 0.9) * t).yz * 0.045 * (1.0 - smoothstep(0.02, 0.07, pixel));
    let normal = normalize(vec3(-slope.x * (0.35 + 0.65 * calm), 1.0, -slope.y * (0.35 + 0.65 * calm)));

    // Light is absorbed on the way down and back up.
    let path = depth / max(abs(pbr.V.y), 0.3);
    let murk = 1.0 - exp(-path * 2.6);
    var color = mix(water.shallow.rgb, water.deep.rgb, 1.0 - exp(-depth * 1.7));
    var alpha = clamp(murk * 1.02 + 0.03, 0.0, 0.985);

    // Surf: lines of foam that roll in and break up.
    let lace = noised(p * 5.5 + vec2(0.1, 0.06) * t).x + 0.6 * noised(p * 13.0 - vec2(0.12, 0.2) * t).x;
    let roll = sin(depth * 34.0 + t * 0.9 + noised(p * 0.8).x * 5.0) * 0.5 + 0.5;
    let near_shore = 1.0 - smoothstep(0.015, 0.20, depth);
    let foam = smoothstep(0.55, 0.95, near_shore * (0.55 + 0.6 * roll) + lace * 0.45) * smoothstep(0.0, 0.012, depth);
    color = mix(color, vec3(0.72, 0.76, 0.78), foam);
    alpha = max(alpha, foam * 0.85) * smoothstep(0.0, 0.02, depth);

    pbr.material.base_color = vec4(color, alpha);
    pbr.material.perceptual_roughness = mix(0.09 + clamp(pixel * 0.7, 0.0, 0.14), 0.8, foam);
    pbr.N = normal;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    let lit = textureSampleLevel(fog_map, surface_sampler, clamp(uv, vec2(0.002), vec2(0.998)), 0.0).r;
    out.color = vec4(out.color.rgb * mix(0.36, 1.0, lit), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
