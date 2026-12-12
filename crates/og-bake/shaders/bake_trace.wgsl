// Origin Engine GPU preview lightmap & SH volume compute path tracer.
// Storage buffer budget: 5 read-only scene buffers + 2 work buffers = 7 (<= 8 WebGPU minimum).

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const MAX_ALPHA_HOPS: u32 = 16u;
const INVALID_U32: u32 = 0xFFFFFFFFu;
const Y0: f32 = 0.2820948;
const Y1: f32 = 0.4886025;
const STATIC_VOLUME_SAMPLES: u32 = 16u;

struct TraceParams {
    // (num_nodes, num_lights, num_emissive, bounces)
    counts0: vec4<u32>,
    // (base_index, work_count, sample_start, sample_count)
    counts1: vec4<u32>,
    // (total_samples, seed_lo, seed_hi, flags) -- flags bit0: has_static, bit1: has_alpha_cutout
    counts2: vec4<u32>,
    // (epsilon, env_offset_as_f32_bits, 0, 0)
    misc: vec4<f32>,
    // (sky_kind [0=Const,1=Nishita,2=Equirect], env_w, env_h, env_offset)
    sky_info: vec4<u32>,
    // Const: (color.xyz, 0) | Nishita: (sun_dir.xyz, turbidity)
    sky_p0: vec4<f32>,
    // Nishita: (sun_radiance.xyz, rayleigh_scale)
    sky_p1: vec4<f32>,
    // Nishita: (ground_albedo.xyz, mie_scale)
    sky_p2: vec4<f32>,
}

struct BvhNodeGpu {
    // xyz = min, bitcast<u32>(w) = first
    min_first: vec4<f32>,
    // xyz = max, bitcast<u32>(w) = count (0 = internal, >0 = leaf)
    max_count: vec4<f32>,
}

struct TriGpu {
    // xyz = p0, bitcast<u32>(w) = base_map_idx (INVALID_U32 if none)
    p0_base_img: vec4<f32>,
    // xyz = p1 - p0, bitcast<u32>(w) = emissive_map_idx (INVALID_U32 if none)
    e1_em_img: vec4<f32>,
    // xyz = p2 - p0, w = emissive pdf_area (0 if non-emissive)
    e2_pdf: vec4<f32>,
    // xyz = n0, bitcast<u32>(w) = flags (bit0 = double_sided)
    n0_flags: vec4<f32>,
    // xyz = n1, w = alpha_cutoff
    n1_alpha: vec4<f32>,
    // xyz = n2, w = avg_opacity
    n2_op: vec4<f32>,
    // xyz = diffuse albedo (base_color * (1 - metallic) * avg_vert_color), w = 0
    albedo_pad: vec4<f32>,
    // xyz = emissive color, w = 0
    emissive_pad: vec4<f32>,
    // Per corner: xy = base/cutout UV, zw = emissive UV.
    uv0: vec4<f32>,
    uv1: vec4<f32>,
    uv2: vec4<f32>,
}

struct LightGpu {
    // xyz = position (or direction_to_light for sun), bitcast<u32>(w) = kind_flags
    // kind = bits 0..2 (0=Sun, 1=Point, 2=Spot, 3=Rect), bit 3 = is_static, bit 4 = two_sided
    pos_flags: vec4<f32>,
    // xyz = radiance (color * intensity), w = range
    rad_range: vec4<f32>,
    // Point: (0,0,0, radius) | Spot: (axis.xyz, cos_outer) | Rect: (half_width.xyz, area)
    p0: vec4<f32>,
    // Spot: (0,0,radius, cos_inner) | Rect: (half_height.xyz, 0)
    p1: vec4<f32>,
}

