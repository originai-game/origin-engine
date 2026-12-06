//! Deterministic periodic PBR road & bridge surface texture generator
//! (migrated from `scripts/road-textures.ts` into `og-generation`).
//!
//! Generates tileable `albedo`, tangent-space `normal`, `metallic_roughness`,
//! and `ao` RGBA8 maps using periodic value noise, periodic faceted Voronoi
//! stones (`F2 - F1` border + tilted facet planes + fines fill), and 3-pass
//! periodic box blur. Zero host libm or non-deterministic hashes.

use og_core::math::double::{cos, sin};
use og_core::rng::Rng;

/// Procedural road / bridge material preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadSurfaceKind {
    Asphalt,
    Gravel,
    Planks,
    Ashlar,
}

/// Parameters for generating a tileable PBR road surface set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadSurfaceDesc {
    pub kind: RoadSurfaceKind,
    /// Texture width and height in texels (power of two recommended, 32..=1024).
    pub size: u32,
    pub seed: u32,
}

/// Complete tileable PBR RGBA8 map set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoadSurfaceMaps {
    pub size: u32,
    pub albedo_rgba: Vec<u8>,
    pub normal_rgba: Vec<u8>,
    pub mr_rgba: Vec<u8>,
    pub ao_rgba: Vec<u8>,
}

fn periodic_value_noise(n: usize, cells: usize, seed: u32) -> Vec<f64> {
    let cells = cells.max(1);
    let mut rng = Rng::new(seed);
    let lattice: Vec<f64> = (0..cells * cells)
        .map(|_| rng.next_f64() * 2.0 - 1.0)
        .collect();
    let mut out = vec![0.0f64; n * n];
    let smooth = |t: f64| t * t * (3.0 - 2.0 * t);
    for y in 0..n {
        let fy = (y as f64 / n as f64) * cells as f64;
        let iy = fy.floor() as usize;
        let ty = smooth(fy - iy as f64);
        let j0 = iy % cells;
        let j1 = (iy + 1) % cells;
        for x in 0..n {
            let fx = (x as f64 / n as f64) * cells as f64;
            let ix = fx.floor() as usize;
            let tx = smooth(fx - ix as f64);
            let i0 = ix % cells;
            let i1 = (ix + 1) % cells;
            let v00 = lattice[j0 * cells + i0];
            let v10 = lattice[j0 * cells + i1];
            let v01 = lattice[j1 * cells + i0];
            let v11 = lattice[j1 * cells + i1];
            let a = v00 + (v10 - v00) * tx;
            let b = v01 + (v11 - v01) * tx;
            out[y * n + x] = a + (b - a) * ty;
        }
    }
    out
}

fn periodic_fbm(n: usize, cells: usize, octaves: usize, seed: u32) -> Vec<f64> {
    let mut out = vec![0.0f64; n * n];
    let mut amp = 1.0f64;
    let mut total = 0.0f64;
    for o in 0..octaves {
        let freq = cells.checked_shl(o as u32).unwrap_or(cells).min(n);
        let layer = periodic_value_noise(n, freq, seed.wrapping_add((o as u32).wrapping_mul(7919)));
        for (dst, &v) in out.iter_mut().zip(&layer) {
            *dst += v * amp;
        }
        total += amp;
        amp *= 0.5;
    }
    if total > 0.0 {
        for v in &mut out {
            *v /= total;
        }
    }
    out
}

struct StoneField {
    height: Vec<f64>,
    tone: Vec<f64>,
    exposed: Vec<f64>,
}

