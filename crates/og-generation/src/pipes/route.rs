//! Ways between ports along x, y and z: over a grid of the lines runs may
//! take, by least cost, every corner far enough from the next for both to be
//! bent round.

use og_core::glam::{DMat3, DVec3};
use og_core::math::double;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f64::consts::FRAC_PI_2;

pub(super) const EPS: f64 = 1e-6;
/// The most crossings of a region's lines.
const NODES: usize = 1 << 21;

/// A box an obstacle fills or the round of a run, and the room kept round it.
pub(super) struct Block {
    pub at: DVec3,
    /// Its axes, as columns.
    pub axes: DMat3,
    pub half: DVec3,
    pub clear: f64,
    /// A run's: its middle's ends and its radius; the box is that round it.
    pub rod: Option<([DVec3; 2], f64)>,
}

/// The least distance between the lines `a` and `b`.
fn apart([a, b]: [DVec3; 2], [c, d]: [DVec3; 2]) -> f64 {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, vv, uv) = (u.length_squared(), v.length_squared(), u.dot(v));
    let on = |p: DVec3, q: DVec3, e: DVec3, ee: f64| {
        let t = if ee > 0.0 {
            ((p - q).dot(e) / ee).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(q + e * t)
    };
    // At one of the ends, or within both.
    let mut least =
        (on(a, c, v, vv).min(on(b, c, v, vv))).min(on(c, a, u, uu).min(on(d, a, u, uu)));
    let det = uu * vv - uv * uv;
    if det > EPS * uu * vv {
        let s = (uv * v.dot(w) - vv * u.dot(w)) / det;
        let t = (uu * v.dot(w) - uv * u.dot(w)) / det;
        if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
            least = least.min((w + u * s - v * t).length());
        }
    }
    least
}

impl Block {
    /// Where the line from `a` to `b` is nearer it than `grow` along its
    /// axes, as shares of the way; none where it is not.
    /// Near a run, the whole way.
    pub fn hit(&self, a: DVec3, b: DVec3, grow: f64) -> Option<[f64; 2]> {
        if let Some((rod, radius)) = self.rod {
            return (apart([a, b], rod) < radius + grow - EPS).then_some([0.0, 1.0]);
        }
        let (p, d) = (
            self.axes.mul_transpose_vec3(a - self.at),
            self.axes.mul_transpose_vec3(b - a),
        );
        let half = self.half + DVec3::splat(grow - EPS);
        let mut span = [0.0f64, 1.0f64];
        for k in 0..3 {
            if d[k].abs() < EPS * EPS {
                if p[k].abs() >= half[k] {
                    return None;
                }
                continue;
            }
            let ends = [(-half[k] - p[k]) / d[k], (half[k] - p[k]) / d[k]];
            span[0] = span[0].max(ends[0].min(ends[1]));
            span[1] = span[1].min(ends[0].max(ends[1]));
        }
        (span[0] < span[1]).then_some(span)
    }

    /// The way out of the box where `p` is on it.
    pub fn face(&self, p: DVec3) -> DVec3 {
        let q = self.axes.mul_transpose_vec3(p - self.at);
        let k = (q.abs() - self.half).max_position();
        self.axes.col(k) * q[k].signum()
    }

    /// How far `p` is from the box.
    pub fn off(&self, p: DVec3) -> f64 {
        let q = self.axes.mul_transpose_vec3(p - self.at);
        q.distance(q.clamp(-self.half, self.half))
    }

    /// The round of a run from `a` to `b`.
    pub fn rod([a, b]: [DVec3; 2], radius: f64, clear: f64) -> Block {
        Block {
            at: (a + b) / 2.0,
            axes: DMat3::IDENTITY,
            half: (b - a).abs() / 2.0 + DVec3::splat(radius),
            clear,
            rod: Some(([a, b], radius)),
        }
    }

    /// Half the size of the box along x, y and z round it.
    fn extent(&self) -> DVec3 {
        let a = self.axes;
        a.x_axis.abs() * self.half.x + a.y_axis.abs() * self.half.y + a.z_axis.abs() * self.half.z
    }
}

