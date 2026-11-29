//! Roofs on a face, every kind but flat and shed over the weighted
//! straight skeleton of the face's eaves ([`crate::generators::skeleton`]),
//! so a roof covers any simple footprint, convex or not: each edge's slope
//! rises from it at the roof's pitch until it meets its neighbours. A
//! gable end is an edge that does not move (a vertical face); a mansard
//! or gambrel stops the skeleton at its break and roofs what is left at a
//! second pitch.
//!
//! Gable ends are the edges whose two corners both turn convex and that
//! are shorter than both their neighbours: an oblong's short sides, the
//! end of each wing of an L, a T or a U. A footprint with no such edge
//! (a square) takes slopes on every side.

use glam::{DVec2, DVec3};
use og_core::math::double;

use super::RoofKind;
use super::face::{self, EPS, Face, Uv};
use crate::generators::skeleton::{self, Skeleton};

/// The tag of a roof's children's ids.
const TAG: u64 = 4;

/// What a roof's face is.
pub(crate) enum Role {
    Slope,
    Gable,
    Eave,
}

/// A roof's numbers: its pitch, a mansard's or gambrel's upper pitch and
/// the height of its break, and how far its eaves stand out.
pub(crate) struct Pitch {
    /// Degrees from level.
    pub angle: f64,
    /// Degrees from level above the break (0: flat).
    pub upper: f64,
    /// Metres from the eaves' line up to the break.
    pub rise: f64,
    pub overhang: f64,
}

/// The roof on `f` (a face facing up or out); `base` is the lot's height,
/// from which a gable's texture reads its height.
pub(crate) fn roof(
    f: &Face,
    kind: RoofKind,
    p: &Pitch,
    base: f64,
) -> Result<Vec<(Role, Face)>, String> {
    if kind == RoofKind::Flat {
        return Ok(vec![(
            Role::Slope,
            f.with_poly(f.poly.clone(), f.child(TAG, 0)),
        )]);
    }
    if !(p.angle > 0.0 && p.angle < 90.0) {
        return Err(format!(
            "a roof's angle is above 0 and under 90 degrees, not {}",
            p.angle
        ));
    }
    if !(p.overhang >= 0.0 && p.overhang.is_finite()) {
        return Err(format!(
            "a roof's overhang is 0 or more, not {}",
            p.overhang
        ));
    }
    let two = matches!(kind, RoofKind::Mansard | RoofKind::Gambrel);
    if two {
        if !(p.upper >= 0.0 && p.upper < 90.0) {
            return Err(format!(
                "a roof's upper angle is 0 or more and under 90 degrees, not {}",
                p.upper
            ));
        }
        if !(p.rise > 0.0 && p.rise.is_finite()) {
            return Err(format!(
                "a roof's rise to its break is above 0, not {}",
                p.rise
            ));
        }
    }
    let pitch = double::tan(double::to_radians(p.angle));
    let ov = p.overhang;
    let o = &f.poly;
    let r = if ov > 0.0 {
        face::offset(o, -ov).ok_or("the overhang turns the roof inside out")?
    } else {
        o.clone()
    };
    let mut out = Vec::new();
    if kind == RoofKind::Shed {
        shed(f, &r, pitch, base, &mut out);
        eaves(f, ov, 0, &mut out);
    } else {
        let ends = if matches!(kind, RoofKind::Gable | RoofKind::Gambrel) {
            gable_ends(o)
        } else {
            vec![false; o.len()]
        };
        let speed: Vec<f64> = ends.iter().map(|&g| if g { 0.0 } else { 1.0 }).collect();
        // Time on the eaves' skeleton: the wall's line at `ov`, so height
        // is (t - ov) · pitch and the break stands at rise above the wall.
        let stop = two.then_some(ov + p.rise / pitch);
        let sk = skeleton::skeleton(&r, &speed, stop)?;
        let lift = move |t: f64| (t - ov) * pitch;
        faces(f, &sk, &r, &ends, ov, &lift, base, &mut out);
        eaves(f, ov, 0, &mut out);
        if two {
            let upper = double::tan(double::to_radians(p.upper));
            for rem in &sk.remnants {
                upper_roof(f, rem, &r, &ends, ov, p.rise, upper, base, &mut out)?;
            }
        }
    }
    Ok(out)
}

