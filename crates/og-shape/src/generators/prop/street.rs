//! What stands in a street or a yard: signs, stalls, fences and gates,
//! wells, carts, bins, letter boxes, planters, bollards.

use super::maker::{At, Maker, circle, curve, rounded};
use super::stuff::{FACE, MAIN, METAL, RUBBER, SOFT, Stuff, TRIM};
use super::{Kind, Make, Shape, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, sin_cos, to_radians};

impl Work<'_> {
    /// A board for the game's own picture: its uvs run 0 to 1 over the side
    /// that looks along `a`'s z, and the frame round it is wood or iron.
    pub(super) fn face(&mut self, a: At, d: DVec2, t: f64) {
        let h = d / 2.0;
        let z = t / 2.0 + 0.0012;
        let at = |x: f64, y: f64| {
            a.point(DVec3::new(x * h.x, y * h.y, z))
                .as_vec3()
                .to_array()
        };
        let n = (a.point(DVec3::Z) - a.point(DVec3::ZERO))
            .as_vec3()
            .to_array();
        self.m.quad(
            FACE,
            [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
            n,
        );
    }

    /// A spoked wheel about `a`'s x, its hub 0.
    pub(super) fn wheel(&mut self, a: At, r: f64, wide: f64) {
        let b = a.roll(FRAC_PI_2);
        let rim = r * 0.12;
        let n = ((r * 22.0).round() as usize).clamp(8, 14);
        // From afar as many sided as its tyre.
        let (k, soft) = if self.m.far() {
            (self.m.round(r - 0.006), 0.0)
        } else {
            (n * 3, 0.004)
        };
        let o = rounded(DVec2::new(rim / 2.0, wide / 2.0), soft, 1);
        self.m.swept(
            MAIN,
            b,
            &super::maker::ring_path(r - 0.006 - rim / 2.0, k),
            &o,
            DVec3::Y,
            true,
            &|_| 1.0,
        );
        self.m.band(METAL, b, r - 0.006, wide, 0.006, 0.0, 0);
        let hub = r * 0.17;
        self.m.turned(
            MAIN,
            b,
            &[
                (hub * 0.55, -wide * 1.7),
                (hub * 0.75, -wide * 1.6),
                (hub, -wide * 0.6),
                (hub, wide * 0.6),
                (hub * 0.75, wide * 1.6),
                (hub * 0.55, wide * 1.7),
            ],
        );
        for s in [-1.0, 1.0] {
            self.m.band(
                METAL,
                b.go(0.0, s * wide * 1.35, 0.0),
                hub * 0.78,
                wide * 0.4,
                0.003,
                0.0,
                0,
            );
        }
        for i in 0..n {
            let (s, c) = sin_cos(TAU * i as f64 / n as f64);
            let e = DVec3::new(s, 0.0, c);
            self.m.beam(
                MAIN,
                b,
                e * hub * 0.8,
                e * (r - rim * 0.7),
                DVec2::splat(wide * 0.62),
                DVec2::splat(wide * 0.5),
            );
        }
    }
}