/// `v` as one of the six ways along the axes: twice the axis, one more the
/// negative way.
pub(super) fn way_of(v: DVec3) -> Option<usize> {
    let v = v.try_normalize()?;
    (0..6).find(|d| v.dot(way(*d)) > 1.0 - EPS)
}

pub(super) fn way(d: usize) -> DVec3 {
    DVec3::AXES[d / 2] * if d % 2 == 0 { 1.0 } else { -1.0 }
}

/// The chords of the bend at `corner` from the way `d` into the way `e`:
/// inside its curve, where it comes nearest what the corner goes round.
pub(super) fn chords(corner: DVec3, d: DVec3, e: DVec3, bend: f64) -> [[DVec3; 2]; 6] {
    let at = |k: usize| {
        let (s, c) = double::sin_cos(FRAC_PI_2 * k as f64 / 6.0);
        corner + (d * (s - 1.0) + e * (1.0 - c)) * bend
    };
    std::array::from_fn(|k| [at(k), at(k + 1)])
}

/// A run to lay: its ports, the ways it leaves them by and its sizes.
#[derive(Clone)]
pub(super) struct Run {
    pub at: [DVec3; 2],
    pub out: [usize; 2],
    /// How far it goes straight from each port to where runs may turn.
    pub far: [f64; 2],
    pub radius: f64,
    pub bend: f64,
    pub clear: f64,
}

impl Run {
    /// How near `b` its middle may come.
    fn grow(&self, b: &Block) -> f64 {
        self.radius + self.clear.max(b.clear)
    }

    /// Whether the straight from `a` to `b` is clear of `blocks`. One at a
    /// port that stands in an obstacle's room, `home`, only has to stay out
    /// of that obstacle.
    fn free(&self, a: DVec3, b: DVec3, blocks: &[Block], home: &[usize]) -> bool {
        (blocks.iter().enumerate()).all(|(i, x)| {
            let grow = match home.contains(&i) {
                true => 0.0,
                false => self.grow(x),
            };
            x.hit(a, b, grow).is_none()
        })
    }

    /// Whether its bend at `corner` is clear of `blocks`.
    fn bends(&self, corner: DVec3, d: DVec3, e: DVec3, blocks: &[Block]) -> bool {
        let (a, b) = (corner - d * self.bend, corner + e * self.bend);
        let (low, high) = (a.min(b), a.max(b));
        let mut near = (blocks.iter())
            .filter(|b| {
                let e = b.extent() + 2.0 * self.grow(b);
                (b.at - e).cmple(high).all() && (b.at + e).cmpge(low).all()
            })
            .peekable();
        if near.peek().is_none() {
            return true;
        }
        let chords = chords(corner, d, e, self.bend);
        near.all(|b| {
            let grow = self.grow(b);
            chords.iter().all(|[p, q]| b.hit(*p, *q, grow).is_none())
        })
    }

    /// The obstacles, the first `solid` of `blocks`, whose room port `k` is
    /// in, and the first corner past the straight that leads out of it and
    /// in to where runs may turn.
    fn stub(&self, k: usize, blocks: &[Block], solid: usize) -> (Vec<usize>, DVec3) {
        let (at, out) = (self.at[k], way(self.out[k]));
        let mut home = Vec::new();
        let mut far = self.bend.max(self.far[k]);
        for (i, b) in blocks[..solid].iter().enumerate() {
            let long = 2.0 * (b.half.length() + self.grow(b)) + self.bend;
            if b.hit(at - out * EPS, at + out * EPS, self.grow(b))
                .is_some()
                && let Some([_, t]) = b.hit(at, at + out * long, self.grow(b))
            {
                home.push(i);
                far = far.max(t * long + self.bend);
            }
        }
        (home, at + out * far)
    }