#[allow(clippy::too_many_arguments)]
fn faceted_stones(
    n: usize,
    grid: usize,
    top: [f64; 2],
    facets: usize,
    slope: f64,
    edge: f64,
    fill: f64,
    gap: f64,
    empty: f64,
    seed: u32,
) -> StoneField {
    let mut rng = Rng::new(seed);
    let cell = n as f64 / grid as f64;
    struct Seed {
        x: f64,
        y: f64,
        h: f64,
        tone: f64,
        inset: f64,
        tilt: [f64; 2],
        planes: Vec<[f64; 3]>,
    }
    let mut seeds = Vec::with_capacity(grid * grid);
    for j in 0..grid {
        for i in 0..grid {
            let mut planes = Vec::with_capacity(facets);
            let turn = rng.next_f64() * core::f64::consts::TAU;
            for k in 0..facets {
                let a = turn
                    + (k as f64 / facets as f64) * core::f64::consts::TAU
                    + (rng.next_f64() - 0.5) * 0.9;
                planes.push([cos(a), sin(a), slope * (0.35 + 0.65 * rng.next_f64())]);
            }
            let ta = rng.next_f64() * core::f64::consts::TAU;
            let tm = slope * 0.6 * rng.next_f64();
            let sx = (i as f64 + 0.075 + 0.85 * rng.next_f64()) * cell;
            let sy = (j as f64 + 0.075 + 0.85 * rng.next_f64()) * cell;
            let h = top[0] + (top[1] - top[0]) * rng.next_f64();
            let tone = rng.next_f64() * 2.0 - 1.0;
            let r_gap = rng.next_f64();
            let inset = if rng.next_f64() < empty {
                f64::INFINITY
            } else {
                gap * (0.2 + 1.6 * r_gap * r_gap)
            };
            seeds.push(Seed {
                x: sx,
                y: sy,
                h,
                tone,
                inset,
                tilt: [cos(ta) * tm, sin(ta) * tm],
                planes,
            });
        }
    }

    let mut height = vec![0.0f64; n * n];
    let mut tone = vec![0.0f64; n * n];
    let mut exposed = vec![0.0f64; n * n];
    let g_i = grid as isize;

    for y in 0..n {
        let cj = (y as f64 / cell).floor() as isize;
        for x in 0..n {
            let ci = (x as f64 / cell).floor() as isize;
            let mut d1 = f64::INFINITY;
            let mut d2 = f64::INFINITY;
            let mut best_idx = 0usize;
            let mut bx = 0.0;
            let mut by = 0.0;
            for dj in -2..=2 {
                for di in -2..=2 {
                    let gi = ci + di;
                    let gj = cj + dj;
                    let wi = gi.rem_euclid(g_i) as usize;
                    let wj = gj.rem_euclid(g_i) as usize;
                    let idx = wj * grid + wi;
                    let s = &seeds[idx];
                    let sx = s.x + (gi.div_euclid(g_i) as f64) * n as f64;
                    let sy = s.y + (gj.div_euclid(g_i) as f64) * n as f64;
                    let dx = x as f64 - sx;
                    let dy = y as f64 - sy;
                    let d = (dx * dx + dy * dy).sqrt();
                    if d < d1 {
                        d2 = d1;
                        d1 = d;
                        best_idx = idx;
                        bx = dx;
                        by = dy;
                    } else if d < d2 {
                        d2 = d;
                    }
                }
            }
            let s = &seeds[best_idx];
            let mut roof = f64::INFINITY;
            for &[px, py, m] in &s.planes {
                let proj = (px * bx + py * by).max(0.0);
                roof = roof.min(s.h - m * proj);
            }
            roof += s.tilt[0] * bx + s.tilt[1] * by;
            let rim = edge * (0.5 * (d2 - d1) - s.inset);
            let stone = roof.min(rim).max(0.0);
            let i = y * n + x;
            height[i] = stone.max(fill);
            tone[i] = s.tone;
            exposed[i] = ((stone - fill) / (0.35 * fill).max(0.5)).clamp(0.0, 1.0);
        }
    }
    StoneField {
        height,
        tone,
        exposed,
    }
}

fn periodic_box_blur(a: &[f64], n: usize, radius: usize) -> Vec<f64> {
    if radius == 0 {
        return a.to_vec();
    }
    let mut cur = a.to_vec();
    let denom = (2 * radius + 1) as f64;
    let r_i = radius as isize;
    let n_i = n as isize;
    for _ in 0..3 {
        for horizontal in [true, false] {
            let mut out = vec![0.0f64; n * n];
            for l in 0..n {
                let at = |k: isize| -> f64 {
                    let w = k.rem_euclid(n_i) as usize;
                    if horizontal {
                        cur[l * n + w]
                    } else {
                        cur[w * n + l]
                    }
                };
                let mut sum = 0.0;
                for k in -r_i..=r_i {
                    sum += at(k);
                }
                for k in 0..n {
                    if horizontal {
                        out[l * n + k] = sum / denom;
                    } else {
                        out[k * n + l] = sum / denom;
                    }
                    sum += at(k as isize + r_i + 1) - at(k as isize - r_i);
                }
            }
            cur = out;
        }
    }
    cur
}