pub(super) fn street(w: &mut Work<'_>) {
    let a = w.origin();
    let (size, make) = (w.size, w.make());
    let half = DVec2::new(size.x, size.z) / 2.0;
    match w.d.kind {
        Kind::Sign => sign(w, a, size),
        Kind::Signpost => {
            let t = 0.09 * w.stout;
            w.m.beam(
                MAIN,
                a,
                DVec3::ZERO,
                DVec3::new(0.0, size.y, 0.0),
                DVec2::splat(t),
                DVec2::splat(t * 0.9),
            );
            w.m.turned(
                MAIN,
                a.go(0.0, size.y, 0.0),
                &[
                    (t * 0.62, 0.0),
                    (t * 0.62, 0.015),
                    (t * 0.3, 0.035),
                    (t * 0.42, 0.07),
                    (0.0, 0.1),
                ],
            );
            let n = if w.d.count > 0 {
                w.d.count.min(12) as usize
            } else {
                w.choose(&[3, 2, 4])
            };
            for k in 0..n {
                let h = 0.16;
                let y = size.y - 0.16 - k as f64 * (h + 0.045);
                let l = size.x * w.m.range(0.78, 1.0) * 0.8;
                let turn = if n == 1 { 0.0 } else { w.m.unit() * TAU };
                let b = a
                    .go(0.0, y, 0.0)
                    .yaw(turn)
                    .roll(w.m.stray(0.03 * (0.3 + w.d.wear)));
                // A board cut to a point.
                let o = [
                    DVec2::new(-0.1, -h / 2.0),
                    DVec2::new(l - h * 0.55, -h / 2.0),
                    DVec2::new(l, 0.0),
                    DVec2::new(l - h * 0.55, h / 2.0),
                    DVec2::new(-0.1, h / 2.0),
                ];
                let c = b.go(0.0, 0.0, t / 2.0 + 0.026).pitch(-FRAC_PI_2);
                w.m.plate(MAIN, c, &o, 0.024);
                w.face(
                    b.go(l * 0.46 - 0.05, 0.0, t / 2.0 + 0.014 + 0.013),
                    DVec2::new(l * 0.78, h * 0.72),
                    0.024,
                );
                w.m.spot(
                    "board",
                    Use::Mount,
                    b.go(l * 0.45, 0.0, t / 2.0 + 0.04),
                    DVec3::new(l, h, 0.02),
                );
            }
            w.coloured(FACE, Stuff::Paper, DVec3::new(0.5, 0.43, 0.3));
            w.m.collide(
                a.go(0.0, size.y / 2.0, 0.0),
                Shape::Cylinder(t * 0.7, size.y),
            );
        }
        Kind::NoticeBoard => {
            let t = 0.085 * w.stout;
            let x = half.x - t / 2.0;
            let roof = make != Make::Modern && make != Make::Industrial;
            let top = size.y - if roof { 0.16 } else { 0.0 };
            for s in [-1.0, 1.0] {
                w.m.beam(
                    MAIN,
                    a,
                    DVec3::new(s * x, 0.0, 0.0),
                    DVec3::new(s * x, top, 0.0),
                    DVec2::splat(t),
                    DVec2::splat(t),
                );
            }
            let (lo, hi) = (size.y * 0.38, top - 0.08);
            let inner = 2.0 * x - t;
            let n = ((hi - lo) / 0.16).round().max(1.0);
            for k in 0..n as usize {
                let y = lo + (hi - lo) * (k as f64 + 0.5) / n;
                w.m.board(
                    MAIN,
                    a.go(0.0, y, -0.01),
                    inner,
                    (hi - lo) / n - 0.002,
                    0.022,
                );
            }
            for y in [lo, hi] {
                w.m.board(MAIN, a.go(0.0, y, 0.006), inner, 0.06, 0.05);
            }
            if roof {
                for s in [-1.0, 1.0] {
                    let b = a
                        .go(0.0, size.y - 0.01, 0.0)
                        .pitch(s * 0.55)
                        .go(0.0, -0.01, s * 0.12);
                    let n = 3;
                    for k in 0..n {
                        w.m.board(
                            MAIN,
                            b.go(0.0, -0.006 * k as f64, s * (0.075 * k as f64 - 0.06)),
                            size.x + 0.16,
                            0.016,
                            0.095,
                        );
                    }
                }
            }
            w.coloured(FACE, Stuff::Paper, DVec3::new(0.62, 0.55, 0.4));
            let notes = if w.d.count > 0 {
                w.d.count as usize
            } else {
                (3.0 + 5.0 * w.d.filled.max(0.3)) as usize
            };
            for k in 0..notes {
                let d = DVec2::new(w.m.range(0.13, 0.24), w.m.range(0.16, 0.3));
                let x = inner * ((k as f64 + 0.5) / notes as f64 - 0.5) + w.m.stray(0.03);
                let y = (lo + hi) / 2.0 + w.m.stray((hi - lo - d.y).max(0.0) * 0.4);
                let b = a
                    .go(x, y, 0.003 + 0.001 * (k % 3) as f64)
                    .roll(w.m.stray(0.09));
                w.face(b, d, 0.0);
                w.m.nail(METAL, b.go(0.0, d.y * 0.44, 0.003).pitch(FRAC_PI_2), 0.005);
            }
            w.m.spot(
                "board",
                Use::Mount,
                a.go(0.0, (lo + hi) / 2.0, 0.02),
                DVec3::new(inner, hi - lo, 0.02),
            );
            w.m.spot(
                "read",
                Use::Stand,
                a.go(0.0, 0.0, 0.8).yaw(PI),
                DVec3::new(1.0, 1.8, 0.8),
            );
            w.m.solid(a.go(0.0, size.y / 2.0, 0.0), size.x, size.y, t);
        }
        Kind::Stall => stall(w, a, size, half),
        Kind::Fence | Kind::Gate => fence(w, a, size),
        Kind::Bollard => {
            let r = half.min_element();
            if make == Make::Rustic {
                w.m.pole(
                    MAIN,
                    a,
                    DVec3::ZERO,
                    DVec3::new(0.0, size.y, 0.0),
                    r,
                    r * 0.92,
                );
            } else {
                let stone = make == Make::Country;
                let c =
                    w.m.pick(&[DVec3::splat(0.02), DVec3::new(0.02, 0.035, 0.026)]);
                w.coloured(
                    MAIN,
                    if stone {
                        Stuff::Stone
                    } else if make == Make::Modern {
                        Stuff::Steel
                    } else {
                        Stuff::Enamel
                    },
                    if stone || make == Make::Modern {
                        DVec3::ONE
                    } else {
                        c
                    },
                );
                let h = size.y;
                let p: &[(f64, f64)] = match make {
                    Make::Modern => &[(1.0, 0.0), (1.0, 0.99), (0.96, 1.0)],
                    Make::Country => &[
                        (1.0, 0.0),
                        (0.98, 0.1),
                        (0.84, 0.8),
                        (0.7, 0.94),
                        (0.35, 1.0),
                    ],
                    _ => &[
                        (1.0, 0.0),
                        (1.0, 0.06),
                        (0.78, 0.09),
                        (0.66, 0.7),
                        (0.86, 0.72),
                        (0.86, 0.76),
                        (0.6, 0.79),
                        (0.86, 0.88),
                        (0.74, 0.96),
                        (0.3, 1.0),
                    ],
                };
                let p: Vec<_> = p.iter().map(|&(x, y)| (x * r, y * h)).collect();
                w.m.turned(MAIN, a, &p);
            }
            w.m.collide(a.go(0.0, size.y / 2.0, 0.0), Shape::Cylinder(r, size.y));
        }
        Kind::Well => well(w, a, size),
        Kind::Cart => cart(w, a, size, half),
        Kind::Bin => bin(w, a, size),
        Kind::Mailbox => mailbox(w, a, size, half),
        Kind::Planter => {
            let round = w.d.top.outline.is_some_and(|o| o != super::Outline::Rect)
                || size.x < size.z * 1.15 && w.d.top.outline.is_none();
            let inside = if round && matches!(make, Make::Rustic | Make::Country) {
                let r = half.min_element();
                w.staves(
                    a,
                    size.y,
                    &|u| r * (0.86 + 0.14 * u),
                    [true, false],
                    &[0.2, 0.8],
                );
                DVec2::splat(r * 0.94)
            } else if round {
                w.finish(
                    MAIN,
                    if make == Make::Modern {
                        Stuff::Concrete
                    } else {
                        Stuff::Clay
                    },
                );
                let (r, h) = (half.min_element(), size.y);
                w.m.hollow(
                    MAIN,
                    a,
                    &[
                        (r * 0.66, 0.0),
                        (r * 0.7, h * 0.03),
                        (r * 0.9, h * 0.8),
                        (r, h * 0.82),
                        (r, h * 0.98),
                        (r * 0.97, h),
                    ],
                    r * 0.09,
                    h * 0.1,
                );
                DVec2::splat(r * 0.88)
            } else {
                if matches!(make, Make::Modern | Make::Classic) {
                    w.finish(
                        MAIN,
                        if make == Make::Modern {
                            Stuff::Concrete
                        } else {
                            Stuff::Stone
                        },
                    );
                }
                let t = if matches!(make, Make::Modern | Make::Classic) {
                    0.05
                } else {
                    0.024 * w.stout
                };
                let rows = if t > 0.04 {
                    1.0
                } else {
                    (size.y / 0.14).round().max(1.0)
                };
                for k in 0..rows as usize {
                    let (y, h) = (size.y * (k as f64 + 0.5) / rows, size.y / rows - 0.002);
                    for s in [-1.0, 1.0] {
                        w.m.board(MAIN, a.go(0.0, y, s * (half.y - t / 2.0)), size.x, h, t);
                        w.m.board(
                            MAIN,
                            a.go(s * (half.x - t / 2.0), y, 0.0),
                            t,
                            h,
                            size.z - 2.0 * t,
                        );
                    }
                }
                if make == Make::Classic {
                    for s in [-1.0, 1.0] {
                        w.m.board(
                            MAIN,
                            a.go(0.0, size.y - 0.03, s * (half.y - 0.02)),
                            size.x + 0.05,
                            0.06,
                            0.09,
                        );
                        w.m.board(
                            MAIN,
                            a.go(s * (half.x - 0.02), size.y - 0.03, 0.0),
                            0.09,
                            0.06,
                            size.z - 0.05,
                        );
                    }
                }
                half - DVec2::splat(t)
            };
            // Earth, a little under the rim, for the game's own plants.
            w.coloured(TRIM, Stuff::Clay, DVec3::new(0.14, 0.1, 0.075));
            let o = if round {
                circle(inside.x, 20)
            } else {
                rounded(inside, 0.0, 1)
            };
            let y = size.y - 0.05;
            w.m.plate(TRIM, a.go(0.0, y - 0.05, 0.0), &o, 0.05);
            w.m.spot(
                "soil",
                Use::Mount,
                a.go(0.0, y, 0.0),
                DVec3::new(inside.x * 2.0, 0.6, inside.y * 2.0),
            );
            w.m.solid(a.go(0.0, size.y / 2.0, 0.0), size.x, size.y, size.z);
        }
        Kind::Hydrant => {
            let c = w.m.pick(&[
                DVec3::new(0.42, 0.03, 0.02),
                DVec3::new(0.55, 0.32, 0.02),
                DVec3::new(0.36, 0.05, 0.03),
            ]);
            w.coloured(MAIN, Stuff::Enamel, c);
            let (r, h) = (half.min_element() * 0.58, size.y);
            let p: Vec<_> = [
                (1.55, 0.0),
                (1.55, 0.04),
                (1.0, 0.05),
                (1.0, 0.56),
                (1.3, 0.58),
                (1.3, 0.63),
                (1.12, 0.65),
                (1.08, 0.74),
                (0.86, 0.84),
                (0.4, 0.9),
                (0.26, 0.91),
                (0.26, 1.0),
            ]
            .iter()
            .map(|&(x, y)| (x * r, y * h))
            .collect();
            w.m.turned(MAIN, a, &p);
            for (yaw, k) in [(0.0, 1.25), (FRAC_PI_2, 1.0), (-FRAC_PI_2, 1.0)] {
                let b = a.go(0.0, h * 0.44, 0.0).yaw(yaw).pitch(FRAC_PI_2);
                let q = r * 0.42 * k;
                let l = half.min_element() * 0.92;
                w.m.turned(
                    MAIN,
                    b,
                    &[
                        (q, r * 0.7),
                        (q, l - 0.05),
                        (q * 1.25, l - 0.045),
                        (q * 1.25, l - 0.012),
                        (q * 0.5, l),
                        (q * 0.42, l + 0.02),
                        (0.0, l + 0.02),
                    ],
                );
                w.m.spot(
                    "outlet",
                    Use::Emit,
                    a.go(0.0, h * 0.44, 0.0).yaw(yaw).go(0.0, 0.0, l),
                    DVec3::splat(0.08),
                );
            }
            w.m.fine(|m| {
                for k in 0..6 {
                    let (s, c) = sin_cos(TAU * k as f64 / 6.0);
                    m.nail(MAIN, a.go(s * r * 1.32, h * 0.04, c * r * 1.32), 0.011);
                }
            });
            w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r * 1.3, h));
        }
        Kind::Trough => {
            let t = 0.045 * w.stout;
            let stone = w.choose(&[false, true]);
            let t = if stone {
                w.finish(MAIN, Stuff::Stone);
                0.09
            } else {
                t
            };
            for s in [-1.0, 1.0] {
                w.m.board(
                    MAIN,
                    a.go(0.0, size.y / 2.0, s * (half.y - t / 2.0)),
                    size.x,
                    size.y,
                    t,
                );
                w.m.board(
                    MAIN,
                    a.go(
                        s * (half.x - t / 2.0 - if stone { 0.0 } else { 0.1 }),
                        size.y / 2.0,
                        0.0,
                    ),
                    t,
                    size.y * if stone { 1.0 } else { 0.94 },
                    size.z - 2.0 * t,
                );
            }
            w.m.board(
                MAIN,
                a.go(0.0, 0.05, 0.0),
                size.x - 2.0 * t,
                0.1,
                size.z - 2.0 * t,
            );
            w.water(
                a.go(0.0, size.y * 0.78, 0.0),
                DVec2::new(half.x - t - if stone { 0.0 } else { 0.1 }, half.y - t),
            );
            w.m.solid(a.go(0.0, size.y / 2.0, 0.0), size.x, size.y, size.z);
        }
        _ => {
            // A ladder, leaning as asked.
            let lean = w.d.back.lean.unwrap_or(0.0);
            let b = a.go(0.0, 0.0, 0.0).pitch(-lean);
            let t = 0.05 * w.stout;
            for s in [-1.0, 1.0] {
                let r = DVec2::new(t * 0.7, size.z.min(0.12));
                w.m.beam(
                    MAIN,
                    b,
                    DVec3::new(s * (half.x - t * 0.35), 0.0, 0.0),
                    DVec3::new(s * (half.x - t * 0.35) * 0.94, size.y, 0.0),
                    r,
                    r,
                );
            }
            let n = if w.d.count > 0 {
                w.d.count as f64
            } else {
                (size.y / 0.29).floor()
            };
            for k in 0..n as usize {
                let y = size.y * (k as f64 + 0.6) / n;
                let x = half.x - t * 0.3;
                w.m.pole(
                    MAIN,
                    b,
                    DVec3::new(-x, y, 0.0),
                    DVec3::new(x, y, 0.0),
                    0.016,
                    0.016,
                );
            }
            w.m.spot(
                "climb",
                Use::Stand,
                b.go(0.0, 0.0, 0.25).yaw(PI),
                DVec3::new(size.x, size.y, 0.5),
            );
            w.m.solid(b.go(0.0, size.y / 2.0, 0.0), size.x, size.y, size.z);
        }
    }
}

