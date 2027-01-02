//! Stones cut and set where a wall's courses do not go: a floor's flags, a
//! ceiling's slabs, the webs and ribs of a vault, pillars, and what is made of
//! stone and iron and stands about. Each is drawn as the faces one sees, its
//! edges eased, over the mortar it is set in.
use super::*;
use og_core::hash::splitmix64;
use og_core::math::double::{cos, sin};
use og_shape::generators::lathe::{Lathe, lathe};
use std::f64::consts::{FRAC_PI_2, TAU};

/// How stones are set side by side: the joint between two, the width of an
/// eased edge, and how far their sides go down, past the mortar.
#[derive(Clone, Copy)]
pub(super) struct Set {
    pub joint: f64,
    pub ease: f64,
    pub deep: f64,
}

/// The most the darkest stone is darker than the lightest, and how far apart
/// in warmth two may be.
const TONE: f64 = 0.32;
const HUE: f64 = 0.1;

/// How wide `form` eases the edges of a stone whose least side is `small`,
/// where life's are `ease` wide.
fn eased(form: Form, ease: f64, small: f64) -> f64 {
    ease.max(0.35 * small.min(0.3) * form.roundness)
}

/// How far behind its stones' faces `form` lays the mortar, `life` in life:
/// under the round of their edges.
pub(super) fn recess(form: Form, life: f64) -> f64 {
    life.max(0.8 * eased(form, 0.0, 0.3))
}

/// 0 to 1, of `key`'s `n`th.
fn roll(key: u64, n: u64) -> f64 {
    (splitmix64(key ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15)) >> 11) as f64 / (1u64 << 53) as f64
}

/// The corners of `c`, counter-clockwise about `n`, each `by` inside its edges.
fn inset(c: [DVec3; 4], n: DVec3, by: f64) -> [DVec3; 4] {
    std::array::from_fn(|i| {
        let into = |a: DVec3, b: DVec3| n.cross((b - a).normalize_or_zero());
        let (p, q) = (into(c[(i + 3) % 4], c[i]), into(c[i], c[(i + 1) % 4]));
        c[i] + (p + q) * (by / (1.0 + p.dot(q)).max(0.3))
    })
}

/// The colour of the stone `key`: a style has three tones of it.
fn shade(key: u64, form: Form) -> [f32; 4] {
    let dark = match roll(key, 1) {
        share if form.simplicity > 0.0 => (3.0 * share).floor() / 2.0,
        share => share,
    };
    let shade = 1.0 - TONE * dark;
    let warm = HUE * (roll(key, 2) - 0.5);
    [shade * (1.0 + warm), shade, shade * (1.0 - warm), 1.0].map(|v| v as f32)
}

/// Appends the face `c` of a stone, seen from the side `out` is on, and its
/// sides: `rings` are how far in from its edges and how deep each lies, the
/// face's own first. A style shades its edge round.
fn dress(m: &mut Mesh, c: [DVec3; 4], out: DVec3, rings: &[[f64; 2]], form: Form, key: u64) {
    let mut c = c;
    let mut n = (c[2] - c[0]).cross(c[3] - c[1]).normalize();
    if n.dot(out) < 0.0 {
        c.reverse();
        n = -n;
    }
    let color = shade(key, form);
    // Its bed lies level, and the pattern begins elsewhere on each.
    let u = if n.y.abs() < 0.7 {
        DVec3::Y.cross(n).normalize()
    } else {
        (c[1] - c[0]).normalize()
    };
    let v = n.cross(u);
    let from = DVec2::new(roll(key, 3), roll(key, 4)) * 7.0;
    let mut quad = |q: [DVec3; 4], facing: [DVec3; 4]| {
        let first = m.positions.len() as u32;
        for (p, facing) in q.into_iter().zip(facing) {
            // Down its sides the pattern goes on by their depth.
            let down = (c[0] - p).dot(n).abs();
            let uv = from + DVec2::new(p.dot(u) + down, -p.dot(v));
            m.positions.push(p.as_vec3().to_array());
            m.normals.push(facing.as_vec3().to_array());
            m.uvs.push(uv.as_vec2().to_array());
            m.colors.push(color);
        }
        m.indices.extend([0, 1, 2, 0, 2, 3].map(|i: u32| first + i));
    };
    let ring = |[by, deep]: [f64; 2]| inset(c, n, by).map(|p| p - n * deep);
    quad(ring(rings[0]), [n; 4]);
    for (k, w) in rings.windows(2).enumerate() {
        let (over, under) = (ring(w[0]), ring(w[1]));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let q = [under[i], under[j], over[j], over[i]];
            let side = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(n);
            let facing = if k > 0 || form.roundness == 0.0 {
                [side; 4]
            } else {
                // Round from the face to the side, or to the middle of an
                // edge that the next face goes on with.
                let under = if rings.len() > 2 {
                    (side * (2.0 * side.dot(n)) - n).normalize()
                } else {
                    side
                };
                [under, under, n, n]
            };
            quad(q, facing);
        }
    }
}

