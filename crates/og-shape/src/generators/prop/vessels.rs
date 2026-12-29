//! What holds things: crates, coopered barrels and buckets, baskets,
//! sacks, jars and bottles, and what is set on a table.

use super::maker::{At, Grain, Maker, circle, curve, flowing, oval, rounded};
use super::stuff::{GLASS, GOODS, MAIN, METAL, SOFT, Stuff, TRIM};
use super::{Goods, Kind, Make, Shape, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, sin_cos};

impl Work<'_> {
    /// Staves round `a`, `radius` (outside) over its height 0 to 1, with a
    /// head `heads` in from either end and iron hoops at `hoops`.
    pub(super) fn staves(
        &mut self,
        a: At,
        tall: f64,
        radius: &dyn Fn(f64) -> f64,
        heads: [bool; 2],
        hoops: &[f64],
    ) {
        let r = radius(0.5);
        let n = ((TAU * r / 0.1).round() as usize).clamp(8, 22);
        let t = (0.022 * self.stout).min(r * 0.14);
        let rows = if (radius(0.0) - radius(0.5)).abs() < r * 0.03 || self.m.detail < 0.4 {
            1
        } else {
            6
        };
        let e = if self.m.detail < 0.5 {
            0.0
        } else {
            0.0025 + 0.002 * self.d.wear
        };
        let worn = 0.0025 * self.d.wear;
        let staves = |m: &mut Maker| {
            for k in 0..n {
                let (p, q) = (TAU * k as f64 / n as f64, TAU * (k + 1) as f64 / n as f64);
                let proud = m.unit() * worn;
                let rings: Vec<Vec<DVec3>> = (0..=rows)
                    .map(|i| {
                        let u = i as f64 / rows as f64;
                        let r = radius(u) + proud;
                        let c = e / r;
                        let mid = (p + q) / 2.0;
                        let outer = [(p, r - e), (p + c, r), (mid, r), (q - c, r), (q, r - e)];
                        outer
                            .into_iter()
                            .chain([(q, r - t), (p, r - t)])
                            .map(|(g, r)| {
                                let (s, c) = sin_cos(g);
                                DVec3::new(c * r, u * tall, -s * r)
                            })
                            .collect()
                    })
                    .collect();
                m.skin(MAIN, a, &rings, &[], [true; 2], Grain::Rings);
            }
        };
        // From afar one turned wall, as many sided as its hoops.
        let sides = if self.m.far() { self.m.round(r) } else { 2 * n };
        self.m.merged(staves, |m| {
            let out = (0..=4).map(|i| (radius(f64::from(i) / 4.0), tall * f64::from(i) / 4.0));
            let wall: Vec<_> = out
                .chain([(radius(1.0) - t, tall), (radius(0.5) - t, tall * 0.5)])
                .collect();
            m.lathe(MAIN, a, &wall, sides, [false; 2]);
        });
        for (k, on) in heads.into_iter().enumerate() {
            if on {
                let y = if k == 0 {
                    0.03_f64.min(tall * 0.2)
                } else {
                    tall - 0.04_f64.min(tall * 0.2)
                };
                let o = circle(radius(y / tall) - t * 0.8, sides.min(n));
                self.m.slab(
                    MAIN,
                    a.go(0.0, y, 0.0),
                    &o,
                    0.016,
                    ((2.0 * r / 0.12) as usize).max(2),
                );
            }
        }
        for &h in hoops {
            let d = 0.03;
            let lean = (radius((h + d).min(1.0)) - radius((h - d).max(0.0))) / (2.0 * d * tall);
            let wide = 0.036 * (tall / 0.88).clamp(0.4, 1.1);
            self.m.band(
                METAL,
                a.go(0.0, h * tall, 0.0),
                radius(h) + 0.0005 + 0.0025 * self.d.wear,
                wide,
                0.0025,
                lean,
                // A stave has a corner in its middle too.
                sides,
            );
        }
    }

    /// A heap of round things over `half`, or the ellipse in it when `round`,
    /// topping out at `a`.
    pub(super) fn heap(&mut self, a: At, half: DVec2, round: bool, each: f64) {
        let of = self.d.goods;
        self.m.tint = DVec3::ONE;
        let base = match of {
            Goods::Produce | Goods::Mixed => self.m.pick(&[
                DVec3::new(0.42, 0.06, 0.03),
                DVec3::new(0.34, 0.24, 0.12),
                DVec3::new(0.24, 0.34, 0.07),
                DVec3::new(0.55, 0.25, 0.04),
            ]),
            _ => self.dye(1.0),
        };
        let (nx, nz) = ((half.x / each) as i32, (half.y / each) as i32);
        let dome = |q: f64| (1.0 - q * q * 0.6).max(0.0) * each * 1.4;
        let things = |m: &mut Maker| {
            for i in -nx..=nx {
                for k in -nz..=nz {
                    let p =
                        DVec2::new(i as f64 + 0.5 * f64::from(k & 1), k as f64 * 0.9) * each * 1.7;
                    let q = p / half;
                    let out = if round {
                        q.length()
                    } else {
                        q.abs().max_element()
                    };
                    if out > 0.92 {
                        continue;
                    }
                    let dome = dome(q.length());
                    let r = each * m.range(0.82, 1.08);
                    let v = m.range(0.75, 1.2);
                    m.tint = base * v;
                    let at = a.go(
                        p.x + m.stray(each * 0.2),
                        dome - each * 0.7,
                        p.y + m.stray(each * 0.2),
                    );
                    let (pitch, roll) = (m.stray(0.7), m.stray(0.7));
                    m.turned_by(
                        GOODS,
                        at.pitch(pitch).roll(roll),
                        &[
                            (0.0, -r * 0.86),
                            (r * 0.62, -r * 0.7),
                            (r, -r * 0.05),
                            (r * 0.66, r * 0.66),
                            (0.0, r * 0.74),
                        ],
                        8,
                    );
                }
            }
        };
        self.m.merged(things, |m| {
            // Fewer and broader tops, no higher, over the dark between them.
            // One smooth mound mirrors the sky and pales; these are steep
            // enough, and their colour such, that a heap is as light as the
            // near one within 6 in 255, by day, evening and against the sun.
            let wide = (half.x * half.y / 30.0).sqrt().max(each);
            m.tint = base * 0.1;
            let floor = if round {
                oval(half * 0.96, 8)
            } else {
                rounded(half * 0.96, 0.0, 1)
            };
            m.plate(GOODS, a.go(0.0, -each * 0.4, 0.0), &floor, 0.002);
            m.tint = base * 0.8;
            let (nx, nz) = ((half.x / wide) as i32, (half.y / wide) as i32);
            for i in -nx..=nx {
                for k in -nz..=nz {
                    let p =
                        DVec2::new(i as f64 + 0.5 * f64::from(k & 1), k as f64 * 0.9) * wide * 1.7;
                    let q = p / half;
                    let out = if round {
                        q.length()
                    } else {
                        q.abs().max_element()
                    };
                    if out > 0.92 {
                        continue;
                    }
                    let y = dome(q.length()) - each * 0.7;
                    let top = [
                        (wide, -each * 0.7),
                        (wide * 0.66, each * 0.25),
                        (0.0, each * 0.74),
                    ];
                    m.lathe(GOODS, a.go(p.x, y, p.y), &top, 6, [false; 2]);
                }
            }
        });
        self.m.tint = DVec3::ONE;
    }
}

