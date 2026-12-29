//! What holds a prop up: legs of every shape under a frame, with the rails
//! that tie them, and the seated or standing solids they collide as.

use super::maker::{At, at, curve};
use super::stuff::{MAIN, METAL, Slot};
use super::{LegShape, Make, Shape, Work, corners};
use glam::{DVec2, DVec3, Vec2Swizzles};

/// What legs stand under: a frame `half` its width and depth, whose
/// underside is at `top`.
pub(super) struct Frame {
    pub half: DVec2,
    pub top: f64,
    /// Across a leg, before the make.
    pub leg: f64,
    pub rails: bool,
}

/// A turned leg's radius over its height, in shares of its thickness: a
/// block left square above, a swell, a neck and a foot.
fn baluster(kind: u32) -> &'static [(f64, f64)] {
    match kind {
        0 => &[
            (0.34, 0.0),
            (0.42, 0.03),
            (0.3, 0.07),
            (0.26, 0.1),
            (0.36, 0.2),
            (0.46, 0.42),
            (0.5, 0.58),
            (0.4, 0.68),
            (0.28, 0.72),
            (0.44, 0.745),
            (0.44, 0.765),
            (0.32, 0.785),
            (0.48, 0.81),
        ],
        1 => &[
            (0.26, 0.0),
            (0.36, 0.025),
            (0.36, 0.06),
            (0.24, 0.085),
            (0.3, 0.12),
            (0.42, 0.5),
            (0.46, 0.7),
            (0.34, 0.735),
            (0.48, 0.755),
            (0.48, 0.78),
            (0.36, 0.81),
        ],
        _ => &[
            (0.4, 0.0),
            (0.5, 0.04),
            (0.5, 0.09),
            (0.3, 0.13),
            (0.3, 0.16),
            (0.48, 0.24),
            (0.3, 0.33),
            (0.46, 0.41),
            (0.3, 0.5),
            (0.46, 0.58),
            (0.3, 0.67),
            (0.48, 0.74),
            (0.34, 0.8),
        ],
    }
}