    /// Whether `corners` still join its ports, bend no tighter and are clear
    /// of `blocks`.
    pub fn holds(&self, corners: &[DVec3], blocks: &[Block], solid: usize) -> bool {
        let n = corners.len();
        let ends = |k: usize, i: usize, j: usize| {
            corners[i].distance(self.at[k]) < 1e-4
                && way_of(corners[j] - corners[i]) == Some(self.out[k])
        };
        if n < 2 || !ends(0, 0, 1) || !ends(1, n - 1, n - 2) {
            return false;
        }
        let homes = [0, 1].map(|k| self.stub(k, blocks, solid));
        // What rounding to f32 and back moved.
        let loose = Run {
            radius: self.radius - 1e-4,
            ..self.clone()
        };
        let clear = corners.windows(3).all(|c| {
            let (d, e) = ((c[1] - c[0]).normalize(), (c[2] - c[1]).normalize());
            loose.bends(c[1], d, e, blocks)
        });
        if !clear {
            return false;
        }
        (1..n).all(|i| {
            let (a, b) = (corners[i - 1], corners[i]);
            let bends = usize::from(i > 1) + usize::from(i + 1 < n);
            let square = i < 2
                || (corners[i - 1] - corners[i - 2])
                    .normalize()
                    .dot((b - a).normalize())
                    .abs()
                    < 1e-4;
            // Along the first straight out of the room at a port, and on.
            let mut cuts = vec![a, b];
            let mut home: Vec<&[usize]> = vec![&[]];
            if i == 1 && n == 2 {
                let both: Vec<usize> = homes.iter().flat_map(|h| h.0.clone()).collect();
                return loose.free(a, b, blocks, &both);
            }
            if i == 1 {
                cuts.insert(1, homes[0].1);
                home.insert(0, &homes[0].0);
            }
            if i == n - 1 {
                cuts.insert(cuts.len() - 1, homes[1].1);
                home.push(&homes[1].0);
            }
            let along = (b - a).normalize_or_zero();
            way_of(b - a).is_some()
                && square
                && a.distance(b) >= self.bend * bends as f64 - 1e-4
                && cuts.windows(2).all(|c| (c[1] - c[0]).dot(along) > -1e-4)
                && (cuts.windows(2).zip(&home)).all(|(c, h)| loose.free(c[0], c[1], blocks, h))
        })
    }
}

/// Where runs may go, and what a metre costs there.
pub(super) struct Region {
    pub min: DVec3,
    pub max: DVec3,
    pub cell: f64,
    /// What a bend costs.
    pub turn: f64,
    /// Boxes and what a metre in each costs.
    pub lanes: Vec<(DVec3, DVec3, f64)>,
}

impl Region {
    /// The lines along each axis: `cell` apart, and those through `through`.
    fn lines(&self, through: &[DVec3]) -> Result<[Vec<f64>; 3], String> {
        let size = (self.max - self.min) / self.cell;
        if (size + 1.0).element_product() > NODES as f64 {
            return Err(format!(
                "lines {} m apart cross {:.1} million times in the region, over 2: a wider cell has fewer",
                self.cell,
                (size + 1.0).element_product() / 1e6
            ));
        }
        Ok([0, 1, 2].map(|k| {
            let own: Vec<f64> = through.iter().map(|p| p[k]).collect();
            let mut x: Vec<f64> = (0..=(size[k] + EPS) as usize)
                .map(|i| self.min[k] + i as f64 * self.cell)
                .filter(|x| own.iter().all(|o| (o - x).abs() > 1e-3))
                .collect();
            x.extend(&own);
            x.sort_by(f64::total_cmp);
            x.dedup_by(|a, b| (*a - *b).abs() < EPS);
            x
        }))
    }