/// Appends a stone set among others, its corners at the middles of its joints.
pub(super) fn set(m: &mut Mesh, c: [DVec3; 4], out: DVec3, how: Set, form: Form, key: u64) {
    let small = c[0].distance(c[1]).min(c[1].distance(c[2]));
    let (g, e) = (how.joint / 2.0, eased(form, how.ease, small));
    let deep = how.deep.max(how.deep - how.ease + e);
    dress(
        m,
        c,
        out,
        &[[g + e, 0.0], [g, e * 0.8], [g, deep]],
        form,
        key,
    );
}

/// Appends a cut block between two corners, turned `yaw` about `middle`.
#[allow(clippy::too_many_arguments)]
pub(super) fn cut(m: &mut Mesh, at: &Place, lo: DVec3, hi: DVec3, ease: f64, form: Form, key: u64) {
    let (c, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
    let ease = eased(form, ease, 2.0 * half.min_element());
    let rings = [[ease, 0.0], [ease / 2.0, ease / 2.0]];
    for (n, u) in [
        (DVec3::X, DVec3::Z),
        (DVec3::NEG_X, DVec3::Z),
        (DVec3::Y, DVec3::X),
        (DVec3::NEG_Y, DVec3::X),
        (DVec3::Z, DVec3::X),
        (DVec3::NEG_Z, DVec3::X),
    ] {
        let v = n.cross(u);
        let corner = |s: f64, t: f64| at.point(c + (n + u * s + v * t) * half);
        let q = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        dress(m, q, at.turn * n, &rings, form, key);
    }
}

/// Where a made thing stands: its foot, and its turn about +y.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub foot: DVec3,
    pub turn: DQuat,
}

impl Place {
    pub fn new(foot: DVec3, yaw: f64) -> Self {
        Place {
            foot,
            turn: DQuat::from_rotation_y(yaw),
        }
    }

    pub fn point(&self, p: DVec3) -> DVec3 {
        self.foot + self.turn * p
    }
}

/// `from` to `to` cut into lengths of about `size`, no two alike.
fn lengths(from: f64, to: f64, size: f64, key: u64) -> Vec<f64> {
    let n = ((to - from) / size).round().max(1.0) as usize;
    let each = (to - from) / n as f64;
    (0..=n)
        .map(|i| {
            let stray = if i == 0 || i == n {
                0.0
            } else {
                0.36 * (roll(key, i as u64) - 0.5)
            };
            from + each * (i as f64 + stray)
        })
        .collect()
}

