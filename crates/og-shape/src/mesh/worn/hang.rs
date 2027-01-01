//! The part of a garment that hangs: below the hips, from where it stands off
//! the legs down. A skirt and a long coat's skirts do; trousers, which go
//! between the legs, and a jacket that ends at the hips do not. And how thick
//! the body is under it, for cloth to lie on.

use super::{Solid, Weights, tree};
use crate::math::DVec3;

/// The height of the slices it is measured in, over the body's.
const SLICE: f64 = 0.025;
/// A slice hangs where half its points are further from the skin than this
/// over the body's height.
const OFF: f64 = 0.02;
/// The way down over which cloth comes free of the skeleton, over the height.
const FREE: f64 = 0.08;
/// A skirt shorter than this over the height stays on the skeleton.
const LEAST: f64 = 0.1;
/// The share of the skin about a bone that its capsule holds.
const FLESH: f64 = 0.85;
/// How much nearer the cloth lies at rest than a capsule reaches (m), and how
/// far off the skin it is held (m).
const PRESSED: f64 = 0.02;
const CLEAR: f64 = 0.01;

/// Where a garment hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hang {
    /// The height it is held above.
    pub top: f64,
    /// The way down from there over which it comes free.
    pub free: f64,
    /// The height of its hem.
    pub hem: f64,
}

/// The joints down a leg, hip first.
pub type Leg = Vec<DVec3>;

/// Where `cloth` hangs about the `legs` of `body`, both at rest. Only points
/// `may` allows count: a sleeve hangs beside the legs too.
pub fn hangs(body: &Solid, cloth: &Solid, may: &[bool], legs: &[Leg; 2]) -> Option<Hang> {
    let (low, high) = (body.positions.iter())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| {
            (a.min(p.y), b.max(p.y))
        });
    let height = high - low;
    if height.is_nan() || height <= 0.0 {
        return None;
    }
    let below = legs[0].first()?.y.min(legs[1].first()?.y);
    let skin = tree::Tree::new(body);
    let most = 0.2 * height;
    let mut off: Vec<Vec<f64>> = Vec::new();
    for (p, _) in cloth.positions.iter().zip(may).filter(|(_, may)| **may) {
        if p.y >= below {
            continue;
        }
        let n = ((below - p.y) / (SLICE * height)) as usize;
        if off.len() <= n {
            off.resize(n + 1, Vec::new());
        }
        off[n].push(skin.nearest(*p, most).map_or(most, |t| t.2.sqrt()));
    }
    let hem = (cloth.positions.iter().zip(may))
        .filter(|(_, may)| **may)
        .map(|(p, _)| p.y)
        .fold(f64::INFINITY, f64::min);
    // From the hem up for as long as it hangs.
    let mut top = off.len();
    for (n, off) in off.iter_mut().enumerate().rev() {
        off.sort_by(f64::total_cmp);
        if off
            .get(off.len() / 2)
            .is_some_and(|half| *half < OFF * height)
        {
            break;
        }
        let y = below - (n as f64 + 0.5) * SLICE * height;
        if let (Some(a), Some(b)) = (at(&legs[0], y), at(&legs[1], y))
            && (cloth.triangles.iter())
                .any(|t| crosses(a, b, t.map(|i| cloth.positions[i as usize])))
        {
            break;
        }
        top = n;
    }
    let top = below - top as f64 * SLICE * height;
    (top - hem >= LEAST * height).then_some(Hang {
        top,
        free: FREE * height,
        hem,
    })
}

/// Where a leg is at a height.
fn at(leg: &Leg, y: f64) -> Option<DVec3> {
    leg.windows(2).find_map(|w| {
        let (a, b) = (w[0], w[1]);
        (a.y >= y && y > b.y).then(|| a.lerp(b, (a.y - y) / (a.y - b.y)))
    })
}

/// Whether the way from `a` to `b` goes through a triangle.
fn crosses(a: DVec3, b: DVec3, [p, q, r]: [DVec3; 3]) -> bool {
    let way = b - a;
    let (u, v) = (q - p, r - p);
    let h = way.cross(v);
    let det = u.dot(h);
    if det.abs() < 1e-18 {
        return false;
    }
    let s = a - p;
    let x = s.dot(h) / det;
    let k = s.cross(u);
    let y = way.dot(k) / det;
    let t = v.dot(k) / det;
    x >= 0.0 && y >= 0.0 && x + y <= 1.0 && (0.0..=1.0).contains(&t)
}

/// How thick the body is at both ends of the bone from `a` to `b`, which is
/// `bone` in its weights: as most of its skin stands off the bone, but no
/// further than the cloth hanging there leaves room for.
pub fn flesh(
    body: &Solid,
    weights: &[Weights],
    bone: u32,
    [a, b]: [DVec3; 2],
    cloth: &Solid,
    hang: &Hang,
) -> [f64; 2] {
    let along = (b - a) / (b - a).length_squared().max(1e-12);
    let end = |p: DVec3, e: usize| {
        let t = (p - a).dot(along);
        (-0.15..1.15).contains(&t) && if e == 0 { t < 0.45 } else { t > 0.55 }
    };
    let off = |p: DVec3| (p - a).reject_from(b - a).length();
    [0, 1].map(|e| {
        let mut skin: Vec<f64> = (body.positions.iter().zip(weights))
            .filter(|(p, w)| end(**p, e) && w.pairs().any(|(i, w)| i == bone && w > 0.5))
            .map(|(p, _)| off(*p))
            .collect();
        skin.sort_by(f64::total_cmp);
        let mut room: Vec<f64> = (cloth.positions.iter())
            .filter(|p| p.y < hang.top && end(**p, e))
            .map(|p| off(*p))
            .collect();
        room.sort_by(f64::total_cmp);
        let skin = skin.get((skin.len() as f64 * FLESH) as usize).copied();
        let room = room.get(room.len() / 50).copied();
        let room = room.unwrap_or(f64::INFINITY) + PRESSED;
        skin.unwrap_or(0.04).min(room).max(0.02) + CLEAR
    })
}