impl Work<'_> {
    /// Still water, `half` its width and depth.
    fn water(&mut self, a: At, half: DVec2) {
        self.coloured(
            super::stuff::GLASS,
            Stuff::Glass,
            DVec3::new(0.05, 0.075, 0.07),
        );
        self.m
            .plate(super::stuff::GLASS, a, &rounded(half, 0.0, 1), 0.004);
        self.m.spot(
            "water",
            Use::Put,
            a,
            DVec3::new(half.x * 2.0, 0.3, half.y * 2.0),
        );
    }
}

/// A board hung from an iron arm on the wall behind it, at +z of it: it
/// reads from either side as one walks along the wall.
fn sign(w: &mut Work<'_>, a: At, size: DVec3) {
    // The wall is at -x; the board hangs clear of it.
    let t = size.z.clamp(0.02, 0.12);
    let arm = size.x;
    let top = size.y;
    let wall = -size.x / 2.0;
    let d = DVec2::new(arm * 0.76, (size.y - 0.2).max(0.1));
    let shape = match w.d.top.outline {
        Some(o) => o,
        None => w.choose(&[
            super::Outline::Rect,
            super::Outline::Oval,
            super::Outline::Rect,
            super::Outline::Octagon,
        ]),
    };
    let fine = matches!(w.make(), Make::Classic | Make::Country);
    w.m.rod(
        METAL,
        a,
        &[
            DVec3::new(wall, top - 0.03, 0.0),
            DVec3::new(size.x / 2.0, top - 0.03, 0.0),
        ],
        0.011,
    );
    w.m.board(
        METAL,
        a.go(wall + 0.004, top - 0.16, 0.0),
        0.008,
        0.34,
        0.06,
    );
    if fine {
        // A scroll under the arm.
        let spiral = |o: DVec3, r: f64, s: f64, turns: f64| -> Vec<DVec3> {
            (0..=18)
                .map(|k| {
                    let u = k as f64 / 18.0;
                    let (sn, c) = sin_cos(TAU * turns * u + PI);
                    o + DVec3::new(c * r * (1.0 - 0.72 * u), s * sn * r * (1.0 - 0.72 * u), 0.0)
                })
                .collect()
        };
        w.m.rod(
            METAL,
            a,
            &spiral(DVec3::new(wall + 0.12, top - 0.15, 0.0), 0.11, 1.0, 1.4),
            0.006,
        );
        w.m.rod(
            METAL,
            a,
            &spiral(
                DVec3::new(size.x / 2.0 - 0.02, top + 0.0, 0.0),
                0.05,
                -1.0,
                1.2,
            ),
            0.005,
        );
    } else {
        w.m.rod(
            METAL,
            a,
            &[
                DVec3::new(wall, top - 0.3, 0.0),
                DVec3::new(wall + arm * 0.55, top - 0.04, 0.0),
            ],
            0.009,
        );
    }
    // The board swings on its rings.
    let mid = wall + arm * 0.56;
    let y = top - 0.13;
    w.m.moving(
        "swing",
        false,
        DVec3::new(mid, top - 0.03, 0.0),
        DVec3::X,
        to_radians(14.0),
    );
    let n = 28;
    let o = super::tables::outline(shape, d / 2.0, 0.01, n);
    let o = if shape == super::Outline::Round {
        circle(d.min_element() / 2.0, n)
    } else {
        o
    };
    let b = a.go(mid, y - d.y / 2.0, 0.0);
    w.m.plate(MAIN, b.go(0.0, 0.0, -t / 2.0).pitch(FRAC_PI_2), &o, t);
    if shape == super::Outline::Rect {
        for s in [-1.0, 1.0] {
            w.m.board(
                MAIN,
                b.go(0.0, s * (d.y / 2.0 - 0.02), 0.0),
                d.x + 0.02,
                0.045,
                t + 0.02,
            );
            w.m.board(
                MAIN,
                b.go(s * (d.x / 2.0 - 0.012), 0.0, 0.0),
                0.04,
                d.y,
                t + 0.016,
            );
        }
    }
    let k = if shape == super::Outline::Rect {
        0.84
    } else {
        0.64
    };
    w.coloured(FACE, Stuff::Painted, DVec3::new(0.5, 0.42, 0.28));
    for s in [0.0, PI] {
        w.face(b.yaw(s), d * k, t);
    }
    for s in [-1.0, 1.0] {
        let x = mid + s * d.x * 0.32;
        w.m.rod(
            METAL,
            a,
            &[DVec3::new(x, y - 0.03, 0.0), DVec3::new(x, top - 0.03, 0.0)],
            0.0045,
        );
    }
    w.m.spot(
        "face",
        Use::Mount,
        b.go(0.0, 0.0, t / 2.0),
        DVec3::new(d.x * k, d.y * k, 0.01),
    );
    w.m.on = None;
    w.m.spot(
        "wall",
        Use::Mount,
        a.go(wall, top - 0.16, 0.0).yaw(FRAC_PI_2),
        DVec3::new(0.06, 0.34, 0.01),
    );
    w.up = 2.3;
}

