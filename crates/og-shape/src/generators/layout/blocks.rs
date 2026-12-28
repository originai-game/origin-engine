//! Blocks: a region cut by a grid and by named streets, or the strips
//! along both sides of a street.

use glam::DVec2;
use og_core::math::double;

use super::geom::{EPS, Poly, convex_parts};
use super::{GridDesc, MAX_CELLS, Stream, Street, key};

/// How far a block stands from a street's centre line: half its roadway
/// and its pavement.
fn half(s: &Street) -> f64 {
    s.width / 2.0 + s.sidewalk
}

fn kept(p: Poly, out: &mut Vec<Poly>) {
    let p = p.tidy();
    if p.len() >= 3 && p.area() > EPS {
        out.push(p);
    }
}

/// The region cut by the grid's streets, which are added to `streets`.
pub(super) fn grid(
    region: &Poly,
    g: &GridDesc,
    seed: u64,
    streets: &mut Vec<Street>,
) -> Result<Vec<Poly>, String> {
    let (s, c) = double::sin_cos(double::to_radians(g.turn));
    let axes = [DVec2::new(c, s), DVec2::new(-s, c)];
    let size = [g.size.x, g.size.y];
    let span = |a: DVec2| {
        region
            .points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.dot(a)), hi.max(p.dot(a)))
            })
    };
    let spans = [span(axes[0]), span(axes[1])];
    let cells: Vec<f64> = (0..2)
        .map(|k| ((spans[k].1 - spans[k].0) / size[k]).ceil() + 3.0)
        .collect();
    if cells[0] * cells[1] > MAX_CELLS as f64 {
        return Err(format!(
            "a grid of {} by {} m over the region makes more than {MAX_CELLS} cells",
            size[0], size[1]
        ));
    }
    let h = g.width / 2.0 + g.sidewalk;
    // Each axis's street lines: where they cross it, and the street.
    let mut lines: [Vec<(f64, usize)>; 2] = [Vec::new(), Vec::new()];
    for k in 0..2 {
        let what = if k == 0 { "grid x" } else { "grid z" };
        let first = (spans[k].0 / size[k]).floor() as i64 - 1;
        let last = (spans[k].1 / size[k]).ceil() as i64 + 1;
        for i in first..=last {
            let jitter =
                Stream::new(key(seed, what, DVec2::new(i as f64, 0.0))).range(-g.jitter, g.jitter);
            let at = (i as f64 + jitter) * size[k];
            if at <= spans[k].0 || at >= spans[k].1 {
                continue;
            }
            let (a, b, across) = (axes[k], axes[1 - k], spans[1 - k]);
            streets.push(Street {
                name: String::new(),
                points: vec![a * at + b * across.0, a * at + b * across.1],
                width: g.width,
                sidewalk: g.sidewalk,
            });
            lines[k].push((at, streets.len() - 1));
        }
    }
    // The cells between neighbouring lines (the region's own edges past
    // the first and the last).
    let between = |k: usize| {
        let mut b: Vec<Option<(f64, usize)>> = vec![None];
        b.extend(lines[k].iter().copied().map(Some));
        b.push(None);
        b.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for (lx, hx) in between(0) {
        for &(lz, hz) in &between(1) {
            let mut p = region.clone();
            for (a, lo, hi) in [(axes[0], lx, hx), (axes[1], lz, hz)] {
                if let Some((at, id)) = lo {
                    p = p.clip(-a, -(at + h), Some(id));
                }
                if let Some((at, id)) = hi {
                    p = p.clip(a, at - h, Some(id));
                }
            }
            kept(p, &mut out);
        }
    }
    Ok(out)
}

/// The offset of vertex `i` of a street's line, to its left, for a unit
/// distance from each segment there: along the bisector of a bend, square
/// to the line at an end.
fn mitre(pts: &[DVec2], i: usize) -> DVec2 {
    let n = pts.len();
    let dir = |i: usize| (pts[i + 1] - pts[i]).normalize();
    let (before, after) = match i {
        _ if (i == 0 || i == n - 1) && closed(pts) => (n - 2, 0),
        0 => return dir(0).perp(),
        _ if i == n - 1 => return dir(n - 2).perp(),
        _ => (i - 1, i),
    };
    let (a, b) = (dir(before).perp(), dir(after).perp());
    let m = (a + b).normalize_or_zero();
    if m.dot(a) < 0.1 { a } else { m / m.dot(a) }
}