struct EmissiveGpu {
    // xyz = p0, w = alias prob
    p0_prob: vec4<f32>,
    // xyz = p1, bitcast<u32>(w) = alias idx
    p1_alias: vec4<f32>,
    // xyz = p2, bitcast<u32>(w) = double_sided
    p2_ds: vec4<f32>,
    // xyz = normal, w = pdf_area
    normal_pdf: vec4<f32>,
    // xyz = emissive, w = 0
    emissive_pad: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: TraceParams;
@group(0) @binding(1) var<storage, read> nodes: array<BvhNodeGpu>;
@group(0) @binding(2) var<storage, read> tris: array<TriGpu>;
@group(0) @binding(3) var<storage, read> lights: array<LightGpu>;
@group(0) @binding(4) var<storage, read> emissives: array<EmissiveGpu>;
// media[0..num_images] = image metas (offset, width, height, 0) bitcast as f32
// followed by image texels, followed by equirect env pixels starting at sky_info.w
@group(0) @binding(5) var<storage, read> media: array<vec4<f32>>;

@group(1) @binding(0) var<storage, read> work_in: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read_write> work_out: array<vec4<f32>>;

fn luminance(c: vec3<f32>) -> f32 {
    return max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
}

fn pcg_hash(v_in: u32) -> u32 {
    let state = v_in * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

fn rng_next(state: ptr<function, u32>) -> f32 {
    let s = pcg_hash(*state);
    *state = s;
    return f32(s >> 8u) * (1.0 / 16777216.0);
}

fn safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    if (l2 > 1e-12) {
        return v * inverseSqrt(l2);
    }
    return fallback;
}

fn build_basis(n: vec3<f32>) -> mat2x3<f32> {
    let sign_z = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (sign_z + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + sign_z * n.x * n.x * a, sign_z * b, -sign_z * n.x);
    let bi = vec3<f32>(b, sign_z + n.y * n.y * a, -n.y);
    return mat2x3<f32>(t, bi);
}

fn cosine_dir(n: vec3<f32>, u: vec2<f32>) -> vec3<f32> {
    let a = 2.0 * u - vec2<f32>(1.0, 1.0);
    var r = 0.0;
    var phi = 0.0;
    if (a.x != 0.0 || a.y != 0.0) {
        if (abs(a.x) > abs(a.y)) {
            r = a.x;
            phi = (PI * 0.25) * (a.y / a.x);
        } else {
            r = a.y;
            phi = (PI * 0.5) - (PI * 0.25) * (a.x / a.y);
        }
    }
    let x = r * cos(phi);
    let y = r * sin(phi);
    let z = sqrt(max(1.0 - x * x - y * y, 0.0));
    let tb = build_basis(n);
    return safe_normalize(tb[0] * x + tb[1] * y + n * z, n);
}

fn r2_point(i: u32, offset: vec2<f32>) -> vec2<f32> {
    let a1 = 0.754877666;
    let a2 = 0.569840291;
    let x = fract(0.5 + a1 * f32(i) + offset.x);
    let y = fract(0.5 + a2 * f32(i) + offset.y);
    return vec2<f32>(x, y);
}

fn sample_image(img_idx: u32, uv: vec2<f32>) -> vec4<f32> {
    let img_meta = bitcast<vec4<u32>>(media[img_idx]);
    let offset = img_meta.x;
    let w = i32(img_meta.y);
    let h = i32(img_meta.z);
    if (w <= 0 || h <= 0) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }
    let x = uv.x * f32(w) - 0.5;
    let y = uv.y * f32(h) - 0.5;
    let x0 = i32(floor(x));
    let y0 = i32(floor(y));
    let fx = x - f32(x0);
    let fy = y - f32(y0);
    let ix0 = ((x0 % w) + w) % w;
    let ix1 = ((ix0 + 1) % w);
    let iy0 = ((y0 % h) + h) % h;
    let iy1 = ((iy0 + 1) % h);
    let c00 = media[offset + u32(iy0 * w + ix0)];
    let c10 = media[offset + u32(iy0 * w + ix1)];
    let c01 = media[offset + u32(iy1 * w + ix0)];
    let c11 = media[offset + u32(iy1 * w + ix1)];
    let top = mix(c00, c10, fx);
    let bot = mix(c01, c11, fx);
    return mix(top, bot, fy);
}

fn eval_nishita_upper(
    dir: vec3<f32>,
    sun_dir: vec3<f32>,
    sun_rad: vec3<f32>,
    turbidity: f32,
    rayleigh_scale: f32,
    mie_scale: f32,
) -> vec3<f32> {
    let beta_r = vec3<f32>(0.0464, 0.1080, 0.2648) * rayleigh_scale;
    let beta_m = vec3<f32>(0.021 * (0.5 + 0.5 * turbidity)) * mie_scale;

    let c_v = clamp(dir.y, 0.02, 1.0);
    let deg_v = acos(c_v) * (180.0 / PI);
    let m_view = min(1.0 / (c_v + 0.15 * pow(max(93.885 - deg_v, 0.1), -1.253)), 38.0);

    let c_s = clamp(sun_dir.y, 0.02, 1.0);
    let deg_s = acos(c_s) * (180.0 / PI);
    let m_sun = min(1.0 / (c_s + 0.15 * pow(max(93.885 - deg_s, 0.1), -1.253)), 38.0);

    let tau_view = beta_r * m_view + beta_m * (m_view * 0.6);
    let tau_sun = beta_r * m_sun + beta_m * (m_sun * 0.6);
    let trans_view = exp(-tau_view);
    let trans_sun = exp(-tau_sun);

    let cos_theta = clamp(dot(dir, sun_dir), -1.0, 1.0);
    let phase_r = (3.0 / (16.0 * PI)) * (1.0 + cos_theta * cos_theta);
    let g = 0.76;
    let g2 = g * g;
    let denom = max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4);
    let phase_m = (1.0 / (4.0 * PI)) * ((1.0 - g2) / (denom * sqrt(denom)));

    let total_beta = max(beta_r + beta_m, vec3<f32>(1e-5));
    let in_scatter = (beta_r * phase_r + beta_m * phase_m) / total_beta;
    let sun_fade = clamp(sun_dir.y + 0.12, 0.0, 1.0);
    let scatter = sun_rad * trans_sun * (vec3<f32>(1.0) - trans_view) * in_scatter * sun_fade;

    let horizon = pow(1.0 - clamp(dir.y, 0.0, 1.0), 3.0);
    let twilight = vec3<f32>(0.008, 0.012, 0.024) * (1.0 - 0.5 * horizon);
    let sun_above = max(sun_dir.y, 0.0);
    return max(scatter + twilight * (1.0 - 0.8 * sun_above), vec3<f32>(0.0));
}

