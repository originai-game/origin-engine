//! One stone's mesh: its outline in the wall's face carried into the wall
//! as a convex solid, its shown edges eased and its corners broken off by
//! planes (a fresh break is another mesh, for another material), then bent
//! with the wall; and the plain prisms the core and the collision are made
//! of.

use glam::{DVec2, DVec3};
use og_core::hash::mix64;

use super::super::Mesh;
use super::{Block, End, Masonry, double, unit};

/// Where a face's point (`s`, `y`) stands `d` out of the wall.
type Place<'a> = dyn Fn(DVec2, f64) -> DVec3 + 'a;

fn vertex(m: &mut Mesh, p: DVec3, n: DVec3, uv: DVec2) -> u32 {
    m.positions.push(p.as_vec3().to_array());
    m.normals.push(n.as_vec3().to_array());
    // v runs down, as og-render's.
    m.uvs.push([uv.x as f32, -uv.y as f32]);
    m.positions.len() as u32 - 1
}

fn normal(a: DVec3, b: DVec3, c: DVec3) -> DVec3 {
    (b - a).cross(c - a).normalize_or_zero()
}

/// `q` with a point wherever its edges cross a bend.
fn split(q: &[DVec2], bends: &[f64]) -> Vec<DVec2> {
    let mut out = Vec::with_capacity(q.len() + 2 * bends.len());
    for i in 0..q.len() {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        out.push(a);
        let mut on: Vec<f64> = bends
            .iter()
            .map(|s| (s - a.x) / (b.x - a.x))
            .filter(|t| t.is_finite() && *t > 1e-6 && *t < 1.0 - 1e-6)
            .collect();
        on.sort_by(f64::total_cmp);
        out.extend(on.into_iter().map(|t| a + (b - a) * t));
    }
    out
}

/// The indices of `q` (convex, counter-clockwise) in convex pieces that
/// each lie between two bends.
fn pieces(q: &[DVec2], bends: &[f64]) -> Vec<Vec<usize>> {
    let mut edges = vec![f64::NEG_INFINITY];
    let mut on = bends.to_vec();
    on.sort_by(f64::total_cmp);
    edges.extend(on);
    edges.push(f64::INFINITY);
    edges
        .windows(2)
        .map(|w| {
            (0..q.len())
                .filter(|&i| q[i].x >= w[0] - 1e-6 && q[i].x <= w[1] + 1e-6)
                .collect::<Vec<_>>()
        })
        .filter(|p| p.len() >= 3)
        .collect()
}

/// A face over `at` (its outline's places, `flat` the outline itself),
/// facing out of the wall or into it.
fn face(m: &mut Mesh, flat: &[DVec2], at: &[DVec3], bends: &[f64], out: bool, uv: DVec2) {
    for piece in pieces(flat, bends) {
        // Its plane from the whole piece: three of its points may lie on
        // one line.
        let mut n = DVec3::ZERO;
        for k in 1..piece.len() - 1 {
            n += (at[piece[k]] - at[piece[0]]).cross(at[piece[k + 1]] - at[piece[0]]);
        }
        let n = if out { n } else { -n }.normalize_or_zero();
        let first: Vec<u32> = piece
            .iter()
            .map(|&i| vertex(m, at[i], n, flat[i] + uv))
            .collect();
        for k in 1..piece.len() - 1 {
            let t = [first[0], first[k], first[k + 1]];
            m.indices.extend(if out { t } else { [t[0], t[2], t[1]] });
        }
    }
}