    /// The corners of the cheapest way for `run` clear of `blocks`, the
    /// first `solid` of them obstacles; none where there is none.
    pub fn lay(
        &self,
        run: &Run,
        blocks: &[Block],
        solid: usize,
    ) -> Result<Option<Vec<DVec3>>, String> {
        let [a, b] = run.at;
        // Straight from one port to the other.
        let (home, start) = run.stub(0, blocks, solid);
        let (home_b, end) = run.stub(1, blocks, solid);
        if way_of(b - a) == Some(run.out[0]) && run.out[0] == run.out[1] ^ 1 {
            let both: Vec<usize> = home.iter().chain(&home_b).copied().collect();
            if run.free(a, b, blocks, &both) {
                return Ok(Some(vec![a, b]));
            }
        }
        let inside = |p: DVec3| (p.clamp(self.min, self.max) - p).length() < EPS;
        if !inside(start)
            || !inside(end)
            || !run.free(a, start, blocks, &home)
            || !run.free(b, end, blocks, &home_b)
        {
            return Ok(None);
        }
        let grid = Grid::new(self, self.lines(&[start, end])?, run, blocks);
        Ok(grid.search(start, end, run, blocks).map(|mut way| {
            way.insert(0, a);
            way.push(b);
            // Only where it turns.
            let mut out: Vec<DVec3> = Vec::new();
            for p in way {
                if let [.., q, r] = out[..]
                    && way_of(r - q) == way_of(p - r)
                {
                    out.pop();
                }
                if out.last().is_none_or(|q| q.distance(p) > EPS) {
                    out.push(p);
                }
            }
            out
        }))
    }
}

/// A bend at the crossing may touch something.
const NEAR: u8 = 8;

/// The crossings of a region's lines.
struct Grid {
    x: [Vec<f64>; 3],
    /// For each crossing a bit an axis: the line on to the next is blocked;
    /// and [`NEAR`].
    shut: Vec<u8>,
    /// What a metre costs at each.
    cost: Vec<f32>,
    turn: f64,
}

impl Grid {
    fn new(r: &Region, x: [Vec<f64>; 3], run: &Run, blocks: &[Block]) -> Grid {
        let n = x.each_ref().map(Vec::len);
        let mut g = Grid {
            shut: vec![0; n[0] * n[1] * n[2]],
            cost: vec![1.0; n[0] * n[1] * n[2]],
            turn: r.turn,
            x,
        };
        for (low, high, cost) in &r.lanes {
            g.each(*low - EPS, *high + EPS, false, |g, i, _| {
                g.cost[i] = g.cost[i].min(*cost as f32);
            });
        }
        for b in blocks {
            let grow = run.grow(b);
            let e = b.extent()
                + grow * b.axes.x_axis.abs()
                + grow * b.axes.y_axis.abs()
                + grow * b.axes.z_axis.abs();
            let wide = e + run.bend;
            g.each(b.at - wide, b.at + wide, false, |g, i, _| g.shut[i] |= NEAR);
            g.each(b.at - e, b.at + e, true, |g, i, at| {
                for k in 0..3 {
                    let mut on = at;
                    on[k] += 1;
                    if on[k] < g.x[k].len()
                        && g.shut[i] & (1 << k) == 0
                        && b.hit(g.at(at), g.at(on), grow).is_some()
                    {
                        g.shut[i] |= 1 << k;
                    }
                }
            });
        }
        g
    }

    /// `f` for each crossing from `low` to `high`, and with `before` for the
    /// last before.
    fn each(
        &mut self,
        low: DVec3,
        high: DVec3,
        before: bool,
        mut f: impl FnMut(&mut Grid, usize, [usize; 3]),
    ) {
        let r = [0, 1, 2].map(|k| {
            let from = self.x[k].partition_point(|x| *x < low[k]);
            from.saturating_sub(usize::from(before))..self.x[k].partition_point(|x| *x <= high[k])
        });
        for z in r[2].clone() {
            for y in r[1].clone() {
                for x in r[0].clone() {
                    let i = self.index([x, y, z]);
                    f(self, i, [x, y, z]);
                }
            }
        }
    }

    fn index(&self, at: [usize; 3]) -> usize {
        (at[2] * self.x[1].len() + at[1]) * self.x[0].len() + at[0]
    }

    fn place(&self, i: usize) -> [usize; 3] {
        let (n, m) = (self.x[0].len(), self.x[1].len());
        [i % n, i / n % m, i / n / m]
    }

    fn at(&self, at: [usize; 3]) -> DVec3 {
        DVec3::new(self.x[0][at[0]], self.x[1][at[1]], self.x[2][at[2]])
    }

    fn find(&self, p: DVec3) -> usize {
        self.index([0, 1, 2].map(|k| self.x[k].partition_point(|x| *x < p[k] - EPS)))
    }

