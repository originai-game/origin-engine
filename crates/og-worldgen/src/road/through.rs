//! Roads run on through the places they join.
//!
//! The router comes to a place and leaves it on roads of their own, each
//! blind to the other's heading there. Where two of them turn tighter
//! through it than a road may, their last stretches are laid again: one
//! heading through the place, and from it to each road the shortest line of
//! arcs and a straight that takes no tighter a turn (Dubins 1957), by what it
//! costs over the ground. Nothing else of them moves, nor any road that
//! already runs through.
//!
//! [`bends`] holds the rest of each road to the same bend, by the same
//! lines, laid from one place on it to another. Its crossings, its places
//! and what joins it stay; a bend with no room keeps the widest that fits.

use super::{Approach, CLOSE, Cost, DRY, Grid, Network, Road, SLACK, Tight, distance};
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
    /// The network's places, which stay on their roads.
    places: Vec<V>,
}

impl<'a> Joiner<'a> {
    fn new(g: &'a Grid<'a>, n: &'a Network, places: &[usize]) -> Joiner<'a> {
        Joiner {
            g,
            cost: &n.cost,
            radius: f64::from(n.cost.radius).max(g.half),
            places: places.iter().map(|&p| g.position(p)).collect(),
        }
    }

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
        let there = ends(&out)[1];
        let shared = (roads.iter().enumerate())
            .any(|(k, r)| k != road && ends(r).iter().any(|&p| distance(p, there) < SAME));
        let mut free = f64::from(curve.length()) * if shared { 0.5 } else { 1.0 };
        for r in out.bridges.iter().chain(&out.fords) {
            free = free.min(along[r[0]] - self.radius);
        }
        for d in self.joined(roads, road, &curve, near) {
            free = free.min(d);
        }
        Ok(Arm {
            road,
            end,
            out,
            curve,
            free,
        })
    }

    /// How far along `curve`, road `road`'s, `p` lies.
    fn along(&self, curve: &Curve, p: V) -> f64 {
        let y = self.height(p).unwrap_or(0.0);
        let at = Vec3::new(p[0] as f32, y as f32, p[1] as f32);
        f64::from(curve.nearest(at).t) * f64::from(curve.length())
    }