pub(super) fn container(w: &mut Work<'_>) {
    let a = w.origin();
    let size = w.size;
    let r = size.x.min(size.z) / 2.0;
    let make = w.make();
    match w.d.kind {
        Kind::Crate => {
            let t = 0.016 * w.stout;
            let half = DVec2::new(size.x, size.z) / 2.0;
            let open = w.d.filled > 0.0 || w.d.open > 0.0;
            let rows = (size.y / 0.125).round().max(1.0);
            let post = 0.055 * w.stout.min(1.2);
            // Boards nailed to posts inside the corners, or battens outside.
            let build = w.choose(&[0, 1, 2]);
            let outside = build != 1;
            // Slats a hand's width apart: what is in it shows.
            let slatted = build == 2;
            let (bx, bz) = if outside {
                (half.x - t, half.y - t)
            } else {
                (half.x, half.y)
            };
            let gap = if slatted {
                0.034
            } else if open {
                0.018
            } else {
                0.004
            };
            for k in 0..rows as usize {
                let y = size.y * (k as f64 + 0.5) / rows;
                let h = size.y / rows - gap * w.m.range(0.7, 1.3);
                for s in [-1.0, 1.0] {
                    w.m.board(MAIN, a.go(0.0, y, s * (bz - t / 2.0)), 2.0 * bx, h, t);
                    w.m.board(MAIN, a.go(s * (bx - t / 2.0), y, 0.0), t, h, 2.0 * (bz - t));
                }
            }
            for p in super::corners(DVec2::new(half.x, half.y)) {
                let s = DVec2::new(p.x.signum(), p.y.signum());
                if outside {
                    w.m.board(
                        MAIN,
                        a.go(p.x - s.x * post / 2.0, size.y / 2.0, p.y - s.y * t / 2.0),
                        post,
                        size.y,
                        t,
                    );
                    w.m.board(
                        MAIN,
                        a.go(
                            p.x - s.x * t / 2.0,
                            size.y / 2.0,
                            p.y - s.y * (t + post / 2.0 - t / 2.0),
                        ),
                        t,
                        size.y,
                        post - t,
                    );
                } else {
                    let i = t + post * 0.36;
                    w.m.board(
                        MAIN,
                        a.go(p.x - s.x * i, size.y / 2.0, p.y - s.y * i),
                        post * 0.7,
                        size.y - 0.004,
                        post * 0.7,
                    );
                }
                for k in 0..rows as usize {
                    let y = size.y * (k as f64 + 0.5) / rows + w.m.stray(0.01);
                    let b = a
                        .go(p.x - s.x * post * 0.45, y, p.y)
                        .yaw(if s.y > 0.0 { 0.0 } else { PI })
                        .pitch(FRAC_PI_2);
                    w.m.nail(METAL, b, 0.004);
                }
            }
            if build == 0 && size.y > 0.35 && w.d.variation > 0.0 && w.m.chance(0.6) {
                // A brace corner to corner.
                for s in [0.0, PI] {
                    let b = a.yaw(s);
                    let (x, y) = (half.x - post, size.y / 2.0 - 0.03);
                    let r = DVec2::new(post * 0.9, t);
                    w.m.beam(
                        MAIN,
                        b,
                        DVec3::new(-x, size.y / 2.0 - y, half.y - t / 2.0),
                        DVec3::new(x, size.y / 2.0 + y, half.y - t / 2.0),
                        r,
                        r,
                    );
                }
            }
            w.m.slab(
                MAIN,
                a.go(0.0, 0.004, 0.0),
                &rounded(DVec2::new(bx - t, bz - t), 0.0, 1),
                t,
                3,
            );
            if open {
                w.m.spot(
                    "inside",
                    Use::Put,
                    a.go(0.0, t, 0.0),
                    DVec3::new(2.0 * (bx - t), size.y - t, 2.0 * (bz - t)),
                );
                if w.d.filled > 0.0 {
                    let y = (size.y - 0.02) * w.d.filled.max(0.3);
                    let q = DVec2::new(bx - t, bz - t);
                    w.m.tint = DVec3::new(0.05, 0.04, 0.03);
                    w.m.plate(GOODS, a.go(0.0, y - 0.05, 0.0), &rounded(q, 0.0, 1), 0.01);
                    w.heap(a.go(0.0, y, 0.0), q, false, 0.038);
                }
            } else {
                let n = (size.z / 0.13).round().max(1.0) as usize;
                w.m.slab(MAIN, a.go(0.0, size.y, 0.0), &rounded(half, 0.0, 1), t, n);
                w.size.y += t;
                w.m.spot(
                    "top",
                    Use::Put,
                    a.go(0.0, size.y + t, 0.0),
                    DVec3::new(size.x, 0.5, size.z),
                );
            }
            for s in [-1.0, 1.0] {
                w.m.spot(
                    "grip",
                    Use::Hold,
                    a.go(s * half.x, size.y * 0.7, 0.0).yaw(-s * FRAC_PI_2),
                    DVec3::new(0.12, 0.03, 0.04),
                );
            }
            w.m.solid(a.go(0.0, w.size.y / 2.0, 0.0), size.x, w.size.y, size.z);
        }
        Kind::Barrel => {
            let belly = w.about(0.14, 0.3);
            let end = r * (1.0 - belly);
            let radius = move |u: f64| {
                let v = 2.0 * u - 1.0;
                r - (r - end) * v * v
            };
            let six = w.choose(&[true, false]);
            let hoops: &[f64] = if six {
                &[0.035, 0.17, 0.33, 0.67, 0.83, 0.965]
            } else {
                &[0.035, 0.24, 0.76, 0.965]
            };
            let open = w.d.filled > 0.0 || w.d.open > 0.0;
            w.staves(a, size.y, &radius, [true, !open], hoops);
            if open {
                let y = size.y * (0.25 + 0.68 * w.d.filled);
                w.m.spot(
                    "inside",
                    Use::Put,
                    a.go(0.0, 0.05, 0.0),
                    DVec3::new(end * 1.4, size.y - 0.05, end * 1.4),
                );
                if w.d.filled > 0.0 && w.d.goods != Goods::Bottles {
                    w.heap(
                        a.go(0.0, y, 0.0),
                        DVec2::splat(radius(y / size.y) * 0.8),
                        true,
                        0.036,
                    );
                }
            } else {
                w.m.spot(
                    "top",
                    Use::Put,
                    a.go(0.0, size.y - 0.02, 0.0),
                    DVec3::new(end * 1.4, 0.4, end * 1.4),
                );
                // The bung.
                w.m.turned(
                    MAIN,
                    a.go(0.0, size.y * 0.5, r).pitch(FRAC_PI_2),
                    &[(0.024, -0.01), (0.022, 0.008), (0.0, 0.009)],
                );
            }
            w.m.collide(a.go(0.0, size.y / 2.0, 0.0), Shape::Cylinder(r, size.y));
        }
        Kind::Bucket => {
            let foot = r * 0.8;
            let radius = move |u: f64| foot + (r - foot) * u;
            if matches!(make, Make::Rustic | Make::Country | Make::Classic) {
                w.staves(a, size.y, &radius, [true, false], &[0.14, 0.78]);
            } else {
                w.m.hollow(
                    METAL,
                    a,
                    &[
                        (foot, 0.0),
                        (foot, 0.012),
                        (r - 0.004, size.y - 0.01),
                        (r + 0.002, size.y - 0.006),
                        (r, size.y),
                    ],
                    0.002,
                    0.01,
                );
            }
            for s in [-1.0, 1.0] {
                w.m.board(METAL, a.go(s * r, size.y * 0.93, 0.0), 0.006, 0.05, 0.03);
            }
            let h = size.y;
            let arc: Vec<DVec3> = (0..=10)
                .map(|k| {
                    let (s, c) = sin_cos(PI * k as f64 / 10.0);
                    DVec3::new(-c * (r + 0.004), h * 0.95 + s * r * 0.35, s * r * 0.95)
                })
                .collect();
            w.m.rod(METAL, a, &arc, 0.004);
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, h * 0.95 + r * 0.35, r * 0.95),
                DVec3::new(0.12, 0.03, 0.03),
            );
            w.m.spot(
                "inside",
                Use::Put,
                a.go(0.0, 0.04, 0.0),
                DVec3::new(foot * 1.4, h - 0.04, foot * 1.4),
            );
            if w.d.filled > 0.0 {
                w.heap(
                    a.go(0.0, h * (0.2 + 0.75 * w.d.filled), 0.0),
                    DVec2::splat(r * 0.75),
                    true,
                    0.034,
                );
            }
            w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
        }
        Kind::Basket => {
            w.finish(MAIN, Stuff::Wicker);
            let n = (size.y / 0.022).round().max(4.0);
            let shape =
                w.d.top
                    .outline
                    .map_or(w.choose(&[true, false]), |o| o != super::Outline::Rect);
            let half = DVec2::new(size.x, size.z) / 2.0;
            let out = |u: f64| 0.78 + 0.22 * sin_cos(u * 1.9).0 / 0.946;
            let seg = w.m.round(r).max(16);
            // Rows of willow one over the other, waving about the stakes.
            let woven = |m: &mut Maker| {
                for k in 0..=n as usize {
                    let u = k as f64 / n;
                    let edge = k == n as usize;
                    let o = if shape {
                        super::maker::oval(half * out(u), seg)
                    } else {
                        rounded(half * out(u), r * 0.4, 4)
                    };
                    let path: Vec<DVec3> = o
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let wave = if edge {
                                1.0
                            } else {
                                1.0 + 0.016 * if (i + k) % 2 == 0 { 1.0 } else { -1.0 }
                            };
                            DVec3::new(p.x * wave, u * (size.y - 0.012) + 0.008, -p.y * wave)
                        })
                        .collect();
                    let t = if edge { 0.013 } else { size.y / n * 0.58 };
                    m.swept(MAIN, a, &path, &circle(t, 5), DVec3::Y, true, &|_| 1.0);
                }
            };
            w.m.merged(woven, |m| {
                let ring = |u: f64, thin: f64| -> Vec<DVec3> {
                    let half = half * out(u) - DVec2::splat(thin);
                    let o = if shape {
                        super::maker::oval(half, 12)
                    } else {
                        rounded(half, r * 0.4, 2)
                    };
                    (o.iter().map(|p| DVec3::new(p.x, u * size.y, -p.y))).collect()
                };
                let rings = [
                    ring(0.0, 0.0),
                    ring(0.5, 0.0),
                    ring(1.0, 0.0),
                    ring(1.0, 0.02),
                    ring(0.0, 0.02),
                ];
                m.skin(MAIN, a, &rings, &[], [false; 2], Grain::Rings);
            });
            let floor = if shape {
                super::maker::oval(half * 0.78, seg)
            } else {
                rounded(half * 0.78, r * 0.4, 4)
            };
            w.m.plate(MAIN, a.go(0.0, 0.004, 0.0), &floor, 0.01);
            if w.d.arms.unwrap_or(true) {
                let arc: Vec<DVec3> = (0..=12)
                    .map(|k| {
                        let (s, c) = sin_cos(PI * k as f64 / 12.0);
                        DVec3::new(-c * half.x * 0.98, size.y * 0.95 + s * size.y * 0.75, 0.0)
                    })
                    .collect();
                w.m.swept(
                    MAIN,
                    a,
                    &arc,
                    &rounded(DVec2::new(0.014, 0.007), 0.004, 1),
                    DVec3::Z,
                    false,
                    &|_| 1.0,
                );
                w.m.spot(
                    "grip",
                    Use::Hold,
                    a.go(0.0, size.y * 1.7, 0.0),
                    DVec3::new(0.12, 0.03, 0.03),
                );
            }
            w.m.spot(
                "inside",
                Use::Put,
                a.go(0.0, 0.02, 0.0),
                DVec3::new(size.x * 0.75, size.y, size.z * 0.75),
            );
            if w.d.filled > 0.0 {
                w.heap(
                    a.go(0.0, size.y * (0.3 + 0.65 * w.d.filled), 0.0),
                    half * 0.85,
                    shape,
                    0.036,
                );
            }
            w.m.solid(a.go(0.0, size.y / 2.0, 0.0), size.x, size.y, size.z);
        }
        Kind::Sack => {
            w.coloured(SOFT, Stuff::Canvas, DVec3::new(0.36, 0.27, 0.16));
            let half = DVec2::new(size.x, size.z) / 2.0;
            let lying = size.y < size.x * 0.7;
            let n = if w.m.detail < 0.5 { 10 } else { 20 };
            let (p1, p2, lean) = (w.m.unit() * TAU, w.m.unit() * TAU, w.m.stray(0.05));
            let k = if lying { 1.0 } else { 0.0 };
            // Fullest below its middle, gathered to a neck and an ear of cloth.
            let profile = [
                (0.7, 0.0),
                (0.93, 0.05),
                (1.0, 0.2),
                (0.98, 0.42),
                (0.88, 0.62),
                (0.62, 0.76),
                (0.24, 0.84),
                (0.2, 0.87),
                (0.34, 0.95),
                (0.4, 1.0),
            ];
            let top = size.y;
            let rings: Vec<Vec<DVec3>> = profile
                .iter()
                .map(|&(r, y)| {
                    (0..n)
                        .map(|i| {
                            let g = TAU * i as f64 / n as f64;
                            let (s, c) = sin_cos(g);
                            let fold = if y > 0.6 {
                                0.07 * sin_cos(g * 7.0 + p1).0
                            } else {
                                0.0
                            };
                            let lump = 1.0
                                + 0.035 * sin_cos(g * 2.0 + p1 + y * 4.0).0
                                + 0.025 * sin_cos(g * 3.0 + p2 - y * 7.0).0
                                + fold;
                            // A square-ish belly.
                            let q = 1.0 / (c.abs().max(s.abs()) * 0.35 + 0.65).max(0.1) * 0.94;
                            DVec3::new(
                                c * r * half.x * lump * q + lean * y,
                                y * top * (1.0 - 0.2 * k),
                                -s * r * half.y * lump * q,
                            )
                        })
                        .collect()
                })
                .collect();
            w.m.skin(SOFT, a, &rings, &[], [true; 2], Grain::Rings);
            w.m.hoop(
                MAIN,
                a.go(lean * 0.85, top * 0.855 * (1.0 - 0.2 * k), 0.0),
                half.min_element() * 0.23,
                0.007,
            );
            w.finish(MAIN, Stuff::Rope);
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, top * 0.86, 0.0),
                DVec3::new(0.1, 0.05, 0.1),
            );
            w.m.solid(
                a.go(0.0, top * 0.4, 0.0),
                size.x * 0.92,
                top * 0.8,
                size.z * 0.92,
            );
        }
        Kind::Jar => {
            let stuff = if make == Make::Modern {
                Stuff::Glass
            } else {
                w.choose(&[Stuff::Clay, Stuff::Ceramic])
            };
            let slot = if stuff == Stuff::Glass { GLASS } else { MAIN };
            w.finish(slot, stuff);
            let neck = w.m.range(0.48, 0.78);
            let high = w.m.range(0.5, 0.68);
            let h = size.y;
            let body = [
                (0.56, 0.0),
                (0.6, 0.02),
                (0.86, high * 0.45),
                (1.0, high),
                (0.9, high + 0.14),
                (neck, 0.86),
                (neck * 0.96, 0.92),
                (neck * 1.14, 0.97),
                (neck * 1.1, 1.0),
            ];
            let p: Vec<_> = body.iter().map(|&(q, y)| (q * r, y * h)).collect();
            let p = flowing(&p, w.m.smooth());
            w.m.hollow(slot, a, &p, r * 0.07, h * 0.04);
            if w.d.open < 0.5 {
                w.finish(
                    TRIM,
                    if make == Make::Modern {
                        Stuff::Oak
                    } else {
                        stuff
                    },
                );
                let q = neck * r;
                w.m.turned(
                    TRIM,
                    a.go(0.0, h, 0.0),
                    &[
                        (q * 1.16, -0.002),
                        (q * 1.18, h * 0.02),
                        (q * 0.7, h * 0.06),
                        (q * 0.2, h * 0.075),
                        (q * 0.3, h * 0.12),
                        (0.0, h * 0.14),
                    ],
                );
            }
            if w.d.arms.unwrap_or(w.d.variation > 0.0 && w.m.unit() < 0.4) {
                for s in [-1.0, 1.0] {
                    let path = curve(
                        &[
                            DVec3::new(s * neck * r, h * 0.9, 0.0),
                            DVec3::new(s * r * 1.12, h * 0.88, 0.0),
                            DVec3::new(s * r * 0.96, h * (high + 0.06), 0.0),
                        ],
                        4,
                    );
                    w.m.rod(slot, a, &path, r * 0.09);
                }
            }
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, h * 0.5, 0.0),
                DVec3::new(size.x, h, size.z),
            );
            w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
        }
        _ => {
            // A bottle: shoulders square or sloping, a cork.
            w.coloured(GLASS, Stuff::Glass, DVec3::ONE);
            let c = w.m.pick(&[
                DVec3::new(0.16, 0.3, 0.12),
                DVec3::new(0.3, 0.15, 0.04),
                DVec3::new(0.6, 0.74, 0.7),
                DVec3::new(0.12, 0.2, 0.24),
            ]);
            w.coloured(GLASS, Stuff::Glass, c);
            let h = size.y;
            let neck = w.m.range(0.32, 0.42);
            let (s, e) = (w.m.range(0.5, 0.64), w.m.range(0.08, 0.2));
            let p = [
                (0.9, 0.0),
                (1.0, 0.02),
                (1.0, s),
                (0.86, s + e * 0.5),
                (neck, s + e),
                (neck * 0.86, 0.93),
                (neck, 0.935),
                (neck, 0.97),
                (neck * 0.8, 0.975),
            ];
            let p: Vec<_> = p.iter().map(|&(q, y)| (q * r, y * h)).collect();
            w.m.turned(GLASS, a, &p);
            w.finish(MAIN, Stuff::Pine);
            w.m.turned(
                MAIN,
                a.go(0.0, h * 0.95, 0.0),
                &[
                    (neck * r * 0.74, 0.0),
                    (neck * r * 0.8, h * 0.05),
                    (0.0, h * 0.05),
                ],
            );
            if w.d.variation > 0.0 && w.m.chance(0.7) {
                w.coloured(TRIM, Stuff::Paper, DVec3::new(0.6, 0.52, 0.38));
                w.m.turned(
                    TRIM,
                    a.go(0.0, h * 0.14, 0.0),
                    &[
                        (r * 1.0, 0.0),
                        (r * 1.012, 0.0005),
                        (r * 1.012, h * 0.26),
                        (r, h * 0.2605),
                    ],
                );
            }
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, h * 0.35, 0.0),
                DVec3::new(size.x, h * 0.6, size.z),
            );
            w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
        }
    }
}