fn stall(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let t = 0.06 * w.stout;
    let high = 0.88;
    let table = size.z * 0.62;
    let front = half.y - 0.12;
    let z = front - table / 2.0;
    // Posts, the front pair taller or shorter as the cloth falls forward.
    let fall = size.y * w.m.range(0.12, 0.2);
    let low = size.y - fall;
    let x = half.x - t;
    // The cloth sags between its ends.
    let (back_z, front_z) = (-half.y - 0.02, half.y + 0.12);
    let sag = 0.05 + 0.04 * w.d.wear;
    let height = |x: f64, u: f64| {
        let q = x / (half.x + 0.08);
        let wave = sin_cos(x * 7.0).0 * 0.008;
        size.y + 0.045
            - fall * u * (front_z - back_z) / (front - back_z).max(0.1)
            - sag * (1.0 - q * q) * (1.0 - (2.0 * u - 1.0) * (2.0 * u - 1.0))
            + wave * u
    };
    // A style's thicker rails stay under the cloth.
    let under = w.m.form.push(0.0, 0.5 * t);
    for s in [-1.0, 1.0] {
        for (z, y) in [(front - t / 2.0, low), (-half.y + 0.1, size.y - 0.02)] {
            w.m.beam(
                MAIN,
                a,
                DVec3::new(s * x, 0.0, z),
                DVec3::new(s * x, y, z),
                DVec2::splat(t),
                DVec2::splat(t),
            );
            w.m.solid(a.go(s * x, y / 2.0, z), t, y, t);
        }
        w.m.beam(
            MAIN,
            a,
            DVec3::new(s * x, size.y - 0.04 - under, -half.y + 0.1),
            DVec3::new(s * x, low - 0.02 - under, front - t / 2.0),
            DVec2::splat(t * 0.7),
            DVec2::splat(t * 0.7),
        );
        w.m.board(MAIN, a.go(s * x, high - 0.09, z), t * 0.6, 0.09, table);
    }
    w.m.board(
        MAIN,
        a.go(0.0, low - 0.03 - under, front - t / 2.0),
        2.0 * x,
        t * 0.8,
        t * 0.6,
    );
    // The rail at the back is low enough for the cloth to sag over it.
    let rail = -half.y + 0.1;
    let over = height(0.0, (rail + 0.3 * t - back_z) / (front_z - back_z));
    let y = (size.y - 0.04).min(over - 0.4 * t - 0.012) - under;
    w.m.board(MAIN, a.go(0.0, y, rail), 2.0 * x, t * 0.8, t * 0.6);
    let boards = ((table / 0.16).round() as usize).max(1);
    w.m.slab(
        MAIN,
        a.go(0.0, high - 0.035, z),
        &rounded(DVec2::new(half.x - 0.02, table / 2.0), 0.0, 1),
        0.035,
        boards,
    );
    // Its front, boarded.
    let n = (size.x / 0.2).round();
    if w.choose(&[true, true, false]) {
        let (y, wide) = (0.12 + (high - 0.16) / 2.0, size.x - 0.1);
        let boarded = |m: &mut Maker, n: f64, gap: f64| {
            for k in 0..n as usize {
                let b = a.go(wide * ((k as f64 + 0.5) / n - 0.5), y, front - 0.02);
                m.board(MAIN, b, wide / n - gap, high - 0.2, 0.018);
            }
        };
        w.m.merged(|m| boarded(m, n, 0.004), |m| boarded(m, 1.0, 0.0));
    }
    w.m.solid(a.go(0.0, high / 2.0, z), size.x, high, table);
    // The awning: striped cloth that sags between its ends, with a valance.
    let c = w.dye(1.0);
    w.coloured(SOFT, Stuff::Canvas, DVec3::ONE);
    let stripes = ((size.x / 0.3).round() as usize).max(2);
    let pale = DVec3::new(0.66, 0.61, 0.5);
    let color = w
        .finishes
        .iter()
        .find(|f| f.slot == SOFT)
        .map_or(DVec3::ONE, |f| f.color);
    let c = if color == DVec3::ONE {
        c * 1.2
    } else {
        DVec3::ONE
    };
    let rows = if w.m.detail < 0.5 { 3 } else { 7 };
    let cols = if w.m.detail < 0.5 { 1 } else { 3 };
    let edge = 0.2;
    for k in 0..stripes {
        let at = |j: usize| {
            (size.x + 0.16) * ((k as f64 + j as f64 / cols as f64) / stripes as f64 - 0.5)
        };
        w.m.tint = if k % 2 == 0 {
            c
        } else {
            pale / color.max(DVec3::splat(0.05)).min(DVec3::ONE)
        };
        let mut grid: Vec<Vec<DVec3>> = (0..=rows)
            .map(|i| {
                let u = i as f64 / rows as f64;
                (0..=cols)
                    .map(|j| DVec3::new(at(j), height(at(j), u), back_z + (front_z - back_z) * u))
                    .collect()
            })
            .collect();
        // The valance hangs in a scallop a stripe.
        for i in 1..=2 {
            grid.push(
                (0..=cols)
                    .map(|j| {
                        let round = if i == 2 {
                            0.05 * sin_cos(PI * j as f64 / cols as f64).0
                        } else {
                            0.0
                        };
                        DVec3::new(
                            at(j),
                            height(at(j), 1.0) - edge * 0.5 * i as f64 - round,
                            front_z + 0.012,
                        )
                    })
                    .collect(),
            );
        }
        w.m.sheet(SOFT, a, &grid, 0.004);
    }
    w.m.tint = DVec3::ONE;
    w.m.spot(
        "top",
        Use::Put,
        a.go(0.0, high, z),
        DVec3::new(size.x - 0.3, 0.6, table - 0.05),
    );
    if w.d.filled > 0.0 {
        // Boxes of what it sells, tipped to the street.
        let n = ((size.x - 0.2) / 0.52).floor().max(1.0);
        for k in 0..n as usize {
            if !w.m.chance(0.4 + 0.6 * w.d.filled) {
                continue;
            }
            let b = a
                .go(
                    (size.x - 0.2) * ((k as f64 + 0.5) / n - 0.5),
                    high + 0.06,
                    z + 0.02,
                )
                .pitch(0.2);
            let (hx, hz, h) = (0.22, (table * 0.42).min(0.3), 0.11);
            for s in [-1.0, 1.0] {
                w.m.board(MAIN, b.go(0.0, h / 2.0, s * hz), 2.0 * hx, h, 0.012);
                w.m.board(MAIN, b.go(s * hx, h / 2.0, 0.0), 0.012, h, 2.0 * hz);
            }
            w.m.board(MAIN, b.go(0.0, 0.01, 0.0), 2.0 * hx, 0.01, 2.0 * hz);
            let each = w.m.range(0.03, 0.045);
            w.heap(b.go(0.0, h * 0.95, 0.0), DVec2::new(hx, hz), false, each);
        }
    }
    w.m.spot(
        "keeper",
        Use::Stand,
        a.go(0.0, 0.0, z - table / 2.0 - 0.3),
        DVec3::new(0.7, 1.8, 0.6),
    );
    for s in [-1.0, 0.0, 1.0] {
        w.m.spot(
            "place",
            Use::Stand,
            a.go(s * size.x * 0.3, 0.0, half.y + 0.4).yaw(PI),
            DVec3::new(0.6, 1.8, 0.6),
        );
    }
    w.front = 1.0;
}