/// The slabs of a level field between two corners of the plane, in rows along
/// its longer side: each one's four corners.
pub(super) fn slabs(lo: DVec2, hi: DVec2, size: [f64; 2], key: u64) -> Vec<[DVec2; 4]> {
    let long = hi.x - lo.x >= hi.y - lo.y;
    let turn = |p: DVec2| if long { p } else { DVec2::new(p.y, p.x) };
    let (a, b) = (turn(lo), turn(hi));
    let rows = lengths(a.y, b.y, size[1], key);
    let mut out = Vec::new();
    for (r, y) in rows.windows(2).enumerate() {
        let own = splitmix64(key ^ (r as u64 + 1));
        // Every other row begins with a shorter one, so joints do not meet.
        let first = a.x + size[0] * (0.35 + 0.3 * roll(own, 0));
        let mut ends = vec![a.x];
        if r % 2 == 1 && first + 0.5 * size[0] < b.x {
            ends.push(first);
        }
        let from = ends.pop().expect("a start");
        ends.extend(lengths(from, b.x, size[0], own));
        for x in ends.windows(2) {
            out.push(
                [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
                    .map(|p| turn(DVec2::from(p))),
            );
        }
    }
    out
}

/// A vault's bays: where they part along x and along z, the height it springs
/// from and its crown's.
pub(super) struct Vault {
    pub x: Vec<f64>,
    pub z: Vec<f64>,
    pub spring: f64,
    pub crown: f64,
}

/// How far a rib hangs under the webs, and its width.
const RIB: [f64; 2] = [0.16, 0.38];
/// The webs' courses, and the length of a stone in one.
const COURSE: [f64; 2] = [0.34, 0.75];
const WEB: Set = Set {
    joint: 0.008,
    ease: 0.012,
    deep: 0.03,
};
/// How far behind the stones' faces the mortar lies.
const RECESS: f64 = 0.01;

impl Vault {
    /// Over a chamber from `lo` to `hi`, its crown at `crown`: an odd number
    /// of bays either way, about 4 m each, so none begins before a door in
    /// the middle of a wall.
    pub fn over(lo: DVec2, hi: DVec2, crown: f64) -> Self {
        let parts = |a: f64, b: f64| -> Vec<f64> {
            let n = (((b - a) / 4.0 - 1.0) / 2.0).round().max(0.0) * 2.0 + 1.0;
            (0..=n as usize)
                .map(|i| a + (b - a) * i as f64 / n)
                .collect()
        };
        let (x, z) = (parts(lo.x, hi.x), parts(lo.y, hi.y));
        let span = (x[1] - x[0]).min(z[1] - z[0]);
        Vault {
            x,
            z,
            spring: crown - span / 2.0,
            crown,
        }
    }

    /// Where its pillars stand.
    pub fn pillars(&self) -> impl Iterator<Item = DVec2> {
        let inner = |v: &'_ [f64]| v[1..v.len() - 1].to_vec();
        let z = inner(&self.z);
        inner(&self.x)
            .into_iter()
            .flat_map(move |x| z.clone().into_iter().map(move |z| DVec2::new(x, z)))
    }

    /// Where its ribs come down on a wall, and which way that faces.
    pub fn corbels(&self) -> Vec<(DVec2, f64)> {
        let (x, z) = (&self.x, &self.z);
        let ends = |v: &[f64]| [v[0], v[v.len() - 1]];
        let mut out = Vec::new();
        for &x in &x[1..x.len() - 1] {
            let [a, b] = ends(z);
            out.extend([
                (DVec2::new(x, a), 0.0),
                (DVec2::new(x, b), std::f64::consts::PI),
            ]);
        }
        for &z in &z[1..z.len() - 1] {
            let [a, b] = ends(x);
            out.extend([
                (DVec2::new(a, z), FRAC_PI_2),
                (DVec2::new(b, z), -FRAC_PI_2),
            ]);
        }
        out
    }

    /// Appends its stones, and the mortar behind them.
    pub fn lay(&self, stones: &mut Mesh, mortar: &mut Mesh, form: Form, key: u64) {
        let rise = self.crown - self.spring;
        let behind = recess(form, RECESS);
        let mut n = key;
        let mut next = || {
            n = splitmix64(n);
            n
        };
        for x in self.x.windows(2) {
            for z in self.z.windows(2) {
                let middle = DVec2::new((x[0] + x[1]) / 2.0, (z[0] + z[1]) / 2.0);
                let half = DVec2::new((x[1] - x[0]) / 2.0, (z[1] - z[0]) / 2.0);
                for along_z in [true, false] {
                    // `p` across the web's courses, `q` along them.
                    let (across, along) = if along_z {
                        (half.x, half.y)
                    } else {
                        (half.y, half.x)
                    };
                    let point = |p: f64, q: f64, y: f64| {
                        let at = if along_z {
                            DVec2::new(p, q)
                        } else {
                            DVec2::new(q, p)
                        };
                        DVec3::new(middle.x + at.x, y, middle.y + at.y)
                    };
                    let courses = (FRAC_PI_2 * (across + rise) / 2.0 / COURSE[0]).round() as usize;
                    // The lowest are the ribs' own.
                    let turn = |i: usize| (i as f64 / courses as f64 * FRAC_PI_2).min(1.42);
                    for (sp, sq) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                        for i in 0..courses {
                            let [a, b] = [turn(i), turn(i + 1)];
                            if b - a < 1e-3 {
                                continue;
                            }
                            let at = |t: f64, q: f64, up: f64| {
                                let y = self.spring + (rise + up) * cos(t);
                                point(sp * (across + up) * sin(t), sq * q, y)
                            };
                            let (from, to) = ([a, b].map(|t| along * sin(t)), along + 0.05);
                            let mid = (a + b) / 2.0;
                            let out = at(mid, along, 0.0) - at(mid, along, 0.1);
                            let long = to - (from[0] + from[1]) / 2.0;
                            let count = (long / COURSE[1]).round().max(1.0);
                            let shift = if i % 2 == 0 { 0.0 } else { 0.22 };
                            let cut_at = |k: f64, from: f64| {
                                let k = if k == 0.0 || k == count { k } else { k - shift };
                                from + (to - from) * k / count
                            };
                            for k in 0..count as usize {
                                let [s, e] = [k as f64, k as f64 + 1.0];
                                let q = [
                                    at(a, cut_at(s, from[0]), 0.0),
                                    at(a, cut_at(e, from[0]), 0.0),
                                    at(b, cut_at(e, from[1]), 0.0),
                                    at(b, cut_at(s, from[1]), 0.0),
                                ];
                                set(stones, q, out, WEB, form, next());
                            }
                            let q = [
                                at(a, from[0], behind),
                                at(a, to, behind),
                                at(b, to, behind),
                                at(b, from[1], behind),
                            ];
                            dress(mortar, q, out, &[[0.0, 0.0]], Form::LIFE, 0);
                        }
                    }
                }
            }
        }
        for &x in &self.x[1..self.x.len() - 1] {
            for z in self.z.windows(2) {
                let ends = [z[0], z[1]].map(|z| DVec2::new(x, z));
                self.rib(stones, mortar, ends, form, next());
            }
        }
        for &z in &self.z[1..self.z.len() - 1] {
            for x in self.x.windows(2) {
                let ends = [x[0], x[1]].map(|x| DVec2::new(x, z));
                self.rib(stones, mortar, ends, form, next());
            }
        }
    }

    /// An arch of wedges from one support to the next.
    fn rib(
        &self,
        stones: &mut Mesh,
        mortar: &mut Mesh,
        [from, to]: [DVec2; 2],
        form: Form,
        key: u64,
    ) {
        let (middle, way) = ((from + to) / 2.0, (to - from).normalize());
        let (half, rise) = (from.distance(to) / 2.0, self.crown - self.spring);
        let side = way.perp();
        let count = ((half + rise) * FRAC_PI_2 / 0.36 / 2.0).round() as i32 * 2 + 1;
        // Angles from the crown; in from the webs' faces by `in_`.
        let at = |k: f64, in_: f64, across: f64| {
            let t = (2.0 * k / f64::from(count) - 1.0) * FRAC_PI_2;
            let p = middle + way * ((half - in_) * sin(t)) + side * across;
            DVec3::new(p.x, self.spring + (rise - in_) * cos(t), p.y)
        };
        let [deep, wide] = [RIB[0], RIB[1] / 2.0];
        let how = Set { ease: 0.014, ..WEB };
        let behind = recess(form, RECESS);
        for k in 0..count {
            let (a, b) = (f64::from(k), f64::from(k + 1));
            let own = splitmix64(key ^ k as u64);
            let mid = (a + b) / 2.0;
            let down = at(mid, deep, 0.0) - at(mid, 0.0, 0.0);
            let under =
                |in_: f64, w: f64| [at(a, in_, -w), at(b, in_, -w), at(b, in_, w), at(a, in_, w)];
            set(stones, under(deep, wide), down, how, form, own);
            dress(
                mortar,
                under(deep - behind, wide - behind),
                down,
                &[[0.0, 0.0]],
                Form::LIFE,
                0,
            );
            for s in [-1.0, 1.0] {
                let flank = |w: f64, top: f64| {
                    [
                        at(a, deep, s * w),
                        at(b, deep, s * w),
                        at(b, top, s * w),
                        at(a, top, s * w),
                    ]
                };
                let out = DVec3::new(side.x, 0.0, side.y) * s;
                set(stones, flank(wide, -0.04), out, how, form, own);
                let face = flank(wide - behind, -0.04);
                dress(mortar, face, out, &[[0.0, 0.0]], Form::LIFE, 0);
            }
        }
    }
}