    /// From crossing `i` the way `d` at least `far` metres on, or one line
    /// for 0: where that is, how many lines and what it costs.
    fn on(&self, i: usize, d: usize, far: f64) -> Option<(usize, u16, f32)> {
        let (k, back) = (d / 2, d % 2 == 1);
        let mut at = self.place(i);
        let from = self.x[k][at[k]];
        let (mut here, mut cost, mut lines) = (i, 0.0, 0);
        loop {
            let next = match back {
                true => at[k].checked_sub(1)?,
                false => at[k] + 1,
            };
            let x = *self.x[k].get(next)?;
            let step = (x - self.x[k][at[k]]).abs() as f32;
            at[k] = next;
            let to = self.index(at);
            if self.shut[here.min(to)] & (1 << k) != 0 {
                return None;
            }
            cost += step * 0.5 * (self.cost[here] + self.cost[to]);
            (here, lines) = (to, lines + 1);
            if (x - from).abs() >= far - EPS {
                return Some((here, lines, cost));
            }
        }
    }

    /// The crossings where the cheapest way from `start` to `end` turns.
    /// After a bend it goes straight for two bends' radii, room for the next.
    fn search(&self, start: DVec3, end: DVec3, run: &Run, blocks: &[Block]) -> Option<Vec<DVec3>> {
        let (first, last) = (self.find(start), self.find(end));
        let arrive = run.out[1] ^ 1;
        let states = 6 * self.shut.len();
        // The state past all: arrived, turned into the port.
        let mut best = vec![f32::INFINITY; states + 1];
        // The way it came by and over how many lines.
        let mut came = vec![(0u8, 0u16); states + 1];
        let cheap = self.cost.iter().copied().fold(1.0, f32::min);
        let left = |i: usize| {
            let d = (self.at(self.place(i)) - end).abs();
            (d.x + d.y + d.z) as f32 * cheap * 0.9999
        };
        let state = |i: usize, d: usize| 6 * i + d;
        let from = state(first, run.out[0]);
        best[from] = 0.0;
        let mut open = BinaryHeap::from([Reverse((left(first).to_bits(), from))]);
        while let Some(Reverse((f, s))) = open.pop() {
            if s == states {
                return Some(self.back(from, came[states].0, last, &came));
            }
            let (i, d) = (s / 6, s % 6);
            if f32::from_bits(f) > best[s] + left(i) {
                continue;
            }
            let bend = self.turn as f32;
            let mut to: Vec<(usize, u16, f32, f32)> = Vec::with_capacity(6);
            if i == last && d != arrive ^ 1 {
                to.push((states, 0, if d == arrive { 0.0 } else { bend }, 0.0));
            }
            for e in (0..6).filter(|e| *e != d ^ 1) {
                let (far, more) = match e == d {
                    true => (0.0, 0.0),
                    false => (2.0 * run.bend, bend),
                };
                if let Some((j, lines, cost)) = self.on(i, e, far) {
                    to.push((state(j, e), lines, cost + more, left(j)));
                }
            }
            for (to, lines, cost, left) in to {
                let cost = best[s] + cost;
                let e = if to == states { arrive } else { to % 6 };
                if cost < best[to]
                    && (e == d
                        || self.shut[i] & NEAR == 0
                        || run.bends(self.at(self.place(i)), way(d), way(e), blocks))
                {
                    (best[to], came[to]) = (cost, (d as u8, lines));
                    open.push(Reverse(((cost + left).to_bits(), to)));
                }
            }
        }
        None
    }

    /// The crossings on the way from the state `from` to `last`, reached
    /// the way `d`.
    fn back(&self, from: usize, d: u8, last: usize, came: &[(u8, u16)]) -> Vec<DVec3> {
        let (mut i, mut d) = (last, usize::from(d));
        let mut out = vec![self.at(self.place(i))];
        while 6 * i + d != from {
            let (before, lines) = came[6 * i + d];
            let mut at = self.place(i);
            match d % 2 {
                0 => at[d / 2] -= usize::from(lines),
                _ => at[d / 2] += usize::from(lines),
            }
            (i, d) = (self.index(at), usize::from(before));
            out.push(self.at(at));
        }
        out.reverse();
        out
    }
}