fn fence(w: &mut Work<'_>, a: At, size: DVec3) {
    let make = w.make();
    let gate = w.d.kind == Kind::Gate;
    let h = size.y;
    let iron = matches!(make, Make::Classic | Make::Industrial);
    if make == Make::Modern && w.d.variation > 0.0 && w.m.chance(0.4) {
        w.finish(MAIN, Stuff::Painted);
    }
    if iron {
        w.coloured(METAL, Stuff::Enamel, DVec3::splat(0.022));
    }
    let slot = if iron { METAL } else { MAIN };
    let t = if iron { 0.05 } else { 0.095 * w.stout };
    let bays = if gate {
        1.0
    } else {
        (size.x / if iron { 2.4 } else { 2.0 }).ceil().max(1.0)
    };
    let each = size.x / bays;
    let rough = w.m.rough;
    // Lengths of fence meet at their ends: a post stands on the left one.
    for k in 0..=bays as usize {
        if k == bays as usize && !gate {
            break;
        }
        let x = -size.x / 2.0
            + each * k as f64
            + if gate {
                if k == 0 { t / 2.0 } else { -t / 2.0 }
            } else {
                0.0
            };
        let top = h + if iron { 0.06 } else { 0.04 };
        let lean = w.m.stray(rough * 1.5);
        let b = a.go(x, 0.0, 0.0).roll(lean);
        if make == Make::Rustic {
            w.m.pole(
                slot,
                b,
                DVec3::new(0.0, -0.2, 0.0),
                DVec3::new(0.0, top, 0.0),
                t * 0.55,
                t * 0.5,
            );
        } else {
            w.m.beam(
                slot,
                b,
                DVec3::new(0.0, -0.2, 0.0),
                DVec3::new(0.0, top, 0.0),
                DVec2::splat(t),
                DVec2::splat(t),
            );
            w.m.turned(
                slot,
                b.go(0.0, top, 0.0),
                &[
                    (t * 0.62, 0.0),
                    (t * 0.62, 0.014),
                    (t * 0.24, 0.03),
                    (t * 0.4, 0.06),
                    (t * 0.3, 0.09),
                    (0.0, 0.1),
                ],
            );
        }
    }
    if gate {
        let hinge = DVec3::new(-size.x / 2.0 + t, 0.0, 0.0);
        w.m.moving("gate", false, hinge, -DVec3::Y, 1.7);
    }
    let style = w.d.back.shape.unwrap_or_else(|| {
        w.choose(match make {
            Make::Rustic => &[super::BackShape::Ladder, super::BackShape::Cross],
            Make::Country => &[super::BackShape::Splat, super::BackShape::Ladder],
            Make::Classic | Make::Industrial => &[super::BackShape::Spindles],
            Make::Modern => &[super::BackShape::Panel],
        })
    });
    for k in 0..bays as usize {
        let (lo, hi) = if gate {
            (-size.x / 2.0 + t + 0.012, size.x / 2.0 - t - 0.012)
        } else {
            let x = -size.x / 2.0 + each * k as f64;
            (x, x + each)
        };
        let (mid, l) = ((lo + hi) / 2.0, hi - lo);
        let front = if iron || gate { 0.0 } else { t * 0.4 };
        use super::BackShape::*;
        match style {
            Ladder | Cross | None => {
                let n = if w.d.count > 0 {
                    w.d.count as usize
                } else if style == Cross {
                    2
                } else {
                    3
                };
                for i in 0..n {
                    let y = if style == Cross {
                        if i == 0 { 0.22 * h } else { 0.9 * h }
                    } else {
                        h * (0.24 + 0.68 * i as f64 / (n - 1).max(1) as f64)
                    };
                    let (p, q) = (w.m.stray(rough * 1.2), w.m.stray(rough * 1.2));
                    if make == Make::Rustic {
                        let r = t * 0.36;
                        let thick = r * w.m.range(0.85, 1.1);
                        w.m.pole(
                            slot,
                            a,
                            DVec3::new(lo - 0.05, y + p, front),
                            DVec3::new(hi + 0.05, y + q, front),
                            thick,
                            r,
                        );
                    } else {
                        w.m.board(slot, a.go(mid, y, front), l, 0.11, 0.028);
                    }
                }
                if style == Cross || gate {
                    let r = DVec2::new(0.07, 0.028) * w.stout;
                    w.m.beam(
                        slot,
                        a,
                        DVec3::new(lo, h * 0.22, front + 0.028),
                        DVec3::new(hi, h * 0.9, front + 0.028),
                        r,
                        r,
                    );
                    if style == Cross && !gate {
                        w.m.beam(
                            slot,
                            a,
                            DVec3::new(lo, h * 0.9, front - 0.028),
                            DVec3::new(hi, h * 0.22, front - 0.028),
                            r,
                            r,
                        );
                    }
                }
                if gate {
                    for x in [lo + 0.045, hi - 0.045] {
                        w.m.board(slot, a.go(x, h * 0.57, 0.0), 0.09, h * 0.84, 0.03);
                    }
                }
            }
            Spindles => {
                for y in [0.12, h * 0.88] {
                    w.m.board(
                        slot,
                        a.go(mid, y, 0.0),
                        l,
                        0.035,
                        if iron { 0.014 } else { 0.05 },
                    );
                }
                let n = (l / 0.125).round().max(1.0);
                for i in 0..n as usize {
                    let x = lo + l * (i as f64 + 0.5) / n;
                    if iron {
                        w.m.pole(
                            slot,
                            a,
                            DVec3::new(x, 0.06, 0.0),
                            DVec3::new(x, h - 0.07, 0.0),
                            0.008,
                            0.008,
                        );
                        w.m.turned_by(
                            slot,
                            a.go(x, h - 0.08, 0.0),
                            &[
                                (0.008, 0.0),
                                (0.013, 0.006),
                                (0.008, 0.012),
                                (0.02, 0.03),
                                (0.0, 0.08),
                            ],
                            5,
                        );
                    } else {
                        w.m.pole(
                            slot,
                            a,
                            DVec3::new(x, 0.12, 0.0),
                            DVec3::new(x, h * 0.88, 0.0),
                            0.015,
                            0.015,
                        );
                    }
                }
            }
            Panel | Padded => {
                // Boards close together, laid along or stood up.
                let along = w.d.top.boards == 0 || w.d.top.boards % 2 == 1;
                if along {
                    let n = ((h - 0.06) / 0.15).round().max(1.0);
                    for i in 0..n as usize {
                        let y = 0.06 + (h - 0.06) * (i as f64 + 0.5) / n;
                        w.m.board(
                            slot,
                            a.go(mid, y, front),
                            l - 0.004,
                            (h - 0.06) / n - 0.015,
                            0.022,
                        );
                    }
                } else {
                    let n = (l / 0.14).round().max(1.0);
                    for i in 0..n as usize {
                        w.m.board(
                            slot,
                            a.go(lo + l * (i as f64 + 0.5) / n, h / 2.0 + 0.03, front),
                            l / n - 0.004,
                            h - 0.06,
                            0.022,
                        );
                    }
                }
            }
            Splat => {
                for y in [h * 0.25, h * 0.75] {
                    w.m.board(slot, a.go(mid, y, 0.0), l, 0.08, 0.035);
                }
                let wide = 0.085;
                let n = (l / (wide * 1.75)).round().max(1.0);
                let point = w.d.top.boards != 1;
                for i in 0..n as usize {
                    let x = lo + l * (i as f64 + 0.5) / n;
                    let y = h * (1.0 + w.m.stray(0.012 * w.d.wear));
                    let e = wide / 2.0;
                    let foot = 0.05;
                    // Laid out in the board's own plane, its grain up it.
                    let b = a
                        .go(x, foot, 0.0175 + 0.011)
                        .roll(FRAC_PI_2 + w.m.stray(rough * 2.0))
                        .pitch(FRAC_PI_2);
                    let o = if point {
                        vec![
                            DVec2::new(0.0, -e),
                            DVec2::new(y - foot - e, -e),
                            DVec2::new(y - foot, 0.0),
                            DVec2::new(y - foot - e, e),
                            DVec2::new(0.0, e),
                        ]
                    } else {
                        vec![
                            DVec2::new(0.0, -e),
                            DVec2::new(y - foot, -e),
                            DVec2::new(y - foot, e),
                            DVec2::new(0.0, e),
                        ]
                    };
                    w.m.plate(slot, b.go(0.0, -0.011, 0.0), &o, 0.02);
                }
            }
        }
    }
    if gate {
        w.m.solid(a.go(0.0, h / 2.0, 0.0), size.x - 2.0 * t, h, 0.05);
        let x = size.x / 2.0 - t - 0.07;
        w.m.board(METAL, a.go(x, h * 0.72, 0.026), 0.12, 0.03, 0.012);
        w.m.spot(
            "latch",
            Use::Hold,
            a.go(x, h * 0.72, 0.05).yaw(PI),
            DVec3::splat(0.1),
        );
        w.m.on = None;
        for s in [-1.0, 1.0] {
            w.m.solid(a.go(s * (size.x - t) / 2.0, h / 2.0, 0.0), t, h, t);
        }
        w.front = size.x;
    } else {
        w.m.solid(a.go(0.0, h / 2.0, 0.0), size.x, h, t);
    }
}