fn eval_sky(dir_in: vec3<f32>) -> vec3<f32> {
    let dir = safe_normalize(dir_in, vec3<f32>(0.0, 1.0, 0.0));
    let kind = params.sky_info.x;
    if (kind == 0u) {
        return max(params.sky_p0.xyz, vec3<f32>(0.0));
    }
    if (kind == 1u) {
        let sun_dir = safe_normalize(params.sky_p0.xyz, vec3<f32>(0.0, 1.0, 0.0));
        let turbidity = clamp(params.sky_p0.w, 1.0, 10.0);
        let sun_rad = max(params.sky_p1.xyz, vec3<f32>(0.0));
        let r_scale = max(params.sky_p1.w, 0.0);
        let ground_alb = clamp(params.sky_p2.xyz, vec3<f32>(0.0), vec3<f32>(1.0));
        let m_scale = max(params.sky_p2.w, 0.0);
        if (dir.y < 0.0) {
            let sun_elev = max(sun_dir.y, 0.0);
            let zenith = eval_nishita_upper(vec3<f32>(0.0, 1.0, 0.0), sun_dir, sun_rad, turbidity, r_scale, m_scale);
            let ground_e = sun_rad * (sun_elev * 0.15) + zenith * 0.5;
            return max(ground_alb * ground_e / PI, vec3<f32>(0.0));
        }
        return eval_nishita_upper(dir, sun_dir, sun_rad, turbidity, r_scale, m_scale);
    }
    // Equirect bilinear lookup from media[env_offset..]
    let w = i32(params.sky_info.y);
    let h = i32(params.sky_info.z);
    let offset = params.sky_info.w;
    if (w <= 0 || h <= 0) {
        return vec3<f32>(0.0);
    }
    let phi = atan2(dir.z, dir.x);
    let u = fract(phi / TAU + 1.0);
    let theta = acos(clamp(dir.y, -1.0, 1.0));
    let v = clamp(theta / PI, 0.0, 1.0);
    let x = u * f32(w) - 0.5;
    let y = v * f32(h) - 0.5;
    let x0 = i32(floor(x));
    let y0 = i32(floor(y));
    let fx = x - f32(x0);
    let fy = y - f32(y0);
    let ix0 = ((x0 % w) + w) % w;
    let ix1 = (ix0 + 1) % w;
    let iy0 = clamp(y0, 0, h - 1);
    let iy1 = clamp(y0 + 1, 0, h - 1);
    let c00 = media[offset + u32(iy0 * w + ix0)].xyz;
    let c10 = media[offset + u32(iy0 * w + ix1)].xyz;
    let c01 = media[offset + u32(iy1 * w + ix0)].xyz;
    let c11 = media[offset + u32(iy1 * w + ix1)].xyz;
    return max(mix(mix(c00, c10, fx), mix(c01, c11, fx), fy), vec3<f32>(0.0));
}

struct HitInfo {
    hit: bool,
    tri: u32,
    t: f32,
    u: f32,
    v: f32,
}

fn slab_dist(bmin: vec3<f32>, bmax: vec3<f32>, origin: vec3<f32>, inv_dir: vec3<f32>, limit: f32) -> f32 {
    let t0 = (bmin - origin) * inv_dir;
    let t1 = (bmax - origin) * inv_dir;
    let tmin = min(t0, t1);
    let tmax = max(t0, t1);
    let near = max(max(tmin.x, tmin.y), max(tmin.z, 0.0));
    let far = min(min(tmax.x, tmax.y), min(tmax.z, limit));
    if (near <= far) {
        return near;
    }
    return -1.0;
}

