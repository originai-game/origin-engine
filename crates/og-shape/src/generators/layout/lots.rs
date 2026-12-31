//! Lots: the ring of lots along a block's street edges, each strip the
//! ground nearest its street within the ring's depth, cut across, with one lot
//! at each corner that fronts both its streets.

use glam::DVec2;
use og_core::math::double;

use super::geom::{EPS, Poly, area2, edge};
use super::{Block, Lot, LotsDesc, Sides, Stream, key};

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

    /// What of `p` is no nearer `o`'s line than this one's; `corner`: the two
    /// share one that has no lot of its own.
    fn nearer(&self, p: Poly, o: &Front, corner: bool) -> Poly {
        let g = self.n - o.n;
        if g.length() > 1e-9 {
            // Two that face each other meet back to back, but where they
            // share a corner no lot has the line between them runs to the
            // street.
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

    /// `p` without the tip where `before` meets this front, `tip` metres of
    /// each.
    fn blunt(&self, p: Poly, before: &Front, tip: f64) -> Poly {
        let out = (before.e - self.e).normalize();
        p.clip(out, (self.a + self.e * tip).dot(out), FRONT)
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

    /// From how far along it to how far `p` lies on it; `None`: nowhere.
    fn span(&self, p: &Poly) -> Option<[f64; 2]> {
        let i = (0..p.len()).find(|&i| self.along(p, i) > EPS)?;
        let at = |q: DVec2| (q - self.a).dot(self.e);
        Some([at(p.points[i]), at(p.points[(i + 1) % p.len()])])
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

/// A corner's own lot: metres it takes at the end of the front before the corner
/// and at the start of the one after.
type Corner = [f64; 2];

/// Streets that meet at less than this many degrees leave a tip no house can
/// stand in: the corner's lot is cut flat across it, where it is half a lot's
/// least width across, and fronts the street there too.
const SHARP: f64 = 60.0;

/// And at less than this one, or as much wider than square, the end of a strip
/// that runs on to the other street would be too slanted for a house.
const SQUARE: f64 = 70.0;

/// The corner two fronts meet at.
struct Turn {
    /// The cosine and sine of the turn from one to the other.
    cos: f64,
    sin: f64,
    /// Metres of each front its tip takes.
    tip: f64,
}

impl Turn {
    fn new(before: &Front, after: &Front, least: f64) -> Turn {
        let (cos, sin) = (before.e.dot(after.e), before.e.perp_dot(after.e));
        let sharp = cos < -double::cos(double::to_radians(SHARP));
        // The sine of half the angle between them.
        let half = ((1.0 + cos) / 2.0).max(1e-9).sqrt();
        let tip = if sharp { least / 4.0 / half } else { 0.0 };
        Turn { cos, sin, tip }
    }

    /// Whether it is square enough for one front's strip to run on to the other
    /// street, its last lot the corner's.
    fn through(&self) -> bool {
        self.cos.abs() < double::cos(double::to_radians(SQUARE))
    }

    /// How wide the corner's own lot is on each street so that the lots beside it
    /// are whole to `depth`, no more than two lots at the widest unless they
    /// would be slivers; `None` where the block's edge hardly turns.
    fn wide(&self, d: &LotsDesc, depth: f64) -> Option<f64> {
        (self.cos < 0.97 && self.sin > 1e-3).then(|| {
            (depth * (1.0 - self.cos) / self.sin)
                .min(2.0 * d.width[1])
                .max(d.width[0])
                .max(2.0 * self.tip)
        })
    }
}

/// Fits each corner's lot (`corners[k]` between fronts `k` and the next) to
/// the fronts it lies on: the two on one share it when it is too short for
/// a lot between them, and one lot of its own width is all a shorter one has.
fn share_out(fronts: &[Front], corners: &mut [Option<Corner>], least: f64) {
    let n = fronts.len();
    for (k, f) in fronts.iter().enumerate() {
        let (before, len) = ((k + n - 1) % n, f.len());
        if len < 2.0 * least && corners[before].is_some() {
            corners[k] = None;
        }
    }
    for (k, f) in fronts.iter().enumerate() {
        let (before, len) = ((k + n - 1) % n, f.len());
        let (a, b) = (corners[before].map(|c| c[1]), corners[k].map(|c| c[0]));
        if len - a.unwrap_or(0.0) - b.unwrap_or(0.0) >= least {
            continue;
        }
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => {
                let a = (len * a / (a + b)).clamp(least, len - least);
                (Some(a), Some(len - a))
            }
            // Room for one more, or none.
            (Some(_), None) if len >= 2.0 * least => (Some(len - least), None),
            (None, Some(_)) if len >= 2.0 * least => (None, Some(len - least)),
            (a, b) => (a.map(|_| len), b.map(|_| len)),
        };
        if let (Some(c), Some(a)) = (&mut corners[before], a) {
            c[1] = a;
        }
        if let (Some(c), Some(b)) = (&mut corners[k], b) {
            c[0] = b;
        }
    }
}

/// The lot at the corner of `before` and `after`, of the ground `block` (its
/// street edges [`FRONT`]) `depth` deep; `None` where the block has no room
/// for its width on either street.
fn corner_lot(
    block: &Poly,
    [before, after]: [&Front; 2],
    [last, first]: Corner,
    depth: f64,
    turn: &Turn,
) -> Option<Poly> {
    let mut p = before.between(block.clone(), Some(before.len() - last), None);
    p = after.between(p, None, Some(first));
    // As deep as the others, or as its longer end on either street needs.
    p = before.within(p, depth.max(first * turn.sin));
    p = after.within(p, depth.max(last * turn.sin));
    let p = p.tidy();
    let on = |f: &Front, wide: f64| {
        (0..p.len()).any(|i| p.streets[i] == FRONT && f.along(&p, i) > wide - turn.tip - 1e-6)
    };
    (p.len() > 3 && on(before, last) && on(after, first)).then_some(p)
}

/// What of `p` lies beside `o`: past the one of its edges that leaves most,
/// tagged `tag`.
fn beside(p: Poly, o: &Poly, tag: Option<usize>) -> Poly {
    let side = |i: usize| {
        let n = edge(&o.points, i).1;
        (n, o.points[i].dot(n))
    };
    let shared = (0..o.len())
        .map(side)
        .fold(p.clone(), |p, (n, at)| p.clip(-n, -at, None));
    if shared.len() < 3 || shared.area() < 1e-6 {
        return p;
    }
    (0..o.len())
        .map(|i| {
            let (n, at) = side(i);
            p.clip(n, at, tag).tidy()
        })
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("an edge")
}

/// The lots of `in_block`, the `b`th, pushed to `lots`, its yard less the tips
/// they leave; a note when it has none.
pub(super) fn lots(
    b: usize,
    in_block: &mut Block,
    d: &LotsDesc,
    seed: u64,
    lots: &mut Vec<Lot>,
) -> Option<String> {
    let poly = &in_block.poly;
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

    // The corners two fronts meet at, the sharp ones' tips cut off.
    let n_f = fronts.len();
    let next = |k: usize| (k + 1) % n_f;
    let mut wanted: Vec<bool> = (0..n_f)
        .map(|k| next(k) != k && (fronts[k].edge + 1) % n == fronts[next(k)].edge)
        .collect();
    let turns: Vec<Turn> = (0..n_f)
        .map(|k| Turn::new(&fronts[k], &fronts[next(k)], d.width[0]))
        .collect();
    for k in (0..n_f).filter(|&k| wanted[k] && turns[k].tip > 0.0) {
        block = fronts[next(k)].blunt(block, &fronts[k], turns[k].tip);
    }
    in_block.yard = block.points.clone();

    // Front `k`'s strip: within the depth, and nearer its line than any
    // other's but where it runs on to the next one's street.
    let strip = |k: usize, through: &[bool], corners: &[Option<Corner>]| {
        let f = &fronts[k];
        let last = (k + n_f - 1) % n_f;
        let mut strip = f.within(block.clone(), depth);
        for (i, o) in fronts.iter().enumerate().filter(|(i, _)| *i != k) {
            let before = i == last && o.end.distance(f.a) < 1e-6;
            let after = i == next(k) && f.end.distance(o.a) < 1e-6;
            if !(before && through[last] || after && through[k]) {
                let bare = before && corners[last].is_none() || after && corners[k].is_none();
                strip = f.nearer(strip, o, bare);
            }
        }
        strip
    };

    // Each corner in one strip where it is square, else with a lot of its own;
    // neither where the block has no room for it.
    let mut through: Vec<bool> = (0..n_f).map(|k| wanted[k] && turns[k].through()).collect();
    let (corners, corner_lots) = 'fit: loop {
        let mut corners: Vec<Option<Corner>> = (0..n_f)
            .map(|k| {
                let wide = turns[k].wide(d, depth);
                wide.filter(|_| wanted[k] && !through[k]).map(|w| [w; 2])
            })
            .collect();
        for (k, f) in fronts.iter().enumerate() {
            let last = (k + n_f - 1) % n_f;
            let start = if through[last] {
                f.span(&strip(last, &through, &corners))
                    .map_or(0.0, |s| s[1])
            } else {
                corners[last].map_or(0.0, |c| c[1])
            };
            let left = f.len() - start - corners[k].map_or(0.0, |c| c[0]);
            if (through[last] || through[k]) && left < d.width[0] {
                let gives = if through[last] { last } else { k };
                through[gives] = false;
                continue 'fit;
            }
        }
        share_out(&fronts, &mut corners, d.width[0]);
        for (corner, turn) in corners.iter_mut().zip(&turns) {
            // At a sharp one the shorter end keeps the longer short.
            if let (Some([a, b]), true) = (corner, turn.cos < 0.0) {
                *a = a.min(*b / -turn.cos);
                *b = b.min(*a / -turn.cos);
            }
        }
        let mut made: Vec<Option<Poly>> = Vec::new();
        for (k, c) in corners.iter().enumerate() {
            let both = [&fronts[k], &fronts[next(k)]];
            let lot = c.and_then(|c| corner_lot(&block, both, c, depth, &turns[k]));
            // None on another's.
            let over = |p: &Poly| {
                made.iter()
                    .flatten()
                    .any(|o| beside(p.clone(), o, BACK) != *p)
            };
            let lot = lot.filter(|p| !over(p));
            made.push(lot);
        }
        match (0..n_f).find(|&k| corners[k].is_some() && made[k].is_none()) {
            Some(k) => wanted[k] = false,
            None => break (corners, made),
        }
    };

    let strips: Vec<Poly> = (0..n_f).map(|k| strip(k, &through, &corners)).collect();
    let before = lots.len();
    for (k, f) in fronts.iter().enumerate() {
        let street = poly.streets[f.edge].expect("a front");
        let mut push = |p: Poly, seed: u64| {
            if p.len() >= 3
                && area2(&p.points) > EPS
                && let Some((footprint, sides)) = f.first(p)
            {
                lots.push(Lot {
                    block: b,
                    street,
                    frontage: footprint[0].distance(footprint[1]),
                    footprint,
                    sides,
                    joined: Vec::new(),
                    depth,
                    seed,
                });
            }
        };
        let last = (k + n_f - 1) % n_f;
        if let Some(p) = &corner_lots[last] {
            push(p.clone(), key(seed, "corner", f.a));
        }
        // Between its corners.
        let mut strip = strips[k].clone();
        if through[last] {
            strip = beside(strip, &strips[last], SIDE);
        }
        let start = corners[last].map(|c| c[1]);
        let stop = corners[k].map(|c| f.len() - c[0]);
        strip = f.between(strip, start, stop);
        for lot in corner_lots.iter().flatten() {
            strip = beside(strip, lot, BACK);
        }
        let strip = strip.tidy();
        let Some([from, to]) = f.span(&strip).filter(|_| strip.area() > EPS) else {
            continue;
        };
        let mut ws = Stream::new(key(seed, "lots", (f.a + f.end) / 2.0));
        let widths = widths(to - from, d.width, &mut ws);
        let mut at = from;
        for (i, w) in widths.iter().enumerate() {
            // The first and the last lot reach the strip's ends.
            let lo = (i > 0).then_some(at);
            let hi = (i + 1 < widths.len()).then_some(at + w);
            let mut piece = f.between(strip.clone(), lo, hi);
            if through[k] && hi.is_none() {
                // Behind the corner's stands the first of the other street's.
                for tag in piece.streets.iter_mut().filter(|t| **t == BACK) {
                    *tag = SIDE;
                }
            }
            let piece = piece.tidy();
            let middle = f.a + f.e * (at + w / 2.0);
            push(piece, key(seed, "lot", middle));
            at += w;
        }
    }
    (lots.len() == before).then(|| format!("block {b} has no room for lots {depth:.1} m deep"))
}

/// `lots`, each told which of its edges another runs along ([`Lot::joined`]).
pub(super) fn joined(mut lots: Vec<Lot>) -> Vec<Lot> {
    /// Metres two edges run along each other at least.
    const LEAST: f64 = 0.05;
    let around: Vec<(DVec2, DVec2)> = (lots.iter())
        .map(|l| {
            let of = |f: fn(DVec2, DVec2) -> DVec2| l.footprint.iter().copied().reduce(f);
            of(DVec2::min).zip(of(DVec2::max)).expect("corners")
        })
        .collect();
    let joined: Vec<Vec<bool>> = (0..lots.len())
        .map(|i| {
            let (lo, hi) = around[i];
            let beside: Vec<&Lot> = (0..lots.len())
                .filter(|&j| {
                    let (a, b) = around[j];
                    j != i && a.cmple(hi + 1e-6).all() && b.cmpge(lo - 1e-6).all()
                })
                .map(|j| &lots[j])
                .collect();
            let q = &lots[i].footprint;
            (0..q.len())
                .map(|k| {
                    let (a, len) = (q[k], q[k].distance(q[(k + 1) % q.len()]));
                    let (e, n) = edge(q, k);
                    beside.iter().any(|o| {
                        let (o, m) = (&o.footprint, o.footprint.len());
                        (0..m).any(|h| {
                            let (b, c) = (o[h] - a, o[(h + 1) % m] - a);
                            // The other way round, as the edge of one beside it.
                            b.dot(n).abs() < 1e-6
                                && c.dot(n).abs() < 1e-6
                                && b.dot(e).min(len) - c.dot(e).max(0.0) > LEAST
                        })
                    })
                })
                .collect()
        })
        .collect();
    for (l, j) in lots.iter_mut().zip(joined) {
        l.joined = j;
    }
    lots
}
