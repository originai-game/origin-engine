//! A storey's floor plan: its rooms by recursive cuts in the manner of a
//! squarified treemap's floor plans (Marson and Musse, *Automatic
//! Real-Time Generation of Floor Plans Based on Squarified Treemaps
//! Algorithm*, 2010), cut square to the building's front, and a door on
//! every cut so every room is reached.
//!
//! The rooms are split into two runs, in the game's order, at the place
//! where their weights are nearest half and half; the polygon is cut
//! across its longer side where the areas fall in the same shares; each
//! half takes its run, again and again. Each cut is one partition wall,
//! with a door between the two rooms either side that share the most of
//! it, and with chance `loops` a door between each other such pair.
//!
//! The facade is solved first: a cut never stands in a `keep` rectangle
//! (an outer opening's span on the wall's inner face, the entrance's hall
//! in front of it, a stair well from below and its landing). A cut that
//! would is moved along its axis to the nearest place clear of them that
//! leaves both sides [`LEAST`] wide, so partitions meet the outer walls
//! between the openings, on their piers.

use glam::DVec2;
use og_core::hash::splitmix64;

use super::{PASSAGE, furnish, rect};
use crate::generators::grammar::face;

/// A cut: the line `p · g = c` from `a` to `b`, the rooms either side.
pub(super) struct Cut {
    pub g: DVec2,
    pub c: f64,
    pub a: DVec2,
    pub b: DVec2,
    pub low: Vec<usize>,
    pub high: Vec<usize>,
}

/// A door in a cut: its cut, the rooms it joins and its middle's
/// distance along the cut from `a`.
pub(super) struct Doorway {
    pub cut: usize,
    pub rooms: [usize; 2],
    pub at: f64,
}

/// The least width a cut leaves either side of it.
pub(super) const LEAST: f64 = 0.9;

pub(super) struct Plan {
    /// Each room's polygon, by its index in the game's list.
    pub rooms: Vec<Vec<DVec2>>,
    pub cuts: Vec<Cut>,
    pub doors: Vec<Doorway>,
}

fn area(poly: &[DVec2]) -> f64 {
    face::area2(poly) / 2.0
}

/// Plans `poly` (counter-clockwise) into rooms weighted `weights`, cut
/// square to `front`, every cut `wall / 2` clear of each rectangle of the
/// first `keep`, or where no place is, of the second, which no cut may cross;
/// each door `door` wide in a partition `wall` thick, where `stairs` leave
/// its passage free, if anywhere.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan(
    poly: &[DVec2],
    weights: &[f64],
    front: DVec2,
    wall: f64,
    door: f64,
    loops: f64,
    keep: [&[[DVec2; 4]]; 2],
    stairs: &[[DVec2; 4]],
    seed: u64,
) -> Result<Plan, String> {
    if weights.is_empty() {
        return Err("an interior lists one room or more".into());
    }
    if let Some(w) = weights.iter().find(|w| !(w.is_finite() && **w > 0.0)) {
        return Err(format!("a room's weight is above 0, not {w}"));
    }
    let mut p = Plan {
        rooms: vec![Vec::new(); weights.len()],
        cuts: Vec::new(),
        doors: Vec::new(),
    };
    let ids: Vec<usize> = (0..weights.len()).collect();
    let margin = wall / 2.0 + 0.02;
    let keep = keep.map(|rects| Keep { rects, margin });
    split(
        &mut p,
        poly.to_vec(),
        &ids,
        weights,
        [front, front.perp()],
        &keep,
    );
    let through = |c: &Cut| {
        let t = c.g.perp();
        let well = Keep {
            margin: 0.0,
            ..keep[1]
        };
        !well.clear(c.g, c.c, c.a.dot(t), c.b.dot(t))
    };
    if p.cuts.iter().any(through) {
        return Err("its rooms leave no wall between two clear of the stairs".into());
    }
    for (i, r) in p.rooms.iter().enumerate() {
        if r.len() < 3 || area(r) <= 1e-9 {
            return Err(format!(
                "room {i} has no floor: the storey is too small for its rooms"
            ));
        }
    }
    // A door on each cut: the pair sharing the most of it (of those whose
    // door the stairs leave free, if any), then the others by chance.
    for k in 0..p.cuts.len() {
        let mut pairs: Vec<(f64, f64, usize, usize)> = Vec::new();
        let mut blocked = Vec::new();
        for &l in &p.cuts[k].low {
            for &h in &p.cuts[k].high {
                if let Some((len, mid, free)) =
                    shared(&p.cuts[k], [&p.rooms[l], &p.rooms[h]], wall, door, stairs)
                {
                    let to = if free { &mut pairs } else { &mut blocked };
                    to.push((len, mid, l, h));
                }
            }
        }
        if pairs.is_empty() {
            pairs = blocked;
        }
        let Some(best) = pairs
            .iter()
            .copied()
            .reduce(|a, b| if b.0 > a.0 + 1e-9 { b } else { a })
        else {
            return Err(format!(
                "no two rooms across cut {k} share {} m of wall for a door",
                door + wall
            ));
        };
        for (n, &(_, mid, l, h)) in pairs.iter().enumerate() {
            let chosen = (l, h) == (best.2, best.3);
            let draw = (splitmix64(seed ^ splitmix64(((k as u64) << 32) | n as u64)) >> 11) as f64
                / (1u64 << 53) as f64;
            if chosen || draw < loops {
                p.doors.push(Doorway {
                    cut: k,
                    rooms: [l, h],
                    at: mid,
                });
            }
        }
    }
    Ok(p)
}

