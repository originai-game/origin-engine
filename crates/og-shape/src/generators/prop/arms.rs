//! What is held in the hand to fight with, but for guns: blades, hafted
//! heads, bows and shields. A blade or a haft stands on its butt with its
//! edge to +x and its flat to +z; what shoots shoots to +z, and a shield
//! faces there. Each is made freely about its hilt, then [`Work::fit`] to its
//! place.

use super::maker::{At, Grain, Grid, at, circle, curve, flowing, oval, rounded};
use super::stuff::{GLASS, GLOW, GOODS, MAIN, METAL, SOFT, Slot, Stuff, TRIM, rgb};
use super::{Blade, Guard, Head, Kind, Make, Outline, Use, Work};
use glam::{DMat4, DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, pow, sin, sin_cos};

/// A blade's lines: how it runs from its foot to its point.
struct Edge {
    long: f64,
    wide: f64,
    thick: f64,
    shape: Blade,
    /// How far it bends back, in radians.
    curve: f64,
    /// The groove down its flats, as a share of its length.
    groove: f64,
}

impl Edge {
    /// Its back and its edge along x, `t` of the way up.
    fn at(&self, t: f64) -> [f64; 2] {
        let h = self.wide / 2.0;
        // What is left of its width toward the point.
        let point = |from: f64, power: f64| {
            let k = ((1.0 - t) / (1.0 - from)).clamp(0.0, 1.0);
            1.0 - pow(1.0 - k, power)
        };
        let [back, edge] = match self.shape {
            Blade::Straight => {
                let w = h * (1.0 - 0.38 * t) * point(0.86, 1.7);
                [-w, w]
            }
            Blade::Leaf => {
                let swell = sin(PI * pow((t * 1.06 - 0.06).clamp(0.0, 1.0), 1.35));
                let w = h * (0.66 + 0.34 * swell) * point(0.6, 2.0);
                [-w, w]
            }
            Blade::Curved => {
                let w = h * (1.0 - 0.22 * t);
                [-w, -w + 2.0 * w * point(0.84, 2.2)]
            }
            Blade::Broad => {
                let w = h * (0.74 + 0.36 * pow((t / 0.8).min(1.0), 2.0));
                [-h * 0.74, 2.0 * w * point(0.74, 2.4) - h * 0.74]
            }
            Blade::Needle => {
                let w = h * 0.5 * (1.0 - 0.85 * t) * point(0.97, 1.0);
                [-w, w]
            }
        };
        let bend = -self.curve * self.long * t * t / 2.0;
        [back + bend, edge + bend]
    }
}

/// The nearest a polygon's side is to square with an axis is where it is cut:
/// its corners, and where it crosses x = 0 and y = 0.
fn quartered(outline: &[DVec2]) -> Vec<DVec2> {
    let n = outline.len();
    let mut out = Vec::with_capacity(n + 4);
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        out.push(a);
        let mut cuts: Vec<f64> = [(a.x, b.x), (a.y, b.y)]
            .into_iter()
            .filter(|(p, q)| p * q < 0.0)
            .map(|(p, q)| p / (p - q))
            .collect();
        cuts.sort_by(f64::total_cmp);
        out.extend(cuts.into_iter().map(|t| a + (b - a) * t));
    }
    out
}