/// Appends an eight-sided stone turned about `foot`: its radii at its
/// heights. `worn`: how much its corners have lost.
fn turned(m: &mut Mesh, foot: DVec3, profile: &[[f64; 2]], worn: f64, key: u64) {
    const SIDES: usize = 8;
    let color = shade(key, Form::LIFE);
    let start = 7.0 * roll(key, 3);
    // Each corner is a narrow face of its own, and has lost its own much.
    let ring: Vec<(DVec2, f64)> = (0..2 * SIDES)
        .map(|i| {
            let corner = i.div_ceil(2) % SIDES;
            let lost = worn * (0.3 + 0.7 * roll(key, 10 + corner as u64));
            let turn = if i % 2 == 0 { -1.0 } else { 1.0 };
            let t = TAU * ((i / 2) as f64 + turn * (0.5 - 0.06 - lost)) / SIDES as f64;
            let flat = cos(TAU / SIDES as f64 / 2.0);
            let off = cos(TAU / SIDES as f64 * (0.44 - lost));
            (DVec2::new(sin(t), cos(t)), flat / off)
        })
        .collect();
    let at = |(d, r): (DVec2, f64), [radius, y]: [f64; 2]| {
        foot + DVec3::new(d.x * r * radius, y, d.y * r * radius)
    };
    for w in profile.windows(2) {
        let mut round = start;
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let q = [at(a, w[0]), at(b, w[0]), at(b, w[1]), at(a, w[1])];
            let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
            if n == DVec3::ZERO {
                continue;
            }
            let long = q[0].distance(q[1]);
            let first = m.positions.len() as u32;
            let tall = [w[0], w[1]].map(|[r, y]| r + y);
            for (p, uv) in q.into_iter().zip([
                [round, -tall[0]],
                [round + long, -tall[0]],
                [round + long, -tall[1]],
                [round, -tall[1]],
            ]) {
                m.positions.push(p.as_vec3().to_array());
                m.normals.push(n.as_vec3().to_array());
                m.uvs.push(uv.map(|v| v as f32));
                m.colors.push(color);
            }
            m.indices.extend([0, 1, 2, 0, 2, 3].map(|i: u32| first + i));
            round += long;
        }
    }
}