fn well(w: &mut Work<'_>, a: At, size: DVec3) {
    let r = size.x.min(size.z) / 2.0;
    let brick = w.choose(&[false, false, true]);
    // Each brick is a block of its own: burnt clay, no wall's pattern.
    w.finish(TRIM, if brick { Stuff::Clay } else { Stuff::Stone });
    let high = 0.78_f64.min(size.y * 0.5);
    let wall = r * 0.24;
    let rows = (high / 0.15).round().max(2.0);
    let n = ((TAU * r / 0.36).round() as usize).max(8);
    let ease = std::mem::replace(&mut w.m.ease, 0.014);
    let laid = |m: &mut Maker| {
        for k in 0..rows as usize {
            let (y0, y1) = (
                high * k as f64 / rows,
                high * (k as f64 + 1.0) / rows - 0.004,
            );
            let cap = k + 1 == rows as usize;
            let mut g = if k % 2 == 0 { 0.0 } else { 0.5 };
            for i in 0..n {
                let next = if i + 1 == n {
                    n as f64 + if k % 2 == 0 { 0.0 } else { 0.5 }
                } else {
                    i as f64 + 1.0 + if k % 2 == 0 { 0.0 } else { 0.5 } + m.stray(0.16)
                };
                let (p, q) = (TAU * g / n as f64, TAU * next / n as f64 - 0.008);
                g = next;
                let out = r - 0.02 + m.unit() * 0.02 + if cap { 0.03 } else { 0.0 };
                let inn = r - wall - if cap { 0.015 } else { 0.0 };
                // A wedge of the ring.
                let o = |s: f64| -> Vec<DVec2> {
                    let m = (p + q) / 2.0;
                    let e = s / r;
                    [
                        (p + e, inn + s),
                        (p + e, out - s),
                        (m, out - s),
                        (q - e, out - s),
                        (q - e, inn + s),
                        (m, inn + s),
                    ]
                    .iter()
                    .map(|&(g, r)| {
                        let (s, c) = sin_cos(g);
                        DVec2::new(c * r, s * r)
                    })
                    .rev()
                    .collect()
                };
                let e = if m.detail < 0.5 { 0.001 } else { 0.012 };
                let ring = |s: f64, y: f64| {
                    o(s).into_iter()
                        .map(|p| DVec3::new(p.x, y, p.y))
                        .collect::<Vec<_>>()
                };
                let rings = [
                    ring(e, y0),
                    ring(0.0, y0 + e),
                    ring(0.0, y1 - e),
                    ring(e, y1),
                ];
                m.skin(
                    TRIM,
                    a,
                    &rings,
                    &[],
                    [true; 2],
                    super::maker::Grain::Axis(DVec3::X),
                );
            }
        }
    };
    w.m.merged(laid, |m| {
        let cap = high * (1.0 - 1.0 / rows);
        let wall = [
            (r - 0.01, 0.0),
            (r - 0.01, cap),
            (r + 0.02, cap),
            (r + 0.02, high - 0.004),
            (r - wall - 0.015, high - 0.004),
            (r - wall, 0.1),
        ];
        m.turned_by(TRIM, a, &wall, 14);
    });
    w.m.ease = ease;
    w.water(a.go(0.0, 0.12, 0.0), DVec2::splat((r - wall) * 0.74));
    // Two posts, a windlass between them, and a little roof.
    let t = 0.1 * w.stout;
    let x = r - wall / 2.0;
    let eaves = size.y * 0.76;
    for s in [-1.0, 1.0] {
        w.m.beam(
            MAIN,
            a,
            DVec3::new(s * x, high - 0.02, 0.0),
            DVec3::new(s * x, size.y - 0.12, 0.0),
            DVec2::splat(t),
            DVec2::splat(t),
        );
        w.m.solid(a.go(s * x, size.y / 2.0, 0.0), t, size.y, t);
        for z in [-1.0, 1.0] {
            w.m.beam(
                MAIN,
                a,
                DVec3::new(s * x, eaves - 0.25, 0.0),
                DVec3::new(s * x, eaves + 0.06, z * r * 0.55),
                DVec2::splat(t * 0.6),
                DVec2::splat(t * 0.6),
            );
        }
    }
    let ridge = size.y;
    let slope = DVec2::new(r * 0.95, ridge - eaves);
    let l = slope.length();
    let angle = og_core::math::double::atan2(slope.y, slope.x);
    let rows = (l / 0.2).round().max(2.0);
    for s in [-1.0, 1.0] {
        for k in 0..rows as usize {
            let u = l * (k as f64 + 0.5) / rows;
            let b = a
                .go(0.0, ridge, 0.0)
                .yaw(if s > 0.0 { 0.0 } else { PI })
                .pitch(angle)
                .go(0.0, -0.012, u);
            let wide = size.x + 0.1 + w.m.stray(0.02);
            w.m.board(MAIN, b.pitch(-0.05), wide, 0.022, l / rows + 0.03);
        }
    }
    let y = high + (eaves - high) * 0.42;
    w.m.moving(
        "windlass",
        false,
        DVec3::new(0.0, y, 0.0),
        DVec3::X,
        6.0 * TAU,
    );
    w.m.pole(
        MAIN,
        a,
        DVec3::new(-x + t / 2.0, y, 0.0),
        DVec3::new(x - t / 2.0, y, 0.0),
        0.06,
        0.06,
    );
    let c = x + t / 2.0;
    w.m.rod(
        METAL,
        a,
        &[
            DVec3::new(x - t, y, 0.0),
            DVec3::new(c + 0.06, y, 0.0),
            DVec3::new(c + 0.065, y - 0.02, 0.0),
            DVec3::new(c + 0.065, y - 0.24, 0.0),
            DVec3::new(c + 0.08, y - 0.25, 0.0),
            DVec3::new(c + 0.2, y - 0.25, 0.0),
        ],
        0.011,
    );
    w.m.spot(
        "crank",
        Use::Hold,
        a.go(c + 0.15, y - 0.25, 0.0),
        DVec3::new(0.12, 0.04, 0.04),
    );
    w.m.on = None;
    w.finish(SOFT, Stuff::Rope);
    let rope = |m: &mut Maker| {
        for k in 0..7 {
            let b = a.go(-0.06 + 0.021 * k as f64, y, 0.0).roll(FRAC_PI_2);
            m.hoop(SOFT, b, 0.068, 0.0105);
        }
    };
    w.m.merged(rope, |m| {
        let end = |x: f64| DVec3::new(x, y, 0.0);
        m.pole(SOFT, a, end(-0.07), end(0.077), 0.078, 0.078);
    });
    let hang = high + 0.12;
    w.m.rod(
        SOFT,
        a,
        &[
            DVec3::new(0.0, hang + 0.3, 0.068),
            DVec3::new(0.0, y, 0.068),
        ],
        0.01,
    );
    w.staves(
        a.go(0.0, hang - 0.06, 0.068),
        0.26,
        &|u| 0.115 + 0.025 * u,
        [true, false],
        &[0.15, 0.8],
    );
    w.m.rod(
        METAL,
        a.go(0.0, hang + 0.18, 0.068),
        &curve(
            &[
                DVec3::new(-0.14, 0.0, 0.0),
                DVec3::new(-0.1, 0.1, 0.0),
                DVec3::new(0.0, 0.135, 0.0),
                DVec3::new(0.1, 0.1, 0.0),
                DVec3::new(0.14, 0.0, 0.0),
            ],
            3,
        ),
        0.005,
    );
    w.m.collide(a.go(0.0, high / 2.0, 0.0), Shape::Cylinder(r, high));
    w.m.spot(
        "draw",
        Use::Stand,
        a.go(0.0, 0.0, r + 0.35).yaw(PI),
        DVec3::new(0.7, 1.8, 0.7),
    );
    w.front = 0.9;
}