impl Work<'_> {
    /// A ground blade standing on `a`: flats, bevels and a groove, each its
    /// own plane.
    fn blade(&mut self, a: At, b: &Edge) {
        let n = if self.m.detail < 0.5 { 5 } else { 14 };
        let single = matches!(b.shape, Blade::Curved | Blade::Broad);
        let rows: Vec<[DVec3; 8]> = (0..=n)
            .map(|i| {
                // Closer together where the point curves.
                let u = f64::from(i) / f64::from(n);
                let t = 1.0 - pow(1.0 - u, 1.7);
                let [x0, x1] = b.at(t);
                let w = x1 - x0;
                let h = b.thick / 2.0 * (1.0 - 0.45 * t) * (w / (b.wide * 0.2)).min(1.0);
                let grind = w * if single { 0.34 } else { 0.3 };
                let back = if single { w * 0.03 } else { grind };
                let deep = if t < b.groove { h * 0.5 } else { 0.0 };
                let y = t * b.long;
                let p = |x: f64, z: f64| DVec3::new(x, y, z);
                let mid = (x0 + back + x1 - grind) / 2.0;
                [
                    p(x1, 0.0),
                    p(x1 - grind, h),
                    p(mid, h - deep),
                    p(x0 + back, h),
                    p(x0, 0.0),
                    p(x0 + back, -h),
                    p(mid, deep - h),
                    p(x1 - grind, -h),
                ]
            })
            .collect();
        // Ground to the edge it shines; the flats keep the forge's dark.
        let dull = 1.0 - 0.45 * self.d.wear;
        for (from, to, shade) in [
            (0, 1, 1.25),
            (1, 3, 0.86 * dull),
            (3, 4, if single { 0.7 } else { 1.25 }),
            (4, 5, if single { 0.7 } else { 1.25 }),
            (5, 7, 0.86 * dull),
            (7, 8, 1.25),
        ] {
            let points: Vec<Vec<DVec3>> = rows
                .iter()
                .map(|r| (from..=to).rev().map(|i| r[i % 8]).collect())
                .collect();
            let face = Grid {
                points: &points,
                face: &|_, _| (METAL, DVec3::splat(shade)),
            };
            self.m.grids(a, &[face]);
        }
    }

    /// What strikes: `size` standing on `a`, its middle's x at `x`.
    fn strikes(&mut self, name: &str, a: At, x: f64, size: DVec3) {
        self.m.spot(name, Use::Strike, a.go(x, 0.0, 0.0), size);
        self.m
            .solid(a.go(x, size.y / 2.0, 0.0), size.x, size.y, size.z);
    }

    /// Where a hand takes a hilt, `z` of the spot the way it strikes.
    fn grasp(&mut self, a: At, long: f64, thick: f64, to: f64) {
        self.m.spot(
            "grip",
            Use::Hold,
            a.go(0.0, long / 2.0, 0.0).yaw(to),
            DVec3::new(thick, long, thick),
        );
    }

    /// A haft up from `a`, oval as a hand has it, its middle bowed by `bow`.
    fn haft(&mut self, slot: Slot, a: At, long: f64, r: f64, bow: f64) {
        let path = curve(
            &[
                DVec3::ZERO,
                DVec3::new(0.0, long * 0.26, 0.0),
                DVec3::new(bow, long * 0.62, 0.0),
                DVec3::new(0.0, long, 0.0),
            ],
            if bow == 0.0 { 1 } else { self.m.smooth() },
        );
        let n = self.m.round(r).max(6);
        self.m.swept(
            slot,
            a,
            &path,
            &oval(DVec2::new(r, r * 0.8), n),
            DVec3::Z,
            false,
            &|t| 1.0 + 0.12 * pow((1.0 - 2.0 * t).abs(), 3.0),
        );
    }

    /// A hilt's grip from `a` up, bound in leather or cord.
    fn bound(&mut self, slot: Slot, a: At, long: f64, r: f64) {
        let flat = At(a.0 * DMat4::from_scale(DVec3::new(1.0, 1.0, 0.76)));
        let turns = (long / 0.011).round().max(3.0) as usize;
        let swell = |t: f64| r * (0.86 + 0.2 * sin(PI * t));
        self.m.merged(
            |m| {
                let ribbed: Vec<(f64, f64)> = (0..=2 * turns)
                    .map(|i| {
                        let t = i as f64 / (2 * turns) as f64;
                        (swell(t) - if i % 2 == 0 { 0.0011 } else { 0.0 }, t * long)
                    })
                    .collect();
                m.turned_by(slot, flat, &ribbed, 10);
            },
            |m| {
                let plain: Vec<_> = [0.0, 0.5, 1.0].map(|t| (swell(t), t * long)).to_vec();
                m.turned_by(slot, flat, &plain, 6);
            },
        );
    }

    /// An axe's bit out along +x from the haft at `a`: `reach` to its edge,
    /// `tall` there, drawn down by `beard`.
    fn bit(&mut self, a: At, reach: f64, tall: f64, beard: f64, eye: f64) {
        let m = if self.m.detail < 0.5 { 3 } else { 8 };
        let neck = tall * 0.36;
        // x, foot, head, thickness, and how far its middle bows out.
        let stations = [
            (-eye * 1.35, -neck * 0.42, neck * 0.42, eye * 1.7, 0.0),
            (eye * 0.9, -neck * 0.5, neck * 0.5, eye * 2.1, 0.0),
            (reach * 0.42, -neck * 0.62, neck * 0.55, eye * 0.95, 0.0),
            (
                reach * 0.72,
                -tall * 0.34 - beard * 0.6,
                tall * 0.36,
                eye * 0.5,
                reach * 0.05,
            ),
            (
                reach * 0.9,
                -tall * 0.47 - beard,
                tall * 0.47,
                eye * 0.3,
                reach * 0.1,
            ),
            (
                reach * 0.9,
                -tall * 0.5 - beard,
                tall * 0.5,
                0.0008,
                reach * 0.1 + 0.012,
            ),
        ];
        let rings: Vec<Vec<DVec3>> = stations
            .iter()
            .map(|&(x, lo, hi, thick, bow)| {
                let point = |i: usize, z: f64| {
                    let t = i as f64 / m as f64;
                    let k = 2.0 * t - 1.0;
                    DVec3::new(x + bow * (1.0 - k * k), lo + (hi - lo) * t, z)
                };
                (0..=m)
                    .map(|i| point(i, -thick / 2.0))
                    .chain((0..=m).rev().map(|i| point(i, thick / 2.0)))
                    .collect()
            })
            .collect();
        self.m.skin(
            METAL,
            a,
            &rings,
            &[false, false, false, false, true],
            [true; 2],
            Grain::Axis(DVec3::X),
        );
    }

    /// A round spike `long` from `a` along its y.
    fn spike(&mut self, slot: Slot, a: At, r: f64, long: f64) {
        let n = if self.m.detail < 0.5 { 4 } else { 6 };
        self.m
            .turned_by(slot, a, &[(r, 0.0), (r * 0.55, long * 0.5), (0.0, long)], n);
    }

    fn head(&mut self, of: &[Head]) -> Head {
        let drawn = self.choose(of);
        self.d.weapon.head.unwrap_or(drawn)
    }

    /// Steel ground bright, or black from the forge.
    fn steel(&mut self) {
        let k = match self.make() {
            Make::Rustic => 0.42,
            Make::Industrial => 0.5,
            _ => 0.95,
        };
        let k = self.about(k, 0.06) * (1.0 - 0.3 * self.d.wear);
        self.coloured(METAL, Stuff::Steel, rgb(k, k, k * 1.01));
    }
}

pub(super) fn arm(w: &mut Work<'_>) {
    w.steel();
    w.m.ease = w.m.ease.min(0.0025);
    w.m.rough *= 0.3;
    match w.d.kind {
        Kind::Sword | Kind::Dagger => sword(w),
        Kind::Axe | Kind::Mace => hafted(w),
        Kind::Spear => spear(w),
        Kind::Staff => staff(w),
        Kind::Bow => bow(w),
        Kind::Crossbow => crossbow(w),
        Kind::Arrow => arrow(w),
        _ => shield(w),
    }
    w.fit();
}