/// Appends a stone turned smooth about `foot`: its radii at its heights.
fn round(m: &mut Mesh, foot: DVec3, profile: &[[f64; 2]], form: Form, key: u64) {
    const SIDES: u32 = 14;
    let (wide, [_, low], [_, high]) = (profile[0][0], profile[0], profile[profile.len() - 1]);
    let mut stone = lathe(&Lathe {
        points: profile.iter().map(|p| DVec2::from(*p)).collect(),
        segments: SIDES,
        ..Lathe::default()
    });
    for p in &mut stone.positions {
        *p = (foot + Vec3::from(*p).as_dvec3()).as_vec3().to_array();
    }
    let start = 7.0 * roll(key, 3);
    for uv in &mut stone.uvs {
        let along = start + f64::from(uv[0]) * TAU * wide;
        *uv = [along as f32, uv[1] * (high - low) as f32];
    }
    stone.colors = vec![shade(key, form); stone.positions.len()];
    super::hewn::join(m, &stone);
}

/// The width of a pillar's plinth and of its shaft.
pub(super) const PILLAR: [f64; 2] = [1.0, 0.76];

/// Appends a pillar `tall` high: a plinth, a moulded base, a shaft in courses
/// and a capital that spreads to what it carries.
pub(super) fn pillar(m: &mut Mesh, foot: DVec3, tall: f64, form: Form, key: u64) {
    let own = |n: u64| splitmix64(key ^ n.wrapping_mul(0x5851_f42d_4c95_7f2d));
    let at = Place::new(foot, 0.0);
    let (wide, r) = (PILLAR[0] / 2.0, PILLAR[1] / 2.0);
    let plinth = 0.24;
    cut(
        m,
        &at,
        DVec3::new(-wide, 0.0, -wide),
        DVec3::new(wide, plinth, wide),
        0.022,
        form,
        own(1),
    );
    let head = 0.46;
    let (from, to) = (plinth + 0.26, tall - head);
    let up = foot + DVec3::Y * to;
    let top = DVec3::new(wide, head, wide);
    if !form.is_life() {
        // A swollen ring, a few drums that belly, and a bowl under a slab.
        let r = form.push(r, 1.25 * r);
        let base = [
            [0.94, 0.0],
            [1.0, 0.05],
            [1.0, 0.11],
            [0.92, 0.17],
            [0.8, 0.2],
            [0.8, 0.27],
        ];
        let base = base.map(|[x, y]| [x * wide, y]);
        round(m, foot + DVec3::Y * plinth, &base, form, own(2));
        let size = 0.44 * (1.0 + form.simplicity);
        for (i, y) in lengths(from, to, size, own(3)).windows(2).enumerate() {
            let e = eased(form, 0.014, 0.3);
            let drum = [
                [r - e, y[0]],
                [r - 0.3 * e, y[0] + 0.5 * e],
                [r, y[0] + 1.4 * e],
                [1.02 * r, (y[0] + y[1]) / 2.0],
                [r, y[1] - 1.4 * e],
                [r - 0.3 * e, y[1] - 0.5 * e],
                [r - e, y[1]],
            ];
            round(m, foot, &drum, form, own(10 + i as u64));
        }
        let bowl = [
            [0.96, 0.0],
            [1.12, 0.03],
            [1.12, 0.09],
            [1.02, 0.12],
            [1.12, 0.2],
            [1.3, 0.27],
            [1.3, 0.29],
        ];
        round(m, up, &bowl.map(|[x, y]| [x * r, y]), form, own(4));
        let lo = DVec3::new(-wide, 0.28, -wide);
        cut(m, &Place::new(up, 0.0), lo, top, 0.016, form, own(5));
        return;
    }
    let base = [
        [wide * 0.6, 0.0],
        [wide * 0.96, 0.004],
        [wide, 0.03],
        [wide, 0.07],
        [wide * 0.95, 0.1],
        [r * 1.12, 0.115],
        [r * 1.08, 0.15],
        [r * 1.12, 0.185],
        [r * 1.17, 0.205],
        [r * 1.14, 0.235],
        [r, 0.255],
        [r * 0.97, 0.26],
    ];
    turned(m, foot + DVec3::Y * plinth, &base, 0.01, own(2));
    let courses = lengths(from, to, 0.44, own(3));
    for (i, y) in courses.windows(2).enumerate() {
        let (e, g) = (0.014, 0.004);
        let shaft = [
            [r - 0.03, y[0] + g],
            [r - e, y[0] + g],
            [r, y[0] + g + e],
            [r, y[1] - g - e],
            [r - e, y[1] - g],
            [r - 0.03, y[1] - g],
        ];
        turned(m, foot, &shaft, 0.045, own(10 + i as u64));
    }
    let capital = [
        [r - 0.03, 0.004],
        [r * 1.06, 0.006],
        [r * 1.12, 0.03],
        [r * 1.06, 0.058],
        [r * 1.0, 0.066],
        [r * 1.02, 0.12],
        [r * 1.1, 0.19],
        [r * 1.24, 0.25],
        [r * 1.38, 0.29],
        [r * 1.38, 0.31],
    ];
    turned(m, up, &capital, 0.01, own(4));
    cut(
        m,
        &Place::new(up, 0.0),
        DVec3::new(-wide, 0.31, -wide),
        top,
        0.016,
        form,
        own(5),
    );
}