/// Whether a street ends where it starts, so has no ends.
fn closed(pts: &[DVec2]) -> bool {
    pts.len() > 3 && pts[0].distance(pts[pts.len() - 1]) <= EPS
}

/// A strip `depth` deep on each side of every segment of street `id`,
/// mitred at its bends, its front on the street.
pub(super) fn along(s: &Street, depth: f64, id: usize) -> Vec<Poly> {
    let (pts, h) = (&s.points, half(s));
    let n = pts.len();
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let (a, b, ma, mb) = (pts[i], pts[i + 1], mitre(pts, i), mitre(pts, i + 1));
        let left = vec![
            a + ma * h,
            b + mb * h,
            b + mb * (h + depth),
            a + ma * (h + depth),
        ];
        let right = vec![
            b - mb * h,
            a - ma * h,
            a - ma * (h + depth),
            b - mb * (h + depth),
        ];
        for points in [left, right] {
            let mut p = Poly::new(points, None);
            p.streets[0] = Some(id);
            kept(p, &mut out);
        }
    }
    out
}

/// Ground a street and a block share under this (m²) is none.
const TOUCH: f64 = 1e-6;

/// The blocks with street `id`'s ground taken out of each one it runs
/// through. A block it bends in is parted along the bend's bisector, as the
/// strips of [`along`] are, and one it ends in square across its end; each
/// part then lies along one straight run and is cut along both its sides,
/// so an edge left by a cut fronts the street all along. The ground inside a
/// bend is then one block again. Err: a bend too
/// tight for the street's width, which has no such parts.
pub(super) fn cut(polys: Vec<Poly>, s: &Street, id: usize) -> Result<Vec<Poly>, String> {
    let (pts, h) = (&s.points, half(s));
    let mut runs = Vec::new();
    for (i, w) in pts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let (ma, mb) = (mitre(pts, i) * h, mitre(pts, i + 1) * h);
        let e = (b - a).normalize();
        let run = [a - ma, b - mb, b + mb, a + ma];
        let short = (run[1] - run[0]).dot(e).min((run[2] - run[3]).dot(e));
        // (A bend back on itself has no bisector to be mitred along.)
        let turned = i + 2 < pts.len() && e.dot((pts[i + 2] - b).normalize()) < -0.98;
        if short <= 0.0 || turned {
            // The end of the run that takes the more of it is the bend.
            let at = if turned || mb.dot(e).abs() > ma.dot(e).abs() {
                b
            } else {
                a
            };
            return Err(format!(
                "street `{}` bends too tightly at ({:.1}, {:.1}) for its {:.1} m (roadway and pavements): {}",
                s.name,
                at.x,
                at.y,
                h * 2.0,
                if turned {
                    "it turns back on itself; turn it over two or more points".to_string()
                } else {
                    format!(
                        "its run from ({:.1}, {:.1}) to ({:.1}, {:.1}) is {:.1} m long and needs more than {:.1}; space its points out, turn it less there or make it narrower",
                        a.x,
                        a.y,
                        b.x,
                        b.y,
                        a.distance(b),
                        a.distance(b) - short
                    )
                }
            ));
        }
        runs.push(Poly::new(run.to_vec(), None));
    }
    let mut out = Vec::new();
    for p in polys {
        if runs.iter().any(|r| overlap(&p, r) > TOUCH) {
            for p in convex_parts(p) {
                let mut parts = Vec::new();
                part(p, pts, h, id, &runs, &mut parts);
                join(&mut parts);
                out.append(&mut parts);
            }
        } else {
            out.push(p);
        }
    }
    Ok(out)
}