fn sword(w: &mut Work<'_>) {
    let (make, long) = (w.make(), w.size.y);
    let short = w.d.kind == Kind::Dagger;
    let of: &[Blade] = match make {
        Make::Rustic => &[Blade::Broad, Blade::Leaf],
        Make::Country => &[Blade::Straight, Blade::Straight, Blade::Leaf],
        Make::Classic => &[Blade::Curved, Blade::Needle, Blade::Straight],
        Make::Industrial => &[Blade::Straight, Blade::Broad],
        Make::Modern => &[Blade::Curved, Blade::Straight],
    };
    let drawn = w.choose(of);
    let shape = w.d.weapon.blade.unwrap_or(drawn);
    let guards: &[Guard] = match (short, make, shape) {
        (_, Make::Classic, Blade::Curved | Blade::Needle) if !short => &[Guard::Basket],
        (true, Make::Rustic | Make::Modern, _) => &[Guard::None, Guard::Cross],
        (_, Make::Modern, _) => &[Guard::Disc],
        _ => &[Guard::Cross],
    };
    let guard = w.choose(guards);
    let guard = w.d.weapon.guard.unwrap_or(guard);
    let bend = w.range_of(0.16, 0.4);
    let curve_by = w.d.weapon.curve.unwrap_or(match shape {
        Blade::Curved => bend,
        _ => 0.0,
    });
    let hands = if short {
        0.1
    } else if long > 1.12 {
        0.24
    } else {
        0.105
    };
    let grip = if w.d.weapon.grip > 0.0 {
        w.d.weapon.grip.min(long * 0.6)
    } else {
        w.about(hands, 0.06)
    };
    let wide = match shape {
        Blade::Broad => 0.056,
        Blade::Leaf => 0.052,
        Blade::Curved => 0.034,
        Blade::Needle => 0.034,
        Blade::Straight => 0.051,
    } * if short {
        0.68
    } else {
        0.55 + 0.45 * (long / 0.96).min(1.6)
    };
    let wide = w.about(wide, 0.1) * w.stout.sqrt();
    let trim = match make {
        Make::Classic => Stuff::Brass,
        Make::Rustic => Stuff::Iron,
        _ => w.choose(&[Stuff::Steel, Stuff::Brass, Stuff::Iron]),
    };
    w.finish(TRIM, trim);
    let leather = w.choose(&[true, true, false]) && make != Make::Rustic;
    let slot = if leather { SOFT } else { MAIN };
    if leather {
        w.finish(SOFT, Stuff::Leather);
    }
    let r = 0.0155;
    let a = at(0.0, 0.0, 0.0);
    // The pommel, from which it is measured.
    let pommel = w.choose(&[0, 1, 2]);
    let top = if short { 0.022 } else { 0.036 };
    match pommel {
        _ if make == Make::Modern => w.m.turned(
            TRIM,
            a,
            &[(r * 0.9, 0.0), (r * 1.1, 0.003), (r * 1.1, top * 0.4)],
        ),
        // A wheel on edge.
        0 => w.m.turned(
            TRIM,
            a.go(0.0, top * 0.5, -0.009).pitch(FRAC_PI_2),
            &[
                (top * 0.38, 0.0),
                (top * 0.6, 0.004),
                (top * 0.6, 0.014),
                (top * 0.38, 0.018),
            ],
        ),
        1 => {
            let ball = flowing(
                &[(0.002, 0.0), (0.017, top * 0.4), (0.009, top)],
                w.m.smooth() * 2,
            );
            w.m.turned(TRIM, a, &ball);
        }
        _ => {
            w.m.turned(TRIM, a, &[(0.006, 0.0), (0.019, top * 0.45), (0.011, top)])
        }
    }
    let foot = if make == Make::Modern { top * 0.4 } else { top };
    w.bound(slot, a.go(0.0, foot, 0.0), grip, r);
    let hilt = foot + grip;
    let g = a.go(0.0, hilt, 0.0);
    let span = if short { 0.036 } else { w.size.x / 2.0 };
    let t = 0.011 * w.stout.sqrt();
    let sweep = w.choose(&[0.0, 0.18, -0.12]);
    let reach = match guard {
        Guard::None => {
            w.m.board(TRIM, g.go(0.0, 0.003, 0.0), wide * 1.05, 0.008, 0.02);
            wide * 0.55
        }
        Guard::Cross => {
            let bar: Vec<DVec3> = (-3..=3)
                .map(|i| {
                    let x = f64::from(i) / 3.0;
                    DVec3::new(x * span, t / 2.0 + sweep * span * x * x, 0.0)
                })
                .collect();
            w.m.swept(
                TRIM,
                g,
                &bar,
                &rounded(DVec2::new(t * 0.62, t * 0.55), 0.002, 1),
                DVec3::Y,
                false,
                &|k| 1.15 - 0.5 * (4.0 * k * (1.0 - k)).min(1.0) * f64::from(sweep == 0.0) * 0.3,
            );
            w.m.board(TRIM, g.go(0.0, t / 2.0, 0.0), wide * 1.1, t * 1.5, 0.024);
            span
        }
        Guard::Disc => {
            let r = (span * 0.42).max(0.03);
            w.m.turned(
                TRIM,
                g,
                &[(r * 0.94, 0.0), (r, 0.0015), (r, 0.0045), (r * 0.94, 0.006)],
            );
            r
        }
        Guard::Basket => {
            let r = (span * 0.5).max(0.045);
            let cup = [
                (0.012, 0.0),
                (r * 0.62, 0.004),
                (r * 0.95, -0.012),
                (r, -0.022),
                (r * 0.985, -0.022),
                (r * 0.6, 0.0),
                (0.012, -0.003),
            ];
            let cup = cup.map(|(r, y)| (r, y)).to_vec();
            w.m.lathe(TRIM, g, &cup, w.m.round(r), [false; 2]);
            // Bars down to the pommel, on the side of the edge.
            for (i, k) in [0.0, 0.55, -0.55].into_iter().enumerate() {
                let bar = |m: &mut super::Maker| {
                    let (s, c) = sin_cos(k);
                    let out = DVec3::new(c, 0.0, s);
                    let path = curve(
                        &[
                            out * r * 0.95 + DVec3::new(0.0, -0.015, 0.0),
                            out * r * 0.98 + DVec3::new(0.0, -grip * 0.45, 0.0),
                            out * r * 0.62 + DVec3::new(0.0, -grip * 0.85, 0.0),
                            DVec3::new(0.012, -grip - foot * 0.4, 0.0),
                        ],
                        3,
                    );
                    m.rod(TRIM, g, &path, 0.0032);
                };
                if i == 0 { bar(&mut w.m) } else { w.m.fine(bar) }
            }
            r
        }
    };
    let blade = (long - hilt).max(0.05);
    let groove = match (shape, make) {
        (Blade::Needle, _) | (_, Make::Modern | Make::Rustic) => 0.0,
        _ => w.choose(&[0.62, 0.0, 0.8]),
    };
    let e = Edge {
        long: blade,
        wide,
        thick: if short { 0.005 } else { 0.0065 } * if shape == Blade::Needle { 1.6 } else { 1.0 },
        shape,
        curve: curve_by,
        groove,
    };
    w.blade(g, &e);
    w.grasp(a.go(0.0, foot, 0.0), grip, 2.0 * r, FRAC_PI_2);
    let ends: Vec<f64> = (0..=8).flat_map(|i| e.at(f64::from(i) / 8.0)).collect();
    let lo = ends.iter().copied().fold(f64::MAX, f64::min);
    let hi = ends.iter().copied().fold(f64::MIN, f64::max);
    w.strikes(
        "edge",
        g,
        (lo + hi) / 2.0,
        DVec3::new(hi - lo, blade, e.thick),
    );
    let deep = if matches!(guard, Guard::Disc | Guard::Basket) {
        2.0 * reach
    } else {
        0.026
    };
    w.m.solid(
        a.go(0.0, (hilt + t) / 2.0, 0.0),
        2.0 * reach,
        hilt + t,
        deep,
    );
}

