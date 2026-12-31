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
use og_core::form::Form;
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
    /// A slope's underside where it overhangs the walls (a soffit).
    Eave,
    /// The boards along the roof's free edges: fascia at the eaves, barge
    /// boards up the verges.
    Fascia,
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
    /// Metres of the roof's build-up: its soffits hang this far under the
    /// slopes, its fascia and barge boards are this deep (0: none).
    pub thickness: f64,
    /// How steep the slopes are outside the walls, of their pitch: 1 as
    /// inside, less an eave that sweeps out.
    pub flare: f64,
}

impl Pitch {
    /// As a style of `form` draws it: the eaves sweep further out and flatter,
    /// over deeper boards. Life's own at [`Form::LIFE`].
    pub fn swept(&self, form: Form) -> Pitch {
        Pitch {
            overhang: self.overhang + form.push(0.0, 1.8),
            thickness: self.thickness + form.push(0.0, 0.35),
            flare: (self.flare * form.push(1.0, -1.0)).max(0.1),
            ..*self
        }
    }

    /// The fascia's bottom at the overhang's edge, over walls up to `top`.
    pub fn soffit(&self, top: f64) -> f64 {
        top - self.thickness
            - self.overhang * double::tan(double::to_radians(self.angle)) * self.flare
    }
}

/// Whether both `ends` of a wall lie on one of `lines` ([`roof`]).
pub(crate) fn on_line(lines: &[(DVec2, f64)], ends: [DVec2; 2]) -> bool {
    let on = |(m, c): &(DVec2, f64)| ends.iter().all(|p| (p.dot(*m) - c).abs() < 1e-4);
    lines.iter().any(on)
}

/// What of `s` lies on this side of each of `lines` on `f`'s plane.
fn held(f: &Face, s: Face, lines: &[(DVec2, f64)]) -> Option<Face> {
    let mut poly = s.poly.clone();
    for &(m, c) in lines {
        let m = f.along(m);
        let g = DVec2::new(m.dot(s.x), m.dot(s.y));
        // A hair over, so what stands on the line is left as it is.
        let c = c + 1e-6 - m.dot(s.origin - f.origin);
        if g.length() < 1e-9 {
            if c < 0.0 {
                return None;
            }
        } else if poly.iter().any(|p| p.dot(g) > c) {
            poly = face::simplify(&face::clip(&poly, g, c - 1e-6));
        }
    }
    (poly.len() >= 3 && face::area2(&poly) > EPS).then_some(Face { poly, ..s })
}

/// The roof on `f` (a face facing up or out); `base` is the lot's height,
/// from which a gable's texture reads its height. It ends at `lines`, each
/// the way over it on `f`'s plane and how far along that it lies: where the
/// next house stands.
pub(crate) fn roof(
    f: &Face,
    kind: RoofKind,
    p: &Pitch,
    base: f64,
    lines: &[(DVec2, f64)],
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
        let flare = p.flare;
        let lift = move |t: f64| (t - ov) * pitch * if t < ov { flare } else { 1.0 };
        faces(f, &sk, &r, &ends, ov, &lift, &mut out);
        if two {
            let upper = double::tan(double::to_radians(p.upper));
            for rem in &sk.remnants {
                upper_roof(f, rem, &r, &ends, p.rise, upper, &mut out)?;
            }
        }
        let slopes: Vec<Vec<DVec3>> = (out.iter())
            .map(|(_, s)| s.poly.iter().map(|q| s.world(*q)).collect())
            .collect();
        for edge in (0..o.len()).filter(|e| ends[*e]) {
            let id = f.child(TAG, out.len() as u64);
            if let Some(g) = gable(f, &slopes, edge, base, id) {
                out.push((Role::Gable, g));
            }
        }
    }
    if !(p.thickness >= 0.0 && p.thickness.is_finite()) {
        return Err(format!(
            "a roof's thickness is 0 or more, not {}",
            p.thickness
        ));
    }
    if !lines.is_empty() {
        out = (out.into_iter())
            .filter_map(|(role, s)| Some((role, held(f, s, lines)?)))
            .collect();
    }
    trim(f, p.thickness, lines, &mut out);
    Ok(out)
}

