//! Uniform 16x16 spatial-grid planar union outline extractor with fixed-point
//! `i64` endpoint quantization and deterministic halo tie-breaking.

use super::outlines::{MapOutline, inside};
use glam::Vec2;

fn poly_aabb(poly: &[Vec2]) -> (Vec2, Vec2) {
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    for &p in poly {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    (lo, hi)
}

fn aabb_overlaps(a_lo: Vec2, a_hi: Vec2, b_lo: Vec2, b_hi: Vec2) -> bool {
    a_lo.x <= b_hi.x && a_hi.x >= b_lo.x && a_lo.y <= b_hi.y && a_hi.y >= b_lo.y
}

fn aabb_contains(lo: Vec2, hi: Vec2, p: Vec2) -> bool {
    p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y
}

/// Whether `poly` has a directed or undirected edge collinear with and covering
/// segment `(p, q)` within tolerance `eps`.
fn poly_covers_segment(poly: &[Vec2], p: Vec2, q: Vec2, eps: f32) -> bool {
    let d = q - p;
    let len = d.length();
    if len <= eps {
        return false;
    }
    let len2 = len * len;
    for (&c, &e) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let v = e - c;
        let vlen = v.length();
        if vlen <= eps {
            continue;
        }
        // Collinear check: both endpoints of (p, q) lie within eps of line (c, e).
        if (p - c).perp_dot(v).abs() > eps * vlen || (q - c).perp_dot(v).abs() > eps * vlen {
            continue;
        }
        let vlen2 = vlen * vlen;
        let tp = (p - c).dot(v) / vlen2;
        let tq = (q - c).dot(v) / vlen2;
        let tol = eps / vlen + eps / len2.sqrt();
        if tp >= -tol && tp <= 1.0 + tol && tq >= -tol && tq <= 1.0 + tol {
            return true;
        }
    }
    false
}