fn hafted(w: &mut Work<'_>) {
    let (make, long) = (w.make(), w.size.y);
    let axe = w.d.kind == Kind::Axe;
    let head = if axe {
        w.head(match make {
            Make::Rustic => &[Head::Bearded, Head::Single],
            Make::Classic => &[Head::Double, Head::Bearded],
            _ => &[Head::Single, Head::Single, Head::Bearded],
        })
    } else {
        w.head(match make {
            Make::Rustic => &[Head::Spiked, Head::Ball],
            Make::Classic => &[Head::Flanged, Head::Hammer],
            _ => &[Head::Hammer, Head::Flanged, Head::Spiked],
        })
    };
    let r = 0.0165 * w.stout.sqrt() * (long / 0.75).clamp(0.7, 1.35).sqrt();
    let a = at(0.0, 0.0, 0.0);
    let steel = matches!(make, Make::Industrial) && !axe || make == Make::Modern;
    let slot = if steel { METAL } else { MAIN };
    let bow = if axe && !steel { long * 0.012 } else { 0.0 };
    w.haft(slot, a, long * 0.985, r, bow);
    let hands = if w.d.weapon.grip > 0.0 {
        w.d.weapon.grip.min(long * 0.7)
    } else {
        (long * 0.2).clamp(0.1, 0.3)
    };
    let foot = long * 0.04;
    if w.choose(&[true, false]) || steel {
        w.finish(SOFT, Stuff::Leather);
        w.bound(SOFT, a.go(0.0, foot, 0.0), hands, r * 1.24);
    }
    w.grasp(a.go(0.0, foot, 0.0), hands, 2.0 * r, FRAC_PI_2);
    if long > 0.95 {
        // The other hand, further up.
        w.grasp(a.go(0.0, long * 0.5, 0.0), hands, 2.0 * r, FRAC_PI_2);
    }
    w.m.band(METAL, a.go(0.0, 0.012, 0.0), r * 1.12, 0.02, 0.002, 0.0, 0);
    let reach = w.size.x * if axe { 0.82 } else { 0.5 };
    let (tall, lo, hi);
    match head {
        Head::Double => {
            tall = (reach * 1.45).min(long * 0.4);
            let h = a.go(0.0, long - tall * 0.5, 0.0);
            let each = reach * 0.62;
            w.bit(h, each, tall, 0.0, r * 0.82);
            w.bit(h.yaw(PI), each, tall, 0.0, r * 0.82);
            (lo, hi) = (-each, each);
        }
        Head::Single | Head::Bearded => {
            let beard = if head == Head::Bearded {
                reach * 0.42
            } else {
                0.0
            };
            let up = (reach * 0.78).min(long * 0.34);
            tall = up + beard;
            let h = a.go(0.0, long - up * 0.5, 0.0);
            w.bit(h, reach, up, beard, r * 0.82);
            (lo, hi) = (-r * 1.4, reach);
        }
        Head::Hammer => {
            tall = (reach * 0.72).clamp(0.03, 0.14);
            let h = a.go(0.0, long - tall * 0.5, 0.0);
            let face = tall * 0.92;
            w.m.beam(
                METAL,
                h,
                DVec3::new(-reach * 0.35, 0.0, 0.0),
                DVec3::new(reach * 0.72, 0.0, 0.0),
                DVec2::splat(face * 0.72),
                DVec2::splat(face * 0.72),
            );
            w.m.beam(
                METAL,
                h,
                DVec3::new(reach * 0.7, 0.0, 0.0),
                DVec3::new(reach, 0.0, 0.0),
                DVec2::splat(face),
                DVec2::splat(face * 0.94),
            );
            w.spike(
                METAL,
                h.go(-reach * 0.33, 0.0, 0.0).roll(FRAC_PI_2 + 0.12),
                face * 0.36,
                reach * 0.95,
            );
            if long < 0.95 {
                w.spike(METAL, h.go(0.0, face * 0.3, 0.0), face * 0.2, face * 0.62);
            }
            (lo, hi) = (-reach * 1.25, reach);
        }
        _ => {
            tall = (reach * 2.1).min(long * 0.4);
            let h = a.go(0.0, long - tall * 0.5, 0.0);
            let ribs = matches!(head, Head::Flanged);
            let core = if ribs { reach * 0.45 } else { reach * 0.72 };
            let ball = flowing(
                &[
                    (r, -tall * 0.5),
                    (core * 0.86, -tall * 0.22),
                    (core, 0.0),
                    (core * 0.8, tall * 0.26),
                    (core * 0.12, tall * 0.44),
                ],
                w.m.smooth(),
            );
            w.m.turned(METAL, h, &ball);
            if ribs {
                let count = if w.d.count > 0 {
                    w.d.count
                } else {
                    w.choose(&[7, 6, 8])
                };
                let rib = [
                    DVec2::new(core * 0.5, -tall * 0.42),
                    DVec2::new(reach * 0.72, -tall * 0.24),
                    DVec2::new(reach, tall * 0.08),
                    DVec2::new(reach * 0.7, tall * 0.34),
                    DVec2::new(core * 0.4, tall * 0.38),
                ];
                for i in 0..count {
                    let turn = TAU * f64::from(i) / f64::from(count);
                    w.m.cut(METAL, h.yaw(turn), &rib, 0.0065);
                }
            } else if head == Head::Spiked {
                for ring in [-0.6, 0.0, 0.6_f64] {
                    let n = if ring == 0.0 { 8 } else { 5 };
                    for i in 0..n {
                        let turn = TAU * (f64::from(i) + ring.abs()) / f64::from(n);
                        let (s, c) = sin_cos(ring);
                        let p = h
                            .yaw(turn)
                            .go(c * core * 0.93, s * core * 1.15, 0.0)
                            .roll(ring - FRAC_PI_2);
                        w.spike(METAL, p, reach * 0.12, reach * 0.36);
                    }
                }
            }
            (lo, hi) = (-reach, reach);
        }
    }
    let deep = match head {
        Head::Single | Head::Double | Head::Bearded => 2.4 * r,
        Head::Hammer => tall,
        _ => 2.0 * reach,
    };
    w.strikes(
        "head",
        a.go(0.0, long - tall, 0.0),
        (lo + hi) / 2.0,
        DVec3::new(hi - lo, tall, deep),
    );
    w.m.solid(a.go(0.0, long / 2.0, 0.0), 2.3 * r, long, 2.0 * r);
}

