//! A broad leaf's outline, from numbers alone: the one shape its texture is
//! cut by, its polygons are fitted round, a botanical blade's mesh follows
//! and its area is counted from.
//!
//! In a leaf one metre long, x runs across it from the midrib and t along
//! it from stem to tip. An envelope says how wide it may be at t; lobes are
//! round-ended fingers along the side veins that end on it, joined by a
//! core about the midrib; teeth are cut out of the margin between veins.

use super::desc::LeafOutline;

use og_core::math::double;
use og_core::rng::Rng;

/// How many a leaf texture holds, each a little unlike the others, in rows
/// and columns.
pub(super) const VARIANTS: u32 = 2;

/// How far a lobe fills the room between it and the next.
const LOBE_FILL: f64 = 0.84;

/// A finger from the midrib along a side vein, as wide as `r` where it
/// starts and at its end.
struct Lobe {
    side: f64,
    from: [f64; 2],
    to: [f64; 2],
    r: [f64; 2],
}

/// One leaf's outline, for a leaf `width` of its length across.
pub(super) struct Outline {
    o: LeafOutline,
    half: f64,
    /// How far a side vein climbs by the envelope's edge at its widest.
    lean: f64,
    lobes: Vec<Lobe>,
    /// How wide its left and right halves grew, and where their teeth start.
    halves: [[f64; 2]; 2],
}

/// The six corners round an outline, as shares of its half width: at its
/// stem, at its widest place `at` and at its tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hull {
    pub stem: f64,
    pub at: f64,
    pub tip: f64,
}

impl LeafOutline {
    /// The envelope's half width at t, a share of the leaf's (0..1).
    pub(super) fn envelope(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        let (rise, sharp) = if t < self.widest {
            (t / self.widest, self.base)
        } else {
            ((1.0 - t) / (1.0 - self.widest), self.tip)
        };
        // 0 blunt, 0.5 a plain curve, 1 drawn out.
        let power = double::pow(4.0, 2.0 * sharp - 1.0);
        double::pow(double::sin_cos(0.5 * double::PI * rise).0.max(0.0), power)
    }
}

/// The larger of two distances, their corner rounded over `k`.
fn join(a: f64, b: f64, k: f64) -> f64 {
    let overlap = (k - (a - b).abs()).max(0.0);
    a.max(b) + overlap * overlap / (4.0 * k)
}

impl Outline {
    /// `variant` 0 is the outline as described; the others shift its lobes
    /// and teeth and narrow one half or the other a little.
    pub fn new(o: &LeafOutline, width: f64, variant: u32) -> Self {
        let half = 0.5 * width;
        let (sin, cos) = double::sin_cos(o.vein_angle * double::PI / 180.0);
        let mut rng = Rng::new(variant).fork("leaf outline");
        let halves = [(); 2].map(|()| match variant {
            0 => [1.0, 0.0],
            _ => [rng.range(0.86, 1.0), rng.next_f64()],
        });
        let mut lobes = Vec::new();
        let n = o.lobes;
        let step = 0.8 / (f64::from(n) + 0.5);
        for side in [-1.0, 1.0] {
            for i in 0..n {
                let loose = if variant == 0 { 0.0 } else { 1.0 };
                // The two sides' lobes stand a little apart, as veins do.
                let place = f64::from(i) + 0.5 + 0.08 * side + 0.16 * loose * rng.range(-1.0, 1.0);
                let y = 0.03 + step * place;
                let r = 0.5 * step * sin * LOBE_FILL;
                let cap = r * o.lobe_round;
                let mut long: f64 = 0.0;
                while long < 2.0 {
                    let (x, up) = (long * sin, y + long * cos);
                    if x + cap > half * o.envelope(up + 0.5 * cap) || up + cap > 1.0 {
                        break;
                    }
                    long += 0.002;
                }
                let long = long * (1.0 - 0.14 * loose * rng.next_f64());
                lobes.push(Lobe {
                    side,
                    from: [0.0, y],
                    to: [long * sin, y + long * cos],
                    r: [r, cap],
                });
            }
        }
        if n > 0 {
            // The last one runs on from the midrib to the tip.
            let r = 0.5 * step * LOBE_FILL * 1.25;
            let cap = r * (0.35 + 0.65 * o.lobe_round);
            for side in [-1.0, 1.0] {
                lobes.push(Lobe {
                    side,
                    from: [0.0, 1.0 - 1.6 * step],
                    to: [0.0, 1.0 - cap],
                    r: [r, cap],
                });
            }
        }
        Outline {
            o: *o,
            half,
            lean: half * cos / sin.max(0.05),
            lobes,
            halves,
        }
    }

    /// Where `(x, t)` stands between the side veins `count` to a side meet
    /// the midrib at: whole numbers lie on one.
    pub fn vein(&self, count: f64, x: f64, t: f64) -> f64 {
        count * (t - self.lean * (x / self.half).abs())
    }