fn bvh_closest_raw(origin: vec3<f32>, dir: vec3<f32>, t_max: f32) -> HitInfo {
    var out = HitInfo(false, 0u, t_max, 0.0, 0.0);
    if (params.counts0.x == 0u) {
        return out;
    }
    let inv_dir = vec3<f32>(
        select(1e30, 1.0 / dir.x, abs(dir.x) > 1e-12),
        select(1e30, 1.0 / dir.y, abs(dir.y) > 1e-12),
        select(1e30, 1.0 / dir.z, abs(dir.z) > 1e-12),
    );
    var stack: array<u32, 64>;
    var sp = 1u;
    stack[0] = 0u;

    while (sp > 0u) {
        sp -= 1u;
        let idx = stack[sp];
        let node = nodes[idx];
        let bmin = node.min_first.xyz;
        let bmax = node.max_count.xyz;
        if (slab_dist(bmin, bmax, origin, inv_dir, out.t) < 0.0) {
            continue;
        }
        let first = bitcast<u32>(node.min_first.w);
        let count = bitcast<u32>(node.max_count.w);
        if (count > 0u) {
            for (var k = 0u; k < count; k += 1u) {
                let ti = first + k;
                let tr = tris[ti];
                let p0 = tr.p0_base_img.xyz;
                let e1 = tr.e1_em_img.xyz;
                let e2 = tr.e2_pdf.xyz;
                let pv = cross(dir, e2);
                let det = dot(e1, pv);
                if (abs(det) < 1e-12) {
                    continue;
                }
                let inv_det = 1.0 / det;
                let s = origin - p0;
                let u = dot(s, pv) * inv_det;
                if (u < 0.0 || u > 1.0) {
                    continue;
                }
                let qv = cross(s, e1);
                let v = dot(dir, qv) * inv_det;
                if (v < 0.0 || u + v > 1.0) {
                    continue;
                }
                let dist = dot(e2, qv) * inv_det;
                if (dist > 0.0 && dist < out.t) {
                    out.hit = true;
                    out.tri = ti;
                    out.t = dist;
                    out.u = u;
                    out.v = v;
                }
            }
            continue;
        }
        let left = idx + 1u;
        let right = first;
        let d1 = slab_dist(nodes[left].min_first.xyz, nodes[left].max_count.xyz, origin, inv_dir, out.t);
        let d2 = slab_dist(nodes[right].min_first.xyz, nodes[right].max_count.xyz, origin, inv_dir, out.t);
        if (d1 >= 0.0 && d2 >= 0.0) {
            if (d1 <= d2) {
                if (sp + 2u <= 64u) {
                    stack[sp] = right;
                    stack[sp + 1u] = left;
                    sp += 2u;
                }
            } else {
                if (sp + 2u <= 64u) {
                    stack[sp] = left;
                    stack[sp + 1u] = right;
                    sp += 2u;
                }
            }
        } else if (d1 >= 0.0) {
            if (sp < 64u) {
                stack[sp] = left;
                sp += 1u;
            }
        } else if (d2 >= 0.0) {
            if (sp < 64u) {
                stack[sp] = right;
                sp += 1u;
            }
        }
    }
    return out;
}

fn passes_alpha(h: HitInfo) -> bool {
    if ((params.counts2.w & 2u) == 0u) {
        return true;
    }
    let tr = tris[h.tri];
    let cutoff = tr.n1_alpha.w;
    if (cutoff <= 0.0) {
        return true;
    }
    let base_img = bitcast<u32>(tr.p0_base_img.w);
    var map_alpha = 1.0;
    if (base_img != INVALID_U32) {
        let w0 = 1.0 - h.u - h.v;
        let uv = tr.uv0.xy * w0 + tr.uv1.xy * h.u + tr.uv2.xy * h.v;
        map_alpha = sample_image(base_img, uv).w;
    }
    return map_alpha * tr.n2_op.w >= cutoff;
}

fn trace_hit(origin: vec3<f32>, dir: vec3<f32>) -> HitInfo {
    if ((params.counts2.w & 2u) == 0u) {
        return bvh_closest_raw(origin, dir, 1e30);
    }
    var o = origin;
    var traveled = 0.0;
    let eps2 = params.misc.x * 2.0;
    for (var hop = 0u; hop < MAX_ALPHA_HOPS; hop += 1u) {
        var h = bvh_closest_raw(o, dir, 1e30);
        if (!h.hit) {
            return h;
        }
        if (passes_alpha(h)) {
            h.t += traveled;
            return h;
        }
        let step_d = h.t + eps2;
        o += dir * step_d;
        traveled += step_d;
    }
    return HitInfo(false, 0u, 1e30, 0.0, 0.0);
}

fn trace_occluded(origin: vec3<f32>, dir: vec3<f32>, dist: f32) -> bool {
    if (params.counts0.x == 0u || dist <= 0.0) {
        return false;
    }
    if ((params.counts2.w & 2u) == 0u) {
        let h = bvh_closest_raw(origin, dir, dist);
        return h.hit;
    }
    var o = origin;
    var rem = dist;
    let eps2 = params.misc.x * 2.0;
    for (var hop = 0u; hop < MAX_ALPHA_HOPS; hop += 1u) {
        if (rem <= 0.0) {
            return false;
        }
        let h = bvh_closest_raw(o, dir, rem);
        if (!h.hit) {
            return false;
        }
        if (passes_alpha(h)) {
            return true;
        }
        let step_d = h.t + eps2;
        o += dir * step_d;
        rem -= step_d;
    }
    return false;
}

fn range_window(d2: f32, range: f32) -> f32 {
    let ratio = d2 / max(range * range, 1e-8);
    let w = clamp(1.0 - ratio * ratio, 0.0, 1.0);
    return w * w;
}

fn power_heuristic(pdf_a: f32, pdf_b: f32) -> f32 {
    let a = max(pdf_a, 0.0);
    let b = max(pdf_b, 0.0);
    let a2 = a * a;
    let b2 = b * b;
    let d = a2 + b2;
    if (d <= 0.0) {
        return 0.0;
    }
    return a2 / d;
}

