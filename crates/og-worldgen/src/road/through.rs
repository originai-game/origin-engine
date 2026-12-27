//! Roads run on through the places they join.
//!
//! The router comes to a place and leaves it on roads of their own, each
//! blind to the other's heading there. Where two of them turn tighter
//! through it than a road may, their last stretches are laid again: one
//! heading through the place, and from it to each road the shortest line of
//! arcs and a straight that takes no tighter a turn (Dubins 1957), by what it
//! costs over the ground. Nothing else of them moves, nor any road that
//! already runs through.

use super::{Cost, DRY, Grid, Network, Road, Tight, distance};
use crate::corridor::{curve, distances};
use og_core::glam::Vec3;
use og_core::math::double::{atan2, sin_cos};
use og_timeline::{Path as Curve, PathKind};
use std::f64::consts::TAU;

type V = [f64; 2];

/// How much wider than asked the arcs tried are: the spline through their
/// points is tighter than they are where an arc starts and ends.
const EASE: [f64; 2] = [1.1, 1.25];
/// Headings tried through a place.
const HEADINGS: usize = 36;
/// Where a road may be left for the place, in radii along it.
const CUTS: [f64; 12] = [
    0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0,
];
/// Of the ways to one road under one heading, how many are tried.
const WAYS: usize = 6;

fn add(a: V, b: V, by: f64) -> V {
    [a[0] + b[0] * by, a[1] + b[1] * by]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// `v` turned a quarter to the right.
fn right(v: V) -> V {
    [-v[1], v[0]]
}

/// `v` turned by `angle` to the right.
fn turned(v: V, angle: f64) -> V {
    let (sin, cos) = sin_cos(angle);
    add([v[0] * cos, v[1] * cos], right(v), sin)
}

/// A place on a line and the unit heading there.
#[derive(Clone, Copy)]
struct Pose {
    at: V,
    to: V,
}

fn pose(curve: &Curve, d: f64) -> Pose {
    let s = curve.sample_distance(d as f32);
    let flat = [f64::from(s.tangent.x), f64::from(s.tangent.z)];
    let len = dot(flat, flat).sqrt().max(1e-9);
    Pose {
        at: [f64::from(s.position.x), f64::from(s.position.z)],
        to: [flat[0] / len, flat[1] / len],
    }
}

/// The lines from `a` to `b` of an arc, a straight and an arc of `radius`,
/// each as points evenly apart, no more than a third of the radius: the
/// spline through them turns as they do.
fn lines(a: Pose, b: Pose, radius: f64) -> Vec<Vec<V>> {
    let mut out = Vec::new();
    for (s, e) in [(1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)] {
        let from = add(a.at, right(a.to), s * radius);
        let to = add(b.at, right(b.to), e * radius);
        let d = add(to, from, -1.0);
        let (len2, off) = (dot(d, d), (s - e) * radius);
        let run2 = len2 - off * off;
        if len2 < 1e-9 || run2 < 0.0 {
            continue;
        }
        let run = run2.sqrt();
        let v = add([d[0] * run / len2, d[1] * run / len2], right(d), off / len2);
        let turn = |f: V, t: V, side: f64| {
            let by = side * atan2(dot(t, right(f)), dot(t, f));
            let by = if by < 0.0 { by + TAU } else { by };
            if by > TAU - 1e-6 { 0.0 } else { by }
        };
        let (first, last) = (turn(a.to, v, s), turn(v, b.to, e));
        // Round further than back the way it came, it would cross itself.
        if first + last > 0.75 * TAU {
            continue;
        }
        let start = add(from, right(v), -s * radius);
        let place = |d: f64| {
            if d < first * radius {
                add(from, right(turned(a.to, s * d / radius)), -s * radius)
            } else if d < first * radius + run {
                add(start, v, d - first * radius)
            } else {
                let by = d / radius - first - run / radius;
                add(to, right(turned(v, e * by)), -e * radius)
            }
        };
        let length = (first + last) * radius + run;
        let n = (3.0 * length / radius).ceil() as usize;
        let line: Vec<V> = (0..=n)
            .map(|k| place(length * k as f64 / n as f64))
            .collect();
        out.push(line);
    }
    out
}

/// The radius of the tightest bend of `line`, its points evenly apart.
fn tightest(line: &[V]) -> f64 {
    line.windows(3)
        .map(|w| {
            let (a, b, c) = (
                add(w[1], w[0], -1.0),
                add(w[2], w[1], -1.0),
                add(w[2], w[0], -1.0),
            );
            let across = dot(right(a), b).abs();
            (dot(a, a) * dot(b, b) * dot(c, c)).sqrt() / (2.0 * across).max(1e-9)
        })
        .fold(f64::INFINITY, f64::min)
}

/// A road's end at a place, seen from there.
struct Arm {
    /// Its road, and whether that ends there.
    road: usize,
    end: bool,
    /// The road from the place on.
    out: Road,
    curve: Curve,
    /// How far along it its last stretch may be laid again.
    free: f64,
}

/// Metres two roads' ends at one place lie apart at the most.
const SAME: f64 = 1e-3;

/// Where a road starts and ends.
fn ends(road: &Road) -> [V; 2] {
    [0, road.points.len() - 1].map(|i| [road.points[i][0], road.points[i][2]])
}

/// `road` from its other end.
fn reversed(road: &Road) -> Road {
    let last = road.points.len() - 1;
    let turn = |r: &[usize; 2]| [last - r[1], last - r[0]];
    Road {
        points: road.points.iter().rev().copied().collect(),
        bridges: road.bridges.iter().rev().map(turn).collect(),
        fords: road.fords.iter().rev().map(turn).collect(),
        ends: [road.ends[1], road.ends[0]],
    }
}

/// A way from a place onto an arm.
struct Way {
    cost: f64,
    /// The arm laid so; none leaves it as it is.
    road: Option<Road>,
    /// Its line from the place, evenly spaced, on past where it is the arm's
    /// own again.
    line: Vec<V>,
}

struct Joiner<'a> {
    g: &'a Grid<'a>,
    cost: &'a Cost,
    radius: f64,
}