/// Appends the stone in a wall that a rib comes down on, its top at `at`.
pub(super) fn corbel(m: &mut Mesh, at: &Place, form: Form, key: u64) {
    let steps = [
        [0.27, -0.14, 0.0],
        [0.21, -0.26, -0.14],
        [0.13, -0.36, -0.26],
    ];
    for (n, [w, lo, hi]) in steps.into_iter().enumerate() {
        let out = w * 0.95;
        cut(
            m,
            at,
            DVec3::new(-w, lo, -0.1),
            DVec3::new(w, hi, out),
            0.012,
            form,
            key ^ (n as u64 / 2),
        );
    }
}

/// Appends a round bar.
pub(super) fn rod(m: &mut Mesh, a: DVec3, b: DVec3, r: f64) {
    const SIDES: usize = 6;
    let way = (b - a).normalize();
    let u = way.any_orthonormal_vector();
    let v = way.cross(u);
    let first = m.positions.len() as u32;
    for i in 0..=SIDES {
        let t = TAU * i as f64 / SIDES as f64;
        let n = u * cos(t) + v * sin(t);
        for (p, y) in [(a, 0.0), (b, a.distance(b))] {
            m.positions.push((p + n * r).as_vec3().to_array());
            m.normals.push(n.as_vec3().to_array());
            m.uvs.push([(t * r) as f32, y as f32]);
            m.colors.push([1.0; 4]);
        }
    }
    for i in 0..SIDES as u32 {
        let k = first + 2 * i;
        m.indices.extend([k, k + 2, k + 3, k, k + 3, k + 1]);
    }
}