/// `q` as a solid from depth `d[0]` out to `d[1]`, flat all over.
pub(super) fn prism(m: &mut Mesh, q: &[DVec2], d: [f64; 2], bends: &[f64], place: &Place) {
    let q = split(q, bends);
    let at = |d: f64| -> Vec<DVec3> { q.iter().map(|p| place(*p, d)).collect() };
    let (back, front) = (at(d[0]), at(d[1]));
    face(m, &q, &front, bends, true, DVec2::ZERO);
    face(m, &q, &back, bends, false, DVec2::ZERO);
    let n = q.len();
    let mut u = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let len = q[i].distance(q[j]);
        let c = [back[i], back[j], front[j], front[i]];
        let nn = normal(c[0], c[1], c[2]);
        let uv = [
            DVec2::new(u, d[0]),
            DVec2::new(u + len, d[0]),
            DVec2::new(u + len, d[1]),
            DVec2::new(u, d[1]),
        ];
        let v: Vec<u32> = (0..4).map(|k| vertex(m, c[k], nn, uv[k])).collect();
        m.indices.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
        u += len;
    }
}

/// What a stone's facet is.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Its end into the wall (false) or out of it (true).
    End(bool),
    /// The side along an edge of its outline.
    Side(usize),
    /// An eased edge between two planes, shaded round from one to the other.
    Worn([usize; 2]),
    /// A fresh break: a chip's, or a snapped end along a side.
    Broken(Option<usize>),
}

/// A flat face of a stone in the wall's own space (along it, up, out of
/// it), counter-clockwise from outside.
struct Facet {
    points: Vec<DVec3>,
    n: DVec3,
    kind: Kind,
}

#[derive(Clone, Copy)]
struct Plane {
    p: DVec3,
    n: DVec3,
}

impl Plane {
    /// Through three points, `inside` behind it.
    fn through([a, b, c]: [DVec3; 3], inside: DVec3) -> Option<Plane> {
        let n = normal(a, b, c);
        (n != DVec3::ZERO).then(|| Plane {
            p: a,
            n: if (inside - a).dot(n) > 0.0 { -n } else { n },
        })
    }

    fn over(&self, q: DVec3) -> f64 {
        (q - self.p).dot(self.n)
    }
}

/// Points nearer than this are one.
const SAME: f64 = 1e-7;

/// `poly`'s part behind `plane`, and where it meets the plane.
fn behind(poly: &[DVec3], plane: &Plane) -> (Vec<DVec3>, Vec<DVec3>) {
    let over = |q: DVec3| {
        let d = plane.over(q);
        if d.abs() < SAME { 0.0 } else { d }
    };
    let (mut kept, mut on) = (Vec::with_capacity(poly.len() + 1), Vec::new());
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (da, db) = (over(a), over(b));
        if da <= 0.0 {
            kept.push(a);
        }
        if da == 0.0 {
            on.push(a);
        }
        if da * db < 0.0 {
            // From the same end for both faces along the edge: one point.
            let first = a.to_array().partial_cmp(&b.to_array()) == Some(std::cmp::Ordering::Less);
            let (p, q, dp, dq) = if first {
                (a, b, da, db)
            } else {
                (b, a, db, da)
            };
            let x = p + (q - p) * (dp / (dp - dq));
            kept.push(x);
            on.push(x);
        }
    }
    (kept, on)
}

/// Cuts what lies over `plane` off the convex `solid`; a plane that misses
/// it or would leave nothing cuts nothing.
fn cut(solid: &mut Vec<Facet>, plane: &Plane, kind: Kind) {
    let points = || solid.iter().flat_map(|f| &f.points);
    if !points().any(|p| plane.over(*p) > SAME) || !points().any(|p| plane.over(*p) < -SAME) {
        return;
    }
    let mut rim: Vec<DVec3> = Vec::new();
    solid.retain_mut(|f| {
        let (kept, on) = behind(&f.points, plane);
        for p in on {
            if !rim.iter().any(|q| q.distance(p) < SAME) {
                rim.push(p);
            }
        }
        f.points = kept;
        f.points.len() >= 3 && f.points.iter().any(|p| plane.over(*p) < -SAME)
    });
    if rim.len() < 3 {
        return;
    }
    let mid = rim.iter().sum::<DVec3>() / rim.len() as f64;
    let u = plane.n.any_orthonormal_vector();
    let v = plane.n.cross(u);
    let turn = |p: &DVec3| double::atan2((*p - mid).dot(v), (*p - mid).dot(u));
    rim.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
    solid.push(Facet {
        points: rim,
        n: plane.n,
        kind,
    });
}