/// Planar union boundary of `polys`. Polygons with `owned == false`
/// participate in interior-edge cancellation without emitting edges of
/// their own. Uses a uniform 16x16 spatial grid and fixed-point quantized
/// keys to avoid O(E^2 * P) brute force and floating-point bit mismatches.
pub fn polygon_outline(
    polys: &[(bool, Vec<Vec2>)],
    eps: f32,
    layers: u32,
    mask: u32,
) -> MapOutline {
    let mut out = MapOutline {
        positions: Vec::new(),
        segments: Vec::new(),
        layers,
        mask,
    };
    if polys.is_empty() {
        return out;
    }

    let eps = eps.max(1e-6);
    let pad = Vec2::splat(eps * 2.0);
    let mut aabbs: Vec<(Vec2, Vec2)> = Vec::with_capacity(polys.len());
    let mut gmin = Vec2::splat(f32::INFINITY);
    let mut gmax = Vec2::splat(f32::NEG_INFINITY);
    for (_, poly) in polys {
        if poly.len() < 3 {
            aabbs.push((Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)));
            continue;
        }
        let (lo, hi) = poly_aabb(poly);
        gmin = gmin.min(lo);
        gmax = gmax.max(hi);
        aabbs.push((lo - pad, hi + pad));
    }
    if !gmin.is_finite() || !gmax.is_finite() {
        return out;
    }

    const GRID_N: usize = 16;
    let span = (gmax - gmin).max(Vec2::splat(eps * 4.0));
    let inv = Vec2::new(GRID_N as f32 / span.x, GRID_N as f32 / span.y);
    let cell_of = |p: Vec2| -> (usize, usize) {
        let gx = ((p.x - gmin.x) * inv.x).floor() as isize;
        let gy = ((p.y - gmin.y) * inv.y).floor() as isize;
        (
            gx.clamp(0, (GRID_N - 1) as isize) as usize,
            gy.clamp(0, (GRID_N - 1) as isize) as usize,
        )
    };
    let mut grid: Vec<Vec<usize>> = vec![Vec::new(); GRID_N * GRID_N];
    for (pi, &(lo, hi)) in aabbs.iter().enumerate() {
        if lo.x > hi.x {
            continue;
        }
        let (x0, y0) = cell_of(lo);
        let (x1, y1) = cell_of(hi);
        for gy in y0..=y1 {
            let row = gy * GRID_N;
            for gx in x0..=x1 {
                grid[row + gx].push(pi);
            }
        }
    }

    // Quantize emitted endpoints onto a fixed-point i64 grid so adjacent chunks
    // and split edges never disagree by 1 ULP of f32::to_bits().
    let quant_scale = 1.0f64 / f64::from((eps * 0.5).max(1e-6));
    let quant = |p: Vec2| -> [i64; 2] {
        [
            (f64::from(p.x) * quant_scale).round() as i64,
            (f64::from(p.y) * quant_scale).round() as i64,
        ]
    };

    let mut emitted: std::collections::BTreeSet<([i64; 2], [i64; 2])> =
        std::collections::BTreeSet::new();
    let mut stamp: Vec<u32> = vec![0; polys.len()];
    let mut epoch: u32 = 0;
    let mut candidates: Vec<usize> = Vec::new();
    let mut cuts: Vec<f32> = Vec::new();

    for (pi, (owned, poly)) in polys.iter().enumerate() {
        if !*owned || poly.len() < 3 {
            continue;
        }
        for (&a, &b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let d = b - a;
            let len = d.length();
            if len <= eps {
                continue;
            }
            let e_lo = a.min(b) - pad;
            let e_hi = a.max(b) + pad;
            let (gx0, gy0) = cell_of(e_lo);
            let (gx1, gy1) = cell_of(e_hi);
            epoch = epoch.wrapping_add(1);
            if epoch == 0 {
                stamp.fill(0);
                epoch = 1;
            }
            candidates.clear();
            for gy in gy0..=gy1 {
                let row = gy * GRID_N;
                for gx in gx0..=gx1 {
                    for &qi in &grid[row + gx] {
                        if stamp[qi] != epoch {
                            stamp[qi] = epoch;
                            let (q_lo, q_hi) = aabbs[qi];
                            if aabb_overlaps(e_lo, e_hi, q_lo, q_hi) {
                                candidates.push(qi);
                            }
                        }
                    }
                }
            }

            cuts.clear();
            cuts.push(0.0);
            cuts.push(1.0);
            let d_len2 = d.length_squared();
            for &qi in &candidates {
                let q = &polys[qi].1;
                for (&c, &e) in q.iter().zip(q.iter().cycle().skip(1)) {
                    let v = e - c;
                    let den = d.perp_dot(v);
                    if den.abs() > eps * eps {
                        let t = (c - a).perp_dot(v) / den;
                        let u = (c - a).perp_dot(d) / den;
                        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                            cuts.push(t);
                        }
                    } else if (c - a).perp_dot(d).abs() <= eps * len {
                        for p in [c, e] {
                            let t = (p - a).dot(d) / d_len2;
                            if (0.0..=1.0).contains(&t) {
                                cuts.push(t);
                            }
                        }
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b).abs() <= eps / len);

            let normal = Vec2::new(-d.y, d.x) * (eps / len);
            for t in cuts.windows(2) {
                let mid = a + d * ((t[0] + t[1]) * 0.5);
                let lp = mid + normal;
                let rp = mid - normal;
                let mut left = false;
                let mut right = false;
                for &qi in &candidates {
                    let (q_lo, q_hi) = aabbs[qi];
                    if !left && aabb_contains(q_lo, q_hi, lp) && inside(lp, &polys[qi].1) {
                        left = true;
                    }
                    if !right && aabb_contains(q_lo, q_hi, rp) && inside(rp, &polys[qi].1) {
                        right = true;
                    }
                    if left && right {
                        break;
                    }
                }
                if left == right {
                    continue;
                }
                let (p, q) = if right {
                    (a + d * t[0], a + d * t[1])
                } else {
                    (a + d * t[1], a + d * t[0])
                };
                if p.distance_squared(q) <= eps * eps {
                    continue;
                }
                // Deterministic cross-chunk tie-breaker: if an earlier non-owned
                // halo polygon (qi < pi in global row-major order) already covers
                // this exact exterior edge, that neighbour chunk owns it.
                let claimed_by_earlier_halo = candidates.iter().any(|&qi| {
                    qi < pi
                        && !polys[qi].0
                        && aabb_contains(aabbs[qi].0, aabbs[qi].1, mid)
                        && poly_covers_segment(&polys[qi].1, p, q, eps)
                });
                if claimed_by_earlier_halo {
                    continue;
                }
                let key = (quant(p), quant(q));
                if !emitted.insert(key) {
                    continue;
                }
                let n = out.positions.len() as u32;
                out.positions.extend([p, q]);
                out.segments.push([n, n + 1]);
            }
        }
    }
    out
}