fn spear(w: &mut Work<'_>) {
    let (make, long) = (w.make(), w.size.y);
    let head = w.head(match make {
        Make::Classic => &[Head::Halberd, Head::Leaf],
        Make::Rustic => &[Head::Leaf, Head::Barbed],
        _ => &[Head::Leaf, Head::Leaf, Head::Trident],
    });
    let r = 0.0145 * w.stout.sqrt();
    let a = at(0.0, 0.0, 0.0);
    let drawn = w.about(0.3, 0.12) * (long / 2.1).clamp(0.4, 1.15);
    let tip = drawn.min(long * 0.4);
    let neck = long - tip;
    let slot = if make == Make::Modern { METAL } else { MAIN };
    w.haft(slot, a.go(0.0, 0.02, 0.0), neck - 0.02, r, 0.0);
    w.m.turned(METAL, a, &[(0.003, 0.0), (r * 1.2, 0.05), (r * 1.2, 0.08)]);
    let s = a.go(0.0, neck, 0.0);
    w.m.turned(
        METAL,
        s,
        &[(r * 1.3, -0.09), (r * 1.2, -0.02), (r * 0.6, 0.035)],
    );
    let half = w.size.x / 2.0;
    let leaf = |long: f64, wide: f64| Edge {
        long,
        wide,
        thick: 0.009,
        shape: w.d.weapon.blade.unwrap_or(Blade::Leaf),
        curve: w.d.weapon.curve.unwrap_or(0.0),
        groove: 0.0,
    };
    let (lo, hi) = match head {
        Head::Trident => {
            let (side, mid) = (leaf(tip * 0.62, 0.026), leaf(tip * 0.86, 0.028));
            w.m.beam(
                METAL,
                s.go(0.0, tip * 0.12, 0.0),
                DVec3::new(-half * 1.05, 0.0, 0.0),
                DVec3::new(half * 1.05, 0.0, 0.0),
                DVec2::splat(0.012),
                DVec2::splat(0.012),
            );
            for x in [-1.0, 1.0] {
                w.m.pole(
                    METAL,
                    s,
                    DVec3::new(x * half, tip * 0.12, 0.0),
                    DVec3::new(x * half, tip * 0.36, 0.0),
                    0.006,
                    0.005,
                );
                w.blade(s.go(x * half, tip * 0.34, 0.0), &side);
            }
            w.blade(s.go(0.0, tip * 0.14, 0.0), &mid);
            (-half - 0.013, half + 0.013)
        }
        Head::Halberd => {
            let point = leaf(tip * 0.62, 0.03);
            w.m.beam(
                METAL,
                s,
                DVec3::new(0.0, -0.05, 0.0),
                DVec3::new(0.0, tip * 0.4, 0.0),
                DVec2::splat(0.022),
                DVec2::splat(0.016),
            );
            w.blade(s.go(0.0, tip * 0.38, 0.0), &point);
            let reach = half.max(0.03) * 3.4;
            w.bit(s.go(0.0, tip * 0.16, 0.0), reach, tip * 0.66, 0.0, 0.009);
            w.spike(
                METAL,
                s.go(-0.008, tip * 0.16, 0.0).roll(FRAC_PI_2 + 0.15),
                0.012,
                reach * 0.85,
            );
            (-reach * 0.86, reach)
        }
        _ => {
            let blade = leaf(tip, 2.0 * half * 0.72);
            w.blade(s, &blade);
            if head == Head::Barbed {
                for x in [-1.0, 1.0] {
                    let barb = leaf(tip * 0.36, 0.02);
                    w.blade(s.go(x * 0.006, tip * 0.3, 0.0).roll(x * 2.35), &barb);
                }
            }
            (-half * 0.9, half * 0.9)
        }
    };
    let hands = if w.d.weapon.grip > 0.0 {
        w.d.weapon.grip.min(long * 0.5)
    } else {
        0.16
    };
    for (i, y) in [long * 0.5, long * 0.24].into_iter().enumerate() {
        if i == 0 && make != Make::Rustic {
            w.finish(SOFT, Stuff::Leather);
            w.bound(SOFT, a.go(0.0, y - hands / 2.0, 0.0), hands, r * 1.12);
        }
        w.grasp(a.go(0.0, y - hands / 2.0, 0.0), hands, 2.0 * r, FRAC_PI_2);
    }
    w.strikes("point", s, (lo + hi) / 2.0, DVec3::new(hi - lo, tip, 0.018));
    w.m.solid(a.go(0.0, neck / 2.0, 0.0), 2.6 * r, neck, 2.6 * r);
}

fn staff(w: &mut Work<'_>) {
    let (make, long) = (w.make(), w.size.y);
    let head = w.head(match make {
        Make::Rustic => &[Head::Crook, Head::Orb],
        Make::Country => &[Head::Knob, Head::Crook],
        Make::Classic => &[Head::Orb, Head::Knob],
        _ => &[Head::Knob],
    });
    let a = at(0.0, 0.0, 0.0);
    let r = 0.0155 * w.stout.sqrt();
    let half = w.size.x / 2.0;
    let gnarl = if make == Make::Rustic { 0.012 } else { 0.0 };
    let steps = w.m.smooth();
    let neck = long - 2.0 * half * if head == Head::Knob { 0.8 } else { 1.0 };
    let mut path: Vec<DVec3> = (0..=7)
        .map(|i| {
            let by = if i == 0 || i == 7 { 0.0 } else { gnarl };
            DVec3::new(w.m.stray(by), neck * f64::from(i) / 7.0, w.m.stray(by))
        })
        .collect();
    if head == Head::Crook {
        // Round and in on itself.
        for i in 1..=9 {
            let t = f64::from(i) / 9.0;
            let (s, c) = sin_cos(-PI + 1.45 * PI * t);
            let k = half * (1.0 - 0.3 * t);
            path.push(DVec3::new(half + c * k, neck - s * k * 1.05, 0.0));
        }
    }
    let slot = if make == Make::Industrial {
        METAL
    } else {
        MAIN
    };
    let n = w.m.round(r).max(7);
    let thin = path.len() as f64;
    w.m.swept(
        slot,
        a,
        &curve(&path, steps),
        &circle(r, n),
        DVec3::ZERO,
        false,
        &|t| 0.86 + 0.24 * t - 0.45 * f64::from(head == Head::Crook) * (t - 8.0 / thin).max(0.0),
    );
    if make != Make::Rustic {
        w.m.turned(
            METAL,
            a,
            &[(r * 0.8, 0.0), (r * 1.05, 0.006), (r * 1.05, 0.07)],
        );
        w.m.band(
            METAL,
            a.go(0.0, neck - 0.02, 0.0),
            r * 1.1,
            0.03,
            0.002,
            0.0,
            0,
        );
    }
    let top = a.go(0.0, neck, 0.0);
    match head {
        Head::Knob => {
            let knob = flowing(
                &[
                    (r * 1.1, -half * 0.2),
                    (half * 0.95, half * 0.75),
                    (half * 0.6, half * 1.4),
                    (0.0, half * 1.6),
                ],
                w.m.smooth(),
            );
            let of = if make == Make::Classic { TRIM } else { slot };
            if of == TRIM {
                w.finish(TRIM, Stuff::Brass);
            }
            w.m.turned(of, top, &knob);
        }
        Head::Crook => {}
        _ => {
            // Lit by how full it is.
            let lit = w.d.filled > 0.0;
            let tint = w.choose(&[
                rgb(0.12, 0.5, 0.75),
                rgb(0.55, 0.12, 0.08),
                rgb(0.16, 0.6, 0.22),
                rgb(0.45, 0.2, 0.7),
            ]);
            let of = if lit { GLOW } else { GLASS };
            w.coloured(of, if lit { Stuff::Light } else { Stuff::Glass }, tint);
            let stone = half * 0.62;
            let ball: Vec<(f64, f64)> = (0..=8)
                .map(|i| {
                    let (s, c) = sin_cos(PI * f64::from(i) / 8.0);
                    (stone * s, half - stone * c)
                })
                .collect();
            w.m.turned(of, top, &ball);
            let claws = 4;
            for i in 0..claws {
                let c = top.yaw(TAU * (f64::from(i) + 0.5) / f64::from(claws));
                let p = |x: f64, y: f64| DVec3::new(x * half, y * half, 0.0);
                let bent = curve(
                    &[p(0.2, -0.3), p(0.72, 0.4), p(0.78, 1.1), p(0.36, 1.75)],
                    3,
                );
                w.m.swept(
                    if make == Make::Rustic { MAIN } else { METAL },
                    c,
                    &bent,
                    &circle(half * 0.12, 5),
                    DVec3::Z,
                    false,
                    &|t| 1.15 - 0.85 * t,
                );
            }
            if lit {
                w.m.lamps.push(super::Lamp {
                    position: DVec3::new(0.0, neck + half, 0.0),
                    aim: None,
                    color: tint / tint.max_element(),
                    candela: 14.0 * w.d.filled,
                    radius: stone,
                });
            }
            w.m.spot(
                "stone",
                Use::Emit,
                top.go(0.0, half, 0.0),
                DVec3::splat(2.0 * stone),
            );
        }
    }
    let hands = 0.14;
    for y in [long * 0.62, long * 0.4] {
        w.grasp(a.go(0.0, y - hands / 2.0, 0.0), hands, 2.0 * r, 0.0);
    }
    let x = if head == Head::Crook { half } else { 0.0 };
    w.strikes(
        "head",
        a.go(0.0, neck, 0.0),
        x,
        DVec3::new(
            2.0 * half,
            long - neck,
            if head == Head::Crook {
                2.4 * r
            } else {
                2.0 * half
            },
        ),
    );
    w.m.solid(a.go(0.0, neck / 2.0, 0.0), 2.4 * r, neck, 2.4 * r);
}