fn eval_direct_surface(
    origin: vec3<f32>,
    normal: vec3<f32>,
    static_only: bool,
    rng: ptr<function, u32>,
) -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    let n_lights = params.counts0.y;
    let eps8 = params.misc.x * 8.0;
    for (var li = 0u; li < n_lights; li += 1u) {
        let lt = lights[li];
        let flags = bitcast<u32>(lt.pos_flags.w);
        let kind = flags & 7u;
        let is_static = (flags & 8u) != 0u;
        if (static_only && !is_static) {
            continue;
        }
        if (kind == 0u) {
            // Directional sun
            let l = safe_normalize(lt.pos_flags.xyz, vec3<f32>(0.0, 1.0, 0.0));
            let ndl = dot(normal, l);
            if (ndl > 0.0 && !trace_occluded(origin, l, 1e30)) {
                acc += lt.rad_range.xyz * ndl;
            }
            continue;
        }
        var to_v = vec3<f32>(0.0);
        var area_term = 0.0;
        var reach = 0.0;
        if (kind == 3u) {
            // Rect light
            let hw = lt.p0.xyz;
            let hh = lt.p1.xyz;
            let area = lt.p0.w;
            if (area <= 0.0) {
                continue;
            }
            let nl = -cross(hw, hh) / (area * 0.25);
            let rx = rng_next(rng);
            let ry = rng_next(rng);
            let q = lt.pos_flags.xyz
                + hw * (2.0 * rx - 1.0)
                + hh * (2.0 * ry - 1.0);
            to_v = q - origin;
            let d2 = max(dot(to_v, to_v), 1e-8);
            let dist = sqrt(d2);
            var cos_l = dot(nl, -to_v / dist);
            if ((flags & 16u) != 0u) {
                cos_l = abs(cos_l);
            }
            if (cos_l <= 0.0) {
                continue;
            }
            let cd = lt.pos_flags.xyz - origin;
            let win = range_window(dot(cd, cd), lt.rad_range.w);
            area_term = (area * cos_l / d2) * win;
            reach = dist - eps8;
        } else {
            // Point (1) or Spot (2)
            to_v = lt.pos_flags.xyz - origin;
            let d2 = max(dot(to_v, to_v), 1e-4);
            let dist = sqrt(d2);
            let l_dir = to_v / dist;
            let radius = select(lt.p1.z, lt.p0.w, kind == 1u);
            var atten = range_window(d2, lt.rad_range.w) / (d2 + radius * radius);
            if (kind == 2u) {
                let axis = lt.p0.xyz;
                let cos_outer = lt.p0.w;
                let cos_inner = lt.p1.w;
                let t = clamp((dot(-l_dir, axis) - cos_outer) / max(cos_inner - cos_outer, 1e-4), 0.0, 1.0);
                atten *= t * t;
            }
            area_term = atten;
            reach = dist;
        }
        let d = max(length(to_v), 1e-4);
        let l = to_v / d;
        let ndl = dot(normal, l);
        if (area_term <= 0.0 || ndl <= 0.0) {
            continue;
        }
        if (!trace_occluded(origin, l, reach)) {
            acc += lt.rad_range.xyz * area_term * ndl;
        }
    }
    return acc;
}

struct RadianceResult {
    rad: vec3<f32>,
    inside: bool,
}

