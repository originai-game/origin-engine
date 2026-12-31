//! Lots: the ring of lots along a block's street edges, each strip the
//! ground nearest its street within the ring's depth, cut across.

use glam::DVec2;

use super::geom::{EPS, Poly, area2, edge};
use super::{Lot, LotsDesc, Sides, Stream, key};

/// The widths a frontage of `len` is cut into: each drawn between the
/// least and the greatest while what is left allows another, the last
/// what remains (outside the range only when no cut can keep it in).
fn widths(len: f64, w: [f64; 2], s: &mut Stream) -> Vec<f64> {
    let mut out = Vec::new();
    let mut left = len;
    while left >= w[0] * 2.0 && left > w[1] {
        let x = s.range(w[0], w[1].min(left - w[0]));
        out.push(x);
        left -= x;
    }
    out.push(left);
    out
}

/// What a cut leaves along it, in place of a street in a [`Poly`]'s tags.
const FRONT: Option<usize> = Some(0);
const SIDE: Option<usize> = Some(1);
const BACK: Option<usize> = Some(2);

/// A block edge that lots front.
struct Front {
    /// Its place in the block.
    edge: usize,
    a: DVec2,
    end: DVec2,
    /// Along it, and into the block.
    e: DVec2,
    n: DVec2,
}

impl Front {
    fn len(&self) -> f64 {
        self.a.distance(self.end)
    }

    /// What of `p` is no nearer `o`'s line than this one's.
    fn nearer(&self, p: Poly, o: &Front) -> Poly {
        let g = self.n - o.n;
        if g.length() > 1e-9 {
            // Two that face each other meet back to back, but where they
            // share a corner the line between them runs to the street.
            let corner = self.end.distance(o.a).min(o.end.distance(self.a)) < 1e-6;
            let tag = if self.n.dot(o.n) < -0.7 && !corner {
                BACK
            } else {
                SIDE
            };
            p.clip(g, self.a.dot(self.n) - o.a.dot(o.n), tag)
        } else if (o.a - self.a).dot(self.e) > 0.0 {
            // In line with it: the land between them is split at the
            // ends that face each other.
            p.clip(self.e, ((self.end + o.a) / 2.0).dot(self.e), SIDE)
        } else {
            p.clip(-self.e, -((self.a + o.end) / 2.0).dot(self.e), SIDE)
        }
    }

    /// What of `p` lies within `depth` of its line.
    fn within(&self, p: Poly, depth: f64) -> Poly {
        p.clip(self.n, depth + self.a.dot(self.n), BACK)
    }

    /// What of `p` lies along it from `from` to `to` metres.
    fn between(&self, p: Poly, from: Option<f64>, to: Option<f64>) -> Poly {
        let at = self.a.dot(self.e);
        let p = match from {
            Some(from) => p.clip(-self.e, -(at + from), SIDE),
            None => p,
        };
        match to {
            Some(to) => p.clip(self.e, at + to, SIDE),
            None => p,
        }
    }

    /// Edge `i` of `p` runs along it for so many metres.
    fn along(&self, p: &Poly, i: usize) -> f64 {
        let (q, r) = (p.points[i], p.points[(i + 1) % p.len()]);
        let on = |q: DVec2| (q - self.a).dot(self.n).abs() < 1e-7;
        if on(q) && on(r) {
            (r - q).dot(self.e).max(0.0)
        } else {
            0.0
        }
    }

    /// `p`'s corners from its edge along this front on, and what each edge
    /// faces: one no cut left by the way it does.
    fn first(&self, p: Poly) -> Option<(Vec<DVec2>, Vec<Sides>)> {
        let k = p.len();
        let start = (0..k).find(|&i| self.along(&p, i) > EPS)?;
        let turn = |i: usize| (start + i) % k;
        let sides = (0..k).map(|i| match p.streets[turn(i)] {
            _ if i == 0 => Sides::Front,
            FRONT => Sides::Front,
            SIDE => Sides::Sides,
            BACK => Sides::Back,
            _ if edge(&p.points, turn(i)).1.dot(self.n) < -0.7 => Sides::Back,
            _ => Sides::Sides,
        });
        let sides = sides.collect();
        Some(((0..k).map(|i| p.points[turn(i)]).collect(), sides))
    }
}

/// The lots of convex block `b` (its edges each naming their street),
/// pushed to `lots`; a note when it has none.
pub(super) fn lots(
    b: usize,
    poly: &Poly,
    d: &LotsDesc,
    seed: u64,
    lots: &mut Vec<Lot>,
) -> Option<String> {
    let n = poly.len();
    // A street edge shorter than one lot fronts none (a stub where a
    // street clips the region's corner); the ring is shared out among
    // the others.
    let fronts: Vec<Front> = (0..n)
        .map(|i| {
            let (e, n) = edge(&poly.points, i);
            let (a, end) = (poly.points[i], poly.points[(i + 1) % poly.len()]);
            Front {
                edge: i,
                a,
                end,
                e,
                n,
            }
        })
        .filter(|f| poly.streets[f.edge].is_some() && f.len() >= d.width[0])
        .collect();
    let Some(first) = fronts.first() else {
        return Some(format!(
            "block {b} fronts no street for a lot's width: it has no lots"
        ));
    };
    let mut s = Stream::new(key(seed, "block", (first.a + first.end) / 2.0));
    let depth = s.range(d.depth[0], d.depth[1]);
    let mut block = Poly::new(poly.points.clone(), None);
    for f in &fronts {
        block.streets[f.edge] = FRONT;
    }

    let before = lots.len();
    for (k, f) in fronts.iter().enumerate() {
        let street = poly.streets[f.edge].expect("a front");
        let mut push = |p: Poly, frontage: f64, seed: u64| {
            if p.len() >= 3
                && area2(&p.points) > EPS
                && let Some((footprint, sides)) = f.first(p)
            {
                lots.push(Lot {
                    block: b,
                    street,
                    footprint,
                    sides,
                    frontage,
                    depth,
                    seed,
                });
            }
        };
        // Within the depth, and nearer this front's line than any other's.
        let mut strip = f.within(block.clone(), depth);
        for (_, o) in fronts.iter().enumerate().filter(|(i, _)| *i != k) {
            strip = f.nearer(strip, o);
        }
        let strip = strip.tidy();
        if strip.len() < 3 || strip.area() <= EPS {
            continue;
        }
        let mut ws = Stream::new(key(seed, "lots", (f.a + f.end) / 2.0));
        let widths = widths(f.len(), d.width, &mut ws);
        let mut at = 0.0;
        for (i, w) in widths.iter().enumerate() {
            // The first and the last lot reach the strip's ends.
            let lo = (i > 0).then_some(at);
            let hi = (i + 1 < widths.len()).then_some(at + w);
            let piece = f.between(strip.clone(), lo, hi).tidy();
            let middle = f.a + f.e * (at + w / 2.0);
            push(piece, *w, key(seed, "lot", middle));
            at += w;
        }
    }
    (lots.len() == before).then(|| format!("block {b} has no room for lots {depth:.1} m deep"))
}