/// A handcart, or with four wheels a wagon; its shafts reach to +z.
fn cart(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let four = w.d.count >= 4 || w.d.count == 0 && size.z > 3.2;
    let r = (size.y * if four { 0.36 } else { 0.42 }).clamp(0.2, 0.75);
    let wide = 0.055 * w.stout;
    let bed = size.z * if four { 0.8 } else { 0.62 };
    let z0 = -half.y + bed / 2.0;
    let deck = r + if four { 0.16 } else { 0.1 };
    let inner = size.x - 2.0 * (wide * 2.6);
    let t = 0.024 * w.stout;
    let n = ((inner / 0.15).round() as usize).max(2);
    // Boards run its length.
    let b = a.go(0.0, deck, z0);
    w.m.slab(
        MAIN,
        b.yaw(FRAC_PI_2),
        &rounded(DVec2::new(bed, inner) / 2.0, 0.0, 1),
        t,
        n,
    );
    for k in 0..3 {
        w.m.board(
            MAIN,
            a.go(0.0, deck - 0.04, z0 + bed * 0.4 * (k as f64 - 1.0)),
            inner * 0.98,
            0.08,
            0.07,
        );
    }
    let side = (size.y - deck - t).max(0.12);
    let rows = (side / 0.16).round().max(1.0);
    let slats = w.choose(&[false, true]);
    for k in 0..rows as usize {
        let h = side / rows * if slats { 0.62 } else { 0.98 };
        let y = deck + t + side * (k as f64 + 0.5) / rows;
        for s in [-1.0, 1.0] {
            w.m.board(MAIN, a.go(s * (inner / 2.0 - t / 2.0), y, z0), t, h, bed);
        }
        w.m.board(
            MAIN,
            a.go(0.0, y, z0 + bed / 2.0 - t / 2.0),
            inner - 2.0 * t,
            h,
            t,
        );
    }
    for s in [-1.0, 1.0] {
        for k in 0..3 {
            w.m.board(
                MAIN,
                a.go(
                    s * (inner / 2.0 + 0.018),
                    deck + side / 2.0 - 0.02,
                    z0 + bed * 0.42 * (k as f64 - 1.0),
                ),
                0.036,
                side + 0.12,
                0.05,
            );
        }
    }
    // The tail board drops on its hinges.
    w.m.moving(
        "tail",
        false,
        DVec3::new(0.0, deck + t, z0 - bed / 2.0),
        -DVec3::X,
        1.9,
    );
    for k in 0..rows as usize {
        let h = side / rows * if slats { 0.62 } else { 0.98 };
        w.m.board(
            MAIN,
            a.go(
                0.0,
                deck + t + side * (k as f64 + 0.5) / rows,
                z0 - bed / 2.0 + t / 2.0,
            ),
            inner - 2.0 * t,
            h,
            t,
        );
    }
    for s in [-1.0, 1.0] {
        w.m.board(
            MAIN,
            a.go(
                s * inner * 0.34,
                deck + t + side / 2.0,
                z0 - bed / 2.0 - 0.012,
            ),
            0.06,
            side * 0.96,
            0.024,
        );
    }
    w.m.solid(
        a.go(0.0, deck + side / 2.0, z0 - bed / 2.0 + t / 2.0),
        inner,
        side,
        t,
    );
    w.m.on = None;
    let axles: Vec<f64> = if four {
        vec![z0 - bed * 0.32, z0 + bed * 0.34]
    } else {
        vec![z0 - bed * 0.04]
    };
    let x = half.x - wide * 1.2;
    for (i, &z) in axles.iter().enumerate() {
        let q = if four && i == 1 { r * 0.84 } else { r };
        w.m.board(MAIN, a.go(0.0, r, z), 2.0 * x - wide * 2.6, 0.09, 0.09);
        w.m.board(
            MAIN,
            a.go(0.0, (r + deck) / 2.0 + 0.02, z),
            inner * 0.9,
            deck - r,
            0.08,
        );
        for s in [-1.0, 1.0] {
            let name = if s < 0.0 { "wheel-right" } else { "wheel-left" };
            w.m.moving(name, false, DVec3::new(s * x, q, z), DVec3::X, TAU);
            w.wheel(a.go(s * x, q, z), q, wide);
            w.m.collide(a.go(s * x, q, z).roll(FRAC_PI_2), Shape::Cylinder(q, wide));
            w.m.on = None;
        }
    }
    // Shafts to push or pull it by.
    let reach = half.y - (z0 + bed / 2.0);
    let sx = if four { inner * 0.2 } else { inner * 0.42 };
    let from = z0 + if four { bed * 0.36 } else { -bed * 0.3 };
    for s in [-1.0, 1.0] {
        let path = curve(
            &[
                DVec3::new(s * sx, deck - 0.07, from),
                DVec3::new(s * sx, deck - 0.07, z0 + bed / 2.0),
                DVec3::new(s * sx * 0.96, deck - 0.02, z0 + bed / 2.0 + reach * 0.6),
                DVec3::new(s * sx * 0.92, deck + 0.02, half.y),
            ],
            3,
        );
        w.m.swept(
            MAIN,
            a,
            &path,
            &rounded(DVec2::splat(0.028 * w.stout.min(1.2)), 0.008, 1),
            DVec3::Y,
            false,
            &|k| 1.0 - 0.3 * k,
        );
        w.m.spot(
            "shaft",
            Use::Hold,
            a.go(s * sx * 0.92, deck + 0.02, half.y - 0.12),
            DVec3::new(0.05, 0.05, 0.2),
        );
    }
    w.m.pole(
        MAIN,
        a,
        DVec3::new(-sx * 0.94, deck, half.y - reach * 0.22),
        DVec3::new(sx * 0.94, deck, half.y - reach * 0.22),
        0.018,
        0.018,
    );
    if !four {
        // Props that keep it level when it stands.
        for s in [-1.0, 1.0] {
            w.m.beam(
                MAIN,
                a,
                DVec3::new(s * sx, 0.0, z0 + bed * 0.46),
                DVec3::new(s * sx, deck - 0.06, z0 + bed * 0.44),
                DVec2::splat(0.045),
                DVec2::splat(0.055),
            );
        }
    }
    w.m.solid(a.go(0.0, deck + t / 2.0, z0), inner, t + 0.08, bed);
    for s in [-1.0, 1.0] {
        w.m.solid(
            a.go(s * inner / 2.0, deck + side / 2.0, z0),
            t * 2.0,
            side,
            bed,
        );
    }
    w.m.solid(
        a.go(0.0, deck + side / 2.0, z0 + bed / 2.0),
        inner,
        side,
        t * 2.0,
    );
    let room = DVec3::new(inner - 3.0 * t, side * 1.4, bed - 3.0 * t);
    w.m.spot("load", Use::Put, a.go(0.0, deck + t, z0), room);
    if w.d.filled > 0.0 {
        w.heap(
            a.go(0.0, deck + t + side * w.d.filled * 0.95, z0),
            DVec2::new(room.x, room.z) / 2.0,
            false,
            0.06,
        );
    }
    w.m.spot(
        "pull",
        Use::Stand,
        a.go(0.0, 0.0, half.y - 0.1),
        DVec3::new(0.7, 1.8, 0.6),
    );
}

fn bin(w: &mut Work<'_>, a: At, size: DVec3) {
    let make = w.make();
    let (r, h) = (size.x.min(size.z) / 2.0, size.y);
    let lid = h * 0.12;
    match make {
        Make::Rustic | Make::Country => {
            // Slats round an iron can, open above.
            let n = ((TAU * r / 0.085).round() as usize).max(8);
            for k in 0..n {
                let b = a.yaw(TAU * k as f64 / n as f64);
                w.m.board(
                    MAIN,
                    b.go(0.0, h / 2.0 + 0.03, r - 0.012),
                    0.062,
                    h - 0.06,
                    0.02,
                );
            }
            w.m.hollow(
                METAL,
                a,
                &[(r * 0.84, 0.04), (r * 0.88, 0.05), (r * 0.9, h - 0.03)],
                0.003,
                0.01,
            );
            for y in [0.16, 0.84] {
                w.m.band(METAL, a.go(0.0, h * y, 0.0), r - 0.024, 0.03, 0.004, 0.0, 0);
            }
            w.m.hoop(METAL, a.go(0.0, h, 0.0), r - 0.012, 0.009);
        }
        Make::Modern => {
            let c = w.m.pick(&[
                DVec3::new(0.03, 0.05, 0.035),
                DVec3::splat(0.035),
                DVec3::new(0.05, 0.055, 0.06),
            ]);
            w.coloured(MAIN, Stuff::Plastic, c);
            let half = DVec2::new(r, r * 1.05);
            // A wheeled bin: a tapered box, a lid hinged behind.
            let o = |k: f64, y: f64| -> Vec<DVec3> {
                rounded(half * k, r * 0.16, 3)
                    .into_iter()
                    .rev()
                    .map(|p| DVec3::new(p.x, y, p.y))
                    .collect()
            };
            let top = h - lid;
            let rings = [
                o(0.76, 0.05),
                o(0.8, 0.07),
                o(0.96, top - 0.05),
                o(1.02, top - 0.045),
                o(1.02, top),
                o(0.94, top),
                o(0.76, 0.12),
            ];
            w.m.skin(
                MAIN,
                a,
                &rings,
                &[],
                [true; 2],
                super::maker::Grain::Axis(DVec3::Y),
            );
            w.finish(RUBBER, Stuff::Rubber);
            for s in [-1.0, 1.0] {
                let b = a.go(s * r * 0.8, 0.1, -half.y * 0.82).roll(FRAC_PI_2);
                w.m.turned(
                    RUBBER,
                    b,
                    &[(0.085, -0.025), (0.1, -0.018), (0.1, 0.018), (0.085, 0.025)],
                );
            }
            w.m.rod(
                MAIN,
                a,
                &[
                    DVec3::new(-r * 0.7, top + 0.02, -half.y * 1.12),
                    DVec3::new(r * 0.7, top + 0.02, -half.y * 1.12),
                ],
                0.014,
            );
            w.m.moving("lid", false, DVec3::new(0.0, top, -half.y), -DVec3::X, 3.6);
            let rings = [
                o(1.05, top + 0.002),
                o(1.06, top + 0.03),
                o(0.98, top + lid * 0.7),
                o(0.7, h),
            ];
            w.m.skin(
                MAIN,
                a,
                &rings,
                &[],
                [true; 2],
                super::maker::Grain::Axis(DVec3::X),
            );
            w.m.spot(
                "lid",
                Use::Hold,
                a.go(0.0, top + 0.02, half.y * 1.05).yaw(PI),
                DVec3::splat(0.12),
            );
            w.m.on = None;
        }
        _ => {
            let stuff = if make == Make::Classic {
                Stuff::Enamel
            } else {
                Stuff::Steel
            };
            w.coloured(
                MAIN,
                stuff,
                if make == Make::Classic {
                    DVec3::new(0.02, 0.035, 0.026)
                } else {
                    DVec3::ONE
                },
            );
            // A dustbin: ribbed, a lid with a handle.
            let top = h - lid;
            let mut p = vec![(r * 0.8, 0.0), (r * 0.82, 0.02)];
            for k in 0..3 {
                let y = top * (0.25 + 0.25 * k as f64);
                let q = r * (0.82 + 0.12 * y / top);
                p.extend([
                    (q, y - 0.015),
                    (q + 0.007, y - 0.007),
                    (q + 0.007, y + 0.007),
                    (q, y + 0.015),
                ]);
            }
            p.extend([(r * 0.94, top - 0.01), (r * 0.96, top)]);
            w.m.hollow(MAIN, a, &p, 0.003, 0.01);
            for s in [-1.0, 1.0] {
                let b = a.go(s * r * 0.9, top * 0.8, 0.0).yaw(s * FRAC_PI_2);
                w.m.rod(
                    METAL,
                    b,
                    &curve(
                        &[
                            DVec3::new(-0.06, 0.02, 0.0),
                            DVec3::new(-0.05, -0.01, 0.035),
                            DVec3::new(0.05, -0.01, 0.035),
                            DVec3::new(0.06, 0.02, 0.0),
                        ],
                        3,
                    ),
                    0.006,
                );
            }
            w.m.moving("lid", true, DVec3::new(0.0, top, 0.0), DVec3::Y, 0.3);
            w.m.turned(
                MAIN,
                a.go(0.0, top, 0.0),
                &[
                    (r, -0.03),
                    (r * 1.01, 0.005),
                    (r * 0.9, 0.012),
                    (r * 0.6, lid * 0.4),
                    (r * 0.2, lid * 0.55),
                    (0.0, lid * 0.58),
                ],
            );
            w.m.rod(
                METAL,
                a.go(0.0, top + lid * 0.5, 0.0),
                &curve(
                    &[
                        DVec3::new(-0.06, 0.0, 0.0),
                        DVec3::new(-0.045, lid * 0.45, 0.0),
                        DVec3::new(0.045, lid * 0.45, 0.0),
                        DVec3::new(0.06, 0.0, 0.0),
                    ],
                    3,
                ),
                0.006,
            );
            w.m.spot("lid", Use::Hold, a.go(0.0, h, 0.0), DVec3::splat(0.1));
            w.m.on = None;
        }
    }
    w.m.spot(
        "inside",
        Use::Put,
        a.go(0.0, 0.08, 0.0),
        DVec3::new(r * 1.2, h * 0.8, r * 1.2),
    );
    w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
}