    /// The distance from `(x, t)` to the nearest lobe's midline, for its
    /// vein; `None` for a leaf without lobes.
    pub fn rib(&self, x: f64, t: f64) -> Option<f64> {
        self.lobes
            .iter()
            .filter(|l| l.side * x >= 0.0)
            .map(|l| l.reach(x.abs(), t).0)
            .min_by(f64::total_cmp)
    }

    /// How far inside the outline `(x, t)` lies, in leaf lengths: 0 on it,
    /// negative outside.
    pub fn inside(&self, x: f64, t: f64) -> f64 {
        let r = x.abs();
        if !(0.0..=1.0).contains(&t) || r > self.half {
            return -1.0;
        }
        let [grown, shift] = self.halves[usize::from(x > 0.0)];
        let edge = self.half * grown * self.o.envelope(t);
        let core = if self.lobes.is_empty() {
            edge
        } else {
            edge * (1.0 - self.o.lobe_depth)
        };
        let mut m = core - r;
        for l in self.lobes.iter().filter(|l| l.side * x >= 0.0) {
            let (d, width) = l.reach(r, t);
            m = join(m, width - d, 0.03);
        }
        let teeth = self.vein(f64::from(self.o.teeth), x, t) + shift;
        m - self.o.tooth_depth * edge * (teeth - teeth.floor())
    }

    /// The share of the leaf's box (its length by its width) inside it.
    pub fn area(&self) -> f64 {
        const N: u32 = 160;
        let at = |i: u32| (f64::from(i) + 0.5) / f64::from(N);
        let inside = (0..N)
            .flat_map(|j| (0..N).map(move |i| (i, j)))
            .filter(|&(i, j)| self.inside(self.half * (2.0 * at(i) - 1.0), at(j)) > 0.0)
            .count();
        inside as f64 / f64::from(N * N)
    }
}

impl Lobe {
    /// How far `(r, t)` is from its midline, and how wide it is there.
    fn reach(&self, r: f64, t: f64) -> (f64, f64) {
        let [dx, dy] = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let (px, py) = (r - self.from[0], t - self.from[1]);
        let k = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
        let (ex, ey) = (px - k * dx, py - k * dy);
        (
            (ex * ex + ey * ey).sqrt(),
            self.r[0] + (self.r[1] - self.r[0]) * k,
        )
    }
}

/// Half the width of a leaf of outline `o`, a share of its length, at each of
/// `rows` even steps from its stem to its tip: its lobes and bays, not its
/// teeth.
pub fn leaf_margin(o: &LeafOutline, width: f64, rows: usize) -> Vec<f64> {
    const N: u32 = 200;
    let whole = LeafOutline { teeth: 0, ..*o };
    let shape = Outline::new(&whole, width, 0);
    (0..=rows)
        .map(|j| {
            let t = j as f64 / rows as f64;
            (0..=N)
                .rev()
                .map(|i| 0.5 * width * f64::from(i) / f64::from(N))
                .find(|x| shape.inside(*x, t) > 0.0)
                .unwrap_or(0.0)
        })
        .collect()
}

/// The smallest hull of six corners, widest across its middle, round every
/// variant of `o`.
pub(super) fn hull(o: &LeafOutline, width: f64) -> Hull {
    const N: u32 = 128;
    let half = 0.5 * width;
    let shapes: Vec<Outline> = (0..VARIANTS * VARIANTS)
        .map(|v| Outline::new(o, width, v))
        .collect();
    let mut wide = vec![0.0f64; N as usize + 1];
    for shape in &shapes {
        for (j, w) in wide.iter_mut().enumerate() {
            let t = j as f64 / f64::from(N);
            for i in 0..=2 * N {
                let u = f64::from(i) / f64::from(N) - 1.0;
                if u.abs() > *w && shape.inside(u * half, t) > 0.0 {
                    *w = u.abs();
                }
            }
        }
    }
    let at = |j: usize| j as f64 / f64::from(N);
    // The lowest corner at `end` whose edge to the full width at `mid`
    // clears the outline between them.
    let corner = |end: f64, mid: f64| {
        wide.iter()
            .enumerate()
            .map(|(j, w)| ((at(j) - end) / (mid - end), *w))
            .filter(|(k, _)| (0.0..1.0).contains(k))
            .map(|(k, w)| (w - k) / (1.0 - k))
            .fold(0.0, f64::max)
            .min(1.0)
    };
    (1..10)
        .map(|k| {
            let at = f64::from(k) / 10.0;
            Hull {
                stem: corner(0.0, at),
                at,
                tip: corner(1.0, at),
            }
        })
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("nine places")
}