    /// Where along road `road` between its ends places lie and others join
    /// it, up to `near` metres off its line: there it stays.
    fn joined(&self, roads: &[Road], road: usize, curve: &Curve, near: f64) -> Vec<f64> {
        let own = ends(&roads[road]);
        let others = (roads.iter().enumerate()).filter(|(k, _)| *k != road);
        (others.flat_map(|(_, r)| ends(r)))
            .chain(self.places.iter().copied())
            .filter(|&p| own.iter().all(|&e| distance(p, e) >= SAME))
            .map(|p| (self.along(curve, p), p))
            .filter(|&(d, p)| distance(pose(curve, d).at, p) < near)
            .map(|(d, _)| d)
            .collect()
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

/// How far off its line a road's junctions lie: what its points strayed.
fn near(g: &Grid, n: &Network) -> f64 {
    f64::from(n.simplify) + g.half + 0.1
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
    let mut joiner = Joiner::new(g, n, places);
    let radius = joiner.radius;
    if radius <= 0.0 {
        return Ok(left);
    }
    let near = near(g, n);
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

/// A stretch of a road that bends tighter than it may.
struct Kink {
    from: f64,
    to: f64,
    /// Where it bends the tightest, and the radius there.
    at: f64,
    radius: f64,
}

/// Metres between two of a curve's samples its bends are read from: where it
/// is far from the lattice's zero, f32 leaves closer ones no bend of their own.
fn fine(radius: f64) -> f64 {
    (radius / 8.0).max(0.25)
}

/// The stretches of `curve` between `from` and `to` that bend tighter than
/// `least`, read every `step` metres from its start on: a part of it reads as
/// the whole does.
fn tight(curve: &Curve, [from, to]: [f64; 2], step: f64, least: f64) -> Vec<Kink> {
    let from = (from / step).floor().max(0.0) * step;
    let n = ((to - from) / step) as usize;
    let line: Vec<V> = (0..=n)
        .map(|k| pose(curve, from + k as f64 * step).at)
        .collect();
    let mut found: Vec<Kink> = Vec::new();
    for (k, w) in line.windows(3).enumerate() {
        let (at, radius) = (from + (k + 1) as f64 * step, tightest(w));
        if radius >= least {
            continue;
        }
        match found.last_mut() {
            Some(t) if at - t.to < 1.5 * step => {
                t.to = at;
                if radius < t.radius {
                    (t.at, t.radius) = (at, radius);
                }
            }
            _ => found.push(Kink {
                from: at,
                to: at,
                at,
                radius,
            }),
        }
    }
    found
}

/// How often the lines `a` and `b` cross.
fn crossings(a: &[V], b: &[V]) -> usize {
    let side = |p: V, q: V, r: V| dot(right(add(q, p, -1.0)), add(r, p, -1.0)) > 0.0;
    let cross = |p: &[V], q: &[V]| {
        side(p[0], p[1], q[0]) != side(p[0], p[1], q[1])
            && side(q[0], q[1], p[0]) != side(q[0], q[1], p[1])
    };
    (a.windows(2))
        .map(|p| b.windows(2).filter(|q| cross(p, q)).count())
        .sum()
}

/// A stretch of a road between two places on it that stay, and the road's
/// heading at each.
struct Span {
    ends: [f64; 2],
    poses: [Pose; 2],
    /// How far along a road joins it between them, and where: it runs on
    /// through there, under any heading.
    via: Option<(f64, V)>,
}

/// A line laid round a bend.
struct Line {
    cost: f64,
    /// Where along the road it leaves it and comes back.
    ends: [f64; 2],
    /// Whether the road is held there.
    held: [bool; 2],
    points: Vec<V>,
}

/// More ways a bend may be left than [`CUTS`]: a slight one takes little.
const SLIGHT: [f64; 2] = [0.25, 0.5];
/// Of the lines round one bend, how many are tried.
const ROUND: usize = 200;
/// Of the lines from one side to a road that joins it, under one heading.
const SIDE: usize = 3;

impl Joiner<'_> {
    /// The stretches of road `i` that may be laid again: between its ends,
    /// its approaches, its crossings, its places and the roads that join it.
    fn spans(
        &self,
        roads: &[Road],
        i: usize,
        curve: &Curve,
        along: &[f64],
        approaches: &[Approach],
        near: f64,
    ) -> Vec<Span> {
        let road = &roads[i];
        let length = f64::from(curve.length());
        let joined = self.joined(roads, i, curve, near);
        let mut stay: Vec<(f64, Pose)> = ([0.0, length].iter().chain(&joined))
            .map(|&d| (d, pose(curve, d)))
            .collect();
        let mut keep = Vec::new();
        for &[a, b] in road.bridges.iter().chain(&road.fords) {
            keep.push([along[a], along[b]]);
            stay.extend([a, b].map(|k| (along[k], pose(curve, along[k]))));
        }
        for (end, at) in ends(road).into_iter().enumerate() {
            for a in approaches {
                let [door, clear] =
                    [0, a.points.len() - 1].map(|k| [a.points[k][0], a.points[k][2]]);
                if distance(at, door) >= SAME {
                    continue;
                }
                // Straight from the door, and to it at the road's end.
                let out = add(clear, door, -1.0);
                let run = distance(clear, door) * if end == 0 { 1.0 } else { -1.0 };
                let d = self.along(curve, clear);
                keep.push(if end == 0 { [0.0, d] } else { [d, length] });
                if run != 0.0 {
                    let to = out.map(|v| v / run);
                    stay.push((d, Pose { at: clear, to }));
                }
            }
        }
        stay.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut spans: Vec<Span> = (stay.windows(2))
            .map(|w| Span {
                ends: [w[0].0, w[1].0],
                poses: [w[0].1, w[1].1],
                via: None,
            })
            .filter(|s| {
                let mid = (s.ends[0] + s.ends[1]) * 0.5;
                s.ends[1] - s.ends[0] > 0.05 * self.radius
                    && !keep.iter().any(|k| k[0] < mid && mid < k[1])
            })
            .collect();
        let over: Vec<Span> = (spans.windows(2))
            .filter(|w| w[1].ends[0] - w[0].ends[1] < 0.05 * self.radius)
            .filter_map(|w| {
                let d = w[0].ends[1];
                let free = joined.contains(&d) && !keep.iter().any(|k| k[0] <= d && d <= k[1]);
                free.then(|| Span {
                    ends: [w[0].ends[0], w[1].ends[1]],
                    poses: [w[0].poses[0], w[1].poses[1]],
                    via: Some((d, w[0].poses[1].at)),
                })
            })
            .collect();
        spans.extend(over);
        spans
    }

    /// Road `i` laid again round `bend`, within `span`: how far along it that
    /// line ends, and the radius it holds. The cheapest line that bends no
    /// tighter than the radius, or the widest where none does.
    fn round(
        &self,
        roads: &[Road],
        i: usize,
        curve: &Curve,
        along: &[f64],
        span: &Span,
        bend: &Kink,
    ) -> Result<Option<(Road, f64, f64)>, String> {
        let (road, radius) = (&roads[i], self.radius);
        let [low, high] = span.ends;
        let lead = radius / 3.0;
        // Where the line may leave the road and come back to it, and whether
        // the road is held there: from that on it runs straight a little.
        let cuts = |from: f64, by: f64, end: usize| {
            let open = (SLIGHT.iter().chain(&CUTS))
                .map(move |c| from + by * c * radius)
                .filter(|d| *d > low + 0.5 * radius && *d < high - 0.5 * radius)
                .map(|d| (d, pose(curve, d), false));
            let Pose { at, to } = span.poses[end];
            let held = Pose {
                at: add(at, to, -by * lead),
                to,
            };
            open.chain([(span.ends[end], held, true)])
                .collect::<Vec<_>>()
        };
        let (from, to) = match span.via {
            Some((d, _)) if d < bend.from - radius || d > bend.to + radius => return Ok(None),
            Some((d, _)) => (bend.from.min(d), bend.to.max(d)),
            None => (bend.from, bend.to),
        };
        let (starts, stops) = (cuts(from, -1.0, 0), cuts(to, 1.0, 1));
        let step = fine(radius);
        let walk = |from: f64, to: f64| -> Vec<V> {
            let n = ((to - from) / step).ceil().max(1.0) as usize;
            (0..=n)
                .map(|k| pose(curve, from + (to - from) * k as f64 / n as f64).at)
                .collect()
        };
        let was_tight = tight(curve, [0.0, curve.length().into()], step, 0.97 * radius);
        // What a line costs over the road it is laid for.
        let over = |[from, to]: [f64; 2], points: &[V]| {
            // A spline may swing off the terrain it is laid on.
            let was = self.over(&walk(from, to)).unwrap_or(to - from);
            Some(self.over(points)? - was + to - from)
        };
        let mut tried = Vec::new();
        let first = |held: bool| held.then_some(span.poses[0].at);
        let last = |held: bool| held.then_some(span.poses[1].at);
        if let Some((d, at)) = span.via {
            let own = pose(curve, d).to;
            for k in 0..HEADINGS {
                let to = turned(own, TAU * k as f64 / HEADINGS as f64);
                let mid = Pose { at, to };
                let side = |cuts: &[(f64, Pose, bool)], end: usize| {
                    let mut found = Vec::new();
                    for &(cut, p, held) in cuts {
                        let ends = if end == 0 { [cut, d] } else { [d, cut] };
                        let (a, b) = if end == 0 { (p, mid) } else { (mid, p) };
                        for line in EASE.iter().flat_map(|e| lines(a, b, e * radius)) {
                            let first = first(held && end == 0).into_iter();
                            let last = last(held && end == 1);
                            let points: Vec<V> = first.chain(line).chain(last).collect();
                            if let Some(cost) = over(ends, &points) {
                                found.push((cost, cut, held, points));
                            }
                        }
                    }
                    found.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let may = found.into_iter().filter(|f| self.may(&f.3));
                    may.take(SIDE).collect::<Vec<_>>()
                };
                let before = side(&starts, 0);
                let after = if before.is_empty() {
                    Vec::new()
                } else {
                    side(&stops, 1)
                };
                for a in &before {
                    tried.extend(after.iter().map(|b| Line {
                        cost: a.0 + b.0,
                        ends: [a.1, b.1],
                        held: [a.2, b.2],
                        points: a.3.iter().chain(&b.3[1..]).copied().collect(),
                    }));
                }
            }
        } else {
            for &(from, a, held_a) in &starts {
                for &(to, b, held_b) in stops.iter().filter(|s| s.0 - from >= 0.5 * radius) {
                    for line in EASE.iter().flat_map(|e| lines(a, b, e * radius)) {
                        let first = first(held_a).into_iter();
                        let points: Vec<V> = first.chain(line).chain(last(held_b)).collect();
                        if let Some(cost) = over([from, to], &points) {
                            tried.push(Line {
                                cost,
                                ends: [from, to],
                                held: [held_a, held_b],
                                points,
                            });
                        }
                    }
                }
            }
        }
        tried.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        let last = along.len() - 1;
        let mut widest: Option<(Road, f64, f64)> = None;
        let may = tried
            .into_iter()
            .filter(|t| self.may(&t.points))
            .take(ROUND);
        for Line {
            ends: [from, to],
            held,
            points: line,
            ..
        } in may
        {
            // The road's own points up to there and from there on. One it is
            // held at is the line's own, but where a crossing ends there.
            let crosses = |k: usize| {
                let mut all = road.bridges.iter().chain(&road.fords);
                all.any(|c| c.contains(&k))
            };
            let up_to = if held[0] {
                from + 10.0 * SAME
            } else {
                from - 0.5 * radius
            };
            let mut head = along.partition_point(|&d| d <= up_to);
            if held[0] && head > 1 && along[head - 1] > from - 0.05 * radius && !crosses(head - 1) {
                head -= 1;
            }
            let on_from = if held[1] {
                to - 10.0 * SAME
            } else {
                to + 0.5 * radius
            };
            let mut tail = along.partition_point(|&d| d < on_from);
            if held[1] && tail < last && along[tail] < to + 0.05 * radius && !crosses(tail) {
                tail += 1;
            }
            let (head, tail) = (head.max(1), tail.min(last));
            // Between them and the line it runs where it ran, held there by
            // ever wider steps: beside a long one a short one bends it.
            let on = |by: f64| {
                let clear = 0.25 * radius;
                let steps = (0..16).map(move |k| 0.5 * radius * f64::from(1u32 << k));
                let start = if by < 0.0 { from } else { to };
                let (a, b) = (along[head - 1] + clear, along[tail] - clear);
                (steps.map(move |d| start + by * d))
                    .take_while(move |d| *d > a && *d < b)
                    .map(|d| pose(curve, d).at)
                    .collect::<Vec<V>>()
            };
            let mut points = road.points[..head].to_vec();
            let new = (on(-1.0).into_iter().rev()).chain(line).chain(on(1.0));
            for p in new {
                // Two closer than their arc's own steps have no heading.
                if points
                    .last()
                    .is_some_and(|q| distance([q[0], q[2]], p) < 0.05 * radius)
                {
                    continue;
                }
                let Some(y) = self.height(p) else { break };
                points.push([p[0], y, p[1]]);
            }
            let next = road.points[tail];
            while points.len() > head
                && points
                    .last()
                    .is_some_and(|p| distance([p[0], p[2]], [next[0], next[2]]) < 0.05 * radius)
            {
                points.pop();
            }
            let by = points.len();
            points.extend_from_slice(&road.points[tail..]);
            let moved = |r: &[usize; 2]| r.map(|k| if k < head { k } else { k + by - tail });
            let laid = Road {
                points,
                bridges: road.bridges.iter().map(moved).collect(),
                fords: road.fords.iter().map(moved).collect(),
                ends: road.ends,
            };
            let new = self::curve(&laid, PathKind::CatmullRom)?;
            let longer = f64::from(new.length()) - f64::from(curve.length());
            // Nor does it bend the road beside it tighter than it was.
            let within = [(from - radius).max(low), (to + radius).min(high) + longer];
            let least = 0.97 * radius;
            let beside = [
                along[head.saturating_sub(2)],
                along[(tail + 1).min(last)] + longer,
            ];
            let held_to = (tight(&new, beside, step, least).into_iter())
                .filter(|t| {
                    let at = if t.at > to { t.at - longer } else { t.at };
                    let was = |o: &Kink| {
                        (o.at < from - radius || o.at > to + radius)
                            && (o.at - at).abs() < radius
                            && o.radius < 1.05 * t.radius
                    };
                    (t.to > within[0] && t.from < within[1]) || !was_tight.iter().any(was)
                })
                .fold(least, |r, t| r.min(t.radius));
            if held_to <= widest.as_ref().map_or(bend.radius, |w| w.2) {
                continue;
            }
            // Clear of the landmarks, and across no road it was not across.
            let n = ((to + longer - from) / step).ceil().max(1.0);
            let line: Vec<V> = (0..=n as usize)
                .map(|k| pose(&new, from + (to + longer - from) * k as f64 / n).at)
                .collect();
            let clear = |p: &V| {
                self.g.t.landmarks.iter().all(|m| {
                    let room = self.g.half + (f64::from(m.clearance) - CLOSE).max(0.0);
                    m.distance(*p) >= room - SLACK
                })
            };
            if !line.iter().all(clear) {
                continue;
            }
            let old = walk(from, to);
            let flat = |r: &[[f64; 3]]| r.iter().map(|p| [p[0], p[2]]).collect::<Vec<V>>();
            let more = |other: &[V]| crossings(&line, other) > crossings(&old, other);
            let others = (roads.iter().enumerate()).filter(|(k, _)| *k != i);
            if [flat(&road.points[..head]), flat(&road.points[tail..])]
                .into_iter()
                .chain(others.map(|(_, r)| flat(&r.points)))
                .any(|other| more(&other))
            {
                continue;
            }
            widest = Some((laid, to + longer, held_to));
            if held_to >= least {
                break;
            }
        }
        Ok(widest)
    }
}

/// Lays the bends of `roads` that are tighter than they may be again, and
/// answers for each road where it still is, and the radius there.
pub(super) fn bends(
    g: &Grid,
    n: &Network,
    places: &[usize],
    approaches: &[Approach],
    roads: &mut [Road],
) -> Result<Vec<Tight>, String> {
    let mut joiner = Joiner::new(g, n, places);
    let radius = joiner.radius;
    if radius <= 0.0 {
        return Ok(vec![Vec::new(); roads.len()]);
    }
    let near = near(g, n);
    let least = 0.97 * radius;
    let whole = |curve: &Curve| tight(curve, [0.0, curve.length().into()], fine(radius), least);
    let mut left = Vec::with_capacity(roads.len());
    for i in 0..roads.len() {
        roads[i].join_repeats();
        if roads[i].points.len() < 2 {
            left.push(Vec::new());
            continue;
        }
        let mut done = 0.0;
        // A road laid again may be shorter, and a bend come up twice: no more
        // of them than there is room for along it.
        let most = f64::from(curve(&roads[i], PathKind::CatmullRom)?.length()) / radius;
        for _ in 0..=most as usize {
            let curve = curve(&roads[i], PathKind::CatmullRom)?;
            let Some(bend) = whole(&curve).into_iter().find(|t| t.at > done) else {
                break;
            };
            done = bend.to;
            let along = distances(&curve, &roads[i].points);
            if !along.is_sorted() {
                break;
            }
            let mut widest: Option<(Road, f64, f64)> = None;
            for tenths in (1..=10).rev() {
                joiner.radius = radius * f64::from(tenths) / 10.0;
                for span in joiner.spans(roads, i, &curve, &along, approaches, near) {
                    let has = widest.as_ref().map_or(bend.radius, |w| w.2);
                    if span.ends[0] > bend.to
                        || span.ends[1] < bend.from
                        || 0.97 * joiner.radius <= has
                    {
                        continue;
                    }
                    let laid = joiner.round(roads, i, &curve, &along, &span, &bend)?;
                    widest = laid.filter(|l| l.2 > has).or(widest);
                }
            }
            if let Some((road, end, _)) = widest {
                (roads[i], done) = (road, end);
            }
        }
        let curve = curve(&roads[i], PathKind::CatmullRom)?;
        // Two of them as near as one bend are one, as tight as the tighter.
        let mut still: Vec<Kink> = Vec::new();
        for t in whole(&curve) {
            match still.last_mut() {
                Some(l) if t.from - l.to < 2.0 * radius => {
                    l.to = t.to;
                    if t.radius < l.radius {
                        (l.at, l.radius) = (t.at, t.radius);
                    }
                }
                _ => still.push(t),
            }
        }
        left.push((still.iter().map(|t| (pose(&curve, t.at).at, t.radius))).collect());
    }
    Ok(left)
}