/// A bow's limb from its riser, `t` 0 to 1: how far up and how far on.
struct Limb {
    half: f64,
    /// Where the riser ends, as a share.
    from: f64,
    deep: f64,
    /// Tips that turn on again.
    recurve: f64,
    drawn: f64,
}

impl Limb {
    fn at(&self, t: f64) -> DVec2 {
        let k = ((t - self.from) / (1.0 - self.from)).max(0.0);
        let back = self.deep * k * k * (1.0 + self.drawn * 1.25);
        let on = self.recurve * self.deep * pow(((k - 0.66) / 0.34).max(0.0), 2.0);
        DVec2::new(on - back, self.half * t * (1.0 - 0.13 * self.drawn * k * k))
    }
}

fn bow(w: &mut Work<'_>) {
    let make = w.make();
    let a = at(0.0, w.size.y / 2.0, 0.0);
    let recurve = match make {
        Make::Classic | Make::Modern => 0.85,
        Make::Rustic => w.choose(&[0.0, 0.5]),
        _ => w.choose(&[0.0, 0.0, 0.6]),
    };
    let limb = Limb {
        half: w.size.y / 2.0,
        from: 0.13,
        deep: w.about(0.17, 0.1) * (w.size.y / 1.5),
        recurve,
        drawn: w.d.open,
    };
    let at_rest = Limb { drawn: 0.0, ..limb };
    let n = if w.m.detail < 0.5 { 8 } else { 22 };
    let path: Vec<DVec3> = (-n..=n)
        .map(|i| {
            let t = f64::from(i) / f64::from(n);
            let p = limb.at(t.abs());
            DVec3::new(0.0, p.y * t.signum(), p.x)
        })
        .collect();
    let wide = 0.0165 * w.stout.sqrt();
    let steel = matches!(make, Make::Industrial | Make::Modern);
    let section = rounded(DVec2::new(wide, wide * 0.42), wide * 0.25, 1);
    w.m.swept(
        if steel { GOODS } else { MAIN },
        a,
        &path,
        &section,
        DVec3::Z,
        false,
        &|t| {
            let k = (2.0 * t - 1.0).abs();
            1.0 - 0.52 * k * k
        },
    );
    if steel {
        // Laminated limbs on a cast riser.
        w.coloured(GOODS, Stuff::Plastic, DVec3::splat(0.05));
    }
    let hand = 0.11;
    let riser = |k: f64| k * w.size.y * 0.5;
    let grip = [
        DVec2::new(-0.012, riser(-0.2)),
        DVec2::new(0.01, riser(-0.2)),
        DVec2::new(0.019, riser(-0.06)),
        DVec2::new(0.012, 0.0),
        DVec2::new(0.02, riser(0.07)),
        DVec2::new(0.01, riser(0.2)),
        DVec2::new(-0.012, riser(0.2)),
        DVec2::new(-0.026, riser(0.08)),
        DVec2::new(-0.021, 0.0),
        DVec2::new(-0.03, riser(-0.08)),
    ];
    if make != Make::Rustic {
        w.m.cut(if steel { METAL } else { MAIN }, a, &grip, wide * 1.5);
    }
    w.finish(SOFT, Stuff::Leather);
    w.bound(SOFT, a.go(0.0, -hand / 2.0, -0.004), hand, wide * 1.12);
    // The string: from nock to nock, or back to the hand that draws it.
    w.coloured(TRIM, Stuff::Cloth, rgb(0.3, 0.26, 0.18));
    // Where a limb turns on again the string lies along its back.
    let laid = |l: &Limb| {
        (10..=20)
            .map(|i| l.at(f64::from(i) * 0.04925))
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .expect("some")
            - DVec2::new(wide * 0.3, 0.0)
    };
    let (tip, off, rest) = (limb.at(0.985), laid(&limb), laid(&at_rest));
    let pull = 0.52 * w.size.y / 1.5;
    let nock = rest.x - pull * w.d.open;
    let up = [
        DVec3::new(0.0, 0.0, nock),
        DVec3::new(0.0, off.y, off.x),
        DVec3::new(0.0, tip.y, tip.x),
    ];
    for s in up.windows(2) {
        for k in [1.0, -1.0] {
            let flip = DVec3::new(1.0, k, 1.0);
            w.m.pole(TRIM, a, s[0] * flip, s[1] * flip, 0.0014, 0.0014);
        }
    }
    // The arrow lies over the hand.
    let rise = hand / 2.0 + 0.006;
    w.grasp(a.go(0.0, -hand / 2.0, 0.0), hand, 2.0 * wide, 0.0);
    let hold = |w: &mut Work<'_>, name: &str, z: f64, y: f64, kind| {
        w.m.spot(name, kind, a.go(0.0, y, z), DVec3::splat(0.03));
    };
    hold(w, "string", nock, 0.0, Use::Hold);
    hold(w, "arrow", nock, rise, Use::Mount);
    let deep = rest.x.abs().max(limb.deep * 1.02);
    w.m.solid(
        a.go(0.0, 0.0, 0.02 - (deep + 0.02) / 2.0),
        2.0 * wide,
        w.size.y,
        deep + 0.02,
    );
}