/// The undersides of the slopes made from `from` on, where they overhang.
fn eaves(f: &Face, ov: f64, from: usize, out: &mut Vec<(Role, Face)>) {
    if ov <= 0.0 {
        return;
    }
    let slopes: Vec<Face> = out[from..]
        .iter()
        .filter(|(r, _)| matches!(r, Role::Slope))
        .map(|(_, s)| s.clone())
        .collect();
    for s in slopes {
        let id = f.child(TAG, out.len() as u64);
        out.push((Role::Eave, s.flipped(id)));
    }
}

/// The edges that take gables.
fn gable_ends(poly: &[DVec2]) -> Vec<bool> {
    let n = poly.len();
    let len = |i: usize| poly[i % n].distance(poly[(i + 1) % n]);
    let convex = |i: usize| {
        let (a, b, c) = (poly[(i + n - 1) % n], poly[i % n], poly[(i + 1) % n]);
        (b - a).perp_dot(c - b) > EPS
    };
    (0..n)
        .map(|i| {
            convex(i) && convex(i + 1) && len(i) < len(i + n - 1) - EPS && len(i) < len(i + 1) - EPS
        })
        .collect()
}

/// A planar face through `points` (counter-clockwise seen from where it
/// faces), its x along `x`; `None` when fewer than three distinct points
/// are left.
fn planar(points: &[DVec3], x: DVec3, uv: Uv, id: u64, detail: u32) -> Option<Face> {
    let mut pts: Vec<DVec3> = Vec::with_capacity(points.len());
    for &p in points {
        if pts.last().is_none_or(|q| q.distance(p) > EPS) {
            pts.push(p);
        }
    }
    while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= EPS {
        pts.pop();
    }
    if pts.len() < 3 {
        return None;
    }
    // Newell's normal: the sum of the edges' cross products.
    let n = (0..pts.len())
        .map(|i| pts[i].cross(pts[(i + 1) % pts.len()]))
        .fold(DVec3::ZERO, |a, b| a + b)
        .normalize_or_zero();
    if n == DVec3::ZERO {
        return None;
    }
    let x = (x - n * x.dot(n)).normalize();
    let y = n.cross(x);
    let o = pts[0];
    let poly = pts
        .iter()
        .map(|p| DVec2::new((*p - o).dot(x), (*p - o).dot(y)))
        .collect();
    Some(Face::new(o, x, y, poly, uv, id, detail))
}

/// The perimeter's length to each corner, from the first.
fn perimeter(poly: &[DVec2]) -> Vec<f64> {
    let mut u = 0.0;
    (0..poly.len())
        .map(|i| {
            let at = u;
            u += poly[i].distance(poly[(i + 1) % poly.len()]);
            at
        })
        .collect()
}

/// A wall's mapping for a vertical face whose own x runs along edge `e`
/// from `a` (the edge's start on the wall, at perimeter distance `u`):
/// the perimeter along, height above the lot up.
fn wall_uv(f: &Face, origin: DVec3, a: DVec2, e: DVec2, u: f64, base: f64) -> Uv {
    if f.n.y > 1.0 - 1e-9 {
        Uv::wall(u + (origin - f.world(a)).dot(f.along(e)), origin.y - base)
    } else {
        f.uv.turned(a, e, -e.perp())
    }
}

/// A gable end's face in the wall's plane: the skeleton's vertical face
/// over the eaves' edge, moved in by the overhang and cut off below the
/// wall's top.
#[allow(clippy::too_many_arguments)]
fn gable(
    f: &Face,
    pts: &[(DVec2, f64)],
    o: &[DVec2],
    edge: usize,
    ov: f64,
    lift: &dyn Fn(f64) -> f64,
    base: f64,
    detail: u32,
    id: u64,
) -> Option<Face> {
    let a = o[edge];
    let (e, inward) = face::edge(o, edge);
    // In the wall's plane: along the edge from its start, and height.
    let flat: Vec<DVec2> = pts
        .iter()
        .map(|&(q, t)| DVec2::new((q + inward * ov - a).dot(e), lift(t)))
        .collect();
    let cut = face::simplify(&face::clip(&flat, -DVec2::Y, 0.0));
    if cut.len() < 3 {
        return None;
    }
    let world: Vec<DVec3> = cut
        .iter()
        .map(|s| f.world(a + e * s.x) + f.n * s.y)
        .collect();
    let u = perimeter(o)[edge];
    let uv = wall_uv(f, world[0], a, e, u, base);
    planar(&world, f.along(e), uv, id, detail)
}