pub(super) fn tableware(w: &mut Work<'_>) {
    let a = w.origin();
    let size = w.size;
    let r = size.x.min(size.z) / 2.0;
    let h = size.y;
    let make = w.make();
    let iron = matches!(w.d.kind, Kind::Pot | Kind::Pan);
    let stuff = match (iron, make) {
        (true, Make::Classic) => Stuff::Copper,
        (true, Make::Modern) => Stuff::Steel,
        (true, _) => Stuff::Iron,
        (_, Make::Rustic) => w.choose(&[Stuff::Pine, Stuff::Clay, Stuff::Oak]),
        (_, Make::Industrial) => Stuff::Enamel,
        _ => w.choose(&[Stuff::Ceramic, Stuff::Clay, Stuff::Ceramic]),
    };
    w.finish(MAIN, stuff);
    let wooden = matches!(stuff, Stuff::Pine | Stuff::Oak);
    let t = if iron {
        0.004_f64
    } else if wooden {
        0.008
    } else {
        0.005
    }
    .min(r * 0.12);
    let grip = |w: &mut Work<'_>, y: f64, size: DVec3| {
        w.m.spot("grip", Use::Hold, a.go(0.0, y, 0.0), size)
    };
    // An ear from `hi` to `lo` up the side, standing `out` from it.
    let ear = |w: &mut Work<'_>, r: f64, hi: f64, lo: f64, out: f64, thick: f64| {
        let path = curve(
            &[
                DVec3::new(r - t * 0.5, hi, 0.0),
                DVec3::new(r + out * 0.8, hi - (hi - lo) * 0.02, 0.0),
                DVec3::new(r + out, (hi + lo) / 2.0, 0.0),
                DVec3::new(r + out * 0.55, lo + (hi - lo) * 0.08, 0.0),
                DVec3::new(r - t * 0.5, lo, 0.0),
            ],
            3,
        );
        w.m.swept(
            MAIN,
            a,
            &path,
            &rounded(DVec2::new(thick, thick * 0.6), thick * 0.4, 1),
            DVec3::Z,
            false,
            &|_| 1.0,
        );
    };
    match w.d.kind {
        Kind::Plate => {
            let well = w.m.range(0.6, 0.72);
            w.m.hollow(
                MAIN,
                a,
                &[
                    (r * 0.55, 0.0),
                    (r * 0.58, h * 0.12),
                    (r * well, h * 0.3),
                    (r * 0.8, h * 0.82),
                    (r, h),
                ],
                t * 0.8,
                h * 0.22,
            );
            grip(w, h, DVec3::new(size.x, h, size.z));
        }
        Kind::Bowl => {
            let round = w.m.range(0.7, 0.92);
            w.m.hollow(
                MAIN,
                a,
                &[
                    (r * 0.42, 0.0),
                    (r * 0.44, h * 0.1),
                    (r * 0.4, h * 0.12),
                    (r * round, h * 0.45),
                    (r * 0.97, h * 0.85),
                    (r, h),
                ],
                t,
                h * 0.16,
            );
            grip(w, h * 0.7, DVec3::new(size.x, h, size.z));
        }
        Kind::Mug => {
            let shape = w.choose(&[0, 1, 2]);
            let q = r * 0.78;
            if stuff == Stuff::Oak || stuff == Stuff::Pine {
                w.staves(a, h, &|u| q * (1.0 - 0.1 * u), [true, false], &[0.14, 0.8]);
            } else {
                let p: &[(f64, f64)] = match shape {
                    0 => &[(0.92, 0.0), (1.0, 0.03), (1.0, 0.97), (0.98, 1.0)],
                    1 => &[
                        (0.7, 0.0),
                        (0.76, 0.04),
                        (1.0, 0.35),
                        (0.96, 0.7),
                        (0.88, 0.85),
                        (0.94, 1.0),
                    ],
                    _ => &[
                        (1.1, 0.0),
                        (1.12, 0.04),
                        (0.98, 0.3),
                        (0.9, 0.97),
                        (0.92, 1.0),
                    ],
                };
                let p: Vec<_> = p.iter().map(|&(x, y)| (x * q, y * h)).collect();
                w.m.hollow(MAIN, a, &p, t * 0.8, h * 0.07);
            }
            ear(w, q * 0.96, h * 0.84, h * 0.24, r * 0.42, 0.007);
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(q + r * 0.3, h * 0.54, 0.0).yaw(-FRAC_PI_2),
                DVec3::new(0.03, h * 0.6, 0.03),
            );
        }
        Kind::Jug => {
            let belly = w.m.range(0.86, 1.0);
            let q = r * 0.86 * belly;
            let p: Vec<_> = [
                (0.66, 0.0),
                (0.7, 0.02),
                (0.96, 0.24),
                (1.0, 0.4),
                (0.84, 0.64),
                (0.58, 0.8),
                (0.56, 0.88),
                (0.7, 1.0),
            ]
            .iter()
            .map(|&(x, y)| (x * q, y * h))
            .collect();
            let p = flowing(&p, w.m.smooth());
            w.m.hollow(MAIN, a, &p, t, h * 0.05);
            let lip = curve(
                &[
                    DVec3::new(-q * 0.5, h * 0.9, 0.0),
                    DVec3::new(-q * 0.8, h * 0.97, 0.0),
                    DVec3::new(-q * 1.04, h * 1.01, 0.0),
                ],
                2,
            );
            w.m.swept(
                MAIN,
                a,
                &lip,
                &rounded(DVec2::new(q * 0.3, t * 0.7), t * 0.5, 1),
                DVec3::Y,
                false,
                &|k| 1.0 - 0.4 * k,
            );
            ear(w, q * 0.62, h * 0.93, h * 0.42, r * 0.62, 0.01);
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(r * 1.1, h * 0.7, 0.0).yaw(-FRAC_PI_2),
                DVec3::new(0.03, h * 0.4, 0.03),
            );
        }
        Kind::Pot => {
            let hung = matches!(make, Make::Rustic | Make::Country) && w.choose(&[true, false]);
            let q = r * 0.86;
            if hung {
                let p: Vec<_> = [
                    (0.3, 0.1),
                    (0.7, 0.16),
                    (0.98, 0.36),
                    (1.0, 0.52),
                    (0.9, 0.7),
                    (0.84, 0.76),
                    (0.94, 0.82),
                ]
                .iter()
                .map(|&(x, y)| (x * q, y * h))
                .collect();
                let p = flowing(&p, w.m.smooth());
                w.m.hollow(MAIN, a, &p, t, h * 0.05);
                for k in 0..3 {
                    let b = a.yaw(TAU * k as f64 / 3.0);
                    w.m.pole(
                        MAIN,
                        b,
                        DVec3::new(0.0, 0.0, q * 0.66),
                        DVec3::new(0.0, h * 0.24, q * 0.6),
                        0.008,
                        0.012,
                    );
                }
                let arc: Vec<DVec3> = (0..=10)
                    .map(|k| {
                        let (s, c) = sin_cos(PI * k as f64 / 10.0);
                        DVec3::new(-c * q * 0.94, h * 0.78 + s * h * 0.3, 0.0)
                    })
                    .collect();
                w.m.rod(MAIN, a, &arc, 0.005);
                w.m.spot(
                    "hang",
                    Use::Mount,
                    a.go(0.0, h * 1.08, 0.0),
                    DVec3::splat(0.03),
                );
            } else {
                w.m.hollow(
                    MAIN,
                    a,
                    &[
                        (q * 0.92, 0.0),
                        (q, 0.012),
                        (q, h * 0.8),
                        (q * 1.03, h * 0.815),
                        (q * 1.02, h * 0.83),
                    ],
                    t,
                    0.006,
                );
                for s in [-1.0, 1.0] {
                    let path = curve(
                        &[
                            DVec3::new(s * q, h * 0.68, -0.04),
                            DVec3::new(s * (q + r * 0.14), h * 0.7, -0.035),
                            DVec3::new(s * (q + r * 0.14), h * 0.7, 0.035),
                            DVec3::new(s * q, h * 0.68, 0.04),
                        ],
                        3,
                    );
                    w.m.rod(MAIN, a, &path, 0.006);
                    w.m.spot(
                        "grip",
                        Use::Hold,
                        a.go(s * (q + r * 0.1), h * 0.7, 0.0),
                        DVec3::new(0.03, 0.03, 0.08),
                    );
                }
                w.m.moving("lid", true, DVec3::new(0.0, h * 0.83, 0.0), DVec3::Y, 0.18);
                w.m.turned(
                    MAIN,
                    a.go(0.0, h * 0.825, 0.0),
                    &[
                        (q * 1.04, 0.0),
                        (q * 1.04, 0.004),
                        (q * 0.6, h * 0.07),
                        (q * 0.1, h * 0.09),
                        (q * 0.08, h * 0.12),
                        (q * 0.16, h * 0.15),
                        (0.0, h * 0.175),
                    ],
                );
                w.m.on = None;
            }
        }
        _ => {
            w.m.hollow(
                MAIN,
                a,
                &[
                    (r * 0.8, 0.0),
                    (r * 0.86, 0.004),
                    (r, h * 0.95),
                    (r * 1.01, h),
                ],
                t,
                0.005,
            );
            let l = r * w.m.range(1.4, 1.8);
            let path = curve(
                &[
                    DVec3::new(0.0, h * 0.75, -r * 0.96),
                    DVec3::new(0.0, h * 1.1, -r - l * 0.35),
                    DVec3::new(0.0, h * 1.15, -r - l),
                ],
                4,
            );
            let o = rounded(DVec2::new(0.013, 0.006), 0.004, 1);
            w.m.swept(MAIN, a, &path, &o, DVec3::Y, false, &|k| 0.8 + 0.3 * k);
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, h * 1.12, -r - l * 0.7),
                DVec3::new(0.03, 0.02, 0.12),
            );
        }
    }
    if w.d.filled > 0.0 && matches!(w.d.kind, Kind::Bowl | Kind::Pot | Kind::Plate | Kind::Mug) {
        let k = if w.d.kind == Kind::Plate { 0.5 } else { 0.78 };
        let y = match w.d.kind {
            Kind::Plate => h * 0.6,
            Kind::Pot => h * 0.6 * w.d.filled,
            _ => h * (0.3 + 0.55 * w.d.filled),
        };
        if w.d.goods == Goods::Produce {
            w.heap(
                a.go(0.0, y, 0.0),
                DVec2::splat(r * k),
                true,
                (r * 0.26).min(0.034),
            );
        } else {
            w.m.tint = w.dye(0.7);
            let q = r * if w.d.kind == Kind::Mug { 0.68 } else { k };
            w.m.turned(
                GOODS,
                a.go(0.0, y, 0.0),
                &[(q, 0.0), (q * 0.9, 0.002), (0.0, 0.003)],
            );
            w.m.tint = DVec3::ONE;
        }
    }
    if matches!(w.d.kind, Kind::Bowl | Kind::Pot | Kind::Plate | Kind::Pan) {
        w.m.spot(
            "inside",
            Use::Put,
            a.go(0.0, h * 0.3, 0.0),
            DVec3::new(r * 1.4, h, r * 1.4),
        );
    }
    w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
}