fn crossbow(w: &mut Work<'_>) {
    let make = w.make();
    let (long, span) = (w.size.z, w.size.x / 2.0);
    let a = at(0.0, 0.0, 0.0);
    let steel = matches!(make, Make::Industrial | Make::Modern);
    let thick = 0.036 * w.stout.sqrt();
    let z = |k: f64| (k - 0.5) * long;
    let p = |k: f64, y: f64| DVec2::new(z(k), y);
    // The tiller: a butt behind, thin where the hand goes round it.
    let tiller = [
        p(0.0, -0.095),
        p(0.03, -0.1),
        p(0.2, -0.05),
        p(0.34, -0.042),
        p(0.62, -0.04),
        p(0.94, -0.026),
        p(0.94, 0.0),
        p(0.3, 0.0),
        p(0.18, -0.008),
        p(0.0, 0.004),
    ];
    w.m.cut(MAIN, a, &tiller, thick);
    let nut = z(0.42);
    let bow = z(0.9);
    w.m.board(
        METAL,
        a.go(0.0, 0.001, (nut + bow) / 2.0),
        thick * 0.5,
        0.003,
        bow - nut,
    );
    // The prod, bent further when it is spanned.
    let spanned = w.d.open.max(f64::from(w.d.filled > 0.0));
    let back = 0.2 * span * 2.0 * (1.0 + 0.55 * spanned);
    let reach = span * (1.0 - 0.07 * spanned);
    let n = if w.m.detail < 0.5 { 4 } else { 10 };
    let prod: Vec<DVec3> = (-n..=n)
        .map(|i| {
            let t = f64::from(i) / f64::from(n);
            DVec3::new(reach * t, -0.012, bow - back * t * t)
        })
        .collect();
    let limb = rounded(DVec2::new(0.006, 0.017), 0.003, 1);
    let slot = if steel || make == Make::Classic {
        METAL
    } else {
        TRIM
    };
    if slot == TRIM {
        w.finish(TRIM, Stuff::Oak);
    }
    w.m.swept(slot, a, &prod, &limb, DVec3::Y, false, &|t| {
        1.0 - 0.45 * pow(2.0 * t - 1.0, 2.0)
    });
    w.m.board(
        METAL,
        a.go(0.0, -0.012, bow - 0.012),
        thick * 1.25,
        0.05,
        0.03,
    );
    // A stirrup to span it by.
    let s = 0.032;
    let foot = |x: f64, z: f64| DVec3::new(x * s, -0.014, bow + z);
    let loop_ = curve(
        &[
            foot(-0.6, 0.0),
            foot(-1.0, 0.03),
            foot(-0.8, 0.075),
            foot(0.8, 0.075),
            foot(1.0, 0.03),
            foot(0.6, 0.0),
        ],
        3,
    );
    w.m.rod(METAL, a, &loop_, 0.0042);
    // The string over the nut or at rest.
    w.coloured(SOFT, Stuff::Cloth, rgb(0.3, 0.26, 0.18));
    let tips = bow - back;
    let caught = tips + (nut - tips) * spanned;
    for x in [-1.0, 1.0] {
        w.m.pole(
            SOFT,
            a,
            DVec3::new(x * reach * 0.985, -0.006, tips),
            DVec3::new(0.0, 0.006, caught),
            0.0022,
            0.0022,
        );
    }
    w.m.turned(
        METAL,
        a.go(-thick * 0.22, -0.002, nut).roll(-FRAC_PI_2),
        &[(0.012, 0.0), (0.012, thick * 0.44)],
    );
    if w.d.filled > 0.0 {
        w.shaft(a.go(0.0, 0.007, nut), (bow - nut) * 1.12, 0.0048);
    }
    w.m.moving(
        "trigger",
        false,
        DVec3::new(0.0, -0.04, z(0.36)),
        DVec3::X,
        0.3,
    );
    let lever = [
        DVec3::new(0.0, -0.035, z(0.36)),
        DVec3::new(0.0, -0.07, z(0.34)),
        DVec3::new(0.0, -0.09, z(0.24)),
    ];
    w.m.rod(METAL, a, &curve(&lever, 3), 0.004);
    w.m.on = None;
    w.m.spot(
        "grip",
        Use::Hold,
        a.go(0.0, -0.035, z(0.27)),
        DVec3::new(thick, 0.07, 0.1),
    );
    w.m.spot(
        "fore",
        Use::Hold,
        a.go(0.0, -0.03, z(0.66)),
        DVec3::new(thick, 0.05, 0.12),
    );
    w.m.spot(
        "bolt",
        Use::Mount,
        a.go(0.0, 0.007, nut),
        DVec3::splat(0.02),
    );
    w.m.spot(
        "muzzle",
        Use::Emit,
        a.go(0.0, 0.007, bow),
        DVec3::splat(0.02),
    );
    w.m.solid(a.go(0.0, -0.045, 0.0), thick, 0.115, long);
    w.m.solid(
        a.go(0.0, -0.01, bow - 0.1 * 2.0 * span),
        2.0 * span,
        0.036,
        0.22 * 2.0 * span,
    );
}

impl Work<'_> {
    /// An arrow from its nock at `a` along +z.
    pub(super) fn shaft(&mut self, a: At, long: f64, r: f64) {
        let n = if self.m.far() { 4 } else { 6 };
        self.m.tint = DVec3::splat(1.1);
        self.m.swept(
            MAIN,
            a,
            &[DVec3::ZERO, DVec3::new(0.0, 0.0, long - 0.03)],
            &circle(r, n),
            DVec3::Y,
            false,
            &|_| 1.0,
        );
        self.m.tint = DVec3::ONE;
        let head = Edge {
            long: 0.045,
            wide: 0.021,
            thick: 0.006,
            shape: self.d.weapon.blade.unwrap_or(Blade::Leaf),
            curve: 0.0,
            groove: 0.0,
        };
        self.blade(a.go(0.0, 0.0, long - 0.045).pitch(FRAC_PI_2), &head);
        let feather = self.dye(1.0);
        self.coloured(GOODS, Stuff::Paper, DVec3::ONE);
        let vane = [
            DVec2::new(0.022, 0.0),
            DVec2::new(0.115, 0.0),
            DVec2::new(0.09, 0.0085),
            DVec2::new(0.028, 0.012),
        ];
        for i in 0..3 {
            self.m.tint = if i == 0 { DVec3::splat(0.75) } else { feather };
            let turn = a.roll(TAU * f64::from(i) / 3.0).go(0.0, r * 0.8, 0.0);
            self.m.cut(GOODS, turn, &vane, 0.0008);
        }
        self.m.tint = DVec3::ONE;
    }
}

fn arrow(w: &mut Work<'_>) {
    let long = w.size.z;
    let count = w.d.count.max(1);
    let r = 0.0042;
    // A sheaf packs round the first.
    let mut wide = 0.013_f64;
    for i in 0..count {
        let ring = (f64::from(i).sqrt() * 1.02).min(8.0);
        let (s, c) = sin_cos(f64::from(i) * 2.399_963);
        let out = if i == 0 { 0.0 } else { 0.011 * ring };
        wide = wide.max(out + 0.013);
        let slip = if i == 0 { 0.0 } else { w.m.unit() * 0.02 };
        let a = at(out * c, out * s, slip - long / 2.0).roll(f64::from(i) * 1.3);
        w.shaft(a, long - slip, r);
    }
    let a = at(0.0, 0.0, 0.0);
    if count > 2 {
        w.coloured(SOFT, Stuff::Leather, rgb(0.12, 0.07, 0.04));
        for z in [-0.16, 0.2] {
            w.m.band(
                SOFT,
                a.go(0.0, 0.0, z * long).pitch(FRAC_PI_2),
                wide - 0.006,
                0.02,
                0.0025,
                0.0,
                0,
            );
        }
    }
    w.m.spot(
        "nock",
        Use::Hold,
        a.go(0.0, 0.0, -long / 2.0),
        DVec3::splat(0.03),
    );
    w.m.spot(
        "point",
        Use::Strike,
        a.go(0.0, 0.0, long / 2.0 - 0.045).pitch(FRAC_PI_2),
        DVec3::new(0.021, 0.045, 0.006),
    );
    w.m.solid(a, 2.0 * wide, 2.0 * wide, long);
}