fn to_u8(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Generates a complete tileable PBR road/bridge texture set (`albedo`, `normal`, `mr`, `ao`).
pub fn generate_road_surface(desc: &RoadSurfaceDesc) -> Result<RoadSurfaceMaps, String> {
    let n = desc.size as usize;
    if !(32..=1024).contains(&n) {
        return Err(format!("road surface size must be in 32..=1024, got {n}"));
    }
    let scale = n as f64 / 512.0;
    let macro_n = periodic_fbm(n, 4, 4, desc.seed ^ 0x1357);
    let fine_n = periodic_fbm(n, 16, 3, desc.seed ^ 0x2468);

    let mut height = vec![0.0f64; n * n];
    let mut albedo_rgba = vec![0u8; n * n * 4];
    let mut mr_rgba = vec![0u8; n * n * 4];

    match desc.kind {
        RoadSurfaceKind::Asphalt | RoadSurfaceKind::Gravel => {
            let (grid, top, fill, gap, empty, base_col, stone_col, base_rough) = match desc.kind {
                RoadSurfaceKind::Asphalt => (
                    (32.0 * scale).round().max(8.0) as usize,
                    [1.6 * scale, 2.8 * scale],
                    1.1 * scale,
                    0.4 * scale,
                    0.08,
                    [0.14, 0.145, 0.155],
                    [0.26, 0.27, 0.28],
                    0.82,
                ),
                RoadSurfaceKind::Gravel => (
                    (20.0 * scale).round().max(6.0) as usize,
                    [2.8 * scale, 5.2 * scale],
                    1.4 * scale,
                    0.9 * scale,
                    0.12,
                    [0.34, 0.30, 0.24],
                    [0.52, 0.48, 0.42],
                    0.92,
                ),
                _ => unreachable!(),
            };
            let st = faceted_stones(
                n,
                grid,
                top,
                5,
                0.28,
                1.4,
                fill,
                gap,
                empty,
                desc.seed.wrapping_add(17),
            );
            for i in 0..n * n {
                height[i] = st.height[i] + macro_n[i] * 0.6 * scale + fine_n[i] * 0.2 * scale;
                let e = st.exposed[i];
                let t = 0.08 * st.tone[i] + 0.05 * macro_n[i];
                for c in 0..3 {
                    let col = base_col[c] + (stone_col[c] - base_col[c]) * e + t;
                    albedo_rgba[i * 4 + c] = to_u8(col);
                }
                albedo_rgba[i * 4 + 3] = 255;
                let rough = (base_rough - 0.12 * e + 0.05 * fine_n[i]).clamp(0.35, 0.98);
                mr_rgba[i * 4] = 0;
                mr_rgba[i * 4 + 1] = to_u8(rough);
                mr_rgba[i * 4 + 2] = 0;
                mr_rgba[i * 4 + 3] = 255;
            }
        }
        RoadSurfaceKind::Planks => {
            let planks = 8usize;
            let grain = periodic_fbm(n, 8, 4, desc.seed ^ 0x55AA);
            for y in 0..n {
                let p_idx = (y * planks) / n;
                let local_y = (y * planks) % n;
                let seam_y = local_y < 2 || local_y + 2 >= n;
                let tone = ((p_idx * 37 + desc.seed as usize) % 11) as f64 / 10.0 - 0.5;
                for x in 0..n {
                    let i = y * n + x;
                    let seam_x = ((x + p_idx * (n / 3)) % n) < 2;
                    let joint = if seam_y || seam_x { 0.0 } else { 1.0 };
                    let h = joint * (2.0 + 0.5 * grain[i] + 0.25 * fine_n[i]) * scale;
                    height[i] = h;
                    let k = 0.75 + 0.18 * grain[i] + 0.12 * tone;
                    let mul = if joint > 0.5 { 1.0 } else { 0.35 };
                    albedo_rgba[i * 4] = to_u8(0.46 * k * mul);
                    albedo_rgba[i * 4 + 1] = to_u8(0.32 * k * mul);
                    albedo_rgba[i * 4 + 2] = to_u8(0.19 * k * mul);
                    albedo_rgba[i * 4 + 3] = 255;
                    mr_rgba[i * 4] = 0;
                    mr_rgba[i * 4 + 1] = to_u8((0.78 - 0.08 * grain[i]).clamp(0.45, 0.95));
                    mr_rgba[i * 4 + 2] = 0;
                    mr_rgba[i * 4 + 3] = 255;
                }
            }
        }
        RoadSurfaceKind::Ashlar => {
            let rows = 8usize;
            let cols = 4usize;
            for y in 0..n {
                let row = (y * rows) / n;
                let ly = (y * rows) % n;
                let mortar_y = ly < 3 || ly + 3 >= n;
                for x in 0..n {
                    let shifted = (x + (row % 2) * (n / (cols * 2))) % n;
                    let col = (shifted * cols) / n;
                    let lx = (shifted * cols) % n;
                    let mortar_x = lx < 3 || lx + 3 >= n;
                    let i = y * n + x;
                    let stone = !(mortar_x || mortar_y);
                    let tone =
                        (((row * 13 + col * 29 + desc.seed as usize) % 17) as f64 / 16.0) - 0.5;
                    height[i] = if stone {
                        (3.0 + 0.7 * macro_n[i] + 0.3 * fine_n[i]) * scale
                    } else {
                        0.4 * scale
                    };
                    let base = if stone {
                        0.52 + 0.09 * tone + 0.05 * macro_n[i]
                    } else {
                        0.30
                    };
                    albedo_rgba[i * 4] = to_u8(base * 1.02);
                    albedo_rgba[i * 4 + 1] = to_u8(base);
                    albedo_rgba[i * 4 + 2] = to_u8(base * 0.94);
                    albedo_rgba[i * 4 + 3] = 255;
                    mr_rgba[i * 4] = 0;
                    mr_rgba[i * 4 + 1] = to_u8(if stone { 0.84 } else { 0.96 });
                    mr_rgba[i * 4 + 2] = 0;
                    mr_rgba[i * 4 + 3] = 255;
                }
            }
        }
    }

    // Normal map from central differences + AO from height minus blurred height.
    let blurred = periodic_box_blur(&height, n, (n / 48).max(2));
    let mut normal_rgba = vec![0u8; n * n * 4];
    let mut ao_rgba = vec![0u8; n * n * 4];
    let n_i = n as isize;
    for y in 0..n {
        let ym = (y as isize - 1).rem_euclid(n_i) as usize;
        let yp = (y as isize + 1).rem_euclid(n_i) as usize;
        for x in 0..n {
            let xm = (x as isize - 1).rem_euclid(n_i) as usize;
            let xp = (x as isize + 1).rem_euclid(n_i) as usize;
            let dx = 0.5 * (height[y * n + xp] - height[y * n + xm]);
            let dy = 0.5 * (height[yp * n + x] - height[ym * n + x]);
            let nx = -dx;
            let ny = -dy;
            let nz = 1.0;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
            let i = y * n + x;
            normal_rgba[i * 4] = to_u8(nx * inv * 0.5 + 0.5);
            normal_rgba[i * 4 + 1] = to_u8(ny * inv * 0.5 + 0.5);
            normal_rgba[i * 4 + 2] = to_u8(nz * inv * 0.5 + 0.5);
            normal_rgba[i * 4 + 3] = 255;

            let ao = (0.78 + 0.18 * (height[i] - blurred[i])).clamp(0.18, 1.0);
            let ao_b = to_u8(ao);
            ao_rgba[i * 4] = ao_b;
            ao_rgba[i * 4 + 1] = ao_b;
            ao_rgba[i * 4 + 2] = ao_b;
            ao_rgba[i * 4 + 3] = 255;
        }
    }

    Ok(RoadSurfaceMaps {
        size: desc.size,
        albedo_rgba,
        normal_rgba,
        mr_rgba,
        ao_rgba,
    })
}
