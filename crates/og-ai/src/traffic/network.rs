//! Lanes from streets: centre lines cut where they meet, a lane each way
//! along every piece, and the ways across each junction.
//!
//! Streets meet where their lines cross, or where one ends on another; one
//! that passes [`OVER`] metres above another (a bridge) does not meet it.
//! Everything is laid in the order the streets are given, by basic
//! arithmetic and square roots, so every host lays the same lanes.

use og_core::glam::{Vec2, Vec3};

/// Lines this far apart in height do not meet.
const OVER: f32 = 3.0;
/// How far past a street's edge another's end still joins it.
const SNAP: f32 = 0.5;
/// Lanes across a junction whose lines come nearer than this conflict.
const CLEAR: f32 = 2.2;
/// Straight pieces one way across a junction is drawn in.
const ARC: usize = 8;

/// The sideways pull a driver takes a bend at, m/s².
const BEND: f32 = 2.2;

/// A street as it is laid out: its centre line, its roadway's width and
/// how fast it is driven (m/s).
#[derive(Clone, Debug, PartialEq)]
pub struct Street {
    pub points: Vec<Vec3>,
    pub width: f32,
    pub speed: f32,
}

/// A line with the distance along it at each point.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub points: Vec<Vec3>,
    pub at: Vec<f32>,
    /// A circle round it, seen from above: its middle and radius.
    pub round: (Vec2, f32),
}

impl Line {
    pub fn new(points: Vec<Vec3>) -> Self {
        let mut s = 0.0;
        let at = (0..points.len())
            .map(|i| {
                if i > 0 {
                    s += points[i].distance(points[i - 1]);
                }
                s
            })
            .collect();
        let lo = points.iter().map(|p| flat(*p)).reduce(Vec2::min);
        let hi = points.iter().map(|p| flat(*p)).reduce(Vec2::max);
        let (lo, hi) = (lo.unwrap_or_default(), hi.unwrap_or_default());
        let round = ((lo + hi) / 2.0, lo.distance(hi) / 2.0);
        Self { points, at, round }
    }

    pub fn length(&self) -> f32 {
        self.at.last().copied().unwrap_or(0.0)
    }

    /// The point `s` metres along and the way the line goes there; held at
    /// its ends.
    pub fn sample(&self, s: f32) -> (Vec3, Vec3) {
        let n = self.points.len();
        if n < 2 {
            return (self.points.first().copied().unwrap_or_default(), Vec3::Z);
        }
        let i = self.at.partition_point(|&a| a <= s).clamp(1, n - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let long = (self.at[i] - self.at[i - 1]).max(1e-6);
        let t = ((s - self.at[i - 1]) / long).clamp(0.0, 1.0);
        (a + (b - a) * t, (b - a).normalize_or(Vec3::Z))
    }

    /// The part between two distances along it.
    fn part(&self, from: f32, to: f32) -> Vec<Vec3> {
        let mut out = vec![self.sample(from).0];
        out.extend(
            (self.points.iter().zip(&self.at))
                .filter(|(_, a)| **a > from + 1e-3 && **a < to - 1e-3)
                .map(|(p, _)| *p),
        );
        out.push(self.sample(to).0);
        out
    }

    /// The nearest place on it to `p` seen from above: how far along and
    /// how far off.
    pub fn nearest(&self, p: Vec3) -> (f32, f32) {
        let mut best = (0.0, f32::INFINITY);
        for i in 1..self.points.len() {
            let (a, b) = (flat(self.points[i - 1]), flat(self.points[i]));
            let d = b - a;
            let t = ((flat(p) - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let off = (a + d * t).distance(flat(p));
            if off < best.1 {
                best = (self.at[i - 1] + (self.at[i] - self.at[i - 1]) * t, off);
            }
        }
        best
    }
}

/// What a lane is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    /// Street `street`, between two junctions.
    Street { street: u32 },
    /// Junction `junction`, from one lane into another.
    Junction { junction: u32 },
}

/// One way for one file of vehicles.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub line: Line,
    /// How fast it is driven at each point of its line: the street's
    /// speed, less in a bend.
    pub speed: Vec<f32>,
    pub along: Along,
    /// Across a junction: the lane it leaves.
    pub from: u32,
    /// The lanes it leads into.
    pub next: Vec<u32>,
    /// Across a junction: the other ways that cross or join it.
    pub conflicts: Vec<u32>,
    /// Across a junction: how far it turns, 0 straight on, 1 right about.
    pub turn: f32,
    /// The radius of its tightest bend.
    pub tightest: f32,
}

/// Where streets meet or end.
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub position: Vec3,
    /// How far from its middle the lanes stop.
    pub radius: f32,
    /// Pieces of street that reach it: 1 a dead end, 2 a bend.
    pub arms: u32,
}