fn shield(w: &mut Work<'_>) {
    let make = w.make();
    let half = DVec2::new(w.size.x, w.size.y) / 2.0;
    let of: &[Outline] = match make {
        Make::Rustic | Make::Country => &[Outline::Round, Outline::Pointed, Outline::Oval],
        Make::Classic => &[Outline::Pointed, Outline::Oval],
        _ => &[Outline::Rect],
    };
    let drawn = w.choose(of);
    let shape = w.d.top.outline.unwrap_or(drawn);
    let half = match (shape, w.d.size.y > 0.0) {
        (Outline::Round, _) => DVec2::splat(half.x),
        (Outline::Rect, false) => DVec2::new(half.x, half.y * 1.3),
        _ => half,
    };
    let n = if w.m.detail < 0.5 { 14 } else { 36 };
    let rim = quartered(&super::tables::outline(shape, half, 0.06, n));
    let t = if w.d.top.thickness > 0.0 {
        w.d.top.thickness
    } else {
        0.011 * w.stout.sqrt()
    };
    let bulge = w.about(w.size.z * 0.62, 0.2);
    let dome = matches!(shape, Outline::Round | Outline::Octagon);
    let a = at(0.0, half.y, 0.0);
    // How far it stands forward of its rim.
    let lift = |p: DVec2| {
        let k = p / half;
        if dome {
            bulge * (1.0 - k.length_squared().min(1.0))
        } else {
            bulge * (1.0 - k.x * k.x)
        }
    };
    let clear = make == Make::Modern;
    let steel = make == Make::Industrial;
    let paint = w.choose(&[true, true, false]);
    let slot = if clear {
        w.coloured(GLASS, Stuff::Glass, rgb(0.6, 0.68, 0.7));
        GLASS
    } else if steel {
        METAL
    } else {
        if paint {
            w.finish(MAIN, Stuff::Painted);
        }
        MAIN
    };
    let other = w.dye(1.0);
    // Halves, quarters or plain, in a second colour.
    let device = if paint && !steel && !clear {
        w.choose(&[2, 1, 0, 2])
    } else {
        0
    };
    let base = w
        .finishes
        .iter()
        .find(|f| f.slot == MAIN)
        .map_or(DVec3::ONE, |f| f.color);
    let second = other / base.max(DVec3::splat(0.02));
    let rings = if w.m.detail < 0.5 { 2 } else { 5 };
    let m = rim.len();
    for front in [true, false] {
        let z = if front { t } else { 0.0 };
        let rows: Vec<Vec<DVec3>> = (0..=rings)
            .map(|i| {
                let k = f64::from(i) / f64::from(rings);
                let mut row: Vec<DVec3> = (0..=m)
                    .map(|j| {
                        let p = rim[j % m] * k;
                        DVec3::new(p.x, p.y, lift(p) + z)
                    })
                    .collect();
                if front {
                    row.reverse();
                }
                row
            })
            .collect();
        let grid = Grid {
            points: &rows,
            face: &|i, j| {
                let p = (rows[i][j] + rows[i + 1][j + 1] + rows[i + 1][j]) / 3.0;
                let on = match device {
                    1 => p.x > 0.0,
                    2 => p.x * p.y > 0.0,
                    _ => false,
                };
                let c = if !front {
                    DVec3::splat(0.6)
                } else if on {
                    second
                } else {
                    DVec3::ONE
                };
                (slot, c)
            },
        };
        w.m.grids(a, &[grid]);
    }
    let edge: Vec<DVec3> = rim
        .iter()
        .map(|p| DVec3::new(p.x, p.y, lift(*p) + t / 2.0))
        .collect();
    let bound = make != Make::Rustic;
    if !bound {
        w.finish(TRIM, Stuff::Leather);
    }
    w.m.swept(
        if bound { METAL } else { TRIM },
        a,
        &edge,
        &rounded(DVec2::new(t * 0.62, t * 0.85), t * 0.3, 1),
        DVec3::Z,
        true,
        &|_| 1.0,
    );
    let mid = lift(DVec2::ZERO);
    let boss = matches!(shape, Outline::Round | Outline::Oval) || make == Make::Rustic;
    let mut high = mid + t;
    if boss && !clear {
        let r = half.min_element() * 0.27;
        let cup = flowing(
            &[
                (r * 1.3, 0.0),
                (r, 0.008),
                (r * 0.72, r * 0.5),
                (0.0, r * 0.68),
            ],
            w.m.smooth(),
        );
        w.m.lathe(
            METAL,
            a.go(0.0, 0.0, mid + t - 0.006).pitch(FRAC_PI_2),
            &cup,
            w.m.round(r),
            [false; 2],
        );
        for i in 0..8 {
            let (s, c) = sin_cos(TAU * f64::from(i) / 8.0);
            let p = DVec2::new(c, s) * r * 1.16;
            w.m.nail(
                METAL,
                a.go(p.x, p.y, lift(p) + t + 0.003).pitch(FRAC_PI_2),
                0.006,
            );
        }
        high += r * 0.68;
    }
    // A bar for the hand and a strap for the arm.
    let grip = 0.13;
    let behind = mid - 0.045;
    let bar = [
        DVec3::new(-grip * 0.75, 0.0, lift(DVec2::new(grip * 0.75, 0.0))),
        DVec3::new(-grip * 0.55, 0.0, behind),
        DVec3::new(grip * 0.55, 0.0, behind),
        DVec3::new(grip * 0.75, 0.0, lift(DVec2::new(grip * 0.75, 0.0))),
    ];
    w.m.rod(METAL, a, &bar, 0.008);
    w.m.spot(
        "grip",
        Use::Hold,
        a.go(0.0, 0.0, behind).roll(FRAC_PI_2),
        DVec3::new(0.03, grip, 0.03),
    );
    w.finish(SOFT, Stuff::Leather);
    let x = (half.x * 0.62).min(0.24);
    let strap: Vec<DVec3> = (0..=6)
        .map(|i| {
            let y = 0.07 * (f64::from(i) / 3.0 - 1.0);
            let k = 1.0 - pow(y / 0.07, 2.0);
            DVec3::new(-x, y, lift(DVec2::new(x, 0.0)) - 0.055 * k)
        })
        .collect();
    w.m.swept(
        SOFT,
        a,
        &strap,
        &rounded(DVec2::new(0.02, 0.002), 0.0, 1),
        DVec3::Z,
        false,
        &|_| 1.0,
    );
    w.m.spot(
        "arm",
        Use::Mount,
        a.go(-x, 0.0, lift(DVec2::new(x, 0.0)) - 0.03),
        DVec3::new(0.05, 0.12, 0.06),
    );
    let low = behind - 0.01;
    w.m.solid(
        a.go(0.0, 0.0, (low + high) / 2.0),
        2.0 * half.x + t,
        2.0 * half.y + t,
        high - low,
    );
}