/// What cuts keep clear of.
#[derive(Clone, Copy)]
struct Keep<'a> {
    rects: &'a [[DVec2; 4]],
    margin: f64,
}

impl Keep<'_> {
    /// Whether the cut `p · g = c`, over `t` in `[t0, t1]` along `g.perp()`,
    /// stands clear of every rectangle.
    fn clear(&self, g: DVec2, c: f64, t0: f64, t1: f64) -> bool {
        let t = g.perp();
        self.rects.iter().all(|r| {
            let span = |a: DVec2| {
                r.iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                        (lo.min(q.dot(a)), hi.max(q.dot(a)))
                    })
            };
            let ((g0, g1), (s0, s1)) = (span(g), span(t));
            c < g0 - self.margin || c > g1 + self.margin || s1 <= t0 || s0 >= t1
        })
    }
}

/// The span along `t` of the cut `p · g = c` across `poly`.
fn extent(poly: &[DVec2], g: DVec2, c: f64) -> (f64, f64) {
    let t = g.perp();
    face::clip(poly, g, c)
        .iter()
        .filter(|q| (q.dot(g) - c).abs() <= 1e-6)
        .map(|q| q.dot(t))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
            (l.min(x), h.max(x))
        })
}

fn split(
    p: &mut Plan,
    poly: Vec<DVec2>,
    ids: &[usize],
    weights: &[f64],
    axes: [DVec2; 2],
    keep: &[Keep; 2],
) {
    if ids.len() == 1 {
        p.rooms[ids[0]] = poly;
        return;
    }
    let span = |g: DVec2| {
        poly.iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(q.dot(g)), hi.max(q.dot(g)))
            })
    };
    let (su, sv) = (span(axes[0]), span(axes[1]));
    let (g, (lo, hi)) = if su.1 - su.0 >= sv.1 - sv.0 {
        (axes[0], su)
    } else {
        (axes[1], sv)
    };
    let total: f64 = ids.iter().map(|&i| weights[i]).sum();
    let mut k = 1;
    let mut best = f64::INFINITY;
    let mut acc = 0.0;
    for (j, &i) in ids.iter().enumerate().take(ids.len() - 1) {
        acc += weights[i];
        let off = (acc - total / 2.0).abs();
        if off < best - 1e-12 {
            best = off;
            k = j + 1;
        }
    }
    let share: f64 = ids[..k].iter().map(|&i| weights[i]).sum::<f64>() / total;
    let whole = area(&poly);
    let (mut a, mut b) = (lo, hi);
    for _ in 0..60 {
        let c = (a + b) / 2.0;
        if area(&face::clip(&poly, g, c)) < share * whole {
            a = c;
        } else {
            b = c;
        }
    }
    let mut c = (a + b) / 2.0;
    // Moved to the nearest place, in 2 cm steps, clear of what the cuts
    // keep off, or else of the stairs and their landings alone; none: where the areas fall.
    let steps = ((hi - lo) / 0.02).ceil() as usize;
    let place = keep.iter().find_map(|keep| {
        std::iter::once(0.0)
            .chain((1..=steps).flat_map(|j| [j as f64 * 0.02, -(j as f64) * 0.02]))
            .map(|d| c + d)
            .find(|&c| {
                let (t0, t1) = extent(&poly, g, c);
                c - lo >= LEAST && hi - c >= LEAST && keep.clear(g, c, t0, t1)
            })
    });
    c = place.unwrap_or(c);
    let low = face::simplify(&face::clip(&poly, g, c));
    let high = face::simplify(&face::clip(&poly, -g, -c));
    let t = g.perp();
    let on: Vec<f64> = low
        .iter()
        .filter(|q| (q.dot(g) - c).abs() <= 1e-6)
        .map(|q| q.dot(t))
        .collect();
    let (t0, t1) = on
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| {
            (l.min(*x), h.max(*x))
        });
    if t1 > t0 {
        p.cuts.push(Cut {
            g,
            c,
            a: g * c + t * t0,
            b: g * c + t * t1,
            low: ids[..k].to_vec(),
            high: ids[k..].to_vec(),
        });
    }
    split(p, low, &ids[..k], weights, axes, keep);
    split(p, high, &ids[k..], weights, axes, keep);
}