/// The stone `b`: its faces into `whole`, what its chips lay bare into
/// `bare`.
pub(super) fn stone(
    whole: &mut Mesh,
    bare: &mut Mesh,
    b: &Block,
    m: &Masonry,
    bends: &[f64],
    place: &Place,
) {
    let draw = |k: u64| unit(mix64(b.seed ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)));
    let uv = DVec2::new(draw(1), draw(2)) * 7.0;
    // Its bed leans its own way.
    let lean = (m.turn * (2.0 * draw(0x22) - 1.0)).to_radians();
    let level = DVec2::new(double::cos(lean), double::sin(lean));
    let q = &b.outline;
    let n = q.len();
    let (lo, hi) = q
        .iter()
        .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(l, h), p| {
            (l.min(*p), h.max(*p))
        });
    let middle = q.iter().sum::<DVec2>() / n as f64;
    let inside = middle.extend((b.d[0] + b.d[1]) / 2.0);
    // No worn edge or chip meets another across the stone.
    let small = (hi - lo).min_element().min(b.d[1] - b.d[0]);
    // One stone is worn more than the next.
    let ease = (m.ease * (0.5 + 1.4 * draw(0x21) * draw(0x21)))
        .min((0.12 + 0.1 * m.form.roundness) * small);

    // Its planes: the sides', then each end's, a shown one dressed a little
    // out of true.
    let mut planes: Vec<Plane> = (0..n)
        .map(|i| Plane {
            p: q[i].extend(0.0),
            n: -(q[(i + 1) % n] - q[i]).normalize().perp().extend(0.0),
        })
        .collect();
    let size = (hi - lo).max(DVec2::splat(1e-6));
    for front in [false, true] {
        let e = usize::from(front);
        let out = if front { 1.0 } else { -1.0 };
        let rough = if b.shown[e] {
            m.rough.min(0.2 * small)
        } else {
            0.0
        };
        let k = 3 + 4 * e as u64;
        // Three shares of the roughness: how deep, and its lean each way.
        let lean = DVec2::new(draw(k + 1) - 0.5, draw(k + 2) - 0.5) * 0.5 * rough;
        let sunk = 0.5 * rough * draw(k) + (lean.x.abs() + lean.y.abs()) / 2.0;
        planes.push(Plane {
            p: middle.extend(b.d[e] - out * sunk),
            n: (lean / size).extend(out).normalize(),
        });
    }
    let planes = &planes[..];
    let snapped = |i: usize| {
        let x = planes[i].n.x;
        i < n && ((b.snapped[0] && x < -0.5) || (b.snapped[1] && x > 0.5))
    };
    let end = |front: bool| n + usize::from(front);
    // Where an end stands at a point of the outline.
    let depth = |front: bool, p: DVec2| {
        let e = planes[end(front)];
        e.p.z - (p - e.p.truncate()).dot(e.n.truncate()) / e.n.z
    };

    let ring = |d: f64| q.iter().map(move |p| p.extend(d));
    let mut solid: Vec<Facet> = (0..n)
        .map(|i| {
            let (a, c) = (q[i], q[(i + 1) % n]);
            Facet {
                points: vec![
                    a.extend(b.d[0]),
                    c.extend(b.d[0]),
                    c.extend(b.d[1]),
                    a.extend(b.d[1]),
                ],
                n: planes[i].n,
                kind: if snapped(i) {
                    Kind::Broken(Some(i))
                } else {
                    Kind::Side(i)
                },
            }
        })
        .collect();
    solid.push(Facet {
        points: ring(b.d[1]).collect(),
        n: DVec3::Z,
        kind: Kind::End(true),
    });
    solid.push(Facet {
        points: ring(b.d[0]).rev().collect(),
        n: DVec3::NEG_Z,
        kind: Kind::End(false),
    });
    for front in [false, true] {
        if b.shown[usize::from(front)] && m.rough > 0.0 {
            cut(&mut solid, &planes[end(front)], Kind::End(front));
        }
    }

    // A snapped end parts along a few planes, each leaning its own way.
    let mut parted: Vec<Vec<Plane>> = Vec::new();
    for i in (0..n).filter(|&i| snapped(i)) {
        let mut by = vec![planes[i]];
        let (a, c) = (q[i], q[(i + 1) % n]);
        let e = (c - a).normalize().extend(0.0);
        let deep = b.d[1] - b.d[0];
        for g in 0..4u64 {
            let d = |k: u64| draw(0x6000 + (i as u64) * 32 + g * 8 + k);
            let lean = |k: u64| (0.35 + 0.55 * d(k)) * if (g >> k) & 1 == 0 { 1.0 } else { -1.0 };
            let at = a.lerp(c, 0.25 + 0.5 * d(2));
            let plane = Plane {
                p: at.extend(b.d[0] + deep * (0.25 + 0.5 * d(3))),
                n: (planes[i].n + e * lean(0) * 0.7 + DVec3::Z * lean(1)).normalize(),
            };
            cut(&mut solid, &plane, Kind::Broken(Some(i)));
            by.push(plane);
        }
        parted.push(by);
    }

    if ease > 0.0 {
        let worn = |k: u64| {
            let w = draw(k);
            ease * (0.55 + 1.5 * w * w)
        };
        for front in [false, true] {
            if !b.shown[usize::from(front)] {
                continue;
            }
            let into = if front { -1.0 } else { 1.0 };
            for i in (0..n).filter(|&i| !snapped(i)) {
                let (a, c) = (q[i], q[(i + 1) % n]);
                let k = 0x1000 + (i as u64) * 4 + 0x800 * u64::from(front);
                let within = (a + c) / 2.0 - planes[i].n.truncate() * worn(k);
                let plane = Plane::through(
                    [
                        a.extend(depth(front, a) + into * worn(k + 1)),
                        c.extend(depth(front, c) + into * worn(k + 2)),
                        within.extend(depth(front, within)),
                    ],
                    inside,
                );
                if let Some(p) = plane {
                    cut(&mut solid, &p, Kind::Worn([i, end(front)]));
                }
            }
        }
        // The edges into the wall, where its sides are seen: at an opening,
        // a corner, a break, and all round a stone that goes through, or
        // that a style makes round.
        for i in 0..n {
            let j = (i + n - 1) % n;
            let seen = m.form.roundness > 0.0
                || b.shown == [true; 2]
                || !matches!(b.ends[usize::from(q[i].x > middle.x)], End::Joint);
            // A break's edges are fresh.
            if !seen || snapped(i) || snapped(j) {
                continue;
            }
            let e = (planes[i].n + planes[j].n).normalize();
            let by = (1.0 + 0.5 * m.form.roundness)
                * worn(0x3000 + i as u64)
                * (1.0 - planes[i].n.dot(planes[j].n)).min(1.0);
            let plane = Plane {
                p: q[i].extend(0.0) - e * 0.7 * by,
                n: e,
            };
            cut(&mut solid, &plane, Kind::Worn([j, i]));
        }
    }

    // A corner breaks off along two planes, one shallower than the other.
    let odds = if b.torn { m.chip.max(0.6) } else { m.chip };
    let (grown, most) = if b.torn { (2.2, 0.35) } else { (1.0, 0.25) };
    for front in [false, true] {
        if !b.shown[usize::from(front)] {
            continue;
        }
        let into = if front { -1.0 } else { 1.0 };
        for i in 0..n {
            let k = 0x5000 + (i as u64) * 16 + 0x800 * u64::from(front);
            let (c, back, on) = (q[i], q[(i + n - 1) % n] - q[i], q[(i + 1) % n] - q[i]);
            let chip = m.chip_size * grown * (0.35 + 0.65 * draw(k + 1));
            let chip = chip.min(most * small);
            if draw(k) >= odds || chip < 2.0 * ease {
                continue;
            }
            for (g, share) in [[1.0, 1.0, 1.0], [1.7, 0.75, 0.6]].into_iter().enumerate() {
                let turned = draw(k + 2) < 0.5;
                let of = |j: usize| {
                    let j = if turned && j < 2 { 1 - j } else { j };
                    chip * share[j] * (0.7 + 0.6 * draw(k + 3 + (3 * g + j) as u64))
                };
                let along = |v: DVec2, by: f64| {
                    let p = c + v.normalize() * by.min(0.4 * v.length());
                    p.extend(depth(front, p))
                };
                let plane = Plane::through(
                    [
                        along(back, of(0)),
                        along(on, of(1)),
                        c.extend(depth(front, c) + into * of(2)),
                    ],
                    inside,
                );
                if let Some(p) = plane {
                    cut(&mut solid, &p, Kind::Broken(None));
                }
            }
        }
    }

    // How far round the outline each side starts, for its texture.
    let mut starts = vec![0.0; n];
    for i in 1..n {
        starts[i] = starts[i - 1] + q[i - 1].distance(q[i]);
    }
    // Its faces dip and its edges waver, only ever into the stone, by one
    // function of the place, so facets that share an edge still do.
    let half = ((hi - lo) / 2.0).max(DVec2::splat(1e-6));
    let centre = (hi + lo) / 2.0;
    let fade = (0.5 * (b.d[1] - b.d[0])).min(0.5 * m.course);
    let relief = m.relief.min(0.1 * small);
    let fine = relief > 0.0 || !parted.is_empty();
    let rugged = (0.22 * m.course).min(0.3 * small);
    let dip = |p: DVec3| -> DVec3 {
        if !fine {
            return p;
        }
        let wave = |k: u64| noise(b.seed ^ k, p / (0.45 * m.course));
        let from = (p.truncate() - centre) / half;
        let mut z = p.z;
        for front in [false, true] {
            if b.shown[usize::from(front)] {
                let far = (p.z - b.d[usize::from(front)]).abs();
                let share = (1.0 - far / fade).max(0.0);
                let way = if front { -1.0 } else { 1.0 };
                z += way * relief * share * wave(0x51 + u64::from(front));
            }
        }
        let mut out = DVec3::new(
            p.x - from.x * relief * wave(0x53),
            p.y - from.y * relief * wave(0x54),
            z,
        );
        // A snapped end is hollow and humped, fading into the stone.
        for by in &parted {
            let under = by.iter().map(|b| b.over(p)).fold(f64::MIN, f64::max);
            let share = (1.0 + under / (2.0 * rugged)).clamp(0.0, 1.0);
            // Never out through the stone's other end.
            let room = (planes[..n].iter())
                .filter(|o| o.n.dot(by[0].n) < -0.5)
                .map(|o| -o.over(p))
                .fold(f64::INFINITY, f64::min);
            let share = share * (room / (3.0 * rugged)).clamp(0.0, 1.0);
            let deep = 0.6 * wave(0x55) + 0.4 * noise(b.seed ^ 0x56, p / (0.3 * m.course));
            out -= by[0].n * rugged * share * deep;
        }
        out
    };
    let at = |p: DVec3| {
        let p = dip(p);
        place(p.truncate(), p.z)
    };
    // The planes that part its facets: the wall's bends, and a grid fine
    // enough for its relief. Facets that share an edge are cut alike.
    let mut on: Vec<(DVec3, f64)> = bends.iter().map(|s| (DVec3::X, *s)).collect();
    if fine {
        let (low, high) = (lo.extend(b.d[0]), hi.extend(b.d[1]));
        // A break is rougher than a dressed face.
        let steps = if parted.is_empty() {
            [0.27, 0.27, 0.5]
        } else {
            [0.18; 3]
        };
        for (axis, step) in DVec3::AXES.into_iter().zip(steps) {
            let step = step * m.course;
            let (a, z) = (low.dot(axis), high.dot(axis));
            let n = ((z - a) / step).round().clamp(1.0, 64.0) as usize;
            on.extend((1..n).map(|k| (axis, a + (z - a) * k as f64 / n as f64)));
        }
    }
    for f in &solid {
        if let Kind::End(front) = f.kind
            && !b.shown[usize::from(front)]
        {
            continue;
        }
        let side = match f.kind {
            Kind::Side(i) => Some(i),
            Kind::Broken(side) => side,
            Kind::Worn([i, j]) if j < n => Some(i),
            _ => None,
        };
        let tex = |p: DVec3| {
            uv + level.rotate(match side {
                Some(i) => {
                    let e = (q[(i + 1) % n] - q[i]).normalize();
                    if e.y.abs() > e.x.abs() {
                        // Up its end the beds stay level, as on its face.
                        DVec2::new(p.z, p.y)
                    } else {
                        DVec2::new(starts[i] + (p.truncate() - q[i]).dot(e), p.z)
                    }
                }
                None => p.truncate(),
            })
        };
        let mesh = if matches!(f.kind, Kind::Broken(_)) {
            &mut *bare
        } else {
            &mut *whole
        };
        let mut parts = vec![f.points.clone()];
        for &(axis, d) in &on {
            let under = Plane {
                p: axis * d,
                n: axis,
            };
            let over = Plane { n: -axis, ..under };
            parts = parts
                .into_iter()
                .flat_map(|q| {
                    let side = |s: f64| q.iter().any(|p| s * under.over(*p) > SAME);
                    if side(1.0) && side(-1.0) {
                        vec![behind(&q, &under).0, behind(&q, &over).0]
                    } else {
                        vec![q]
                    }
                })
                .collect();
        }
        for part in parts.iter().filter(|p| p.len() >= 3) {
            let mid = part.iter().sum::<DVec3>() / part.len() as f64;
            let flat = bent(f.n, mid, mid, &at);
            let v: Vec<u32> = part
                .iter()
                .map(|&p| {
                    let nn = match f.kind {
                        Kind::Worn(of) => of
                            .iter()
                            .rev()
                            .find(|&&k| planes[k].over(p).abs() < 10.0 * SAME)
                            .map_or(flat, |&k| bent(planes[k].n, p, mid, &at)),
                        // A break is faceted.
                        Kind::Broken(_) => flat,
                        _ => bent(f.n, p, mid, &at),
                    };
                    vertex(mesh, at(p), nn, tex(p))
                })
                .collect();
            for k in 1..v.len() - 1 {
                mesh.indices.extend([v[0], v[k], v[k + 1]]);
            }
        }
    }
}