/// Makes each two of `parts` (convex) that lie along one whole edge neither
/// fronts a street by, and are convex together, one.
fn join(parts: &mut Vec<Poly>) {
    let one = |a: &Poly, b: &Poly| {
        let (n, m) = (a.len(), b.len());
        let same = |p: DVec2, q: DVec2| p.distance(q) < 1e-6;
        let (i, j) = (0..n)
            .flat_map(|i| (0..m).map(move |j| (i, j)))
            .find(|&(i, j)| {
                a.streets[i].is_none()
                    && b.streets[j].is_none()
                    && same(a.points[i], b.points[(j + 1) % m])
                    && same(a.points[(i + 1) % n], b.points[j])
            })?;
        // Round `a` from the shared edge's end to its start, then round `b`.
        let round = (1..n)
            .map(|k| (a, (i + k) % n))
            .chain((1..m).map(|k| (b, (j + k) % m)));
        let mut p = Poly::new(Vec::new(), None);
        for (from, k) in round {
            p.points.push(from.points[k]);
            p.streets.push(from.streets[k]);
        }
        let p = p.tidy();
        (convex_parts(p.clone()).len() == 1).then_some(p)
    };
    let mut i = 0;
    while i < parts.len() {
        match (i + 1..parts.len()).find_map(|j| Some((j, one(&parts[i], &parts[j])?))) {
            Some((j, p)) => {
                parts[i] = p;
                parts.remove(j);
                // (Those before may join the larger one.)
                i = 0;
            }
            None => i += 1,
        }
    }
}

/// The area `p` and convex, counter-clockwise `r` share.
fn overlap(p: &Poly, r: &Poly) -> f64 {
    let mut p = p.clone();
    for i in 0..r.len() {
        let out = -(r.points[(i + 1) % r.len()] - r.points[i]).perp();
        p = p.clip(out, out.dot(r.points[i]), None);
        if p.len() < 3 {
            return 0.0;
        }
    }
    p.area()
}

/// Convex `p` less the street's `runs`, each the ground of one segment of
/// `pts` within `h` of it, to `out`.
fn part(p: Poly, pts: &[DVec2], h: f64, id: usize, runs: &[Poly], out: &mut Vec<Poly>) {
    let n = runs.len();
    let on = |k: usize| overlap(&p, &runs[k]) > TOUCH;
    let Some(k) = (0..n).find(|&k| on(k)) else {
        return kept(p, out);
    };
    let (a, b) = (pts[k], pts[k + 1]);
    let e = (b - a).normalize();
    let side = e.perp();
    // How far the street's strip across `p` goes on past each end of the
    // segment; no more than its own half width, the street runs on to the
    // block's edge.
    let strip = p
        .clip(side, side.dot(a) + h, None)
        .clip(-side, h - side.dot(a), None);
    let past = |from: DVec2, way: DVec2| {
        strip
            .points
            .iter()
            .fold(0.0f64, |m, q| m.max((q - from).dot(way)))
            > h
    };
    let next = if k + 1 < n {
        Some(k + 1)
    } else {
        closed(pts).then_some(0)
    };
    let before = if k > 0 {
        Some(k - 1)
    } else {
        closed(pts).then(|| n - 1)
    };
    // Where the segment's part ends: at the bisector of a bend in `p`, or
    // at the street's end.
    let mut ends = Vec::new();
    for (i, neighbour, way) in [(k, before, -1.0), (k + 1, next, 1.0)] {
        let ahead = match neighbour {
            Some(j) if on(j) => -mitre(pts, i).perp() * way,
            None if past(pts[i], e * way) => e * way,
            _ => continue,
        };
        ends.push((ahead, ahead.dot(pts[i])));
    }
    let mut mine = p;
    for (ahead, c) in ends {
        let beyond = mine.clip(-ahead, -c, None).tidy();
        if beyond.len() >= 3 && beyond.area() > EPS {
            part(beyond, pts, h, id, runs, out);
        }
        mine = mine.clip(ahead, c, None);
    }
    for half in [
        mine.clip(-side, -(side.dot(a) + h), Some(id)),
        mine.clip(side, side.dot(a) - h, Some(id)),
    ] {
        let half = half.tidy();
        if half.len() >= 3 && half.area() > EPS {
            part(half, pts, h, id, runs, out);
        }
    }
}
