//! Exact integer-grid planar union outline extractor powered by `i_overlay`,
//! with deterministic chunk-boundary halo seam cancellation and tie-breaking.

use super::outlines::{MapOutline, inside};
use glam::Vec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

type Contour = Vec<[f64; 2]>;
type Shape = Vec<Contour>;

fn signed_area2_f64(pts: &[[f64; 2]]) -> f64 {
    let mut sum = 0.0;
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        sum += a[0] * b[1] - a[1] * b[0];
    }
    sum
}

fn signed_area2_vec2(pts: &[Vec2]) -> f64 {
    let mut sum = 0.0;
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        sum += f64::from(a.x) * f64::from(b.y) - f64::from(a.y) * f64::from(b.x);
    }
    sum
}

/// Convert a tile polygon to a CCW `f64` contour for `i_overlay` `NonZero` union.
/// Returns `None` for degenerate polygons (< 3 vertices or ~0 area).
fn to_ccw_contour(poly: &[Vec2], eps2: f64) -> Option<Contour> {
    if poly.len() < 3 {
        return None;
    }
    let area2 = signed_area2_vec2(poly);
    if area2.abs() <= eps2 {
        return None;
    }
    let mut out: Contour = poly
        .iter()
        .map(|p| [f64::from(p.x), f64::from(p.y)])
        .collect();
    if area2 < 0.0 {
        out.reverse();
    }
    Some(out)
}

/// Point-in-contour test in `f64` (even-odd ray cast).
fn point_in_contour(p: [f64; 2], c: &[[f64; 2]]) -> bool {
    let mut odd = false;
    let n = c.len();
    for i in 0..n {
        let a = c[i];
        let b = c[(i + 1) % n];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            odd = !odd;
        }
    }
    odd
}

/// Whether `p` lies inside the union of `shapes` (each shape is `[outer, hole...]`).
fn point_in_shapes(p: [f64; 2], shapes: &[Shape], aabbs: &[([f64; 2], [f64; 2])]) -> bool {
    for (shape, &(lo, hi)) in shapes.iter().zip(aabbs) {
        if p[0] < lo[0] || p[0] > hi[0] || p[1] < lo[1] || p[1] > hi[1] {
            continue;
        }
        if shape.is_empty() || !point_in_contour(p, &shape[0]) {
            continue;
        }
        if shape[1..].iter().any(|hole| point_in_contour(p, hole)) {
            continue;
        }
        return true;
    }
    false
}

fn shape_aabb(shape: &Shape, pad: f64) -> ([f64; 2], [f64; 2]) {
    let mut lo = [f64::INFINITY, f64::INFINITY];
    let mut hi = [f64::NEG_INFINITY, f64::NEG_INFINITY];
    if let Some(outer) = shape.first() {
        for &[x, y] in outer {
            lo[0] = lo[0].min(x);
            lo[1] = lo[1].min(y);
            hi[0] = hi[0].max(x);
            hi[1] = hi[1].max(y);
        }
    }
    ([lo[0] - pad, lo[1] - pad], [hi[0] + pad, hi[1] + pad])
}

