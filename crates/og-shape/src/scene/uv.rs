//! Exact 2D UV triangle overlap and coverage measures.

use core::cmp::Ordering;

use crate::math::DVec2;
use crate::math::predicates::orient2d;

/// UV measures.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UvMeasures {
    /// Sum of the UV triangles' areas (the unit square is 1); overlaps
    /// count twice.
    pub area: f64,
    /// Fraction of texel centres in the unit square covered by a triangle.
    pub coverage: f64,
    /// Fraction of texel centres covered by two triangles or more.
    pub overlap: f64,
    /// Pairs of UV triangles whose interiors overlap (exact).
    pub overlapping_pairs: usize,
    /// UV triangles wound clockwise (mirrored against their face).
    pub flipped: usize,
    /// UV triangles of zero area.
    pub zero_area: usize,
    /// Triangles with a corner outside the unit square.
    pub outside: usize,
}

/// Two 2D triangles overlap in a region of positive area (touching along
/// an edge or at a point does not count). Zero-area triangles overlap
/// nothing.
pub fn tris_overlap_2d(a: [DVec2; 3], b: [DVec2; 3]) -> bool {
    let ccw = |t: [DVec2; 3]| match orient2d(t[0], t[1], t[2]) {
        Ordering::Greater => Some(t),
        Ordering::Less => Some([t[0], t[2], t[1]]),
        Ordering::Equal => None,
    };
    let (Some(a), Some(b)) = (ccw(a), ccw(b)) else {
        return false;
    };
    // Separating axis: an edge of either with the other wholly on its
    // outer side (or on it).
    let separates = |t: [DVec2; 3], o: [DVec2; 3]| {
        (0..3).any(|k| {
            o.iter()
                .all(|&p| orient2d(t[k], t[(k + 1) % 3], p) != Ordering::Greater)
        })
    };
    !(separates(a, b) || separates(b, a))
}

/// A texel centre on a triangle's edge belongs to it when the edge runs up,
/// or flat and left: opposite edges of neighbours never both take it.
pub fn takes(a: DVec2, b: DVec2) -> bool {
    let d = b - a;
    d.y > 0.0 || (d.y == 0.0 && d.x < 0.0)
}

/// Measure UV coverage, overlap, exact overlapping pairs, flips and bounds
/// at `res × res` texel centres.
pub fn uv_measures(uv: &[[DVec2; 3]], res: u32) -> UvMeasures {
    let mut m = UvMeasures::default();
    let r = res as usize;
    let mut hits = vec![0u8; r * r];
    let mut live: Vec<u32> = Vec::new();
    for (i, t) in uv.iter().enumerate() {
        if t.iter()
            .any(|q| q.x < 0.0 || q.x > 1.0 || q.y < 0.0 || q.y > 1.0)
        {
            m.outside += 1;
        }
        let t = match orient2d(t[0], t[1], t[2]) {
            Ordering::Greater => *t,
            Ordering::Less => {
                m.flipped += 1;
                [t[0], t[2], t[1]]
            }
            Ordering::Equal => {
                m.zero_area += 1;
                continue;
            }
        };
        live.push(i as u32);
        m.area += (t[1] - t[0]).perp_dot(t[2] - t[0]) / 2.0;
        let lo = t[0].min(t[1]).min(t[2]);
        let hi = t[0].max(t[1]).max(t[2]);
        let span = |a: f64, b: f64| {
            let x0 = (a * res as f64 - 0.5).ceil().max(0.0) as i64;
            let x1 = (b * res as f64 - 0.5).floor().min(res as f64 - 1.0) as i64;
            (x0, x1)
        };
        let (x0, x1) = span(lo.x, hi.x);
        let (y0, y1) = span(lo.y, hi.y);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (x, y) = (x as usize, y as usize);
                let p = DVec2::new((x as f64 + 0.5) / res as f64, (y as f64 + 0.5) / res as f64);
                let inside = (0..3).all(|k| {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    match orient2d(a, b, p) {
                        Ordering::Greater => true,
                        Ordering::Equal => takes(a, b),
                        Ordering::Less => false,
                    }
                });
                if inside {
                    let h = &mut hits[y * r + x];
                    *h = h.saturating_add(1);
                }
            }
        }
    }
    let total = (r * r) as f64;
    m.coverage = hits.iter().filter(|&&h| h > 0).count() as f64 / total;
    m.overlap = hits.iter().filter(|&&h| h > 1).count() as f64 / total;
    m.overlapping_pairs = overlapping_pairs(uv, live).count();
    m
}

/// Exact interior intersections in a chart or a whole atlas, swept along u.
pub fn overlapping_pairs(
    uv: &[[DVec2; 3]],
    mut members: Vec<u32>,
) -> impl Iterator<Item = (u32, u32)> + '_ {
    let bounds = move |i: u32| {
        let t = uv[i as usize];
        (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]))
    };
    members.sort_by(|&a, &b| bounds(b).0.x.total_cmp(&bounds(a).0.x).then(b.cmp(&a)));
    let mut active = Vec::new();
    let mut next = 0;
    std::iter::from_fn(move || {
        loop {
            let &i = members.last()?;
            let (lo, hi) = bounds(i);
            if next == 0 {
                active.retain(|&j| bounds(j).1.x > lo.x);
            }
            while let Some(&j) = active.get(next) {
                next += 1;
                let (lo2, hi2) = bounds(j);
                if lo2.y < hi.y && hi2.y > lo.y && tris_overlap_2d(uv[i as usize], uv[j as usize]) {
                    return Some((i, j));
                }
            }
            members.pop();
            active.push(i);
            next = 0;
        }
    })
}