impl Joiner<'_> {
    fn height(&self, p: V) -> Option<f64> {
        crate::ground::value(self.g.t.lattice, self.g.t.height, p[0], p[1])
            .map(|s| f64::from(s.height))
    }

    /// The first `length` metres of `curve`, evenly spaced.
    fn walk(&self, curve: &Curve, length: f64) -> Vec<V> {
        let step = self.radius / 8.0;
        let n = (length.min(f64::from(curve.length())) / step) as usize;
        (0..=n).map(|k| pose(curve, k as f64 * step).at).collect()
    }

    fn arm(&self, roads: &[Road], road: usize, end: bool, near: f64) -> Result<Arm, String> {
        let mut out = if end {
            reversed(&roads[road])
        } else {
            roads[road].clone()
        };
        out.join_repeats();
        let curve = curve(&out, PathKind::CatmullRom)?;
        let along = distances(&curve, &out.points);
        // Half of it is its other end's to bend, where a road comes there too.
        let [here, there] = ends(&out);
        let shared = (roads.iter().enumerate())
            .any(|(k, r)| k != road && ends(r).iter().any(|&p| distance(p, there) < SAME));
        let mut free = f64::from(curve.length()) * if shared { 0.5 } else { 1.0 };
        for r in out.bridges.iter().chain(&out.fords) {
            free = free.min(along[r[0]] - self.radius);
        }
        // Where another road joins it, it stays.
        for (_, other) in roads.iter().enumerate().filter(|(k, _)| *k != road) {
            for (p, place) in ends(other).into_iter().zip(other.ends) {
                if place != u32::MAX || [here, there].iter().any(|&e| distance(p, e) < SAME) {
                    continue;
                }
                let y = self.height(p).unwrap_or(0.0);
                let at = Vec3::new(p[0] as f32, y as f32, p[1] as f32);
                let d = f64::from(curve.nearest(at).t) * f64::from(curve.length());
                if distance(pose(&curve, d).at, p) < near {
                    free = free.min(d);
                }
            }
        }
        Ok(Arm {
            road,
            end,
            out,
            curve,
            free,
        })
    }

    /// What a road along `line` costs, as the router counts it; none where
    /// it may not run.
    fn over(&self, line: &[V]) -> Option<f64> {
        let grade = f64::from(self.cost.grade);
        let mut sum = 0.0;
        let mut before = self.height(line[0])?;
        for w in line.windows(2) {
            let len = distance(w[0], w[1]);
            let y = self.height(w[1])?;
            let rise = (y - before).abs() / len.max(1e-9) / grade;
            sum += len * (1.0 + f64::from(self.cost.slope) * rise * rise);
            before = y;
        }
        Some(sum)
    }

    /// Whether a road may run along `line`: on dry ground clear of the
    /// landmarks, its ends no steeper apart than the grade.
    fn may(&self, line: &[V]) -> bool {
        let Some(ends) = self.height(line[0]).zip(self.height(line[line.len() - 1])) else {
            return false;
        };
        let length: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
        let t = &self.g.t;
        let first = t.lattice.position(t.height.region.index(0, 0));
        let dry = |p: &V| {
            let [c, r] = [0, 1].map(|k| ((p[k] - first[k]) / t.lattice.spacing[k]).round());
            let region = t.height.region;
            (0.0..region.columns() as f64).contains(&c)
                && (0.0..region.rows() as f64).contains(&r)
                && self.g.water(c as usize, r as usize) == DRY
        };
        (ends.0 - ends.1).abs() <= f64::from(self.cost.grade) * length
            && line.iter().all(dry)
            && line.windows(2).all(|w| self.g.room(w[0], w[1]) >= 0.0)
    }

    /// The cheapest ways from the place, leaving it along `to`, onto `arm`.
    fn ways(&self, arm: &Arm, to: V) -> Result<Vec<Way>, String> {
        let from = pose(&arm.curve, 0.0);
        let least = 0.97 * self.radius;
        let mut found = Vec::new();
        // As it is, where that is its heading.
        if dot(from.to, to) > 0.9999 {
            let line = self.walk(&arm.curve, 8.0 * self.radius);
            if tightest(&line[..line.len().min(9)]) >= least {
                found.push(Way {
                    cost: 0.0,
                    road: None,
                    line,
                });
            }
        }
        let lead = self.radius / 3.0;
        let start = Pose {
            at: add(from.at, to, lead),
            to,
        };
        let along = distances(&arm.curve, &arm.out.points);
        let mut tried = Vec::new();
        let cuts = CUTS.iter().map(|c| c * self.radius);
        for cut in cuts.filter(|c| *c < arm.free).chain([arm.free]) {
            if cut < 0.5 * self.radius {
                continue;
            }
            let Some(was) = self.over(&self.walk(&arm.curve, cut)) else {
                continue;
            };
            let onto = pose(&arm.curve, cut);
            for line in EASE
                .iter()
                .flat_map(|e| lines(start, onto, e * self.radius))
            {
                let line: Vec<V> = [from.at].into_iter().chain(line).collect();
                if let Some(cost) = self.over(&line) {
                    // A metre laid again counts one more: the rest was well
                    // laid by the router.
                    tried.push((cost - was + cut, cut, line));
                }
            }
        }
        tried.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (cost, cut, line) in tried {
            if found.len() >= WAYS {
                break;
            }
            if !self.may(&line) {
                continue;
            }
            let length: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
            // On along the arm as it ran: its own points past there, and
            // where it was until the first of them.
            let next = along.partition_point(|&d| d <= cut + 0.5 * self.radius);
            let next = next.min(along.len() - 1);
            let on = [0.5, 1.0].map(|k| cut + k * self.radius);
            let on = on
                .into_iter()
                .filter(|d| *d < along[next] - 0.25 * self.radius);
            let mut points = Vec::new();
            for p in line.into_iter().chain(on.map(|d| pose(&arm.curve, d).at)) {
                // Two closer than their arc's own steps have no heading.
                let last: Option<&[f64; 3]> = points.last();
                if last.is_some_and(|q| distance([q[0], q[2]], p) < 0.05 * self.radius) {
                    continue;
                }
                let Some(y) = self.height(p) else { break };
                points.push([p[0], y, p[1]]);
            }
            let ahead = arm.out.points[next];
            points.pop_if(|p| distance([p[0], p[2]], [ahead[0], ahead[2]]) < 0.05 * self.radius);
            let by = points.len();
            points.extend_from_slice(&arm.out.points[next..]);
            let moved = |r: &[usize; 2]| r.map(|i| i + by - next);
            let road = Road {
                points,
                bridges: arm.out.bridges.iter().map(moved).collect(),
                fords: arm.out.fords.iter().map(moved).collect(),
                ends: arm.out.ends,
            };
            let curve = curve(&road, PathKind::CatmullRom)?;
            let line = self.walk(&curve, length + 8.0 * self.radius);
            let bend = ((length / self.radius * 8.0) as usize + 1).min(line.len());
            if tightest(&line[..bend]) >= least {
                found.push(Way {
                    cost,
                    road: Some(road),
                    line,
                });
            }
        }
        Ok(found)
    }

    /// What the beds of two roads leaving a place along `a` and `b` cost by
    /// the metres they lie on one another past the turn between them; none
    /// where the roads cross.
    fn beside(&self, a: &[V], b: &[V]) -> Option<f64> {
        // Closer along the road than half a turn they are its own bend.
        let round = (4.0 * TAU) as usize + 1;
        let step = self.radius / 8.0;
        let mut on = 0.0;
        for (i, p) in a.iter().enumerate().step_by(2) {
            let past = round.saturating_sub(i).min(b.len());
            let gap = (b[past..].iter())
                .map(|q| distance(*p, *q))
                .fold(f64::INFINITY, f64::min);
            if gap < 2.0 * step {
                return None;
            }
            if gap < 2.0 * self.g.half {
                on += 2.0 * step;
            }
        }
        Some(on * (1.0 + f64::from(self.cost.slope)))
    }

    /// The radius of the tightest bend from one arm through to the other.
    fn bend(&self, a: &Arm, b: &Arm) -> f64 {
        // Within the shorter of them: fewer steps than these show no bend.
        let reach = [a, b].map(|arm| f64::from(arm.curve.length()));
        let step = reach[0].min(reach[1]).min(self.radius) / 8.0;
        let [a, b] = [a, b].map(|arm| {
            let along = (0..=8).map(|k| pose(&arm.curve, f64::from(k) * step).at);
            along.collect::<Vec<V>>()
        });
        let line: Vec<V> = a.into_iter().rev().chain(b.into_iter().skip(1)).collect();
        tightest(&line)
    }

    /// Two arms laid so that one runs on into the other; none where nothing
    /// does.
    fn join(&self, a: &Arm, b: &Arm) -> Result<Option<[Way; 2]>, String> {
        let own = [pose(&a.curve, 0.0).to, pose(&b.curve, 0.0).to.map(|v| -v)];
        let round = (0..HEADINGS).map(|k| turned(own[0], TAU * k as f64 / HEADINGS as f64));
        let mut tried = Vec::new();
        for to in round.chain([own[1]]) {
            let from_a = self.ways(a, to)?;
            if from_a.is_empty() {
                continue;
            }
            let from_b = self.ways(b, to.map(|v| -v))?;
            tried.push((from_a, from_b));
        }
        let mut best: Option<(f64, [usize; 3])> = None;
        for (h, (from_a, from_b)) in tried.iter().enumerate() {
            for (i, p) in from_a.iter().enumerate() {
                for (j, q) in from_b.iter().enumerate() {
                    let cost = p.cost + q.cost;
                    if best.is_some_and(|b| cost >= b.0) {
                        continue;
                    }
                    let Some(beside) = self.beside(&p.line, &q.line) else {
                        continue;
                    };
                    if best.is_none_or(|b| cost + beside < b.0) {
                        best = Some((cost + beside, [h, i, j]));
                    }
                }
            }
        }
        Ok(best.map(|(_, [h, i, j])| {
            let (mut p, mut q) = tried.swap_remove(h);
            [p.swap_remove(i), q.swap_remove(j)]
        }))
    }
}