/// The longest stretch of `cut` both rooms lie along, shortened by half a
/// wall at each end, when a door fits; the nearest place to its middle
/// `stairs` leave a door's passage free, along the cut, and whether they do.
fn shared(
    cut: &Cut,
    [l, h]: [&[DVec2]; 2],
    wall: f64,
    door: f64,
    stairs: &[[DVec2; 4]],
) -> Option<(f64, f64, bool)> {
    let t = cut.g.perp();
    let base = cut.a.dot(t);
    let along = |poly: &[DVec2]| -> Vec<(f64, f64)> {
        let n = poly.len();
        (0..n)
            .filter_map(|i| {
                let (p, q) = (poly[i], poly[(i + 1) % n]);
                ((p.dot(cut.g) - cut.c).abs() <= 1e-6 && (q.dot(cut.g) - cut.c).abs() <= 1e-6).then(
                    || {
                        let (x, y) = (p.dot(t) - base, q.dot(t) - base);
                        (x.min(y), x.max(y))
                    },
                )
            })
            .collect()
    };
    let mut best: Option<(f64, f64)> = None;
    for (a0, a1) in along(l) {
        for (b0, b1) in along(h) {
            let (s, e) = (a0.max(b0) + wall / 2.0, a1.min(b1) - wall / 2.0);
            if e - s >= door && best.is_none_or(|b| e - s > b.0 + 1e-9) {
                best = Some((e - s, (s + e) / 2.0));
            }
        }
    }
    let (len, mid) = best?;
    let e = (cut.b - cut.a).normalize();
    let free = |at: f64| {
        let depth = wall / 2.0 + PASSAGE;
        let a = cut.a + e * (at - door / 2.0) - e.perp() * depth;
        let way = rect(a, e, door, 2.0 * depth);
        !stairs.iter().any(|q| furnish::overlap(&way, q))
    };
    let steps = ((len - door) / 2.0 / 0.02 + 1e-9) as usize;
    let place = std::iter::once(0.0)
        .chain((1..=steps).flat_map(|j| [j as f64 * 0.02, -(j as f64) * 0.02]))
        .find(|d| free(mid + d));
    Some((len, mid + place.unwrap_or(0.0), place.is_some()))
}

/// What a room is for, read from its storey's plan ([`roles`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Hall,
    Living,
    Kitchen,
    Bedroom,
    Store,
    Stair,
}