/// The points of `pts` ordered so their Newell normal points along `want`.
fn facing(mut pts: Vec<DVec3>, want: DVec3) -> Vec<DVec3> {
    let n = (0..pts.len())
        .map(|i| pts[i].cross(pts[(i + 1) % pts.len()]))
        .fold(DVec3::ZERO, |a, b| a + b);
    if n.dot(want) < 0.0 {
        pts.reverse();
    }
    pts
}

/// The slopes' undersides where they stand out past the face (each slope's
/// plan less the face, `thickness` under the slope), and a board
/// `thickness` deep under every edge of a slope no other slope shares (the
/// eaves and the verges); along one of `lines` only past the walls, which
/// reach up to the slope there.
fn trim(f: &Face, thickness: f64, lines: &[(DVec2, f64)], out: &mut Vec<(Role, Face)>) {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::core::overlay_rule::OverlayRule;
    use i_overlay::float::single::SingleFloatOverlay;
    let slopes: Vec<Vec<DVec3>> = out
        .iter()
        .filter(|(r, _)| matches!(r, Role::Slope))
        .map(|(_, s)| s.poly.iter().map(|q| s.world(*q)).collect())
        .collect();
    let plan = |p: DVec3| DVec2::new((p - f.origin).dot(f.x), (p - f.origin).dot(f.y));
    let wall: Vec<Vec<Vec<[f64; 2]>>> = vec![vec![f.poly.iter().map(|q| [q.x, q.y]).collect()]];
    let key = |p: DVec3| (p * 1e5).round().as_i64vec3().to_array();
    let mut edges: std::collections::BTreeMap<([i64; 3], [i64; 3]), usize> = Default::default();
    for s in &slopes {
        for i in 0..s.len() {
            let (a, b) = (key(s[i]), key(s[(i + 1) % s.len()]));
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let down = -f.n * thickness;
    for s in &slopes {
        let n_s = (0..s.len())
            .map(|i| s[i].cross(s[(i + 1) % s.len()]))
            .fold(DVec3::ZERO, |a, b| a + b)
            .normalize_or_zero();
        if n_s.dot(f.n).abs() < 1e-9 {
            continue;
        }
        // The slope's height over a point of the face's plane.
        let on = |q: DVec2| {
            let w = f.world(q);
            w + f.n * (n_s.dot(s[0] - w) / n_s.dot(f.n)) + down
        };
        let shape: Vec<Vec<Vec<[f64; 2]>>> =
            vec![vec![s.iter().map(|p| plan(*p).to_array()).collect()]];
        for piece in shape.overlay(&wall, OverlayRule::Difference, FillRule::NonZero) {
            let Some(outer) = piece.first() else { continue };
            let pts: Vec<DVec3> = outer.iter().map(|q| on(DVec2::new(q[0], q[1]))).collect();
            let pts = facing(pts, -n_s);
            let id = f.child(TAG, out.len() as u64);
            if let Some(e) = planar(&pts, f.x, f.uv, id, f.detail) {
                out.push((Role::Eave, e));
            }
        }
        if thickness <= 0.0 {
            continue;
        }
        let mid = s.iter().copied().sum::<DVec3>() / s.len() as f64;
        for i in 0..s.len() {
            let (a, b) = (s[i], s[(i + 1) % s.len()]);
            let (ka, kb) = (key(a), key(b));
            if edges[&(ka.min(kb), ka.max(kb))] > 1 || a.distance(b) <= EPS {
                continue;
            }
            let mut m = (b - a).cross(f.n).normalize_or_zero();
            if m.dot((a + b) / 2.0 - mid) < 0.0 {
                m = -m;
            }
            for [a, b] in
                past_walls(&f.poly, lines, [plan(a), plan(b)]).map(|t| t.map(|t| a.lerp(b, t)))
            {
                let pts = facing(vec![a, b, b + down, a + down], m);
                let id = f.child(TAG, out.len() as u64);
                if let Some(board) =
                    planar(&pts, (b - a).normalize(), Uv::wall(0.0, 0.0), id, f.detail)
                {
                    out.push((Role::Fascia, board));
                }
            }
        }
    }
}

/// The stretches of a roof's edge `ends` that want a board, as shares of it:
/// all of it, or on one of `lines` what no wall of `walls` stands under.
fn past_walls(
    walls: &[DVec2],
    lines: &[(DVec2, f64)],
    ends: [DVec2; 2],
) -> impl Iterator<Item = [f64; 2]> {
    let [a, b] = ends;
    let n = walls.len();
    let under = (0..n).map(|i| [walls[i], walls[(i + 1) % n]]).find(|w| {
        lines
            .iter()
            .any(|l| on_line(&[*l], *w) && on_line(&[*l], ends))
    });
    let (from, to) = under.map_or((1.0, 1.0), |w| {
        let along = |p: DVec2| ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0);
        let [s, t] = w.map(along);
        (s.min(t), s.max(t))
    });
    [[0.0, from], [to, 1.0]]
        .into_iter()
        .filter(move |[s, t]| (t - s) * a.distance(b) > EPS)
}

/// The roof as a style of `form` draws it over the walls life's stands on:
/// its eaves sweep out, its covering is a thick mat with a rounded lip, its
/// ridges and hips wear a roll, its boards are deep. It rises no higher than
/// its covering's thickness over life's, and keeps clear of what is under it.
pub(crate) fn heavy(
    f: &Face,
    kind: RoofKind,
    p: &Pitch,
    base: f64,
    form: Form,
    lines: &[(DVec2, f64)],
) -> Result<Vec<(Role, Face)>, String> {
    if kind == RoofKind::Flat {
        return roof(f, kind, p, base, lines);
    }
    let mut out = roof(f, kind, &p.swept(form), base, lines)?;
    let mat = form.push(0.05, 0.55);
    let lip = mat * (0.3 + form.roundness);
    let roll = form.push(0.08, 0.6);
    let lifted = f.n * mat;
    let slopes: Vec<Vec<DVec3>> = (out.iter())
        .filter(|(r, _)| matches!(r, Role::Slope))
        .map(|(_, s)| s.poly.iter().map(|q| s.world(*q)).collect())
        .collect();
    for (_, s) in out.iter_mut().filter(|(r, _)| matches!(r, Role::Slope)) {
        s.origin += lifted;
    }
    // Every edge with the slopes it is of: one along the eaves and verges,
    // two along a fold.
    let key = |p: DVec3| (p * 1e5).round().as_i64vec3().to_array();
    let mut edges: std::collections::BTreeMap<_, Vec<(usize, DVec3, DVec3)>> = Default::default();
    for (i, s) in slopes.iter().enumerate() {
        for j in 0..s.len() {
            let (a, b) = (s[j], s[(j + 1) % s.len()]);
            let (ka, kb) = (key(a), key(b));
            if a.distance(b) > EPS {
                (edges.entry((ka.min(kb), ka.max(kb))).or_default()).push((i, a, b));
            }
        }
    }
    let middle = |i: usize| slopes[i].iter().copied().sum::<DVec3>() / slopes[i].len() as f64;
    let out_of = |&(i, a, b): &(usize, DVec3, DVec3)| {
        let m = (b - a).cross(f.n).normalize_or_zero();
        m * m.dot((a + b) / 2.0 - middle(i)).signum()
    };
    let plan = |p: DVec3| DVec2::new((p - f.origin).dot(f.x), (p - f.origin).dot(f.y));
    // Where the lip stands out at a corner: both its edges' ways, and how far
    // over each: not at all where the next house begins.
    let mut ways: std::collections::BTreeMap<[i64; 3], Vec<(DVec3, f64)>> = Default::default();
    for e in edges.values().filter(|e| e.len() == 1) {
        let (_, a, b) = e[0];
        let over = f64::from(!on_line(lines, [plan(a), plan(b)]));
        for p in [a, b] {
            ways.entry(key(p)).or_default().push((out_of(&e[0]), over));
        }
    }
    let free = |p: DVec3| match ways[&key(p)][..] {
        [(a, 1.0), (b, 1.0)] => (a + b) / (1.0 + a.dot(b)).max(0.3),
        [(a, s), (b, t)] => {
            let d = a.dot(b);
            let square = 1.0 - d * d;
            if square < 0.05 {
                return a * s.min(t);
            }
            (a * (s - t * d) + b * (t - s * d)) / square
        }
        ref all => all[0].0 * all[0].1,
    };
    // As far as the lip may stand out that way: another line may be near.
    let way = |p: DVec3| {
        let w = free(p);
        (lines.iter()).fold(w, |w, (m, c)| {
            let to = lip * f.along(*m).dot(w);
            let left = (c - plan(p).dot(*m)).max(0.0);
            if to > left + 1e-6 { w * (left / to) } else { w }
        })
    };
    let mut strip = |a: [DVec3; 2], b: [DVec3; 2], want: DVec3| {
        let ways = [a, b].map(|[p, q]| (q - p).try_normalize());
        let Some(x) = ways[0].or(ways[1]) else { return };
        for tri in [[a[0], a[1], b[1]], [a[0], b[1], b[0]]] {
            let id = f.child(TAG, out.len() as u64);
            let pts = facing(tri.to_vec(), want);
            if let Some(t) = planar(&pts, x, Uv::wall(0.0, 0.0), id, f.detail) {
                out.push((Role::Slope, t));
            }
        }
    };
    for e in edges.values() {
        match e[..] {
            [ref own @ (_, a, b)] => {
                let m = out_of(own);
                let at = |up: f64, over: f64| [a, b].map(|p| p + f.n * up + way(p) * over);
                strip(at(mat, 0.0), at(0.45 * mat, lip), m + f.n);
                strip(at(0.45 * mat, lip), at(0.0, lip), m);
                if !on_line(lines, [plan(a), plan(b)]) {
                    strip(at(0.0, lip), at(0.0, 0.0), -f.n);
                    continue;
                }
                // Along a line it has no depth: only its ends, which stop there.
                for p in [a, b].into_iter().filter(|p| way(*p) != DVec3::ZERO) {
                    let at = |up: f64, over: f64| p + f.n * up + way(p) * over;
                    strip(
                        [at(mat, 0.0), at(0.45 * mat, lip)],
                        [at(0.0, 0.0), at(0.0, lip)],
                        m,
                    );
                }
            }
            [(i, a, b), (j, ..)] => {
                let e = (b - a).normalize();
                let down = |i: usize| {
                    let d = middle(i) - a;
                    (d - e * d.dot(e)).normalize_or_zero()
                };
                let (di, dj) = (down(i), down(j));
                let up = -(di + dj).normalize_or_zero();
                // A fold that stands out, not a valley or a sweep.
                if up.dot(f.n) <= 0.0 || di.dot(dj) < -0.97 {
                    continue;
                }
                // Along the fold, as far as the lines let it.
                let at = |d: DVec3, on: f64, over: f64| {
                    let [p, q] = [a, b].map(|p| p + lifted + d * (roll * on) + up * (roll * over));
                    let (mut s, mut t) = (0.0f64, 1.0f64);
                    for (m, c) in lines {
                        let [u, v] = [p, q].map(|p| plan(p).dot(*m) - c);
                        if u > 0.0 && v < u {
                            s = s.max((u / (u - v)).min(1.0));
                        } else if v > 0.0 && u < v {
                            t = t.min((u / (u - v)).max(0.0));
                        }
                    }
                    if (s, t) == (0.0, 1.0) {
                        [p, q]
                    } else {
                        [p.lerp(q, s), p.lerp(q, t.max(s))]
                    }
                };
                strip(at(di, 1.0, 0.0), at(di, 0.6, 0.45), di + up);
                strip(at(di, 0.6, 0.45), at(dj, 0.6, 0.45), up);
                strip(at(dj, 0.6, 0.45), at(dj, 1.0, 0.0), dj + up);
                for (k, want) in [(0, -e), (1, e)] {
                    let end = |d, on, over| at(d, on, over)[k];
                    let (foot, head) = (
                        [end(di, 1.0, 0.0), end(dj, 1.0, 0.0)],
                        [end(di, 0.6, 0.45), end(dj, 0.6, 0.45)],
                    );
                    strip(foot, head, want);
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// The edges of `poly` whose walls stand under an eave: a slope's foot, not
/// a gable's verge (a flat roof's all, under its edge).
pub(crate) fn eaved(poly: &[DVec2], kind: RoofKind) -> Vec<bool> {
    match kind {
        RoofKind::Gable | RoofKind::Gambrel => gable_ends(poly).iter().map(|g| !g).collect(),
        RoofKind::Shed => (0..poly.len()).map(|i| i == 0).collect(),
        RoofKind::Flat | RoofKind::Hip | RoofKind::Mansard => vec![true; poly.len()],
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

/// Whether the slopes of `lift` change pitch over the wall, `ov` in from the
/// eaves.
fn bends(ov: f64, lift: &dyn Fn(f64) -> f64) -> bool {
    ov > 0.0 && (lift(2.0 * ov) + lift(0.0)).abs() > EPS
}

/// The face of the gable end over wall `edge`, up to the roof: where `slopes`
/// cross the wall's plane, whatever way the walls beside it run.
fn gable(f: &Face, slopes: &[Vec<DVec3>], edge: usize, base: f64, id: u64) -> Option<Face> {
    /// Metres in from the wall's face the roof is read, so that a verge right
    /// over the wall counts.
    const IN: f64 = 1e-6;
    let (o, a) = (&f.poly, f.poly[edge]);
    let (e, inward) = face::edge(o, edge);
    let len = a.distance(o[(edge + 1) % o.len()]);
    // The roof over the wall: along it from its start, and height.
    let mut over: Vec<DVec2> = Vec::new();
    for s in slopes {
        let at: Vec<(f64, DVec2)> = (s.iter())
            .map(|p| {
                let w = *p - f.origin;
                let q = DVec2::new(w.dot(f.x), w.dot(f.y)) - a;
                (q.dot(inward) - IN, DVec2::new(q.dot(e), w.dot(f.n)))
            })
            .collect();
        for (i, &(d, p)) in at.iter().enumerate() {
            let (c, q) = at[(i + 1) % at.len()];
            if (d < 0.0) != (c < 0.0) {
                over.push(p.lerp(q, d / (d - c)));
            }
        }
    }
    over.retain(|p| (-EPS..=len + EPS).contains(&p.x) && p.y > 1e-4);
    over.sort_by(|p, q| q.x.total_cmp(&p.x));
    over.dedup_by(|p, q| p.distance(*q) < 1e-4);
    let mut face = vec![DVec2::ZERO, DVec2::X * len];
    face.extend(over);
    let face = face::simplify(&face);
    if face.len() < 3 {
        return None;
    }
    let world: Vec<DVec3> = (face.iter())
        .map(|s| f.world(a + e * s.x) + f.n * s.y)
        .collect();
    let uv = wall_uv(f, world[0], a, e, perimeter(o)[edge], base);
    planar(&world, f.along(e), uv, id, f.detail)
}

/// The skeleton's faces as slopes; those of the gable `ends` are left out.
fn faces(
    f: &Face,
    sk: &Skeleton,
    r: &[DVec2],
    ends: &[bool],
    ov: f64,
    lift: &dyn Fn(f64) -> f64,
    out: &mut Vec<(Role, Face)>,
) {
    let u = perimeter(r);
    for sf in sk.faces.iter().filter(|sf| !ends[sf.edge]) {
        let pts: Vec<DVec3> = sf
            .points
            .iter()
            .map(|&(q, t)| f.world(q) + f.n * lift(t))
            .collect();
        let (e, inward) = face::edge(r, sf.edge);
        // An eave that sweeps out bends over the wall: two slopes, each flat.
        let parts = if bends(ov, lift) {
            let a = r[sf.edge];
            let flat: Vec<DVec2> = (sf.points.iter())
                .map(|&(q, t)| DVec2::new((q - a).dot(e), t))
                .collect();
            [(DVec2::Y, ov), (-DVec2::Y, -ov)]
                .map(|(g, c)| {
                    (face::clip(&flat, g, c).iter())
                        .map(|s| f.world(a + e * s.x + inward * s.y) + f.n * lift(s.y))
                        .collect()
                })
                .to_vec()
        } else {
            vec![pts]
        };
        for pts in parts {
            let id = f.child(TAG, out.len() as u64);
            if let Some(slope) = planar(&pts, f.along(e), Uv::wall(u[sf.edge], 0.0), id, f.detail) {
                out.push((Role::Slope, slope));
            }
        }
    }
}

/// A mansard's or gambrel's roof above its break: the wavefront left at
/// the break, roofed at the upper pitch (flat at 0), its gable ends open.
fn upper_roof(
    f: &Face,
    rem: &skeleton::Remnant,
    r: &[DVec2],
    ends: &[bool],
    rise: f64,
    upper: f64,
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
        if ends[edge] {
            continue;
        }
        let id = f.child(TAG, out.len() as u64);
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