/// Planar union boundary of `polys`. Polygons with `owned == false`
/// participate in interior-edge cancellation without emitting edges of
/// their own. Uses `i_overlay`'s exact integer-grid boolean union so
/// collinear edges merge and floating-point cracks never occur.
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

    let eps_f32 = eps.max(1e-6);
    let eps = f64::from(eps_f32);
    let eps2 = eps * eps;

    let mut owned_in: Vec<Contour> = Vec::new();
    let mut halo_in: Vec<Contour> = Vec::new();
    for (owned, poly) in polys {
        let Some(c) = to_ccw_contour(poly, eps2) else {
            continue;
        };
        if *owned {
            owned_in.push(c);
        } else {
            halo_in.push(c);
        }
    }
    if owned_in.is_empty() {
        return out;
    }

    let empty: Vec<Contour> = Vec::new();
    let owned_shapes: Vec<Shape> = owned_in.overlay(&empty, OverlayRule::Union, FillRule::NonZero);
    if owned_shapes.is_empty() {
        return out;
    }

    let halo_shapes: Vec<Shape> = if halo_in.is_empty() {
        Vec::new()
    } else {
        halo_in.overlay(&empty, OverlayRule::Union, FillRule::NonZero)
    };
    let halo_aabbs: Vec<([f64; 2], [f64; 2])> = halo_shapes
        .iter()
        .map(|s| shape_aabb(s, eps * 2.0))
        .collect();

    // Collect directed edges of halo shapes for exact sub-segment splitting.
    type HaloEdge = ([f64; 2], [f64; 2], [f64; 2], [f64; 2]);
    let mut halo_edges: Vec<HaloEdge> = Vec::new();
    for shape in &halo_shapes {
        for contour in shape {
            let n = contour.len();
            for i in 0..n {
                let c = contour[i];
                let e = contour[(i + 1) % n];
                let lo = [c[0].min(e[0]) - eps * 2.0, c[1].min(e[1]) - eps * 2.0];
                let hi = [c[0].max(e[0]) + eps * 2.0, c[1].max(e[1]) + eps * 2.0];
                halo_edges.push((c, e, lo, hi));
            }
        }
    }

    let mut cuts: Vec<f64> = Vec::new();
    let mut push_segment = |a: [f64; 2], b: [f64; 2]| {
        let p = Vec2::new(a[0] as f32, a[1] as f32);
        let q = Vec2::new(b[0] as f32, b[1] as f32);
        if p.distance_squared(q) <= eps_f32 * eps_f32 {
            return;
        }
        let n = out.positions.len() as u32;
        out.positions.extend([p, q]);
        out.segments.push([n, n + 1]);
    };

    for shape in owned_shapes {
        for (ci, mut contour) in shape.into_iter().enumerate() {
            let n = contour.len();
            if n < 3 {
                continue;
            }
            // Convention: solid lies on the RIGHT of directed segment a -> b,
            // outward normal (-dy, dx) lies on the LEFT.
            // Outer boundary (ci == 0) must be CW (area < 0); holes (ci > 0) must be CCW (area > 0).
            let area2 = signed_area2_f64(&contour);
            let want_cw = ci == 0;
            if (want_cw && area2 > 0.0) || (!want_cw && area2 < 0.0) {
                contour.reverse();
            }

            for i in 0..n {
                let a = contour[i];
                let b = contour[(i + 1) % n];
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let len2 = dx * dx + dy * dy;
                if len2 <= eps2 {
                    continue;
                }
                if halo_shapes.is_empty() {
                    push_segment(a, b);
                    continue;
                }

                let len = len2.sqrt();
                let e_lo = [a[0].min(b[0]) - eps * 2.0, a[1].min(b[1]) - eps * 2.0];
                let e_hi = [a[0].max(b[0]) + eps * 2.0, a[1].max(b[1]) + eps * 2.0];

                cuts.clear();
                cuts.push(0.0);
                cuts.push(1.0);
                for &(c, e, h_lo, h_hi) in &halo_edges {
                    if e_lo[0] > h_hi[0]
                        || e_hi[0] < h_lo[0]
                        || e_lo[1] > h_hi[1]
                        || e_hi[1] < h_lo[1]
                    {
                        continue;
                    }
                    let vx = e[0] - c[0];
                    let vy = e[1] - c[1];
                    let den = dx * vy - dy * vx;
                    let cax = c[0] - a[0];
                    let cay = c[1] - a[1];
                    if den.abs() > eps2 {
                        let t = (cax * vy - cay * vx) / den;
                        let u = (cax * dy - cay * dx) / den;
                        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                            cuts.push(t);
                        }
                    } else if (cax * dy - cay * dx).abs() <= eps * len {
                        for pt in [c, e] {
                            let t = ((pt[0] - a[0]) * dx + (pt[1] - a[1]) * dy) / len2;
                            if (0.0..=1.0).contains(&t) {
                                cuts.push(t);
                            }
                        }
                    }
                }
                cuts.sort_by(f64::total_cmp);
                cuts.dedup_by(|x, y| (*x - *y).abs() <= eps / len);

                // Outward normal points LEFT of a -> b.
                let nx = -dy * (eps / len);
                let ny = dx * (eps / len);
                for w in cuts.windows(2) {
                    let tm = 0.5 * (w[0] + w[1]);
                    let mid = [a[0] + dx * tm, a[1] + dy * tm];
                    let out_pt = [mid[0] + nx, mid[1] + ny];
                    // If the outward side lies inside a neighbour chunk's halo,
                    // this is an interior seam between chunks — discard.
                    if point_in_shapes(out_pt, &halo_shapes, &halo_aabbs) {
                        continue;
                    }
                    // If the inward side ALSO lies inside a halo polygon, an
                    // overhanging neighbour polygon shares this exact exterior
                    // boundary; let the earliest polygon in row-major order win.
                    let in_pt = [mid[0] - nx, mid[1] - ny];
                    if point_in_shapes(in_pt, &halo_shapes, &halo_aabbs) {
                        let in_v = Vec2::new(in_pt[0] as f32, in_pt[1] as f32);
                        let first_owner = polys
                            .iter()
                            .find(|(_, poly)| poly.len() >= 3 && inside(in_v, poly))
                            .map(|(owned, _)| *owned);
                        if first_owner == Some(false) {
                            continue;
                        }
                    }
                    let p = [a[0] + dx * w[0], a[1] + dy * w[0]];
                    let q = [a[0] + dx * w[1], a[1] + dy * w[1]];
                    push_segment(p, q);
                }
            }
        }
    }

    out
}