fn trace_radiance(origin_in: vec3<f32>, dir_in: vec3<f32>, rng: ptr<function, u32>) -> RadianceResult {
    var throughput = vec3<f32>(1.0);
    var out = vec3<f32>(0.0);
    var o = origin_in;
    var d = dir_in;
    var prev_bsdf_pdf = 0.0;
    let bounces = params.counts0.w;
    let n_emissive = params.counts0.z;
    let eps = params.misc.x;

    for (var bounce = 0u; bounce <= bounces; bounce += 1u) {
        let h = trace_hit(o, d);
        if (!h.hit) {
            out += throughput * eval_sky(d);
            break;
        }
        let tr = tris[h.tri];
        let w0 = 1.0 - h.u - h.v;
        let pos = tr.p0_base_img.xyz + tr.e1_em_img.xyz * h.u + tr.e2_pdf.xyz * h.v;
        let raw_face = safe_normalize(cross(tr.e1_em_img.xyz, tr.e2_pdf.xyz), vec3<f32>(0.0, 1.0, 0.0));
        var normal = safe_normalize(tr.n0_flags.xyz * w0 + tr.n1_alpha.xyz * h.u + tr.n2_op.xyz * h.v, raw_face);
        let back = dot(raw_face, d) > 0.0;
        let double_sided = (bitcast<u32>(tr.n0_flags.w) & 1u) != 0u;
        let inside = back && !double_sided;
        if (inside) {
            return RadianceResult(out, bounce == 0u);
        }
        var face_n = raw_face;
        if (back) {
            face_n = -raw_face;
            normal = -normal;
        }

        let uv = tr.uv0 * w0 + tr.uv1 * h.u + tr.uv2 * h.v;
        var albedo = tr.albedo_pad.xyz;
        let base_img = bitcast<u32>(tr.p0_base_img.w);
        if (base_img != INVALID_U32) {
            albedo *= sample_image(base_img, uv.xy).xyz;
        }
        albedo = clamp(albedo, vec3<f32>(0.0), vec3<f32>(0.98));

        var emissive = tr.emissive_pad.xyz;
        let em_img = bitcast<u32>(tr.e1_em_img.w);
        if (em_img != INVALID_U32 && max(emissive.x, max(emissive.y, emissive.z)) > 0.0) {
            emissive *= sample_image(em_img, uv.zw).xyz;
        }

        if (max(emissive.x, max(emissive.y, emissive.z)) > 0.0) {
            var mis_w = 1.0;
            if (bounce > 0u && n_emissive > 0u) {
                let pdf_area = tr.e2_pdf.w;
                if (pdf_area > 0.0) {
                    let cos_l = max(dot(-d, face_n), 1e-6);
                    let pdf_nee = pdf_area * (h.t * h.t) / cos_l;
                    mis_w = power_heuristic(prev_bsdf_pdf, pdf_nee);
                }
            }
            out += throughput * emissive * mis_w;
        }

        if (bounce == bounces) {
            break;
        }

        let next_o = pos + face_n * (eps * 4.0);
        out += throughput * (albedo / PI) * eval_direct_surface(next_o, normal, false, rng);

        // Emissive triangle NEE via Walker alias table + Veach MIS
        if (n_emissive > 0u) {
            let u_sel = clamp(rng_next(rng), 0.0, 0.999999);
            let scaled = u_sel * f32(n_emissive);
            let col = min(u32(scaled), n_emissive - 1u);
            let frac = scaled - f32(col);
            let e_col = emissives[col];
            let pick = select(bitcast<u32>(e_col.p1_alias.w), col, frac < e_col.p0_prob.w);
            let em = emissives[pick];

            let su = sqrt(clamp(rng_next(rng), 0.0, 1.0));
            let b0 = 1.0 - su;
            let b1 = su * clamp(rng_next(rng), 0.0, 1.0);
            let b2 = 1.0 - b0 - b1;
            let em_pos = em.p0_prob.xyz * b0 + em.p1_alias.xyz * b1 + em.p2_ds.xyz * b2;
            let to_em = em_pos - next_o;
            let d2 = dot(to_em, to_em);
            let dist = sqrt(d2);
            if (dist > eps * 16.0) {
                let l = to_em / dist;
                let cos_surf = dot(normal, l);
                var cos_light = dot(em.normal_pdf.xyz, -l);
                if (bitcast<u32>(em.p2_ds.w) != 0u) {
                    cos_light = abs(cos_light);
                }
                if (cos_surf > 0.0 && dot(face_n, l) > 0.0 && cos_light > 1e-5
                    && !trace_occluded(next_o, l, dist - eps * 8.0))
                {
                    let pdf_nee = em.normal_pdf.w * d2 / cos_light;
                    let pdf_bsdf = cos_surf / PI;
                    let mis_w = power_heuristic(pdf_nee, pdf_bsdf);
                    out += throughput * (albedo / PI) * em.emissive_pad.xyz
                        * (cos_surf / max(pdf_nee, 1e-8)) * mis_w;
                }
            }
        }

        throughput *= albedo;
        if (bounce >= 2u) {
            let keep = clamp(max(throughput.x, max(throughput.y, throughput.z)), 0.05, 1.0);
            if (rng_next(rng) >= keep) {
                break;
            }
            throughput /= keep;
        }
        o = next_o;
        let ud0 = rng_next(rng);
        let ud1 = rng_next(rng);
        let u_dir = vec2<f32>(ud0, ud1);
        d = cosine_dir(normal, u_dir);
        if (dot(d, face_n) <= 0.0) {
            d = face_n;
        }
        prev_bsdf_pdf = max(dot(d, normal), 1e-5) / PI;
    }
    return RadianceResult(out, false);
}