fn mailbox(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    let c = w.m.pick(&[
        DVec3::new(0.38, 0.025, 0.02),
        DVec3::new(0.04, 0.08, 0.18),
        DVec3::new(0.03, 0.09, 0.05),
    ]);
    if make == Make::Classic {
        // A pillar box.
        w.coloured(METAL, Stuff::Enamel, c);
        let (r, h) = (half.min_element(), size.y);
        let p: Vec<_> = [
            (1.0, 0.0),
            (1.0, 0.07),
            (0.88, 0.09),
            (0.88, 0.8),
            (0.96, 0.815),
            (0.96, 0.835),
            (0.9, 0.85),
            (1.06, 0.87),
            (1.06, 0.9),
            (0.8, 0.955),
            (0.0, 1.0),
        ]
        .iter()
        .map(|&(x, y)| (x * r, y * h))
        .collect();
        w.m.turned(METAL, a, &p);
        w.coloured(TRIM, Stuff::Enamel, DVec3::splat(0.01));
        w.m.board(TRIM, a.go(0.0, h * 0.75, r * 0.86), r * 1.0, 0.05, 0.03);
        w.m.board(METAL, a.go(0.0, h * 0.785, r * 0.9), r * 1.15, 0.02, 0.07);
        let d = DVec2::new(r * 1.1, h * 0.46);
        w.m.moving(
            "door",
            false,
            DVec3::new(-d.x / 2.0, h * 0.42, r * 0.84),
            -DVec3::Y,
            1.7,
        );
        w.m.board(METAL, a.go(0.0, h * 0.42, r * 0.84), d.x, d.y, 0.035);
        w.m.on = None;
        w.coloured(FACE, Stuff::Paper, DVec3::splat(0.6));
        w.face(
            a.go(0.0, h * 0.5, r * 0.84 + 0.018),
            DVec2::new(r * 0.5, r * 0.62),
            0.0,
        );
        w.m.spot(
            "slot",
            Use::Put,
            a.go(0.0, h * 0.75, r * 0.9).yaw(PI),
            DVec3::new(r, 0.05, 0.05),
        );
        w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
    } else {
        // A box on a post, its flap at the front.
        w.coloured(
            TRIM,
            if make == Make::Rustic {
                Stuff::Pine
            } else {
                Stuff::Enamel
            },
            if make == Make::Rustic { DVec3::ONE } else { c },
        );
        let t = 0.09 * w.stout;
        let (x, long) = (0.11_f64.min(half.x), size.z.min(0.5) / 2.0);
        let top = 0.2;
        let y = size.y - top - x;
        w.m.beam(
            MAIN,
            a,
            DVec3::ZERO,
            DVec3::new(0.0, y, 0.0),
            DVec2::splat(t),
            DVec2::splat(t),
        );
        w.m.beam(
            MAIN,
            a,
            DVec3::new(0.0, y - 0.24, 0.0),
            DVec3::new(0.0, y, long * 0.7),
            DVec2::splat(t * 0.5),
            DVec2::splat(t * 0.5),
        );
        w.m.board(
            MAIN,
            a.go(0.0, y + 0.012, 0.0),
            2.0 * x + 0.03,
            0.024,
            2.0 * long,
        );
        let foot = y + 0.024;
        let arch = |k: f64| -> Vec<DVec2> {
            let q = x * k;
            let mut o = vec![DVec2::new(q, foot)];
            for i in 0..=8 {
                let (s, c) = sin_cos(PI * i as f64 / 8.0);
                o.push(DVec2::new(c * q, foot + top - 0.02 + s * q));
            }
            o.push(DVec2::new(-q, foot));
            o
        };
        let ring = |k: f64, z: f64| {
            arch(k)
                .into_iter()
                .map(|p| DVec3::new(p.x, p.y, z))
                .collect::<Vec<_>>()
        };
        w.m.skin(
            TRIM,
            a,
            &[ring(1.0, -long), ring(1.0, long - 0.012)],
            &[],
            [true; 2],
            super::maker::Grain::Axis(DVec3::Z),
        );
        w.m.moving("door", false, DVec3::new(0.0, foot, long), DVec3::X, 1.6);
        w.m.skin(
            TRIM,
            a,
            &[ring(1.05, long - 0.012), ring(1.05, long)],
            &[],
            [true; 2],
            super::maker::Grain::Axis(DVec3::Z),
        );
        w.m.board(
            METAL,
            a.go(0.0, foot + top + x * 0.7, long + 0.012),
            0.03,
            0.03,
            0.02,
        );
        w.m.on = None;
        w.m.moving(
            "flag",
            false,
            DVec3::new(x + 0.008, foot + 0.12, 0.02),
            -DVec3::X,
            FRAC_PI_2,
        );
        w.m.board(
            METAL,
            a.go(x + 0.008, foot + 0.12, -0.06),
            0.004,
            0.018,
            0.18,
        );
        w.m.board(
            METAL,
            a.go(x + 0.008, foot + 0.14, -0.13),
            0.004,
            0.06,
            0.05,
        );
        w.m.on = None;
        w.m.spot(
            "slot",
            Use::Put,
            a.go(0.0, foot + top * 0.5, long).yaw(PI),
            DVec3::new(2.0 * x, top, 2.0 * long),
        );
        w.m.solid(
            a.go(0.0, foot + top * 0.6, 0.0),
            2.0 * x,
            top + x,
            2.0 * long,
        );
        w.m.solid(a.go(0.0, y / 2.0, 0.0), t, y, t);
    }
    w.front = 0.6;
}
