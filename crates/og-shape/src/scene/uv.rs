//! Exact 2D UV triangle overlap and coverage measures.

use core::cmp::Ordering;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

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
///
/// Triangles with the same three UV corners (every copy of a leaf card)
/// are rasterised and paired once and counted by how many there are, so a
/// canopy of one card costs a card and not its square.
pub fn uv_measures(uv: &[[DVec2; 3]], res: u32) -> UvMeasures {
    let mut m = UvMeasures::default();
    let r = res as usize;
    let mut hits = vec![0u8; r * r];
    // Distinct counter-clockwise triangles in first-seen order, with how
    // many input triangles each stands for.
    let mut classes: Vec<([DVec2; 3], u64)> = Vec::new();
    let mut class_of: BTreeMap<[u64; 6], usize> = BTreeMap::new();
    for t in uv {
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
        m.area += (t[1] - t[0]).perp_dot(t[2] - t[0]) / 2.0;
        let key = [t[0].x, t[0].y, t[1].x, t[1].y, t[2].x, t[2].y].map(f64::to_bits);
        match class_of.entry(key) {
            Entry::Occupied(e) => classes[*e.get()].1 += 1,
            Entry::Vacant(e) => {
                e.insert(classes.len());
                classes.push((t, 1));
            }
        }
    }
    for &(t, copies) in &classes {
        let copies = copies.min(u8::MAX as u64) as u8;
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
                    *h = h.saturating_add(copies);
                }
            }
        }
    }
    let total = (r * r) as f64;
    m.coverage = hits.iter().filter(|&&h| h > 0).count() as f64 / total;
    m.overlap = hits.iter().filter(|&&h| h > 1).count() as f64 / total;
    // Copies of one triangle overlap each other; two classes that overlap
    // do so once for every pairing of their copies.
    let distinct: Vec<[DVec2; 3]> = classes.iter().map(|&(t, _)| t).collect();
    let within: u64 = classes.iter().map(|&(_, n)| n * (n - 1) / 2).sum();
    let across: u64 = overlapping_pairs(&distinct, (0..distinct.len() as u32).collect())
        .map(|(i, j)| classes[i as usize].1 * classes[j as usize].1)
        .sum();
    m.overlapping_pairs = (within + across) as usize;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_a_uv_triangle_count_as_many_triangles() {
        let v = DVec2::new;
        // Three copies of a half square (one wound clockwise), two of a
        // triangle inside it, and one triangle clear of both.
        let half = [v(0., 0.), v(1., 0.), v(0., 1.)];
        let inner = [v(0.25, 0.25), v(0.75, 0.25), v(0.25, 0.75)];
        let clear = [v(0.7, 0.8), v(1., 0.8), v(1., 1.)];
        let uv = [half, inner, [half[0], half[2], half[1]], clear, inner, half];
        let m = uv_measures(&uv, 4);
        // 3 pairs among the halves, 1 among the inners, 3 × 2 between them.
        assert_eq!(m.overlapping_pairs, 10);
        assert_eq!(m.flipped, 1);
        // The half square takes 10 of 16 texel centres, the clear one 1.
        assert_eq!(m.coverage, 11.0 / 16.0);
        assert_eq!(m.overlap, 10.0 / 16.0);
        assert_eq!(m.area, 3.0 * 0.5 + 2.0 * 0.125 + 0.03);
    }
}