@compute @workgroup_size(64)
fn trace_lightmap(@builtin(global_invocation_id) gid: vec3<u32>) {
    let local_i = gid.x;
    if (local_i >= params.counts1.y) {
        return;
    }
    let idx = params.counts1.x + local_i;
    let in_base = idx * 3u;
    let out_base = idx * 3u;

    let pos_page = work_in[in_base];
    let nrm_index = work_in[in_base + 1u];
    let face_pad = work_in[in_base + 2u];

    let pos = pos_page.xyz;
    let page_id = bitcast<u32>(pos_page.w);
    let normal = nrm_index.xyz;
    let texel_id = bitcast<u32>(nrm_index.w);
    let face = face_pad.xyz;

    let acc_rad = work_out[out_base];
    let acc_dir = work_out[out_base + 1u];
    let acc_welf = work_out[out_base + 2u];

    var rad_sum = acc_rad.xyz;
    var inside_cnt = bitcast<u32>(acc_rad.w);
    var dir_sum = acc_dir.xyz;
    var dir_w = acc_dir.w;
    var w_mean = acc_welf.x;
    var w_m2 = acc_welf.y;
    var w_count = bitcast<u32>(acc_welf.z);

    let texel_seed = params.counts2.y ^ (page_id * 2654435761u) ^ (texel_id * 2246822519u);
    var shift_rng = texel_seed ^ 0x9E3779B9u;
    let off_x = rng_next(&shift_rng);
    let off_y = rng_next(&shift_rng);
    let offset = vec2<f32>(off_x, off_y);
    let origin = pos + face * (params.misc.x * 4.0);
    let has_static = (params.counts2.w & 1u) != 0u;
    let n_lights = params.counts0.y;
    let eps8 = params.misc.x * 8.0;

    let s_start = params.counts1.z;
    let s_end = s_start + params.counts1.w;
    for (var s = s_start; s < s_end; s += 1u) {
        var rng = pcg_hash(texel_seed ^ (s * 0x9E3779B9u) ^ params.counts2.z);
        var d = cosine_dir(normal, r2_point(s, offset));
        let d_face = dot(d, face);
        if (d_face <= 0.0) {
            d = safe_normalize(d - face * (d_face * 1.01), face);
        }
        let res = trace_radiance(origin, d, &rng);
        var sample_e = res.rad;
        if (res.inside) {
            inside_cnt += 1u;
        }
        let lum = luminance(res.rad);
        dir_sum += d * lum;
        dir_w += lum;

        if (has_static) {
            for (var li = 0u; li < n_lights; li += 1u) {
                let lt = lights[li];
                let flags = bitcast<u32>(lt.pos_flags.w);
                if ((flags & 8u) == 0u) {
                    continue;
                }
                let kind = flags & 7u;
                var e_dir = vec3<f32>(0.0);
                var l_vec = vec3<f32>(0.0);
                var valid = false;
                if (kind == 0u) {
                    l_vec = safe_normalize(lt.pos_flags.xyz, vec3<f32>(0.0, 1.0, 0.0));
                    let ndl = dot(normal, l_vec);
                    if (ndl > 0.0 && !trace_occluded(origin, l_vec, 1e30)) {
                        e_dir = lt.rad_range.xyz * (ndl / PI);
                        valid = true;
                    }
                } else {
                    var to_v = vec3<f32>(0.0);
                    var area_term = 0.0;
                    var reach = 0.0;
                    if (kind == 3u) {
                        let hw = lt.p0.xyz;
                        let hh = lt.p1.xyz;
                        let area = lt.p0.w;
                        if (area > 0.0) {
                            let nl = -cross(hw, hh) / (area * 0.25);
                            let rx = rng_next(&rng);
                            let ry = rng_next(&rng);
                            let q = lt.pos_flags.xyz
                                + hw * (2.0 * rx - 1.0)
                                + hh * (2.0 * ry - 1.0);
                            to_v = q - origin;
                            let d2 = max(dot(to_v, to_v), 1e-8);
                            let dist = sqrt(d2);
                            var cos_l = dot(nl, -to_v / dist);
                            if ((flags & 16u) != 0u) {
                                cos_l = abs(cos_l);
                            }
                            if (cos_l > 0.0) {
                                let cd = lt.pos_flags.xyz - origin;
                                let win = range_window(dot(cd, cd), lt.rad_range.w);
                                area_term = (area * cos_l / d2) * win;
                                reach = dist - eps8;
                            }
                        }
                    } else {
                        to_v = lt.pos_flags.xyz - origin;
                        let d2 = max(dot(to_v, to_v), 1e-4);
                        let dist = sqrt(d2);
                        let ld = to_v / dist;
                        let radius = select(lt.p1.z, lt.p0.w, kind == 1u);
                        var atten = range_window(d2, lt.rad_range.w) / (d2 + radius * radius);
                        if (kind == 2u) {
                            let axis = lt.p0.xyz;
                            let t = clamp((dot(-ld, axis) - lt.p0.w) / max(lt.p1.w - lt.p0.w, 1e-4), 0.0, 1.0);
                            atten *= t * t;
                        }
                        area_term = atten;
                        reach = dist;
                    }
                    let dist = max(length(to_v), 1e-4);
                    l_vec = to_v / dist;
                    let ndl = dot(normal, l_vec);
                    if (area_term > 0.0 && ndl > 0.0 && !trace_occluded(origin, l_vec, reach)) {
                        e_dir = lt.rad_range.xyz * (area_term * ndl / PI);
                        valid = true;
                    }
                }
                if (valid) {
                    sample_e += e_dir;
                    let elum = luminance(e_dir);
                    dir_sum += l_vec * elum;
                    dir_w += elum;
                }
            }
        }

        rad_sum += sample_e;
        let sl = luminance(sample_e);
        w_count += 1u;
        let delta = sl - w_mean;
        w_mean += delta / f32(w_count);
        let delta2 = sl - w_mean;
        w_m2 += delta * delta2;
    }

    work_out[out_base] = vec4<f32>(rad_sum, bitcast<f32>(inside_cnt));
    work_out[out_base + 1u] = vec4<f32>(dir_sum, dir_w);
    work_out[out_base + 2u] = vec4<f32>(w_mean, w_m2, bitcast<f32>(w_count), 0.0);
}

fn fibonacci_dir(i: u32, n: u32, turn: f32) -> vec3<f32> {
    let golden = PI * (3.0 - sqrt(5.0));
    let y = 1.0 - ((f32(i) + 0.5) / f32(n)) * 2.0;
    let r = sqrt(max(1.0 - y * y, 0.0));
    let phi = golden * f32(i) + turn;
    return vec3<f32>(r * cos(phi), y, r * sin(phi));
}