/// The skeleton's faces as slopes and gables.
#[allow(clippy::too_many_arguments)]
fn faces(
    f: &Face,
    sk: &Skeleton,
    r: &[DVec2],
    ends: &[bool],
    ov: f64,
    lift: &dyn Fn(f64) -> f64,
    base: f64,
    out: &mut Vec<(Role, Face)>,
) {
    let u = perimeter(r);
    for sf in &sk.faces {
        let id = f.child(TAG, out.len() as u64);
        if ends[sf.edge] {
            if let Some(g) = gable(
                f, &sf.points, &f.poly, sf.edge, ov, lift, base, f.detail, id,
            ) {
                out.push((Role::Gable, g));
            }
            continue;
        }
        let pts: Vec<DVec3> = sf
            .points
            .iter()
            .map(|&(q, t)| f.world(q) + f.n * lift(t))
            .collect();
        let (e, _) = face::edge(r, sf.edge);
        if let Some(slope) = planar(&pts, f.along(e), Uv::wall(u[sf.edge], 0.0), id, f.detail) {
            out.push((Role::Slope, slope));
        }
    }
}

/// A mansard's or gambrel's roof above its break: the wavefront left at
/// the break, roofed at the upper pitch (flat at 0), its gable ends kept.
#[allow(clippy::too_many_arguments)]
fn upper_roof(
    f: &Face,
    rem: &skeleton::Remnant,
    r: &[DVec2],
    ends: &[bool],
    ov: f64,
    rise: f64,
    upper: f64,
    base: f64,
    out: &mut Vec<(Role, Face)>,
) -> Result<(), String> {
    let poly = &rem.points;
    if face::area2(poly) <= EPS {
        return Ok(());
    }
    if upper == 0.0 {
        let id = f.child(TAG, out.len() as u64);
        let top = Face::new(
            f.world(DVec2::ZERO) + f.n * rise,
            f.x,
            f.y,
            poly.clone(),
            f.uv,
            id,
            f.detail,
        );
        out.push((Role::Slope, top));
        return Ok(());
    }
    let speed: Vec<f64> = rem
        .edges
        .iter()
        .map(|&e| if ends[e] { 0.0 } else { 1.0 })
        .collect();
    let sk = skeleton::skeleton(poly, &speed, None)?;
    let lift = move |t: f64| rise + t * upper;
    let u = perimeter(r);
    for sf in &sk.faces {
        let edge = rem.edges[sf.edge];
        let id = f.child(TAG, out.len() as u64);
        if ends[edge] {
            if let Some(g) = gable(f, &sf.points, &f.poly, edge, ov, &lift, base, f.detail, id) {
                out.push((Role::Gable, g));
            }
            continue;
        }
        let pts: Vec<DVec3> = sf
            .points
            .iter()
            .map(|&(q, t)| f.world(q) + f.n * lift(t))
            .collect();
        let (e, _) = face::edge(r, edge);
        if let Some(slope) = planar(&pts, f.along(e), Uv::wall(u[edge], 0.0), id, f.detail) {
            out.push((Role::Slope, slope));
        }
    }
    Ok(())
}

/// One slope rising from the front edge (the face's first) to the back,
/// and a wall under it on every other edge.
fn shed(f: &Face, r: &[DVec2], pitch: f64, base: f64, out: &mut Vec<(Role, Face)>) {
    let o = &f.poly;
    let (e0, in0) = face::edge(o, 0);
    let h = |q: DVec2| (q - o[0]).dot(in0) * pitch;
    let pts: Vec<DVec3> = r.iter().map(|&q| f.world(q) + f.n * h(q)).collect();
    let id = f.child(TAG, 0);
    let u = perimeter(r);
    if let Some(slope) = planar(&pts, f.along(e0), Uv::wall(u[0], 0.0), id, f.detail) {
        out.push((Role::Slope, slope));
    }
    let uo = perimeter(o);
    for i in 1..o.len() {
        let (a, b) = (o[i], o[(i + 1) % o.len()]);
        let (e, _) = face::edge(o, i);
        let mut wall = vec![f.world(a), f.world(b)];
        for q in [b, a] {
            if h(q) > EPS {
                wall.push(f.world(q) + f.n * h(q));
            }
        }
        let uv = wall_uv(f, wall[0], a, e, uo[i], base);
        let id = f.child(TAG, out.len() as u64);
        if let Some(g) = planar(&wall, f.along(e), uv, id, f.detail) {
            out.push((Role::Gable, g));
        }
    }
}