/// The normal `n` of the wall's own space at `p`, on the bent wall: on the
/// side of `p` that `towards` lies.
fn bent(n: DVec3, p: DVec3, towards: DVec3, at: &dyn Fn(DVec3) -> DVec3) -> DVec3 {
    const STEP: f64 = 1e-5;
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let here = at(p);
    // Along `t` the way that stays on this side of a bend.
    let along = |t: DVec3| {
        let sign = if t.x * (towards.x - p.x) < 0.0 {
            -1.0
        } else {
            1.0
        };
        (at(p + t * STEP * sign) - here) * sign
    };
    along(u).cross(along(v)).normalize_or_zero()
}

/// Smooth noise, 0 to 1, over cells one across.
pub(super) fn noise(seed: u64, p: DVec3) -> f64 {
    let cell = p.floor();
    let t = p - cell;
    let t = t * t * (DVec3::splat(3.0) - 2.0 * t);
    let [x, y, z] = cell.to_array().map(|v| v as i64 as u64);
    let corner = |i: u64, j: u64, k: u64| {
        let h = mix64(seed ^ x.wrapping_add(i).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let h = mix64(h ^ y.wrapping_add(j));
        unit(mix64(h ^ z.wrapping_add(k)))
    };
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let row = |j, k| mix(corner(0, j, k), corner(1, j, k), t.x);
    let side = |k| mix(row(0, k), row(1, k), t.y);
    mix(side(0), side(1), t.z)
}