impl Hull {
    /// The share of the leaf's box it covers.
    pub fn area(&self) -> f64 {
        0.5 * ((self.stem + 1.0) * self.at + (1.0 + self.tip) * (1.0 - self.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::plant::{Kind, Leaves};

    fn all() -> Vec<(LeafOutline, f64)> {
        let kind = |k: Kind| {
            let l = k.plant().0.leaves.unwrap();
            (l.outline, l.width)
        };
        let plain = Leaves::default();
        vec![
            (plain.outline, plain.width),
            kind(Kind::Oak),
            kind(Kind::Birch),
            kind(Kind::Willow),
        ]
    }

    /// Ways this could fail: a corner of the drawn polygon cuts a lobe off,
    /// or it is so loose that most of what is drawn is thrown away.
    #[test]
    fn a_leafs_polygon_holds_every_variant_of_its_outline() {
        for (o, width) in all() {
            let h = hull(&o, width);
            for v in 0..4 {
                let shape = Outline::new(&o, width, v);
                for j in 0..200 {
                    let t = (f64::from(j) + 0.5) / 200.0;
                    let across = if t < h.at {
                        h.stem + (1.0 - h.stem) * t / h.at
                    } else {
                        h.tip + (1.0 - h.tip) * (1.0 - t) / (1.0 - h.at)
                    };
                    for side in [-1.0, 1.0] {
                        let x = side * (across + 0.02) * 0.5 * width;
                        assert!(shape.inside(x, t) <= 0.0, "{o:?} at {t}");
                    }
                }
                assert!(shape.area() > 0.55 * h.area(), "{o:?}");
            }
        }
    }

    /// How many times the margin turns in and out along one side.
    fn fingers(o: &LeafOutline) -> usize {
        let shape = Outline::new(o, 0.6, 0);
        let edge: Vec<f64> = (0..400)
            .map(|j| {
                let t = f64::from(j) / 400.0;
                (0..300)
                    .rev()
                    .map(|i| f64::from(i) * 0.001)
                    .find(|x| shape.inside(*x, t) > 0.0)
                    .unwrap_or(0.0)
            })
            .collect();
        (4..edge.len() - 4)
            .filter(|&j| {
                edge[j] > edge[j - 1]
                    && edge[j..]
                        .iter()
                        .find(|e| **e != edge[j])
                        .is_some_and(|e| *e < edge[j])
                    && edge[j..(j + 40).min(edge.len())]
                        .iter()
                        .any(|e| *e < edge[j] - 0.01)
            })
            .count()
    }

    /// Ways this could fail: a number of the outline is read and does
    /// nothing, or does another's work.
    #[test]
    fn each_number_of_an_outline_shapes_the_leaf_it_names() {
        let plain = LeafOutline {
            lobes: 0,
            teeth: 0,
            ..LeafOutline::default()
        };
        let area = |o: LeafOutline| Outline::new(&o, 0.6, 0).area();
        let oak = LeafOutline {
            lobes: 4,
            lobe_depth: 0.6,
            widest: 0.6,
            tip: 0.2,
            ..plain
        };
        for lobes in [3, 4, 5] {
            // Each side's lobes and the tip's own.
            let n = fingers(&LeafOutline { lobes, ..oak });
            assert!(
                (lobes as usize..=lobes as usize + 1).contains(&n),
                "{n} for {lobes}"
            );
        }
        assert!(
            area(LeafOutline {
                lobe_depth: 0.2,
                ..oak
            }) > 1.05 * area(oak)
        );
        assert!(
            area(LeafOutline {
                lobe_round: 0.0,
                ..oak
            }) < 0.95 * area(oak)
        );
        assert!(
            area(LeafOutline {
                teeth: 10,
                tooth_depth: 0.3,
                ..plain
            }) < 0.95 * area(plain)
        );
        assert!(area(LeafOutline { tip: 1.0, ..plain }) < 0.9 * area(plain));
        assert!(area(LeafOutline { base: 1.0, ..plain }) < 0.95 * area(plain));
        let widest = |widest: f64| {
            let shape = Outline::new(&LeafOutline { widest, ..plain }, 0.6, 0);
            let reach = |t: f64| {
                (0..300)
                    .filter(|i| shape.inside(f64::from(*i) * 0.001, t) > 0.0)
                    .count()
            };
            (1..100)
                .map(|j| f64::from(j) * 0.01)
                .max_by_key(|t| reach(*t))
                .unwrap()
        };
        assert!((widest(0.3) - 0.3).abs() < 0.05 && (widest(0.7) - 0.7).abs() < 0.05);
        // A steeper vein carries its lobe's end nearer the tip.
        let end = |vein_angle: f64| {
            let shape = Outline::new(&LeafOutline { vein_angle, ..oak }, 0.6, 0);
            shape.lobes[1].to[1] - shape.lobes[1].from[1]
        };
        assert!(end(35.0) > 1.4 * end(65.0));
    }
}