/// Bends the ends of `roads` at each of the `places` (router nodes) two or
/// more of them end at, so that two run on into one another there: by the
/// radius, or the widest there is room for. Answers for each road the places
/// it comes to tighter than the radius, and the bend it has there.
pub(super) fn through(
    g: &Grid,
    n: &Network,
    places: &[usize],
    roads: &mut [Road],
) -> Result<Vec<Tight>, String> {
    let mut left = vec![Tight::new(); roads.len()];
    let mut joiner = Joiner {
        g,
        cost: &n.cost,
        radius: f64::from(n.cost.radius).max(g.half),
    };
    let radius = joiner.radius;
    if radius <= 0.0 {
        return Ok(left);
    }
    // How far off its line a road's junctions lie: what its points strayed.
    let near = f64::from(n.simplify) + g.half + 0.1;
    for (k, &node) in places.iter().enumerate() {
        if places[..k].contains(&node) {
            continue;
        }
        // Also one that came to it along another and left it here.
        let at = g.position(node);
        let met: Vec<(usize, bool)> = (roads.iter().enumerate())
            .flat_map(|(i, r)| [false, true].map(|end| (i, end, ends(r)[usize::from(end)])))
            .filter(|&(_, _, p)| distance(p, at) < SAME)
            .map(|(i, end, _)| (i, end))
            .collect();
        if met.len() < 2 {
            continue;
        }
        let arms = |joiner: &Joiner, roads: &[Road]| {
            met.iter()
                .map(|&(i, end)| joiner.arm(roads, i, end, near))
                .collect::<Result<Vec<_>, _>>()
        };
        let mut found = arms(&joiner, roads)?;
        // The straightest two first; the rest meet them there.
        let mut pairs: Vec<(f64, usize, usize)> = (0..found.len())
            .flat_map(|a| (a + 1..found.len()).map(move |b| (a, b)))
            .map(|(a, b)| {
                let [p, q] = [a, b].map(|i| pose(&found[i].curve, 0.0).to);
                (dot(p, q), a, b)
            })
            .collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let runs =
            |&(_, a, b): &(f64, usize, usize)| joiner.bend(&found[a], &found[b]) >= 0.97 * radius;
        if pairs.iter().any(runs) {
            continue;
        }
        let mut joined = None;
        for tenths in (1..=10).rev() {
            joiner.radius = radius * f64::from(tenths) / 10.0;
            if tenths < 10 {
                found = arms(&joiner, roads)?;
            }
            for &(_, a, b) in &pairs {
                if let Some([p, q]) = joiner.join(&found[a], &found[b])? {
                    joined = Some([(a, p), (b, q)]);
                    break;
                }
            }
            if joined.is_some() {
                break;
            }
        }
        for (arm, way) in joined.into_iter().flatten() {
            if let Some(road) = way.road {
                let Arm { road: i, end, .. } = found[arm];
                roads[i] = if end { reversed(&road) } else { road };
            }
        }
        // Told by the bend it has, not by the radius it was laid for.
        joiner.radius = radius;
        let found = arms(&joiner, roads)?;
        let bend = (pairs.iter())
            .map(|&(_, a, b)| joiner.bend(&found[a], &found[b]))
            .fold(0.0, f64::max);
        if bend < 0.97 * radius {
            left[met[0].0].push((at, bend));
        }
    }
    Ok(left)
}