impl Work<'_> {
    pub(super) fn leg_shape(&mut self, of: &[LegShape]) -> LegShape {
        match self.d.legs.shape {
            Some(s) => s,
            None => self.choose(of),
        }
    }

    /// Legs of `shape` under `f`, all in `slot`; answers how far their
    /// thickness reaches in from the frame's corner.
    pub(super) fn legs(&mut self, a: At, slot: Slot, shape: LegShape, f: &Frame) {
        let t = match self.d.legs.thickness {
            t if t > 0.0 => t,
            _ => {
                let t = f.leg * self.stout;
                self.about(t, 0.08)
            }
        };
        let rails = self.d.legs.rails.unwrap_or(f.rails);
        let (h, half) = (f.top, f.half);
        let turned = if self.d.variation > 0.0 {
            (self.m.unit() * 3.0) as u32
        } else {
            0
        };
        let square = DVec2::splat(t);
        let stand = |w: &mut Self, p: DVec2, r: f64| {
            w.m.solid(a.go(p.x, h / 2.0, p.y), r, h, r);
        };
        let low = h * if h > 0.6 { 0.17 } else { 0.3 };
        match shape {
            LegShape::Square | LegShape::Taper | LegShape::Turned | LegShape::Round => {
                let c = half - DVec2::splat(t / 2.0);
                for p in corners(c) {
                    let (foot, top) = (DVec3::new(p.x, 0.0, p.y), DVec3::new(p.x, h, p.y));
                    match shape {
                        LegShape::Square => self.m.beam(slot, a, foot, top, square, square),
                        LegShape::Taper => {
                            // Cut away on the inside alone.
                            let foot =
                                foot + DVec3::new(p.x.signum(), 0.0, p.y.signum()) * (t * 0.2);
                            self.m.beam(slot, a, foot, top, square * 0.58, square);
                        }
                        LegShape::Round => self.m.pole(slot, a, foot, top, t * 0.42, t * 0.5),
                        _ => {
                            let block = h * 0.81;
                            let turn: Vec<_> = baluster(turned)
                                .iter()
                                .map(|&(r, y)| (r * t, y * h))
                                .collect();
                            self.m.turned(slot, a.go(p.x, 0.0, p.y), &turn);
                            self.m
                                .beam(slot, a, DVec3::new(p.x, block, p.y), top, square, square);
                        }
                    }
                    stand(self, p, t);
                }
                if rails {
                    let r = DVec2::new(t * 0.45, t * 0.62);
                    for s in [-1.0, 1.0] {
                        self.m.beam(
                            slot,
                            a,
                            DVec3::new(s * c.x, low, -c.y),
                            DVec3::new(s * c.x, low, c.y),
                            r,
                            r,
                        );
                    }
                    if half.x > 0.4 && half.y > 0.25 {
                        // An H, so knees go under.
                        self.m.beam(
                            slot,
                            a,
                            DVec3::new(-c.x, low, 0.0),
                            DVec3::new(c.x, low, 0.0),
                            r.yx(),
                            r.yx(),
                        );
                    } else {
                        for s in [-1.0, 1.0] {
                            let y = low + if s > 0.0 { t * 0.9 } else { 0.0 };
                            self.m.beam(
                                slot,
                                a,
                                DVec3::new(-c.x, y, s * c.y),
                                DVec3::new(c.x, y, s * c.y),
                                r.yx(),
                                r.yx(),
                            );
                        }
                    }
                }
            }
            LegShape::Splayed => {
                let out = h * 0.13;
                let c = half - DVec2::splat(out + t);
                let round = self.make() != Make::Industrial;
                let feet: Vec<_> = corners(c)
                    .map(|p| {
                        let s = DVec2::new(p.x.signum(), p.y.signum()) * out;
                        (
                            DVec3::new(p.x + s.x, 0.0, p.y + s.y),
                            DVec3::new(p.x, h, p.y),
                        )
                    })
                    .to_vec();
                for &(foot, top) in &feet {
                    if round {
                        self.m.pole(slot, a, foot, top, t * 0.32, t * 0.5);
                    } else {
                        self.m.beam(slot, a, foot, top, square * 0.7, square);
                    }
                }
                if rails {
                    let on = |k: usize, s: f64| feet[k].0 + (feet[k].1 - feet[k].0) * s;
                    let r = t * 0.26;
                    self.m.pole(slot, a, on(0, 0.42), on(3, 0.42), r, r);
                    self.m.pole(slot, a, on(1, 0.42), on(2, 0.42), r, r);
                    let (l, m) = (
                        (on(0, 0.42) + on(3, 0.42)) / 2.0,
                        (on(1, 0.42) + on(2, 0.42)) / 2.0,
                    );
                    self.m.pole(slot, a, l, m, r, r);
                }
                self.m.solid(
                    a.go(0.0, h / 2.0, 0.0),
                    (c.x + out) * 2.0,
                    h,
                    (c.y + out) * 2.0,
                );
            }
            LegShape::Trestle | LegShape::Slab | LegShape::Cross => {
                let x = half.x - (half.x * 0.2).min(0.28) - t / 2.0;
                let deep = half.y * 2.0 * 0.86;
                for s in [-1.0, 1.0] {
                    let b = a.go(s * x, 0.0, 0.0);
                    match shape {
                        LegShape::Trestle => {
                            let f = t * 0.95;
                            self.m.board(slot, b.go(0.0, f / 2.0, 0.0), t, f, deep);
                            self.m
                                .board(slot, b.go(0.0, h - f / 2.0, 0.0), t, f, deep * 0.94);
                            let n = if deep > 0.6 { 2 } else { 1 };
                            for k in 0..n {
                                let z = if n == 1 {
                                    0.0
                                } else {
                                    (k as f64 - 0.5) * deep * 0.34
                                };
                                let wide =
                                    DVec2::new(t * 0.8, if n == 1 { t * 2.2 } else { t * 1.2 });
                                self.m.beam(
                                    slot,
                                    b,
                                    DVec3::new(0.0, f, z),
                                    DVec3::new(0.0, h - f, z),
                                    wide,
                                    wide,
                                );
                            }
                        }
                        LegShape::Slab => {
                            self.m
                                .board(slot, b.go(0.0, h / 2.0, 0.0), t * 0.62, h, deep);
                        }
                        _ => {
                            let r = DVec2::new(t * 0.7, t);
                            let z = deep / 2.0 - t * 0.5;
                            for (k, d) in [-1.0, 1.0].into_iter().enumerate() {
                                let o = (k as f64 - 0.5) * t * 0.72;
                                self.m.beam(
                                    slot,
                                    b,
                                    DVec3::new(o, 0.0, -d * z),
                                    DVec3::new(o, h, d * z),
                                    r,
                                    r,
                                );
                            }
                        }
                    }
                    self.m.solid(b.go(0.0, h / 2.0, 0.0), t, h, deep);
                }
                let y = if shape == LegShape::Cross {
                    h / 2.0
                } else {
                    h * 0.32
                };
                let r = DVec2::new(t * 1.3, t * 0.5);
                self.m.beam(
                    slot,
                    a,
                    DVec3::new(-x, y, 0.0),
                    DVec3::new(x, y, 0.0),
                    r.yx(),
                    r.yx(),
                );
            }
            LegShape::Pedestal => {
                let n = if half.x > half.y * 1.7 { 2 } else { 1 };
                for k in 0..n {
                    let b = a.go(
                        if n == 1 {
                            0.0
                        } else {
                            (k as f64 - 0.5) * half.x * 1.05
                        },
                        0.0,
                        0.0,
                    );
                    let r = t * 1.05;
                    let reach = half.y * 0.82;
                    if self.make() == Make::Modern || self.make() == Make::Industrial {
                        let foot = [
                            (reach, 0.0),
                            (reach, 0.012),
                            (r * 0.7, 0.03),
                            (r * 0.6, 0.05),
                            (r * 0.6, h - 0.04),
                            (r * 2.0, h),
                        ];
                        self.m.turned(slot, b, &foot);
                    } else {
                        let turn: Vec<_> = baluster(turned)
                            .iter()
                            .map(|&(q, y)| (q * r * 2.0, h * (0.2 + 0.72 * y)))
                            .collect();
                        self.m.turned(slot, b, &turn);
                        self.m.turned(
                            slot,
                            b,
                            &[
                                (r * 0.8, h * 0.1),
                                (r * 1.1, h * 0.14),
                                (r * 1.1, h * 0.27),
                                (r * 0.8, h * 0.3),
                            ],
                        );
                        self.m.turned(
                            slot,
                            b,
                            &[(r * 0.9, h * 0.77), (r * 1.5, h * 0.93), (r * 2.4, h)],
                        );
                        let feet = if self.d.variation > 0.0 && self.m.chance(0.5) {
                            3
                        } else {
                            4
                        };
                        for i in 0..feet {
                            let c =
                                b.yaw(og_core::math::double::TAU * (i as f64 + 0.5) / feet as f64);
                            let path = curve(
                                &[
                                    DVec3::new(0.0, h * 0.24, r * 0.6),
                                    DVec3::new(0.0, h * 0.2, reach * 0.45),
                                    DVec3::new(0.0, h * 0.075, reach * 0.8),
                                    DVec3::new(0.0, 0.022, reach),
                                ],
                                4,
                            );
                            let s =
                                super::maker::rounded(DVec2::new(t * 0.38, t * 0.5), t * 0.12, 1);
                            self.m
                                .swept(slot, c, &path, &s, DVec3::Y, false, &|k| 1.0 - 0.45 * k);
                        }
                    }
                    self.m
                        .collide(b.go(0.0, h / 2.0, 0.0), Shape::Cylinder(r, h));
                }
            }
            LegShape::Sled => {
                let r = t * 0.2;
                let x = half.x - r;
                let z = half.y - r;
                for s in [-1.0, 1.0] {
                    let e = (t * 0.5).min(z * 0.4);
                    let path: Vec<DVec3> = [
                        (-z, h),
                        (-z, e),
                        (-z + e * 0.3, e * 0.3 + r * 0.7),
                        (-z + e, r),
                        (z - e, r),
                        (z - e * 0.3, e * 0.3 + r * 0.7),
                        (z, e),
                        (z, h),
                    ]
                    .iter()
                    .map(|&(z, y)| DVec3::new(s * x, y, z))
                    .collect();
                    self.m.swept(
                        METAL,
                        a,
                        &path,
                        &super::maker::circle(r, 8),
                        DVec3::X,
                        false,
                        &|_| 1.0,
                    );
                    self.m.solid(a.go(s * x, h / 2.0, 0.0), r * 2.0, h, z * 2.0);
                }
                for z in [-z, z] {
                    self.m.rod(
                        METAL,
                        a,
                        &[DVec3::new(-x, h - r, z), DVec3::new(x, h - r, z)],
                        r,
                    );
                }
            }
        }
    }

    /// The boards under a top that tie legs `t` thick together.
    pub(super) fn apron(&mut self, a: At, half: DVec2, t: f64, top: f64, tall: f64) {
        let b = 0.022 * self.stout;
        let (x, z) = (half.x - t * 0.5, half.y - t * 0.5);
        for s in [-1.0, 1.0] {
            self.m.board(
                MAIN,
                a.go(0.0, top - tall / 2.0, s * z),
                (x - t * 0.4) * 2.0,
                tall,
                b,
            );
            self.m.board(
                MAIN,
                a.go(s * x, top - tall / 2.0, 0.0),
                b,
                tall,
                (z - t * 0.4) * 2.0,
            );
        }
    }

    pub(super) fn origin(&self) -> At {
        at(0.0, 0.0, 0.0)
    }
}
