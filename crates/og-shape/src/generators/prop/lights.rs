//! What gives light: candlesticks, lamps, lanterns, pendants, chandeliers
//! and street lamps. Each says where its light comes from and how strong it
//! is, in candela.

use super::maker::{At, circle, curve, ring_path, rounded};
use super::stuff::{GLASS, GLOW, GOODS, MAIN, METAL, SOFT, Stuff};
use super::{Kind, Lamp, Make, Shape, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, sin_cos};

/// A flame's and a filament's light.
const FLAME: DVec3 = DVec3::new(1.0, 0.58, 0.24);
pub(super) const WARM: DVec3 = DVec3::new(1.0, 0.74, 0.46);

impl Work<'_> {
    pub(super) fn lamp(
        &mut self,
        at: DVec3,
        aim: Option<DVec3>,
        color: DVec3,
        candela: f64,
        radius: f64,
    ) {
        self.m.lamps.push(Lamp {
            position: at,
            aim,
            color,
            candela,
            radius,
        });
    }

    /// A lit candle standing on `a`.
    pub(super) fn candle(&mut self, a: At, r: f64, h: f64) {
        self.m.tint = DVec3::new(0.78, 0.7, 0.52);
        self.m.turned(
            GOODS,
            a,
            &[
                (r * 1.02, 0.0),
                (r, h * 0.3),
                (r, h - r * 0.4),
                (r * 0.8, h),
                (r * 0.5, h - r * 0.15),
                (0.0, h - r * 0.25),
            ],
        );
        self.m.tint = DVec3::ONE;
        let f = 0.028;
        self.m.turned_by(
            GLOW,
            a.go(0.0, h, 0.0),
            &[
                (0.0008, 0.0),
                (0.0042, f * 0.22),
                (0.0046, f * 0.38),
                (0.0026, f * 0.72),
                (0.0, f),
            ],
            7,
        );
        let p = a.point(DVec3::new(0.0, h + f * 0.4, 0.0));
        self.lamp(p, None, FLAME, 1.4, 0.008);
    }

    pub(super) fn bulb(&mut self, a: At, r: f64, candela: f64) {
        self.m.turned(
            GLOW,
            a,
            &[
                (r * 0.42, 0.0),
                (r * 0.5, r * 0.4),
                (r, r * 1.35),
                (r * 0.86, r * 1.95),
                (r * 0.4, r * 2.3),
                (0.0, r * 2.36),
            ],
        );
        let p = a.point(DVec3::new(0.0, r * 1.3, 0.0));
        self.lamp(p, None, WARM, candela, r);
    }

    /// A cone or drum of cloth, or a spun metal bowl, `r` at its foot.
    pub(super) fn shade(&mut self, slot: super::stuff::Slot, a: At, r: f64, top: f64, h: f64) {
        let t = 0.0015;
        if slot == METAL {
            let p = [
                (r, 0.0),
                (r * 0.98, h * 0.1),
                (r * 0.8, h * 0.42),
                (r * 0.46, h * 0.72),
                (top, h * 0.86),
                (top, h),
            ];
            let mut q: Vec<_> = p.to_vec();
            q.extend(p.iter().rev().map(|&(x, y)| {
                (
                    (x - 0.002).max(0.001),
                    y - if y > 0.0 { 0.002 } else { 0.0 },
                )
            }));
            q.push(p[0]);
            self.m.turned(slot, a, &q);
            return;
        }
        self.m.turned(
            slot,
            a,
            &[(r - t, 0.0), (r, 0.0), (top, h), (top - t, h), (r - t, 0.0)],
        );
        for (x, y) in [(r, 0.004), (top, h - 0.004)] {
            self.m
                .band(slot, a.go(0.0, y, 0.0), x, 0.008, 0.001, 0.0, 0);
        }
    }

    /// Four or six panes under a cap, a flame or bulb inside; `h` its body.
    pub(super) fn lantern(
        &mut self,
        a: At,
        r: f64,
        h: f64,
        sides: usize,
        flare: f64,
        candela: f64,
    ) {
        let n = sides;
        let at = |r: f64, y: f64, k: usize| {
            let (s, c) = sin_cos(TAU * (k as f64 + 0.5) / n as f64);
            DVec3::new(s * r, y, c * r)
        };
        let (lo, hi) = (h * 0.1, h * 0.74);
        let (rl, rh) = (r / flare, r);
        self.m.turned_by(
            METAL,
            a,
            &[
                (rl * 0.8, 0.0),
                (rl * 1.06, h * 0.03),
                (rl * 1.06, h * 0.07),
                (rl, lo),
            ],
            n,
        );
        let bar = DVec2::splat((r * 0.13).clamp(0.005, 0.018));
        for k in 0..n {
            self.m
                .beam(METAL, a, at(rl, lo, k), at(rh, hi, k), bar, bar);
            self.m
                .beam(METAL, a, at(rh, hi, k), at(rh, hi, k + 1), bar, bar);
            let (p, q, s, t) = (
                at(rl * 0.94, lo, k),
                at(rl * 0.94, lo, k + 1),
                at(rh * 0.94, hi, k + 1),
                at(rh * 0.94, hi, k),
            );
            self.m.sheet(GLASS, a, &[vec![p, q], vec![t, s]], 0.002);
        }
        // Rings turned `n` sided stand a half step round.
        let cap = a.yaw(PI / n as f64 + FRAC_PI_2);
        self.m.turned_by(
            METAL,
            cap,
            &[
                (rh * 1.02, hi),
                (rh * 1.18, hi + h * 0.015),
                (rh * 0.5, h * 0.9),
                (rh * 0.34, h * 0.91),
                (rh * 0.34, h * 0.95),
                (rh * 0.42, h * 0.955),
                (0.0, h),
            ],
            n,
        );
        if self.make() == Make::Modern {
            self.bulb(a.go(0.0, lo, 0.0), (r * 0.26).min(0.04), candela);
        } else if candela > 20.0 {
            self.bulb(a.go(0.0, lo, 0.0), r * 0.3, candela);
        } else {
            self.candle(a.go(0.0, lo, 0.0), r * 0.2, (hi - lo) * 0.45);
        }
    }

    fn chain(&mut self, a: At, from: DVec3, to: DVec3) {
        let l = (to - from).length();
        let each = 0.03;
        let n = ((l / each) as usize).max(1);
        if n > 60 || self.m.detail < 0.5 {
            self.m.rod(METAL, a, &[from, to], 0.0025);
            return;
        }
        let up = (to - from) / l;
        let side = super::super::normalize(if up.x.abs() < 0.9 {
            DVec3::X - up * up.x
        } else {
            DVec3::Z - up * up.z
        });
        for k in 0..n {
            let c = from + (to - from) * ((k as f64 + 0.5) / n as f64);
            let o = if k % 2 == 0 { side } else { up.cross(side) };
            let path: Vec<DVec3> = circle(1.0, 8)
                .into_iter()
                .map(|p| c + up * (p.x * each * 0.62) + o * (p.y * each * 0.3))
                .collect();
            self.m.swept(
                METAL,
                a,
                &path,
                &circle(0.0022, 4),
                o.cross(up),
                true,
                &|_| 1.0,
            );
        }
    }
}