/// Appends iron bars from `a` to `b` on the floor, `tall` high.
/// A style has fewer and thicker ones.
pub(super) fn bars(m: &mut Mesh, a: DVec3, b: DVec3, tall: f64, form: Form) {
    let long = a.distance(b);
    let count = (long / 0.13).round().max(1.0) as u32;
    let count = form.count(count, count.div_ceil(2));
    for i in 0..=count {
        let p = a.lerp(b, f64::from(i) / f64::from(count));
        rod(m, p, p + DVec3::Y * tall, form.push(0.011, 0.05));
    }
    for y in [0.12, tall * 0.42, tall * 0.8] {
        let at = Place::new((a + b) / 2.0 + DVec3::Y * y, 0.0);
        let half = (b - a).abs() / 2.0 + DVec3::splat(0.018);
        flat(m, &at, half.with_y(0.022));
    }
}

/// Appends a plain bar of iron about `at`.
fn flat(m: &mut Mesh, at: &Place, half: DVec3) {
    let first = m.positions.len();
    kit::cuboid(m, DVec3::ZERO, half);
    for (p, n) in (m.positions[first..].iter_mut()).zip(&mut m.normals[first..]) {
        *p = at.point(Vec3::from(*p).as_dvec3()).as_vec3().to_array();
        *n = (at.turn * Vec3::from(*n).as_dvec3()).as_vec3().to_array();
    }
    m.colors.resize(m.positions.len(), [1.0; 4]);
}

/// Appends a chain that hangs from `top` down to `foot`, and the ring it
/// hangs from.
pub(super) fn chain(m: &mut Mesh, top: DVec3, foot: f64) {
    let (link, wide, r) = (0.085, 0.024, 0.0065);
    let count = ((top.y - foot) / (link - 3.0 * r)).ceil().max(1.0) as usize;
    let each = (top.y - foot) / count as f64;
    for i in 0..count {
        let c = top - DVec3::Y * (each * (i as f64 + 0.5));
        let across = if i % 2 == 0 { DVec3::X } else { DVec3::Z } * wide;
        let (up, bend) = (
            DVec3::Y * (link / 2.0),
            DVec3::Y * (link / 2.0 - wide * 0.7),
        );
        let ring = [
            c + across + bend,
            c + up,
            c - across + bend,
            c - across - bend,
            c - up,
            c + across - bend,
        ];
        for k in 0..6 {
            rod(m, ring[k], ring[(k + 1) % 6], r);
        }
    }
    let plate = Place::new(top + DVec3::Y * 0.012, 0.0);
    flat(m, &plate, DVec3::new(0.09, 0.02, 0.09));
}