/// The lanes of a town.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Network {
    pub lanes: Vec<Lane>,
    pub junctions: Vec<Junction>,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Rightwards of a way seen from above.
fn right(d: Vec3) -> Vec3 {
    Vec3::new(-d.z, 0.0, d.x).normalize_or(Vec3::X)
}

/// Where segments `a` and `b` cross seen from above, as shares of each.
fn cross(a: [Vec3; 2], b: [Vec3; 2]) -> Option<(f32, f32)> {
    let (p, r) = (flat(a[0]), flat(a[1]) - flat(a[0]));
    let (q, s) = (flat(b[0]), flat(b[1]) - flat(b[0]));
    let d = r.perp_dot(s);
    if d.abs() < 1e-6 {
        return None;
    }
    let (t, u) = ((q - p).perp_dot(s) / d, (q - p).perp_dot(r) / d);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// `points` moved `by` metres to the right of the way they go, mitred at
/// the bends.
fn beside(points: &[Vec3], by: f32) -> Vec<Vec3> {
    let way = |i: usize| (points[i + 1] - points[i]).normalize_or(Vec3::Z);
    let last = points.len() - 1;
    (0..=last)
        .map(|i| {
            let (a, b) = (right(way(i.saturating_sub(1))), right(way(i.min(last - 1))));
            let m = (a + b).normalize_or(a);
            points[i] + m * (by / m.dot(a).max(0.5))
        })
        .collect()
}

/// The smallest distance between two lines seen from above, by their points.
fn apart(a: &Line, b: &Line) -> f32 {
    (a.points.iter().map(|p| b.nearest(*p).1))
        .chain(b.points.iter().map(|p| a.nearest(*p).1))
        .fold(f32::INFINITY, f32::min)
}

/// The radius `line` bends with at each point.
fn radii(line: &Line) -> Vec<f32> {
    let p = &line.points;
    (0..p.len())
        .map(|i| {
            if i == 0 || i + 1 == p.len() {
                return f32::INFINITY;
            }
            let (a, b) = (flat(p[i]) - flat(p[i - 1]), flat(p[i + 1]) - flat(p[i]));
            // The circle through the three points: its radius from the sine
            // of the bend and the chord across it.
            let sine = (a.perp_dot(b) / (a.length() * b.length()).max(1e-6)).abs();
            let sine = if a.dot(b) < 0.0 { 1.0 } else { sine };
            (a + b).length().max(1.0) / (2.0 * sine).max(1e-4)
        })
        .collect()
}

/// A lane along `line`, driven at `speed`, less where it bends.
fn lane(line: Line, speed: f32, along: Along, from: u32) -> Lane {
    let radii = radii(&line);
    let bent = |r: &f32| speed.min((BEND * r).sqrt().max(1.5));
    Lane {
        speed: radii.iter().map(bent).collect(),
        tightest: radii.iter().copied().fold(f32::INFINITY, f32::min),
        line,
        along,
        from,
        next: Vec::new(),
        conflicts: Vec::new(),
        turn: 0.0,
    }
}

impl Network {
    /// The lanes along `streets`, on the right of each, or the left.
    pub fn new(streets: &[Street], left: bool) -> Self {
        let of = |street: u32| streets[street as usize].speed.max(1.0);
        let kept: Vec<(u32, f32, Line)> = (0..)
            .zip(streets)
            .map(|(i, s)| {
                let mut points = s.points.clone();
                points.dedup_by(|a, b| a.distance(*b) < 1e-3);
                (i, s.width, Line::new(points))
            })
            .filter(|(_, _, l)| l.points.len() > 1)
            .collect();

        // Where each street is cut: how far along it, and by which junction.
        let mut junctions: Vec<Junction> = Vec::new();
        let mut cuts: Vec<Vec<(f32, u32)>> = vec![Vec::new(); kept.len()];
        let mut meet = |at: Vec3, half: f32| -> u32 {
            let near = junctions.iter().position(|j| {
                flat(j.position).distance(flat(at)) < half.max(j.radius)
                    && (j.position.y - at.y).abs() < OVER
            });
            let k = near.unwrap_or(junctions.len());
            if near.is_none() {
                junctions.push(Junction {
                    position: at,
                    radius: half,
                    arms: 0,
                });
            }
            junctions[k].radius = junctions[k].radius.max(half);
            k as u32
        };
        for (i, (_, wide, a)) in kept.iter().enumerate() {
            for (j, (_, other, b)) in kept.iter().enumerate().skip(i + 1) {
                let half = wide.max(*other) / 2.0;
                for p in 1..a.points.len() {
                    for q in 1..b.points.len() {
                        let (s, t) = (
                            [a.points[p - 1], a.points[p]],
                            [b.points[q - 1], b.points[q]],
                        );
                        let Some((u, v)) = cross(s, t) else { continue };
                        let (x, y) = (s[0].lerp(s[1], u), t[0].lerp(t[1], v));
                        if (x.y - y.y).abs() < OVER {
                            let k = meet(x, half);
                            cuts[i].push((a.at[p - 1] + (a.at[p] - a.at[p - 1]) * u, k));
                            cuts[j].push((b.at[q - 1] + (b.at[q] - b.at[q - 1]) * v, k));
                        }
                    }
                }
            }
        }
        for (i, (_, wide, a)) in kept.iter().enumerate() {
            for (s, end) in [
                (0.0, a.points[0]),
                (a.length(), a.points[a.points.len() - 1]),
            ] {
                // An end on another street joins it there.
                let on = (kept.iter().enumerate())
                    .filter(|(j, _)| *j != i)
                    .map(|(j, (_, w, b))| (j, *w, b.nearest(end)))
                    .filter(|(j, w, (t, off))| {
                        *off < w / 2.0 + SNAP && (kept[*j].2.sample(*t).0.y - end.y).abs() < OVER
                    })
                    .min_by(|a, b| a.2.1.total_cmp(&b.2.1));
                let k = match on {
                    Some((j, w, (t, _))) => {
                        let k = meet(kept[j].2.sample(t).0, wide.max(w) / 2.0);
                        cuts[j].push((t, k));
                        k
                    }
                    None => meet(end, wide / 2.0),
                };
                cuts[i].push((s, k));
            }
        }

        // The pieces between cuts.
        let mut pieces: Vec<(usize, [f32; 2], [u32; 2])> = Vec::new();
        for (i, own) in cuts.iter_mut().enumerate() {
            own.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for w in own.windows(2) {
                let ([(from, a), (to, b)], half) = ([w[0], w[1]], kept[i].1 / 2.0);
                // One junction cuts a street more than once where its end
                // lies in another's roadway.
                if a == b && to - from < 4.0 * half.max(1.0) {
                    continue;
                }
                pieces.push((i, [from, to], [a, b]));
                junctions[a as usize].arms += 1;
                junctions[b as usize].arms += 1;
            }
        }

        // A lane each way along every piece, short of its junctions.
        let mut lanes: Vec<Lane> = Vec::new();
        let mut into: Vec<Vec<(u32, usize)>> = vec![Vec::new(); junctions.len()];
        let mut out: Vec<Vec<(u32, usize)>> = vec![Vec::new(); junctions.len()];
        for (e, (i, [from, to], [a, b])) in pieces.iter().enumerate() {
            let (street, wide, line) = &kept[*i];
            let trim = [a, b].map(|k| junctions[*k as usize].radius + 1.0);
            let fits = (0.8 * (to - from) / (trim[0] + trim[1])).min(1.0);
            let middle = line.part(from + trim[0] * fits, to - trim[1] * fits);
            let back: Vec<Vec3> = middle.iter().rev().copied().collect();
            let side = if left { -wide / 4.0 } else { wide / 4.0 };
            for (points, from, to) in [(&middle, a, b), (&back, b, a)] {
                let id = lanes.len() as u32;
                out[*from as usize].push((id, e));
                into[*to as usize].push((id, e));
                let line = Line::new(beside(points, side));
                let along = Along::Street { street: *street };
                lanes.push(lane(line, of(*street), along, id));
            }
        }

        // The ways across each junction: a dead end turns back.
        for (k, j) in junctions.iter().enumerate() {
            let first = lanes.len();
            let mut from = Vec::new();
            for &(a, piece) in &into[k] {
                for &(b, other) in &out[k] {
                    if piece == other && j.arms > 1 {
                        continue;
                    }
                    let (start, u) = lanes[a as usize].line.sample(f32::INFINITY);
                    let (end, v) = lanes[b as usize].line.sample(0.0);
                    let reach = start.distance(end) * if piece == other { 0.8 } else { 0.4 };
                    let (p, q) = (start + u * reach, end - v * reach);
                    let points = (0..=ARC).map(|i| {
                        let t = i as f32 / ARC as f32;
                        let r = 1.0 - t;
                        start * (r * r * r)
                            + p * (3.0 * r * r * t)
                            + q * (3.0 * r * t * t)
                            + end * (t * t * t)
                    });
                    let id = lanes.len() as u32;
                    let line = Line::new(points.collect());
                    let over = (lanes[a as usize].speed[0]).min(lanes[b as usize].speed[0]);
                    let along = Along::Junction { junction: k as u32 };
                    lanes.push(Lane {
                        next: vec![b],
                        turn: (1.0 - flat(u).dot(flat(v))) / 2.0,
                        ..lane(line, over, along, a)
                    });
                    lanes[a as usize].next.push(id);
                    from.push((a, b));
                }
            }
            for x in 0..from.len() {
                for y in 0..from.len() {
                    // Out of one lane they follow each other.
                    if from[x].0 != from[y].0
                        && (from[x].1 == from[y].1
                            || apart(&lanes[first + x].line, &lanes[first + y].line) < CLEAR)
                    {
                        lanes[first + x].conflicts.push((first + y) as u32);
                    }
                }
            }
        }
        Self { lanes, junctions }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn street(points: &[[f32; 3]], width: f32) -> Street {
        Street {
            points: points.iter().map(|p| Vec3::from_array(*p)).collect(),
            width,
            speed: 10.0,
        }
    }

    fn arms(n: &Network) -> Vec<u32> {
        let mut arms: Vec<u32> = n.junctions.iter().map(|j| j.arms).collect();
        arms.sort_unstable();
        arms
    }

    #[test]
    fn a_crossroads_leads_every_way_but_back() {
        let n = Network::new(
            &[
                street(&[[-50., 0., 0.], [50., 0., 0.]], 8.0),
                street(&[[0., 0., -40.], [0., 0., 40.]], 6.0),
            ],
            false,
        );
        assert_eq!(arms(&n), [1, 1, 1, 1, 4]);
        // Four pieces, two lanes each; 4 ways in by 3 out, and 4 turns back.
        let ways = |l: &&Lane| matches!(l.along, Along::Junction { .. });
        assert_eq!(n.lanes.iter().filter(ways).count(), 12 + 4);
        assert_eq!(n.lanes.len(), 8 + 16);
        // Going +x, the right is +z, a quarter of the width over.
        let east = &n.lanes[0].line;
        assert!((east.points[0].z - 2.0).abs() < 1e-4, "{east:?}");
        assert!(east.sample(1.0).1.x > 0.99);
        for l in n.lanes.iter().filter(ways) {
            let (end, _) = l.line.sample(f32::INFINITY);
            let (start, _) = n.lanes[l.next[0] as usize].line.sample(0.0);
            assert!(end.distance(start) < 1e-3, "a way ends off its lane");
        }
    }

    #[test]
    fn opposite_ways_straight_on_pass_and_crossing_ones_conflict() {
        let n = Network::new(
            &[
                street(&[[-50., 0., 0.], [50., 0., 0.]], 8.0),
                street(&[[0., 0., -40.], [0., 0., 40.]], 8.0),
            ],
            false,
        );
        let straight: Vec<usize> = (0..n.lanes.len())
            .filter(|&i| {
                matches!(n.lanes[i].along, Along::Junction { .. }) && n.lanes[i].turn < 0.01
            })
            .collect();
        assert_eq!(straight.len(), 4);
        for &a in &straight {
            let way = n.lanes[a].line.sample(0.0).1;
            for &b in &straight {
                let other = n.lanes[b].line.sample(0.0).1;
                let across = way.dot(other).abs() < 0.1;
                assert_eq!(n.lanes[a].conflicts.contains(&(b as u32)), across);
            }
        }
    }

    #[test]
    fn a_lane_that_ends_short_of_a_street_joins_it_and_a_bridge_does_not() {
        let high = street(&[[-50., 0., 0.], [50., 0., 0.]], 8.0);
        let lane = street(&[[10., 0., 3.], [10., 0., 60.]], 5.0);
        assert_eq!(
            arms(&Network::new(&[high.clone(), lane], false)),
            [1, 1, 1, 3]
        );
        let bridge = street(&[[0., 6., -40.], [0., 6., 40.]], 6.0);
        assert_eq!(arms(&Network::new(&[high, bridge], false)), [1, 1, 1, 1]);
    }

    #[test]
    fn left_hand_traffic_keeps_left() {
        let one = [street(&[[0., 0., 0.], [40., 0., 0.]], 8.0)];
        let z = |left| Network::new(&one, left).lanes[0].line.points[0].z;
        assert!((z(false) - 2.0).abs() < 1e-4 && (z(true) + 2.0).abs() < 1e-4);
    }
}