pub(super) fn light(w: &mut Work<'_>) {
    w.finish(GLOW, Stuff::Light);
    let a = w.origin();
    let make = w.make();
    let size = w.size;
    let r = size.x.min(size.z) / 2.0;
    let h = size.y;
    let flame = matches!(make, Make::Rustic | Make::Country);
    match w.d.kind {
        Kind::Candlestick => {
            let c = (h * 0.42).min(0.16);
            let s = h - c;
            let shape = w.choose(&[0, 1, 2]);
            let turn: &[(f64, f64)] = match shape {
                0 => &[
                    (1.0, 0.0),
                    (1.0, 0.03),
                    (0.6, 0.09),
                    (0.26, 0.16),
                    (0.4, 0.26),
                    (0.2, 0.36),
                    (0.16, 0.8),
                    (0.34, 0.86),
                    (0.4, 0.92),
                    (0.4, 1.0),
                ],
                1 => &[
                    (1.0, 0.0),
                    (0.96, 0.05),
                    (0.32, 0.1),
                    (0.22, 0.2),
                    (0.44, 0.45),
                    (0.22, 0.7),
                    (0.3, 0.8),
                    (0.62, 0.9),
                    (0.6, 0.93),
                    (0.3, 0.94),
                    (0.3, 1.0),
                ],
                _ => &[
                    (1.0, 0.0),
                    (1.02, 0.12),
                    (0.94, 0.12),
                    (0.9, 0.03),
                    (0.26, 0.05),
                    (0.24, 0.9),
                    (0.4, 0.92),
                    (0.4, 1.0),
                ],
            };
            let slot = if make == Make::Rustic { MAIN } else { METAL };
            let p: Vec<_> = turn.iter().map(|&(x, y)| (x * r, y * s)).collect();
            w.m.turned(slot, a, &p);
            w.candle(
                a.go(0.0, s - 0.003, 0.0),
                (r * 0.24).clamp(0.008, 0.02),
                c - 0.028,
            );
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, s * 0.5, 0.0),
                DVec3::new(0.04, s * 0.6, 0.04),
            );
            w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
        }
        Kind::Lamp | Kind::FloorLamp => {
            let floor = w.d.kind == Kind::FloorLamp;
            if flame && !floor {
                // An oil lamp: a font, a burner and a glass chimney.
                let f = h * 0.42;
                w.m.turned(
                    METAL,
                    a,
                    &[
                        (r * 0.62, 0.0),
                        (r * 0.6, h * 0.03),
                        (r * 0.24, h * 0.07),
                        (r * 0.2, h * 0.16),
                        (r * 0.55, h * 0.24),
                        (r * 0.62, h * 0.31),
                        (r * 0.5, h * 0.38),
                        (r * 0.24, f),
                    ],
                );
                w.m.turned(
                    METAL,
                    a.go(0.0, f, 0.0),
                    &[(r * 0.3, 0.0), (r * 0.32, h * 0.05), (r * 0.2, h * 0.06)],
                );
                let c = [
                    (r * 0.27, 0.0),
                    (r * 0.42, h * 0.13),
                    (r * 0.36, h * 0.24),
                    (r * 0.2, h * 0.36),
                    (r * 0.19, h * 0.54),
                ];
                let mut q = c.to_vec();
                q.extend(c.iter().rev().map(|&(x, y)| (x - 0.002, y)));
                w.m.turned(GLASS, a.go(0.0, f + h * 0.04, 0.0), &q);
                w.m.turned_by(
                    GLOW,
                    a.go(0.0, f + h * 0.05, 0.0),
                    &[(0.004, 0.0), (0.01, 0.012), (0.007, 0.032), (0.0, 0.05)],
                    8,
                );
                w.lamp(DVec3::new(0.0, f + h * 0.12, 0.0), None, FLAME, 9.0, 0.015);
            } else {
                let tall = if floor {
                    0.26_f64.min(h * 0.2)
                } else {
                    h * 0.42
                };
                let stem = h - tall;
                let base = r * if floor { 0.66 } else { 0.52 };
                match make {
                    Make::Modern | Make::Industrial => {
                        if floor && w.choose(&[true, false]) {
                            for k in 0..3 {
                                let (s, c) = sin_cos(TAU * k as f64 / 3.0 + 0.3);
                                w.m.pole(
                                    MAIN,
                                    a,
                                    DVec3::new(s * r, 0.0, c * r),
                                    DVec3::new(s * 0.03, stem, c * 0.03),
                                    0.011,
                                    0.015,
                                );
                            }
                            w.m.turned(
                                METAL,
                                a.go(0.0, stem - 0.04, 0.0),
                                &[(0.045, 0.0), (0.045, 0.03), (0.01, 0.04)],
                            );
                        } else {
                            w.m.turned(
                                METAL,
                                a,
                                &[
                                    (base, 0.0),
                                    (base, 0.018),
                                    (0.012, 0.024),
                                    (0.009, 0.05),
                                    (0.009, stem + tall * 0.2),
                                ],
                            );
                        }
                    }
                    _ => {
                        let slot = if make == Make::Classic && !floor {
                            MAIN
                        } else {
                            METAL
                        };
                        if slot == MAIN && w.choose(&[true, false]) {
                            w.finish(MAIN, Stuff::Ceramic);
                        }
                        let p: &[(f64, f64)] = if floor {
                            &[
                                (1.0, 0.0),
                                (1.0, 0.012),
                                (0.3, 0.03),
                                (0.12, 0.06),
                                (0.09, 0.3),
                                (0.16, 0.34),
                                (0.09, 0.38),
                                (0.07, 0.9),
                                (0.14, 0.94),
                                (0.05, 1.0),
                            ]
                        } else {
                            &[
                                (1.0, 0.0),
                                (1.0, 0.05),
                                (0.55, 0.12),
                                (0.7, 0.3),
                                (0.95, 0.5),
                                (0.8, 0.72),
                                (0.3, 0.88),
                                (0.2, 1.0),
                            ]
                        };
                        let p: Vec<_> = p.iter().map(|&(x, y)| (x * base, y * stem)).collect();
                        w.m.turned(slot, a, &p);
                    }
                }
                let top = w.m.range(0.45, 0.8);
                w.bulb(
                    a.go(0.0, stem - 0.01, 0.0),
                    0.03,
                    if floor { 90.0 } else { 45.0 },
                );
                let slot = if make == Make::Industrial {
                    METAL
                } else {
                    SOFT
                };
                if slot == SOFT {
                    let c = w.m.pick(&[
                        DVec3::new(0.66, 0.6, 0.46),
                        DVec3::new(0.6, 0.5, 0.33),
                        DVec3::new(0.32, 0.07, 0.05),
                        DVec3::new(0.12, 0.2, 0.14),
                    ]);
                    w.coloured(SOFT, Stuff::Cloth, c);
                }
                w.shade(slot, a.go(0.0, stem, 0.0), r, r * top, tall);
            }
            w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r * 0.7, h));
            w.m.spot(
                "switch",
                Use::Hold,
                a.go(0.0, h * 0.55, 0.0),
                DVec3::splat(0.1),
            );
        }
        Kind::Lantern => {
            let ring = h * 0.16;
            w.lantern(
                a,
                r * 0.84,
                h - ring,
                4,
                1.0,
                if make == Make::Modern { 30.0 } else { 4.0 },
            );
            let path: Vec<DVec3> = circle(ring * 0.5, 14)
                .into_iter()
                .map(|p| DVec3::new(p.x, h - ring * 0.52 + p.y, 0.0))
                .collect();
            w.m.swept(METAL, a, &path, &circle(0.0035, 6), DVec3::Z, true, &|_| {
                1.0
            });
            w.m.spot(
                "grip",
                Use::Hold,
                a.go(0.0, h, 0.0),
                DVec3::new(0.08, 0.02, 0.02),
            );
            w.m.spot("hang", Use::Mount, a.go(0.0, h, 0.0), DVec3::splat(0.03));
            w.m.solid(a.go(0.0, h / 2.0, 0.0), r * 1.5, h, r * 1.5);
        }
        Kind::Sconce => {
            // Its plate is on the wall at -z; its foot is y 0.
            let back = -size.z / 2.0;
            let half = DVec2::new(size.x * 0.32, h * 0.3);
            let o = if w.choose(&[true, false]) {
                super::maker::oval(half, 16)
            } else {
                rounded(half, 0.01, 1)
            };
            w.m.plate(
                if make == Make::Rustic { MAIN } else { METAL },
                a.go(0.0, h * 0.4, back).pitch(FRAC_PI_2),
                &o.iter()
                    .rev()
                    .map(|p| DVec2::new(p.x, -p.y))
                    .collect::<Vec<_>>(),
                0.012,
            );
            let cup = DVec3::new(0.0, h * 0.42, size.z / 2.0 - r * 0.75);
            let path = curve(
                &[
                    DVec3::new(0.0, h * 0.3, back + 0.01),
                    DVec3::new(0.0, h * 0.18, back + size.z * 0.5),
                    DVec3::new(0.0, h * 0.24, cup.z),
                    DVec3::new(0.0, cup.y, cup.z),
                ],
                5,
            );
            w.m.rod(METAL, a, &path, 0.006);
            let c = a.go(cup.x, cup.y, cup.z);
            w.m.turned(
                METAL,
                c,
                &[
                    (0.006, -0.02),
                    (r * 0.6, -0.004),
                    (r * 0.64, 0.004),
                    (r * 0.2, 0.0),
                ],
            );
            if flame || make == Make::Classic {
                w.candle(c, 0.011, h * 0.4);
            } else {
                w.bulb(c, 0.026, 45.0);
                w.shade(METAL, c.go(0.0, h * 0.06, 0.0), r, r * 0.4, h * 0.4);
            }
            w.up = 1.55;
        }
        Kind::Pendant => {
            let shade = (r * 0.95).min(h * 0.4);
            let y = -h;
            w.m.turned(
                METAL,
                a.go(0.0, -0.03, 0.0),
                &[(0.02, 0.0), (0.05, 0.012), (0.05, 0.03)],
            );
            match make {
                Make::Rustic | Make::Country => {
                    // A lantern on a chain.
                    let l = (h * 0.45).min(0.42);
                    w.lantern(a.go(0.0, y, 0.0), (l * 0.3).min(r), l, 4, 1.0, 4.0);
                    w.chain(a, DVec3::new(0.0, y + l, 0.0), DVec3::new(0.0, -0.02, 0.0));
                }
                _ => {
                    let soft =
                        make == Make::Classic || make == Make::Modern && w.choose(&[true, false]);
                    let slot = if soft { SOFT } else { METAL };
                    if slot == METAL {
                        let s = w.choose(&[Stuff::Enamel, Stuff::Copper, Stuff::Iron]);
                        w.finish(METAL, s);
                    }
                    let top = if soft {
                        r * w.m.range(0.4, 0.95)
                    } else {
                        r * 0.2
                    };
                    w.shade(slot, a.go(0.0, y, 0.0), r, top, shade);
                    w.m.rod(
                        METAL,
                        a,
                        &[
                            DVec3::new(0.0, y + shade * 0.7, 0.0),
                            DVec3::new(0.0, -0.01, 0.0),
                        ],
                        0.0035,
                    );
                    let b = 0.034;
                    w.bulb(a.go(0.0, y + shade * 0.72, 0.0).pitch(PI), b, 70.0);
                    w.m.turned(
                        METAL,
                        a.go(0.0, y + shade * 0.7, 0.0),
                        &[(0.018, 0.0), (0.018, 0.045), (0.006, 0.06)],
                    );
                }
            }
            w.up = 0.0;
            w.m.spot("hang", Use::Mount, a, DVec3::splat(0.1));
        }
        _ => {
            // A chandelier: lights round a ring, or on arms from a stem.
            let n = if w.d.count > 0 {
                w.d.count as usize
            } else {
                w.choose(&[6, 8, 5])
            };
            let y = -h + 0.16;
            let wheel = flame || make == Make::Industrial;
            if wheel {
                let k = w.m.round(r).max(20);
                if make == Make::Rustic || make == Make::Country {
                    let o = [
                        DVec2::new(-0.035, -0.022),
                        DVec2::new(0.035, -0.022),
                        DVec2::new(0.035, 0.022),
                        DVec2::new(-0.035, 0.022),
                    ];
                    w.m.swept(
                        MAIN,
                        a.go(0.0, y, 0.0),
                        &ring_path(r - 0.05, k),
                        &o,
                        DVec3::Y,
                        true,
                        &|_| 1.0,
                    );
                    for t in [0.0, FRAC_PI_2] {
                        w.m.board(
                            MAIN,
                            a.go(0.0, y, 0.0).yaw(t + 0.4),
                            2.0 * r - 0.16,
                            0.035,
                            0.05,
                        );
                    }
                    w.m.band(METAL, a.go(0.0, y, 0.0), r - 0.014, 0.03, 0.002, 0.0, 0);
                } else {
                    w.m.hoop(METAL, a.go(0.0, y, 0.0), r - 0.02, 0.014);
                }
                for i in 0..4 {
                    let (s, c) = sin_cos(FRAC_PI_2 * i as f64 + 0.4);
                    w.chain(
                        a,
                        DVec3::new(s * (r - 0.05), y + 0.02, c * (r - 0.05)),
                        DVec3::new(0.0, -h * 0.28, 0.0),
                    );
                }
                w.chain(
                    a,
                    DVec3::new(0.0, -h * 0.28, 0.0),
                    DVec3::new(0.0, -0.01, 0.0),
                );
            } else {
                let p: Vec<_> = [
                    (0.0, 0.0),
                    (0.03, 0.02),
                    (0.014, 0.05),
                    (0.05, 0.13),
                    (0.056, 0.17),
                    (0.02, 0.23),
                    (0.012, 0.36),
                    (0.03, 0.42),
                    (0.01, 0.48),
                    (0.007, 1.0),
                ]
                .iter()
                .map(|&(x, u)| (x, -h + u * (h - 0.02)))
                .collect();
                w.m.turned(METAL, a, &p);
            }
            for i in 0..n {
                let (s, c) = sin_cos(TAU * i as f64 / n as f64);
                let e = DVec3::new(s, 0.0, c);
                let at = r - 0.05;
                let cup = if wheel { y + 0.022 } else { y + 0.03 };
                if !wheel {
                    let path = curve(
                        &[
                            DVec3::Y * y + e * 0.03,
                            DVec3::Y * (y - 0.07) + e * (at * 0.45),
                            DVec3::Y * (y - 0.05) + e * (at * 0.86),
                            DVec3::Y * cup + e * at,
                        ],
                        5,
                    );
                    w.m.rod(METAL, a, &path, 0.0065);
                }
                let b = a.go(e.x * at, cup, e.z * at);
                w.m.turned(
                    METAL,
                    b,
                    &[
                        (0.008, -0.012),
                        (0.034, 0.0),
                        (0.036, 0.006),
                        (0.014, 0.004),
                    ],
                );
                if make == Make::Modern || make == Make::Industrial {
                    w.bulb(b, 0.028, 30.0);
                } else {
                    w.candle(b, 0.011, 0.095);
                }
            }
            w.m.spot("hang", Use::Mount, a, DVec3::splat(0.1));
        }
    }
}