/// Square metres of floor under which a room is a store.
pub const STORE: f64 = 4.0;

/// Metres of wall two rooms share to be beside each other.
const BESIDE: f64 = 0.5;

/// Each room's role, from the plan alone: `hall` the room the entrance
/// opens into, `well` the room holding the stair well. The hall is `Hall`
/// even when the well is in it; else the well's room is `Stair`. Of the
/// rest, a room under [`STORE`] m² is `Store`. On the ground floor the
/// largest left is `Living`, the next largest beside it or the hall
/// `Kitchen`, any others `Bedroom`; above, every room left is `Bedroom`,
/// the smallest room other than the hall and the stair room `Store` when
/// the storey has three rooms or more. Ties go to the earlier room.
pub(super) fn roles(
    rooms: &[Vec<DVec2>],
    ground: bool,
    hall: Option<usize>,
    well: Option<usize>,
) -> Vec<Role> {
    let mut out: Vec<Option<Role>> = vec![None; rooms.len()];
    if let Some(h) = hall {
        out[h] = Some(Role::Hall);
    }
    if let Some(w) = well
        && out[w].is_none()
    {
        out[w] = Some(Role::Stair);
    }
    let areas: Vec<f64> = rooms.iter().map(|r| area(r)).collect();
    if !ground
        && rooms.len() >= 3
        && let Some(s) = (0..rooms.len())
            .filter(|&i| out[i].is_none())
            .min_by(|&a, &b| areas[a].total_cmp(&areas[b]))
    {
        out[s] = Some(Role::Store);
    }
    for (i, r) in out.iter_mut().enumerate() {
        if r.is_none() && areas[i] < STORE {
            *r = Some(Role::Store);
        }
    }
    if ground {
        let mut free: Vec<usize> = (0..rooms.len()).filter(|&i| out[i].is_none()).collect();
        free.sort_by(|&a, &b| areas[b].total_cmp(&areas[a]));
        if let Some(&living) = free.first() {
            out[living] = Some(Role::Living);
            let next = free[1..].iter().copied().find(|&j| {
                beside(&rooms[j], &rooms[living])
                    || hall.is_some_and(|h| beside(&rooms[j], &rooms[h]))
            });
            if let Some(kitchen) = next {
                out[kitchen] = Some(Role::Kitchen);
            }
        }
    }
    out.into_iter()
        .map(|r| r.unwrap_or(Role::Bedroom))
        .collect()
}

/// Whether two rooms share [`BESIDE`] m of wall.
fn beside(p: &[DVec2], q: &[DVec2]) -> bool {
    let (n, m) = (p.len(), q.len());
    (0..n).any(|i| {
        let (a0, a1) = (p[i], p[(i + 1) % n]);
        let len = a0.distance(a1);
        if len <= 1e-9 {
            return false;
        }
        let t = (a1 - a0) / len;
        (0..m).any(|j| {
            let (b0, b1) = (q[j], q[(j + 1) % m]);
            if t.perp_dot(b0 - a0).abs() > 1e-6 || t.perp_dot(b1 - a0).abs() > 1e-6 {
                return false;
            }
            let (s, e) = (t.dot(b0 - a0), t.dot(b1 - a0));
            e.max(s).min(len) - e.min(s).max(0.0) >= BESIDE
        })
    })
}

/// Whether `p` lies in `poly` (counter-clockwise), its edges included.
pub(super) fn inside(poly: &[DVec2], p: DVec2) -> bool {
    let n = poly.len();
    let mut wind = 0i32;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let side = (b - a).perp_dot(p - a);
        let len = (b - a).length();
        if side.abs() <= 1e-7 * len.max(1.0)
            && (p - a).dot(b - a) >= -1e-9
            && (p - b).dot(a - b) >= -1e-9
        {
            return true;
        }
        if a.y <= p.y {
            if b.y > p.y && side > 0.0 {
                wind += 1;
            }
        } else if b.y <= p.y && side < 0.0 {
            wind -= 1;
        }
    }
    wind != 0
}
