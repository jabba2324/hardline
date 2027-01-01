// Ground: blends eight tiling PBR materials by the weights in two splat maps,
// using each material's own height so that, say, sand fills in between stones.

import bevy_pbr::render::{
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
};

struct Terrain {
    // margin, 1 / size x, 1 / size z, hex grid strength
    frame: vec4<f32>,
    tint: vec4<f32>,
    // how grey, how dusty, what roads are like: cobbled, sand, gravel in snow, moon dust, streets
    dust: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> terrain: Terrain;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_maps: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_maps: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var map_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var splat_a: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var splat_b: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var splat_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var surface_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var fog_map: texture_2d<f32>;

const ROCK: i32 = 5;
const SNOW: i32 = 6;

struct Sample {
    albedo: vec4<f32>,
    // normal xy, roughness, occlusion
    detail: vec4<f32>,
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return value_noise(p) * 0.55 + value_noise(p * 2.7 + 5.1) * 0.3 + value_noise(p * 6.9 + 9.7) * 0.15;
}

fn fetch(layer: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Sample {
    var s: Sample;
    s.albedo = textureSampleGrad(albedo_maps, map_sampler, uv, layer, dx, dy);
    s.detail = textureSampleGrad(normal_maps, map_sampler, uv, layer, dx, dy);
    s.detail = vec4(s.detail.xy * 2.0 - 1.0, s.detail.zw);
    return s;
}

// Two differently scaled and turned copies, mixed in patches: hides the repeat.
fn fetch_varied(layer: i32, p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, patch_mix: f32) -> Sample {
    let turn = mat2x2(0.7986, 0.6018, -0.6018, 0.7986);
    let k = 0.71;
    var a = fetch(layer, p, dx, dy);
    let b = fetch(layer, turn * p * k + 0.37, turn * dx * k, turn * dy * k);
    let t = smoothstep(0.35, 0.65, patch_mix + (b.albedo.a - a.albedo.a) * 0.4);
    // Turn b's normal back into the shared frame.
    let bn = vec2(dot(b.detail.xy, vec2(0.7986, 0.6018)), dot(b.detail.xy, vec2(-0.6018, 0.7986)));
    a.albedo = mix(a.albedo, b.albedo, t);
    a.detail = mix(a.detail, vec4(bn, b.detail.zw), t);
    return a;
}

// Distance to the nearest hex border on the pointy-top grid (see hex.rs).
fn hex_edge(p: vec2<f32>) -> f32 {
    let q = 0.57735027 * p.x - p.y / 3.0;
    let r = 0.6666667 * p.y;
    var rq = round(q);
    var rr = round(r);
    let rs = round(-q - r);
    let d = abs(vec3(rq - q, rr - r, rs + q + r));
    if d.x > d.y && d.x > d.z { rq = -rr - rs; } else if d.y > d.z { rr = -rq - rs; }
    let o = abs(p - vec2(1.7320508 * (rq + rr * 0.5), 1.5 * rr));
    return 0.8660254 - max(o.x, dot(o, vec2(0.5, 0.8660254)));
}

// Setts: distance from the edge of the nearest stone, a number of its own, and
// which way its top leans.
fn cobbles(p: vec2<f32>) -> vec4<f32> {
    let i = floor(p);
    var near = 9.0;
    var second = 9.0;
    var stone = vec2(0.0);
    var lean = vec2(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = i + vec2(f32(x), f32(y));
            let middle = cell + 0.5 + (vec2(hash(cell + 3.0), hash(cell + 71.0)) - 0.5) * 0.5;
            let d = distance(p, middle);
            if d < near { second = near; near = d; stone = cell; lean = p - middle; } else if d < second { second = d; }
        }
    }
    return vec4(second - near, hash(stone + 17.0), lean);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xyz;
    let p = world.xz;
    let n = normalize(in.world_normal);

    let map_uv = (p + terrain.frame.x) * terrain.frame.yz;
    let wobble = vec2(fbm(p * 2.3), fbm(p * 2.3 + 31.0)) - 0.5;
    let splat_uv = (p + wobble * 0.55 + terrain.frame.x) * terrain.frame.yz;
    let wa = textureSampleLevel(splat_a, splat_sampler, splat_uv, 0.0);
    let wb = textureSampleLevel(splat_b, splat_sampler, splat_uv, 0.0);
    var weights = array<f32, 8>(wa.x, wa.y, wa.z, wa.w, wb.x, wb.y, wb.z, wb.w);

    let scale = 0.26;
    let uv = p * scale;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let side_uv_x = world.zy * scale;
    let side_uv_z = world.xy * scale;
    let sx_dx = dpdx(side_uv_x);
    let sx_dy = dpdy(side_uv_x);
    let sz_dx = dpdx(side_uv_z);
    let sz_dy = dpdy(side_uv_z);
    let patches = fbm(p * 0.45 + 7.0);
    // Cities have slabs and rubble in place of snow and dry ground.
    let city = i32(terrain.dust.z + 0.5) == 4;

    var samples: array<Sample, 8>;
    var level: array<f32, 8>;
    var top = 0.0;
    for (var i = 0; i < 8; i++) {
        if weights[i] < 0.012 { continue; }
        var s: Sample;
        if city && i == SNOW {
            s = fetch(8, uv * 1.7, dx * 1.7, dy * 1.7);
        } else {
            s = fetch_varied(select(i, 9, city && i == 7), uv, dx, dy, patches);
        }
        if i == ROCK && n.y < 0.93 {
            // Steep: project from the side as well, so cliffs don't smear.
            let axis = pow(abs(n), vec3(4.0));
            let t = axis / (axis.x + axis.y + axis.z);
            let a = fetch(i, side_uv_x, sx_dx, sx_dy);
            let b = fetch(i, side_uv_z, sz_dx, sz_dy);
            s.albedo = s.albedo * t.y + a.albedo * t.x + b.albedo * t.z;
            s.detail = s.detail * t.y + a.detail * t.x + b.detail * t.z;
        }
        // Sandstone in the desert.
        if i == ROCK && i32(terrain.dust.z + 0.5) == 1 { s.albedo = vec4(s.albedo.rgb * vec3(1.75, 1.22, 0.82), s.albedo.a); }
        samples[i] = s;
        level[i] = weights[i] + s.albedo.a * 0.45 * min(1.0, weights[i] * 6.0);
        top = max(top, level[i]);
    }

    var albedo = vec3(0.0);
    var detail = vec4(0.0);
    var total = 0.0;
    var snow = 0.0;
    for (var i = 0; i < 8; i++) {
        if weights[i] < 0.012 { continue; }
        let w = max(level[i] - top + 0.16, 0.0);
        albedo += samples[i].albedo.rgb * w;
        detail += samples[i].detail * w;
        total += w;
        if i == SNOW && !city { snow += w; }
    }
    albedo /= total;
    detail /= total;
    snow /= total;

    // Large soft variation, as seen from the air.
    let macro_tone = fbm(p * 0.16) * 0.6 + fbm(p * 0.6 + 19.0) * 0.4;
    albedo *= mix(0.74 + 0.52 * macro_tone, 1.0, snow * 0.8);
    albedo *= mix(terrain.tint.rgb, vec3(1.0), snow * 0.7);

    // Moon dust: grey, matt, and lying over the small bumps.
    let grey_dust = vec3(dot(albedo, vec3(0.3, 0.55, 0.15))) * vec3(1.02, 1.0, 0.97);
    albedo = mix(albedo, grey_dust * 0.36 + 0.035, terrain.dust.x);
    detail = mix(detail, vec4(0.0, 0.0, 0.96, 1.0), terrain.dust.y * smoothstep(0.75, 0.95, n.y));

    let surface = textureSampleLevel(surface_map, splat_sampler, map_uv, 0.0);

    // Roads: paved or trodden, with ruts, and frayed where few go.
    if city {
        if surface.b > 0.02 {
            let off = (1.0 - surface.b) * 2.4;
            let wear = fbm(p * 0.7 + 21.0);
            // Patched, cracked, and worn through to what is under it in places.
            let crack = smoothstep(0.0, 0.035, abs(fbm(p * 1.5 + 60.0) - 0.5)) ;
            var tar = vec3(0.050, 0.051, 0.054) * (0.75 + 0.6 * fbm(p * 7.0) + 0.5 * wear) * mix(0.55, 1.0, crack);
            let mend = smoothstep(0.68, 0.70, value_noise(floor(p * 0.9) * 3.7 + 0.5));
            tar = mix(tar, vec3(0.030, 0.030, 0.032), mend * 0.7);
            // Dashes down the middle, and a line along each side.
            let along = select(p.y, p.x, surface.a < 2.0);
            let crossing = smoothstep(0.25, 0.1, abs(surface.a - 2.0));
            let dash = (1.0 - smoothstep(0.045, 0.065, off)) * smoothstep(0.0, 0.05, 0.28 - abs(fract(along * 0.45) - 0.5));
            let side = 1.0 - smoothstep(0.02, 0.04, abs(off - 1.22));
            let paint = max(dash, side) * (1.0 - crossing) * smoothstep(0.34, 0.5, fbm(p * 3.3 + 80.0) + 0.1);
            tar = mix(tar, vec3(0.34, 0.33, 0.29), paint * 0.75);
            let gone = smoothstep(0.66, 0.74, fbm(p * 0.9 + 90.0));
            let road = (1.0 - smoothstep(1.36, 1.40, off + (fbm(p * 5.0) - 0.5) * 0.06));
            let kerb = smoothstep(1.35, 1.38, off) * (1.0 - smoothstep(1.50, 1.53, off));
            albedo = mix(albedo, tar, road * (1.0 - gone * 0.85));
            detail = mix(detail, vec4(detail.xy * 0.22, 0.88, mix(0.75, 1.0, crack)), road * (1.0 - gone));
            albedo = mix(albedo, vec3(0.30, 0.29, 0.27) * (0.7 + 0.5 * wear), kerb * 0.8);
        }
    } else if surface.b > 0.02 && surface.a > 0.01 {
        let kind = i32(terrain.dust.z + 0.5);
        let paved = select(0.0, smoothstep(0.62, 0.9, surface.a), kind == 0);
        let off = (1.0 - surface.b) * 1.2 + (fbm(p * 1.1 + 40.0) - 0.5) * 0.12;
        let frayed = off + (fbm(p * 4.3 + 11.0) - 0.5) * mix(0.34, 0.10, paved);
        let width = mix(0.34, 0.46, smoothstep(0.5, 1.0, surface.a));
        var cover = (1.0 - smoothstep(width - 0.07, width + 0.07, frayed)) * smoothstep(0.02, 0.35, surface.a);
        var layer = 7;
        if kind == 2 { layer = 4; }
        let earth = fetch_varied(layer, uv * 1.3, dx * 1.3, dy * 1.3, patches);
        var colour = earth.albedo.rgb;
        var finish = earth.detail;
        let rut = 1.0 - smoothstep(0.03, 0.13, abs(off - 0.2 + (fbm(p * 0.9 + 3.0) - 0.5) * 0.06));
        if kind == 0 { colour *= vec3(0.80, 0.74, 0.68); }
        if kind == 1 { colour = mix(colour, vec3(0.34, 0.21, 0.115), 0.5) * 0.62; }
        if kind == 2 { colour *= vec3(0.62, 0.59, 0.57); }
        if kind == 3 { colour = albedo * 0.66; finish = vec4(detail.xy * 0.3, 0.9, 1.0); }
        colour *= 1.0 - 0.34 * rut * (1.0 - paved);
        // Between the ruts, and on tracks that few use, what was there comes through.
        let spare = 1.0 - smoothstep(0.05, 0.13, off + (fbm(p * 5.0) - 0.5) * 0.1);
        cover *= 1.0 - (1.0 - paved) * spare * mix(0.75, 0.4, surface.a);
        if paved > 0.0 {
            let c = cobbles(p * 9.0);
            // Too far away to tell the stones apart.
            let far = smoothstep(0.25, 0.9, length(fwidth(p * 9.0)));
            let joint = mix(smoothstep(0.03, 0.2, c.x), 0.72, far);
            let tone = mix(0.72 + 0.5 * c.y, 0.95, far);
            let stone = vec3(0.200, 0.188, 0.172) * tone * (0.8 + 0.4 * fbm(p * 0.8)) * mix(0.35, 1.0, joint);
            colour = mix(colour, stone, paved);
            finish = mix(finish, vec4(c.zw * 0.55 * (1.0 - far), 0.72, mix(0.6, 1.0, joint)), paved);
        }
        albedo = mix(albedo, colour, cover);
        detail = mix(detail, finish, cover);
    }

    // Iron staining on ore fields.
    let ore = smoothstep(0.25, 0.6, surface.g + (fbm(p * 3.1) - 0.5) * 0.7);
    let rust = mix(vec3(0.10, 0.036, 0.018), vec3(0.27, 0.092, 0.036), fbm(p * 5.0 + 3.0));
    albedo = mix(albedo, rust * (0.55 + 0.9 * detail.w), ore * 0.94);

    // Wet, darker ground along the waterline.
    let above = world.y - terrain.tint.w;
    let wet = 1.0 - smoothstep(0.0, 0.10 + 0.05 * wobble.x, above);
    albedo *= 1.0 - 0.45 * wet;
    let rough = mix(detail.z, 0.35, wet * 0.7);

    let nx = detail.xy * 1.15;
    let bumped = normalize(n + vec3(nx.x, 0.0, nx.y));

    // Hex grid, only shown while it matters.
    if terrain.frame.w > 0.0 {
        let e = hex_edge(p);
        let width = max(fwidth(e) * 1.2, 0.012);
        let line = (1.0 - smoothstep(width * 0.4, width * 1.4, e)) * terrain.frame.w * step(0.0, above);
        albedo = mix(albedo, vec3(0.9), line * 0.4);
    }

    pbr.material.base_color = vec4(albedo, 1.0);
    pbr.material.perceptual_roughness = clamp(rough, 0.08, 1.0);
    pbr.material.metallic = 0.0;
    pbr.diffuse_occlusion *= detail.w;
    pbr.N = bumped;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    // Out of sight: dim and drained of colour.
    let seen = textureSampleLevel(fog_map, splat_sampler, map_uv, 0.0).r;
    let grey = dot(out.color.rgb, vec3(0.3, 0.55, 0.15)) * vec3(0.30, 0.33, 0.38);
    out.color = vec4(mix(mix(out.color.rgb * 0.3, grey, 0.5), out.color.rgb, seen), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