/// Appends a stone coffin along z, its lid coped to a ridge.
pub(super) fn coffin(m: &mut Mesh, at: &Place, form: Form, key: u64) {
    let own = |n: u64| splitmix64(key ^ n);
    let mut block = |half: [f64; 2], y: [f64; 2], ease, n| {
        let lo = DVec3::new(-half[0], y[0], -half[1]);
        let hi = DVec3::new(half[0], y[1], half[1]);
        cut(m, at, lo, hi, ease, form, own(n));
    };
    block([0.5, 1.18], [0.0, 0.12], 0.018, 1);
    block([0.46, 1.14], [0.12, 0.17], 0.02, 1);
    block([0.38, 1.05], [0.17, 0.6], 0.012, 2);
    // Its corners and the middle of its sides stand out as piers.
    for z in [-1.0, 0.0, 1.0] {
        for x in [-1.0, 1.0] {
            let c = DVec3::new(x * 0.375, 0.0, z * 0.99);
            let half = DVec3::new(0.035, 0.0, 0.075);
            let (lo, hi) = (c - half, c + half);
            let (lo, hi) = (lo.with_y(0.17), hi.with_y(0.6));
            cut(m, at, lo, hi, 0.01, form, own(2));
        }
    }
    let mut block = |half: [f64; 2], y: [f64; 2], ease, n| {
        let lo = DVec3::new(-half[0], y[0], -half[1]);
        let hi = DVec3::new(half[0], y[1], half[1]);
        cut(m, at, lo, hi, ease, form, own(n));
    };
    block([0.44, 1.12], [0.6, 0.65], 0.016, 2);
    block([0.48, 1.16], [0.655, 0.75], 0.016, 3);
    let (eave, ridge) = ([0.45, 1.13, 0.75], [0.07, 0.8, 0.93]);
    let p = |[x, z, y]: [f64; 3], sx: f64, sz: f64| at.point(DVec3::new(sx * x, y, sz * z));
    let rings = [[0.01, 0.0], [0.0, 0.006]];
    for s in [-1.0, 1.0] {
        let slope = [
            p(eave, s, -1.0),
            p(eave, s, 1.0),
            p(ridge, s, 1.0),
            p(ridge, s, -1.0),
        ];
        dress(
            m,
            slope,
            at.turn * DVec3::new(s, 1.0, 0.0),
            &rings,
            form,
            own(3),
        );
        let hip = [
            p(eave, -1.0, s),
            p(eave, 1.0, s),
            p(ridge, 1.0, s),
            p(ridge, -1.0, s),
        ];
        dress(
            m,
            hip,
            at.turn * DVec3::new(0.0, 1.0, s),
            &rings,
            form,
            own(3),
        );
    }
    let top = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| p(ridge, x, z));
    dress(m, top, DVec3::Y, &rings, form, own(3));
}

/// An altar's top over the floor.
pub(super) const ALTAR: f64 = 1.08;

/// Appends an altar that faces +z, on a step.
pub(super) fn altar(m: &mut Mesh, at: &Place, form: Form, key: u64) {
    let own = |n: u64| splitmix64(key ^ n);
    for (n, (half, y, ease)) in [
        ([1.35, 0.85], [0.0, 0.15], 0.02),
        ([0.86, 0.4], [0.15, 0.27], 0.02),
        ([0.76, 0.32], [0.27, 0.92], 0.014),
        ([0.82, 0.37], [0.92, 0.97], 0.018),
        ([0.92, 0.45], [0.97, ALTAR], 0.016),
    ]
    .into_iter()
    .enumerate()
    {
        let lo = DVec3::new(-half[0], y[0], -half[1]);
        cut(
            m,
            at,
            lo,
            DVec3::new(half[0], y[1], half[1]),
            ease,
            form,
            own(n as u64),
        );
    }
    for x in [-0.6, -0.2, 0.2, 0.6] {
        let c = DVec3::new(x, 0.0, 0.325);
        let half = DVec3::new(0.055, 0.0, 0.03);
        cut(
            m,
            at,
            (c - half).with_y(0.27),
            (c + half).with_y(0.92),
            0.01,
            form,
            own(2),
        );
    }
}