pub(super) fn street(w: &mut Work<'_>) {
    w.finish(GLOW, Stuff::Light);
    let a = w.origin();
    let (size, make) = (w.size, w.make());
    let h = size.y;
    let mut foot = 0.09 * (h / 3.8).clamp(0.6, 1.6);
    match make {
        Make::Rustic | Make::Country => {
            // A timber post, an arm, and a lantern hung from it.
            let t = 0.13 * w.stout;
            foot = t / 2.0;
            let post = DVec2::splat(t);
            w.m.beam(
                MAIN,
                a,
                DVec3::ZERO,
                DVec3::new(0.0, h, 0.0),
                post,
                post * 0.92,
            );
            let l = (h * 0.13).min(0.5);
            let out = (size.z.max(0.3)).max(l * 0.8) * 1.1;
            let y = h - 0.18;
            w.m.beam(
                MAIN,
                a,
                DVec3::new(0.0, y, -0.12),
                DVec3::new(0.0, y, out + 0.1),
                post * 0.62,
                post * 0.55,
            );
            w.m.beam(
                MAIN,
                a,
                DVec3::new(0.0, y - 0.5, t * 0.4),
                DVec3::new(0.0, y - 0.02, out * 0.7),
                post * 0.45,
                post * 0.45,
            );
            w.lantern(
                a.go(0.0, y - 0.1 - l - 0.06, out),
                l * 0.32,
                l,
                4,
                1.12,
                25.0,
            );
            w.m.rod(
                METAL,
                a,
                &[DVec3::new(0.0, y - 0.18, out), DVec3::new(0.0, y, out)],
                0.006,
            );
            w.size.z = 2.0 * (out + l * 0.4);
        }
        Make::Classic => {
            // Cast iron, fluted, with a ladder rest and a glazed head.
            let c = w.m.pick(&[
                DVec3::new(0.018, 0.03, 0.022),
                DVec3::new(0.02, 0.02, 0.022),
                DVec3::new(0.02, 0.026, 0.04),
            ]);
            w.coloured(METAL, Stuff::Enamel, c);
            let head = (h * 0.19).min(0.85);
            let r = foot;
            let top = h - head;
            let shape = w.choose(&[0, 1]);
            let p: &[(f64, f64)] = if shape == 0 {
                &[
                    (1.9, 0.0),
                    (1.9, 0.045),
                    (1.6, 0.06),
                    (1.45, 0.2),
                    (1.6, 0.215),
                    (1.6, 0.235),
                    (0.9, 0.27),
                    (0.78, 0.3),
                    (0.9, 0.31),
                    (0.6, 0.86),
                    (0.85, 0.88),
                    (0.6, 0.9),
                    (0.5, 0.95),
                    (1.0, 0.985),
                    (1.0, 1.0),
                ]
            } else {
                &[
                    (1.7, 0.0),
                    (1.8, 0.03),
                    (1.3, 0.05),
                    (1.1, 0.09),
                    (1.4, 0.14),
                    (1.4, 0.16),
                    (0.8, 0.2),
                    (0.72, 0.5),
                    (0.95, 0.51),
                    (0.95, 0.53),
                    (0.66, 0.55),
                    (0.55, 0.93),
                    (0.9, 0.97),
                    (1.2, 1.0),
                ]
            };
            let p: Vec<_> = p.iter().map(|&(x, y)| (x * r, y * top)).collect();
            w.m.turned(METAL, a, &p);
            w.m.fine(|m| {
                for k in 0..8 {
                    let (s, c) = sin_cos(TAU * k as f64 / 8.0);
                    let (q, t) = (r * 0.86, r * 0.62);
                    m.rod(
                        METAL,
                        a,
                        &[
                            DVec3::new(s * q, top * 0.32, c * q),
                            DVec3::new(s * t, top * 0.84, c * t),
                        ],
                        r * 0.1,
                    );
                }
            });
            for s in [-1.0, 1.0] {
                w.m.pole(
                    METAL,
                    a,
                    DVec3::new(0.0, top * 0.92, 0.0),
                    DVec3::new(s * r * 3.6, top * 0.92, 0.0),
                    0.012,
                    0.01,
                );
                w.m.turned(
                    METAL,
                    a.go(s * r * 3.6, top * 0.92, 0.0),
                    &[(0.0, -0.02), (0.018, -0.01), (0.018, 0.01), (0.0, 0.02)],
                );
            }
            let heads = w.d.count.clamp(1, 4) as usize;
            if heads == 1 {
                let n = w.choose(&[4, 6]);
                w.lantern(a.go(0.0, top, 0.0), head * 0.3, head, n, 1.45, 350.0);
            } else {
                for k in 0..heads {
                    let (s, c) = sin_cos(TAU * k as f64 / heads as f64 + FRAC_PI_2);
                    let e = DVec3::new(s, 0.0, c) * head * 0.75;
                    let y = top - head * 0.4;
                    let path = curve(
                        &[
                            DVec3::new(0.0, y, 0.0),
                            e * 0.5 + DVec3::Y * (y - head * 0.18),
                            e + DVec3::Y * (y - head * 0.05),
                            e + DVec3::Y * y,
                        ],
                        5,
                    );
                    w.m.rod(METAL, a, &path, r * 0.28);
                    w.lantern(a.go(e.x, y, e.z), head * 0.26, head * 0.9, 6, 1.4, 250.0);
                }
                w.m.turned(
                    METAL,
                    a.go(0.0, top, 0.0),
                    &[
                        (r * 0.9, 0.0),
                        (r * 1.1, 0.04),
                        (r * 0.3, 0.1),
                        (r * 0.5, 0.14),
                        (0.0, 0.22),
                    ],
                );
            }
        }
        Make::Industrial | Make::Modern => {
            let arm = if w.d.size.z > 0.0 {
                size.z
            } else {
                (h * 0.2).min(1.8)
            };
            let r = foot * 0.75;
            w.finish(
                METAL,
                if make == Make::Modern {
                    Stuff::Enamel
                } else {
                    Stuff::Steel
                },
            );
            if make == Make::Modern {
                w.coloured(METAL, Stuff::Enamel, DVec3::new(0.05, 0.052, 0.056));
            }
            w.m.turned(
                METAL,
                a,
                &[
                    (r * 1.9, 0.0),
                    (r * 1.9, 0.02),
                    (r * 1.1, 0.03),
                    (r, 0.1),
                    (r, 0.9),
                    (r * 0.94, 0.92),
                    (r * 0.6, h * 0.93),
                ],
            );
            w.m.board(METAL, a.go(0.0, 0.62, r * 0.96), 0.09, 0.3, 0.012);
            let bent = make == Make::Industrial || w.choose(&[true, false]);
            let path = if bent {
                curve(
                    &[
                        DVec3::new(0.0, h * 0.92, 0.0),
                        DVec3::new(0.0, h * 0.98, arm * 0.1),
                        DVec3::new(0.0, h, arm * 0.5),
                        DVec3::new(0.0, h, arm),
                    ],
                    6,
                )
            } else {
                vec![
                    DVec3::new(0.0, h * 0.9, 0.0),
                    DVec3::new(0.0, h, 0.0),
                    DVec3::new(0.0, h, 0.001),
                    DVec3::new(0.0, h, arm),
                ]
            };
            w.m.swept(
                METAL,
                a,
                &path,
                &circle(r * 0.58, 10),
                DVec3::X,
                false,
                &|_| 1.0,
            );
            let l = (arm * 0.4).clamp(0.25, 0.7);
            let b = a.go(0.0, h - 0.02, arm + l * 0.3);
            w.m.board(METAL, b, 0.2, 0.07, l);
            w.m.board(GLOW, b.go(0.0, -0.036, l * 0.06), 0.15, 0.008, l * 0.72);
            w.lamp(
                b.point(DVec3::new(0.0, -0.06, 0.0)),
                Some(-DVec3::Y),
                DVec3::new(1.0, 0.86, 0.68),
                2600.0,
                0.1,
            );
            w.size.z = 2.0 * (arm + l * 0.8);
        }
    }
    w.m.collide(a.go(0.0, h / 2.0, 0.0), Shape::Cylinder(foot * 1.3, h));
    // What it takes up on the ground is its foot.
    w.size.x = w.size.x.max(foot * 3.0);
}