@compute @workgroup_size(64)
fn trace_volume(@builtin(global_invocation_id) gid: vec3<u32>) {
    let local_i = gid.x;
    if (local_i >= params.counts1.y) {
        return;
    }
    let idx = params.counts1.x + local_i;
    let p = work_in[idx].xyz;
    let out_base = idx * 4u;

    let total_samples = params.counts2.x;
    let s_start = params.counts1.z;
    let s_end = s_start + params.counts1.w;

    var sh0 = work_out[out_base].xyz;
    var back_cnt = bitcast<u32>(work_out[out_base].w);
    var sh1 = work_out[out_base + 1u].xyz;
    var sh2 = work_out[out_base + 2u].xyz;
    var sh3 = work_out[out_base + 3u].xyz;

    let probe_seed = params.counts2.y ^ (idx * 0x9E3779B9u);
    var turn_rng = probe_seed;
    let turn = rng_next(&turn_rng) * TAU;
    let w_sphere = (4.0 * PI) / f32(total_samples);

    for (var j = s_start; j < s_end; j += 1u) {
        var rng = pcg_hash(probe_seed ^ (j * 2246822519u) ^ params.counts2.z);
        let d = fibonacci_dir(j, total_samples, turn);
        let res = trace_radiance(p, d, &rng);
        if (res.inside) {
            back_cnt += 1u;
        }
        let l = res.rad * w_sphere;
        sh0 += l * Y0;
        sh1 += l * (Y1 * d.y);
        sh2 += l * (Y1 * d.z);
        sh3 += l * (Y1 * d.x);
    }

    // Add static lights' direct contribution once on the first pass (s_start == 0)
    if (s_start == 0u && (params.counts2.w & 1u) != 0u) {
        let n_lights = params.counts0.y;
        let eps8 = params.misc.x * 8.0;
        let k_stat = 1.0 / f32(STATIC_VOLUME_SAMPLES);
        var rng = pcg_hash(probe_seed ^ 0xA5A5A5A5u);
        for (var si = 0u; si < STATIC_VOLUME_SAMPLES; si += 1u) {
            for (var li = 0u; li < n_lights; li += 1u) {
                let lt = lights[li];
                let flags = bitcast<u32>(lt.pos_flags.w);
                if ((flags & 8u) == 0u) {
                    continue;
                }
                let kind = flags & 7u;
                var e_rad = vec3<f32>(0.0);
                var l_vec = vec3<f32>(0.0);
                var valid = false;
                if (kind == 0u) {
                    l_vec = safe_normalize(lt.pos_flags.xyz, vec3<f32>(0.0, 1.0, 0.0));
                    if (!trace_occluded(p, l_vec, 1e30)) {
                        e_rad = lt.rad_range.xyz;
                        valid = true;
                    }
                } else {
                    var to_v = vec3<f32>(0.0);
                    var area_term = 0.0;
                    var reach = 0.0;
                    if (kind == 3u) {
                        let hw = lt.p0.xyz;
                        let hh = lt.p1.xyz;
                        let area = lt.p0.w;
                        if (area > 0.0) {
                            let nl = -cross(hw, hh) / (area * 0.25);
                            let rx = rng_next(&rng);
                            let ry = rng_next(&rng);
                            let q = lt.pos_flags.xyz
                                + hw * (2.0 * rx - 1.0)
                                + hh * (2.0 * ry - 1.0);
                            to_v = q - p;
                            let d2 = max(dot(to_v, to_v), 1e-8);
                            let dist = sqrt(d2);
                            var cos_l = dot(nl, -to_v / dist);
                            if ((flags & 16u) != 0u) {
                                cos_l = abs(cos_l);
                            }
                            if (cos_l > 0.0) {
                                let cd = lt.pos_flags.xyz - p;
                                let win = range_window(dot(cd, cd), lt.rad_range.w);
                                area_term = (area * cos_l / d2) * win;
                                reach = dist - eps8;
                            }
                        }
                    } else {
                        to_v = lt.pos_flags.xyz - p;
                        let d2 = max(dot(to_v, to_v), 1e-4);
                        let dist = sqrt(d2);
                        let ld = to_v / dist;
                        let radius = select(lt.p1.z, lt.p0.w, kind == 1u);
                        var atten = range_window(d2, lt.rad_range.w) / (d2 + radius * radius);
                        if (kind == 2u) {
                            let axis = lt.p0.xyz;
                            let t = clamp((dot(-ld, axis) - lt.p0.w) / max(lt.p1.w - lt.p0.w, 1e-4), 0.0, 1.0);
                            atten *= t * t;
                        }
                        area_term = atten;
                        reach = dist;
                    }
                    let dist = max(length(to_v), 1e-4);
                    l_vec = to_v / dist;
                    if (area_term > 0.0 && !trace_occluded(p, l_vec, reach)) {
                        e_rad = lt.rad_range.xyz * area_term;
                        valid = true;
                    }
                }
                if (valid) {
                    sh0 += e_rad * (Y0 * k_stat);
                    sh1 += e_rad * (Y1 * l_vec.y * k_stat);
                    sh2 += e_rad * (Y1 * l_vec.z * k_stat);
                    sh3 += e_rad * (Y1 * l_vec.x * k_stat);
                }
            }
        }
    }

    work_out[out_base] = vec4<f32>(sh0, bitcast<f32>(back_cnt));
    work_out[out_base + 1u] = vec4<f32>(sh1, 0.0);
    work_out[out_base + 2u] = vec4<f32>(sh2, 0.0);
    work_out[out_base + 3u] = vec4<f32>(sh3, 0.0);
}
