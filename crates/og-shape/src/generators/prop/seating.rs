//! What one sits or lies on: chairs, armchairs, stools, benches, sofas and
//! beds.

use super::maker::{At, curve, rounded};
use super::stuff::{MAIN, METAL, SOFT, Stuff};
use super::support::Frame;
use super::{BackShape, Kind, LegShape, Make, Outline, Shape, Use, Work, tables};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, sin_cos, to_radians};

pub(super) fn seat(w: &mut Work<'_>) {
    let kind = w.d.kind;
    if kind == Kind::Sofa
        || kind == Kind::Armchair
            && matches!(w.make(), Make::Modern | Make::Classic | Make::Industrial)
    {
        return sofa(w);
    }
    let make = w.make();
    let a = w.origin();
    let size = w.size;
    let low = matches!(kind, Kind::Stool | Kind::Bench);
    let back = match w.d.back.shape {
        Some(b) => b,
        None if low => BackShape::None,
        None => {
            let of: &[BackShape] = match make {
                Make::Rustic => &[BackShape::Ladder, BackShape::Panel, BackShape::Cross],
                Make::Country => &[
                    BackShape::Ladder,
                    BackShape::Spindles,
                    BackShape::Cross,
                    BackShape::Splat,
                ],
                Make::Classic => &[BackShape::Splat, BackShape::Padded, BackShape::Cross],
                Make::Industrial => &[BackShape::Panel, BackShape::Ladder],
                Make::Modern => &[BackShape::Panel, BackShape::Padded, BackShape::Spindles],
            };
            w.choose(of)
        }
    };
    let backed = back != BackShape::None;
    // The seat is where a knee bends, unless all of it is lower or higher.
    let high = match (low, backed) {
        (true, false) => size.y,
        _ if size.y < 0.75 => size.y * 0.52,
        _ => (0.45 + (size.y - 0.92).max(0.0) * 0.55).min(0.8),
    };
    let pad = w.d.padding.unwrap_or(match (make, kind) {
        (Make::Classic, Kind::Chair) => 0.045,
        (Make::Modern, Kind::Chair) if w.d.variation > 0.0 && w.m.chance(0.4) => 0.03,
        _ => 0.0,
    });
    let thick = w.thick(if low { 0.036 } else { 0.026 });
    let under = high - thick - pad * 0.8;
    let half = DVec2::new(size.x, size.z) / 2.0;
    let round =
        w.d.top
            .outline
            .map_or(kind == Kind::Stool && w.choose(&[true, true, false]), |o| {
                o != Outline::Rect
            });
    let shape = match w.d.top.outline {
        Some(o) => o,
        None if round => Outline::Round,
        None => Outline::Rect,
    };
    let n = w.m.round(half.max_element()).max(14);
    let soft = if make == Make::Rustic { 0.008 } else { 0.03 };
    let outline = tables::outline(shape, half, soft, n);
    let boards = if kind == Kind::Bench && backed {
        w.d.top.boards.max(4) as usize
    } else if low {
        w.boards(size.z).min(3)
    } else {
        1
    };
    w.m.slab(MAIN, a.go(0.0, under, 0.0), &outline, thick, boards);
    if pad > 0.0 {
        let k = if round { 0.72 } else { 0.95 };
        w.m.cushion(
            SOFT,
            a.go(0.0, under + thick, 0.0),
            size.x * k,
            pad,
            size.z * k,
            0.4,
        );
    }
    let legs: &[LegShape] = match (make, kind) {
        (Make::Rustic, Kind::Bench) => &[LegShape::Slab, LegShape::Splayed, LegShape::Trestle],
        (Make::Rustic, Kind::Stool) => &[LegShape::Splayed, LegShape::Square],
        (_, Kind::Bench) if make == Make::Industrial => &[LegShape::Sled, LegShape::Square],
        (Make::Country, Kind::Bench) => &[LegShape::Slab, LegShape::Square, LegShape::Splayed],
        (Make::Country, Kind::Stool) => &[LegShape::Splayed, LegShape::Turned],
        (Make::Classic, _) => &[LegShape::Turned, LegShape::Taper],
        (Make::Industrial, _) => &[LegShape::Splayed, LegShape::Square, LegShape::Sled],
        (Make::Modern, _) => &[LegShape::Splayed, LegShape::Round, LegShape::Sled],
        _ => &[LegShape::Square, LegShape::Turned],
    };
    let shape = w.leg_shape(legs);
    let leg = 0.038 * (1.0 + (size.x - 0.5).max(0.0) * 0.35);
    let slot = if make == Make::Industrial {
        METAL
    } else {
        MAIN
    };
    let framed = matches!(
        shape,
        LegShape::Square | LegShape::Taper | LegShape::Turned | LegShape::Round
    );
    let k = match shape {
        LegShape::Pedestal => 0.97,
        // Their corners stay in under a round seat.
        _ if round && (framed || shape == LegShape::Sled) => 0.7,
        _ if round => 0.9,
        _ => 0.97,
    };
    w.legs(
        a,
        slot,
        shape,
        &Frame {
            half: half * k,
            top: under,
            leg,
            rails: make != Make::Modern,
        },
    );
    if framed && slot == MAIN {
        w.apron(a, half * k, leg * w.stout, under, (high * 0.13).min(0.06));
    }
    let lean = w.d.back.lean.unwrap_or(to_radians(match make {
        Make::Rustic => 6.0,
        Make::Modern => 12.0,
        _ => 9.0,
    }));
    if backed {
        let t = leg * w.stout;
        let b = a.go(0.0, under + thick * 0.4, -half.y * k + t / 2.0);
        let tall = size.y - under - thick * 0.4;
        w.back(b, slot, back, size.x * k, tall, t, lean, pad);
        let (s, c) = sin_cos(lean);
        w.m.solid(
            b.pitch(-lean).go(0.0, tall / c / 2.0, 0.0),
            size.x,
            tall / c,
            0.05,
        );
        // Its top leans out behind; what it takes up is the whole of it.
        w.size.z = size.z + (tall * s / c - t / 2.0).max(0.0) * 0.5;
    }
    let armed =
        w.d.arms
            .unwrap_or(kind == Kind::Armchair || kind == Kind::Bench && backed);
    if armed {
        let y = high
            + if size.y > high + 0.3 {
                0.21
            } else {
                (size.y - high) * 0.6
            };
        for s in [-1.0, 1.0] {
            let x = s * (half.x * k - leg / 2.0);
            let front = half.y * k - leg;
            let r = DVec2::splat(leg * w.stout * 0.8);
            w.m.beam(
                slot,
                a,
                DVec3::new(x, under + thick * 0.5, front),
                DVec3::new(x, y, front),
                r,
                r,
            );
            let behind = -half.y * k + leg / 2.0 - (y - under) * lean;
            let path = curve(
                &[
                    DVec3::new(x, y + 0.014, behind),
                    DVec3::new(x * 1.01, y + 0.02, 0.0),
                    DVec3::new(x * 1.03, y + 0.01, front + 0.035),
                ],
                4,
            );
            let e = rounded(DVec2::new(0.028, 0.012) * w.stout.max(0.9), 0.006, 1);
            w.m.swept(MAIN, a, &path, &e, DVec3::Y, false, &|_| 1.0);
        }
    }
    // Drop the legs' own solids for one a sitter does not catch on.
    w.m.solids.retain(|s| s.collider.position.y > high * 0.9);
    let block = if round {
        Shape::Cylinder(half.min_element(), high)
    } else {
        Shape::Box(DVec3::new(size.x, high, size.z))
    };
    w.m.collide(a.go(0.0, high / 2.0, 0.0), block);
    seats(w, a.go(0.0, high, 0.0), size.x, size.z);
    if kind != Kind::Bench {
        w.m.spot(
            "grip",
            Use::Hold,
            a.go(
                0.0,
                if backed { size.y - 0.05 } else { under },
                if backed { -half.y } else { 0.0 },
            ),
            DVec3::new(size.x, 0.05, 0.05),
        );
    }
    // What is drawn up to a table has the table before it.
    w.front = if kind == Kind::Armchair { 0.45 } else { 0.0 };
}

/// Places to sit, a sitter to each 0.55 m.
fn seats(w: &mut Work<'_>, a: At, wide: f64, deep: f64) {
    let n = (wide / 0.52).floor().max(1.0);
    for k in 0..n as usize {
        let x = wide * ((k as f64 + 0.5) / n - 0.5);
        w.m.spot(
            "seat",
            Use::Sit,
            a.go(x, 0.0, 0.0),
            DVec3::new(wide / n, 0.9, deep),
        );
    }
}

impl Work<'_> {
    /// A back `wide` and `tall` standing on `a`, leaning back.
    #[allow(clippy::too_many_arguments)]
    fn back(
        &mut self,
        a: At,
        slot: super::stuff::Slot,
        shape: BackShape,
        wide: f64,
        tall: f64,
        t: f64,
        lean: f64,
        pad: f64,
    ) {
        let a = a.pitch(-lean);
        let tall = tall / sin_cos(lean).1;
        let x = (wide - t) / 2.0;
        let make = self.make();
        // Two posts, bowed a little.
        for s in [-1.0, 1.0] {
            let end = DVec3::new(s * x, tall, 0.0);
            match make {
                Make::Country | Make::Classic
                    if shape == BackShape::Ladder || shape == BackShape::Spindles =>
                {
                    self.m
                        .pole(slot, a, DVec3::new(s * x, 0.0, 0.0), end, t * 0.5, t * 0.36);
                    self.m.turned(
                        slot,
                        a.go(s * x, tall, 0.0),
                        &[
                            (t * 0.3, -0.004),
                            (t * 0.42, 0.006),
                            (t * 0.42, 0.018),
                            (0.0, 0.03),
                        ],
                    );
                }
                _ => self.m.beam(
                    slot,
                    a,
                    DVec3::new(s * x, 0.0, 0.0),
                    end,
                    DVec2::splat(t),
                    DVec2::new(t, t * 0.7),
                ),
            }
        }
        let inner = 2.0 * x - t * 0.7;
        let bow = |k: f64| -0.03 * (1.0 - (2.0 * k - 1.0) * (2.0 * k - 1.0));
        let slat = |w: &mut Self, y: f64, h: f64, b: f64| {
            // Bent to a back.
            let path: Vec<DVec3> = (0..=6)
                .map(|k| k as f64 / 6.0)
                .map(|k| DVec3::new(inner * (k - 0.5), y, bow(k)))
                .collect();
            let o = rounded(DVec2::new(b, h) / 2.0, 0.004, 1);
            w.m.swept(MAIN, a, &path, &o, DVec3::Y, false, &|_| 1.0);
        };
        let b = 0.014 * self.stout.max(0.9);
        let bench = wide > 0.9;
        let foot = if bench { 0.12 } else { 0.0 };
        match shape {
            BackShape::None => {}
            BackShape::Ladder => {
                let n = if self.d.back.count > 0 {
                    self.d.back.count as usize
                } else {
                    self.choose(&[3, 4, 2])
                };
                let h = (tall * 0.5 / n as f64).min(0.09);
                for k in 0..n {
                    let y = tall * (0.32 + 0.62 * (k as f64 + 0.5) / n as f64);
                    slat(self, y, h * (0.85 + 0.08 * k as f64), b);
                }
            }
            BackShape::Panel => {
                let h = (tall - foot) * if bench { 0.7 } else { self.m.range(0.42, 0.62) };
                if bench {
                    let n = if self.d.back.count > 0 {
                        self.d.back.count as usize
                    } else {
                        3
                    };
                    for k in 0..n {
                        slat(
                            self,
                            tall - h * (k as f64 + 0.5) / n as f64,
                            h / n as f64 * 0.86,
                            b * 1.4,
                        );
                    }
                } else {
                    slat(self, tall - h / 2.0 - 0.01, h, b);
                }
            }
            BackShape::Padded => {
                let h = tall * 0.62;
                slat(self, tall - 0.03, 0.055, b * 1.5);
                slat(self, tall - h, 0.045, b * 1.5);
                let puff = pad.max(0.035);
                self.m.cushion(
                    SOFT,
                    a.go(0.0, tall - h / 2.0 - 0.015, -0.012).pitch(FRAC_PI_2),
                    inner * 0.97,
                    puff,
                    h - 0.06,
                    0.5,
                );
                self.m.board(
                    SOFT,
                    a.go(0.0, tall - h / 2.0 - 0.015, -0.014),
                    inner * 0.96,
                    h - 0.06,
                    0.006,
                );
            }
            BackShape::Spindles | BackShape::Splat | BackShape::Cross => {
                let rail = if shape == BackShape::Spindles {
                    0.055
                } else {
                    0.07
                } * self.stout.max(0.85);
                slat(self, tall - rail / 2.0, rail, b * 1.4);
                let low = tall
                    * if shape == BackShape::Cross {
                        0.36
                    } else {
                        0.24
                    };
                slat(self, low, rail * 0.6, b * 1.2);
                let top = tall - rail;
                match shape {
                    BackShape::Spindles => {
                        let n = if self.d.back.count > 0 {
                            self.d.back.count as usize
                        } else {
                            ((inner / 0.065) as usize).max(3)
                        };
                        for k in 0..n {
                            let u = (k as f64 + 0.5) / n as f64;
                            let p = DVec3::new(inner * (u - 0.5), low, bow(u));
                            self.m
                                .pole(MAIN, a, p, DVec3::new(p.x, top, p.z), 0.0075, 0.006);
                        }
                    }
                    BackShape::Splat => {
                        let n = (inner / 0.5).round().max(1.0);
                        for k in 0..n as usize {
                            let u = (k as f64 + 0.5) / n;
                            let wide = self.m.range(0.055, 0.08);
                            // A vase in outline.
                            let h = top - low;
                            let side = [
                                (0.7, 0.0),
                                (0.62, 0.1),
                                (1.0, 0.32),
                                (0.94, 0.45),
                                (0.45, 0.66),
                                (0.5, 0.74),
                                (1.1, 0.94),
                                (1.15, 1.0),
                            ];
                            let mid = a.go(inner * (u - 0.5), low, bow(u));
                            for q in side.windows(2) {
                                let (p, r) = (q[0], q[1]);
                                self.m.beam(
                                    MAIN,
                                    mid,
                                    DVec3::new(0.0, h * p.1, 0.0),
                                    DVec3::new(0.0, h * r.1, 0.0),
                                    DVec2::new(wide * 2.0 * p.0, b),
                                    DVec2::new(wide * 2.0 * r.0, b),
                                );
                            }
                        }
                    }
                    _ => {
                        let n = (inner / 0.55).round().max(1.0);
                        let each = inner / n;
                        for k in 0..n as usize {
                            let c = inner * ((k as f64 + 0.5) / n - 0.5);
                            for s in [-1.0, 1.0] {
                                let z = bow((k as f64 + 0.5) / n) * 0.6 + s * b * 0.3;
                                let r = DVec2::new(0.03, b * 0.8);
                                self.m.beam(
                                    MAIN,
                                    a,
                                    DVec3::new(c - s * each * 0.47, low, z),
                                    DVec3::new(c + s * each * 0.47, top, z),
                                    r,
                                    r,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Upholstered: a base on short legs, arms, and cushions a sitter to each.
fn sofa(w: &mut Work<'_>) {
    let make = w.make();
    let a = w.origin();
    let size = w.size;
    let feet = match make {
        Make::Modern => 0.14,
        Make::Industrial => 0.12,
        _ => 0.09,
    };
    let arms = w.d.arms.unwrap_or(true);
    let arm = if arms {
        w.about(if make == Make::Modern { 0.09 } else { 0.15 }, 0.15)
    } else {
        0.0
    };
    let high = 0.44_f64.min(size.y * 0.58);
    let pad = w.d.padding.unwrap_or(0.15).clamp(0.02, high - feet - 0.05);
    let base = high - pad;
    let lean = w.d.back.lean.unwrap_or(to_radians(11.0));
    let behind = 0.12 + 0.06 * w.stout;
    let half = DVec2::new(size.x, size.z) / 2.0;
    let shape = match make {
        Make::Modern => w.leg_shape(&[LegShape::Splayed, LegShape::Sled, LegShape::Round]),
        Make::Industrial => w.leg_shape(&[LegShape::Square, LegShape::Sled]),
        Make::Classic => w.leg_shape(&[LegShape::Turned, LegShape::Taper]),
        _ => w.leg_shape(&[LegShape::Square]),
    };
    let slot = if make == Make::Industrial {
        METAL
    } else {
        MAIN
    };
    w.legs(
        a,
        slot,
        shape,
        &Frame {
            half: half * 0.95,
            top: feet,
            leg: 0.045,
            rails: false,
        },
    );
    w.m.solids.clear();
    // The base's rail shows wood where the make is proud of it.
    let rail = if make == Make::Classic || make == Make::Modern {
        0.045
    } else {
        0.0
    };
    if rail > 0.0 {
        w.m.board(
            MAIN,
            a.go(0.0, feet + rail / 2.0, 0.0),
            size.x * 0.97,
            rail,
            size.z * 0.95,
        );
    }
    w.m.cushion(
        SOFT,
        a.go(0.0, feet + rail, 0.0),
        size.x - arm * 0.6,
        base - feet - rail + 0.02,
        size.z * 0.97,
        0.0,
    );
    let n = (((size.x - 2.0 * arm) / 0.68).round().max(1.0)) as usize;
    let each = (size.x - 2.0 * arm) / n as f64;
    let deep = size.z - behind - 0.02;
    let rise = size.y - high;
    // Its back, one roll along the whole of it, and a cushion a seat.
    let b = a
        .go(0.0, base * 0.8, -half.y + behind * 0.55)
        .pitch(-lean * 0.6);
    let tall = size.y - base * 0.8 - 0.02;
    w.m.cushion(
        SOFT,
        b.go(0.0, tall / 2.0, -behind * 0.45).pitch(FRAC_PI_2),
        size.x - arm * 0.5,
        behind * 0.9,
        tall,
        0.12,
    );
    for k in 0..n {
        let x = each * (k as f64 + 0.5) - each * n as f64 / 2.0;
        let turn = w.m.stray(0.012 + 0.03 * w.d.wear);
        w.m.cushion(
            SOFT,
            a.go(x, base, (behind + 0.02) / 2.0 + 0.01).yaw(turn),
            each * 0.985,
            pad,
            deep,
            0.35,
        );
        let c = a.go(x, high - 0.01, -half.y + behind + 0.075).pitch(-lean);
        let h = rise * 0.94;
        let sag = w.m.stray(0.03);
        w.m.cushion(
            SOFT,
            c.go(0.0, h / 2.0, -0.075).roll(sag).pitch(FRAC_PI_2),
            each * 0.96,
            0.15,
            h,
            0.6,
        );
    }
    if arms {
        let y = high + rise * if make == Make::Classic { 0.55 } else { 0.4 };
        for s in [-1.0, 1.0] {
            let x = s * (half.x - arm / 2.0);
            if make == Make::Classic {
                // A scroll over a straight cheek.
                w.m.cushion(
                    SOFT,
                    a.go(x, feet + rail, 0.0),
                    arm * 0.8,
                    y - feet - rail - arm * 0.3,
                    size.z * 0.94,
                    0.05,
                );
                let r = arm * 0.56;
                let roll = a
                    .go(x + s * arm * 0.06, y - r * 0.8, -half.y * 0.94)
                    .pitch(FRAC_PI_2);
                let l = size.z * 0.94;
                w.m.turned(
                    SOFT,
                    roll,
                    &[(r * 0.8, 0.0), (r, 0.015), (r, l - 0.015), (r * 0.8, l)],
                );
                w.m.turned(
                    MAIN,
                    roll.go(0.0, l, 0.0),
                    &[
                        (r * 0.62, -0.002),
                        (r * 0.62, 0.008),
                        (r * 0.4, 0.014),
                        (0.0, 0.014),
                    ],
                );
            } else {
                w.m.cushion(
                    SOFT,
                    a.go(x, feet + rail, 0.0),
                    arm,
                    y - feet - rail,
                    size.z * 0.96,
                    0.1,
                );
            }
            w.m.solid(a.go(x, y / 2.0, 0.0), arm, y, size.z);
        }
    }
    w.m.solid(a.go(0.0, high / 2.0, 0.0), size.x - 2.0 * arm, high, size.z);
    w.m.solid(
        a.go(0.0, size.y / 2.0, -half.y + behind / 2.0),
        size.x,
        size.y,
        behind + 0.04,
    );
    seats(w, a.go(0.0, high, behind / 2.0), size.x - 2.0 * arm, deep);
    w.front = 0.45;
}

/// A bed's head is at its back, so it stands against a wall and one lies
/// with the feet to +z.
pub(super) fn bed(w: &mut Work<'_>) {
    let make = w.make();
    let a = w.origin();
    let size = w.size;
    w.coloured(
        super::stuff::GOODS,
        Stuff::Cloth,
        DVec3::new(0.62, 0.59, 0.52),
    );
    let t = 0.06 * w.stout;
    let half = DVec2::new(size.x, size.z) / 2.0;
    let slot = if make == Make::Industrial {
        METAL
    } else {
        MAIN
    };
    let deck = 0.3_f64.min(size.y * 0.4);
    let foot = if make == Make::Modern {
        deck + 0.02
    } else {
        size.y * w.m.range(0.58, 0.72)
    };
    let x = half.x - t / 2.0;
    let fill = w.d.back.shape.unwrap_or_else(|| {
        w.choose(match make {
            Make::Rustic => &[BackShape::Panel, BackShape::Ladder],
            Make::Country => &[BackShape::Spindles, BackShape::Panel, BackShape::Ladder],
            Make::Classic => &[BackShape::Panel, BackShape::Padded],
            Make::Industrial => &[BackShape::Spindles],
            Make::Modern => &[BackShape::Padded, BackShape::Panel],
        })
    });
    for (z, tall) in [(-half.y + t / 2.0, size.y), (half.y - t / 2.0, foot)] {
        for s in [-1.0, 1.0] {
            let (p, q) = (DVec3::new(s * x, 0.0, z), DVec3::new(s * x, tall - 0.03, z));
            if make == Make::Classic || make == Make::Country {
                w.m.beam(
                    slot,
                    a,
                    p,
                    DVec3::new(s * x, deck + 0.05, z),
                    DVec2::splat(t),
                    DVec2::splat(t),
                );
                let l = tall - deck - 0.08;
                let turn: Vec<_> = [
                    (0.4, 0.0),
                    (0.5, 0.06),
                    (0.32, 0.12),
                    (0.44, 0.4),
                    (0.34, 0.86),
                    (0.48, 0.92),
                    (0.3, 1.0),
                ]
                .iter()
                .map(|&(r, y)| (r * t, y * l))
                .collect();
                w.m.turned(slot, a.go(s * x, deck + 0.05, z), &turn);
                w.m.turned(
                    slot,
                    a.go(s * x, tall - 0.03, z),
                    &[
                        (t * 0.28, 0.0),
                        (t * 0.5, 0.012),
                        (t * 0.42, 0.03),
                        (0.0, 0.05),
                    ],
                );
            } else {
                w.m.beam(slot, a, p, q, DVec2::splat(t), DVec2::splat(t));
            }
        }
        if tall < deck + 0.1 {
            w.m.board(
                MAIN,
                a.go(0.0, deck - 0.05, z),
                size.x - 2.0 * t,
                0.12,
                0.025,
            );
            continue;
        }
        let (lo, hi) = (deck - 0.08, tall - 0.06);
        let inner = size.x - 2.0 * t;
        let cap = if slot == METAL { 0.03 } else { 0.075 };
        w.m.board(slot, a.go(0.0, hi - cap / 2.0, z), inner, cap, t * 0.6);
        w.m.board(slot, a.go(0.0, lo + 0.05, z), inner, 0.1, t * 0.55);
        let (lo, hi) = (lo + 0.1, hi - cap);
        match fill {
            BackShape::Spindles => {
                let n = (inner / 0.11).round().max(2.0);
                for k in 0..n as usize {
                    let x = inner * ((k as f64 + 0.5) / n - 0.5);
                    w.m.pole(
                        slot,
                        a,
                        DVec3::new(x, lo, z),
                        DVec3::new(x, hi, z),
                        0.011,
                        0.01,
                    );
                }
            }
            BackShape::Ladder => {
                let n = ((hi - lo) / 0.17).round().max(1.0);
                for k in 0..n as usize {
                    let y = lo + (hi - lo) * (k as f64 + 0.5) / n;
                    w.m.board(MAIN, a.go(0.0, y, z), inner, 0.1, 0.022);
                }
            }
            BackShape::Padded => {
                let d = if z < 0.0 { 1.0 } else { -1.0 };
                w.m.board(MAIN, a.go(0.0, (lo + hi) / 2.0, z), inner, hi - lo, 0.02);
                w.m.cushion(
                    SOFT,
                    a.go(0.0, (lo + hi) / 2.0, z + d * 0.008)
                        .pitch(d * FRAC_PI_2),
                    inner * 0.98,
                    0.06,
                    hi - lo,
                    0.4,
                );
            }
            _ => {
                let n = (inner / if make == Make::Rustic { 0.17 } else { 0.48 })
                    .round()
                    .max(1.0);
                for k in 0..n as usize {
                    let b = a
                        .go(inner * ((k as f64 + 0.5) / n - 0.5), (lo + hi) / 2.0, z)
                        .yaw(if z < 0.0 {
                            0.0
                        } else {
                            og_core::math::double::PI
                        });
                    if make == Make::Rustic {
                        w.m.board(MAIN, b, inner / n - 0.002, hi - lo, 0.024);
                    } else {
                        w.front(b, DVec2::new(inner / n, hi - lo), 0.024, false);
                    }
                }
            }
        }
    }
    for s in [-1.0, 1.0] {
        w.m.board(
            MAIN,
            a.go(s * (half.x - 0.018), deck - 0.05, 0.0),
            0.028,
            0.15,
            size.z - 2.0 * t,
        );
    }
    w.m.board(
        MAIN,
        a.go(0.0, deck - 0.03, 0.0),
        size.x - 0.08,
        0.02,
        size.z - 2.0 * t,
    );
    // The mattress, pillows, and a blanket turned down from them.
    let pad =
        w.d.padding
            .unwrap_or(if make == Make::Rustic { 0.13 } else { 0.19 });
    let long = size.z - 2.0 * t - 0.02;
    let wide = size.x - 0.1;
    let linen = super::stuff::GOODS;
    w.m.cushion(linen, a.go(0.0, deck - 0.02, 0.0), wide, pad, long, 0.12);
    let top = deck - 0.02 + pad;
    let n = if size.x > 1.25 { 2 } else { 1 };
    for k in 0..n {
        let each = wide / n as f64;
        let (dx, turn) = (w.m.stray(0.02), w.m.stray(0.06));
        let b = a
            .go(
                each * (k as f64 + 0.5) - wide / 2.0 + dx,
                top - 0.025,
                -long / 2.0 + 0.23,
            )
            .yaw(turn);
        w.m.cushion(
            linen,
            b.pitch(0.1),
            (each * 0.86).min(0.68),
            0.13,
            0.38,
            0.8,
        );
    }
    let from = -long / 2.0 + w.m.range(0.46, 0.62);
    let (m, k) = (
        if w.m.detail < 0.5 { 4 } else { 10 },
        if w.m.detail < 0.5 { 6 } else { 16 },
    );
    let drop = 0.6 * pad + 0.05;
    let side = wide / 2.0 + 0.012;
    let phase = w.m.unit() * 6.0;
    let rows: Vec<Vec<DVec3>> = (0..=m)
        .map(|i| {
            let z = from + (long / 2.0 - from + 0.008) * i as f64 / m as f64;
            (0..=k)
                .map(|j| {
                    // Across the top and down both sides.
                    let run = side + drop;
                    let u = -run + 2.0 * run * j as f64 / k as f64;
                    let fold = sin_cos(z * 9.0 + u * 5.0 + phase).0 * 0.006
                        + sin_cos(z * 23.0 - u * 13.0).0 * 0.003;
                    let over = (u.abs() - side).max(0.0);
                    let x = u.clamp(-side, side)
                        + u.signum() * if over > 0.0 { 0.008 + fold } else { 0.0 };
                    let edge = (1.0 - (side - u.abs()).max(0.0) / 0.06).clamp(0.0, 1.0);
                    let y = top + 0.016 + fold - over - 0.022 * edge * edge;
                    DVec3::new(x, y, z)
                })
                .collect()
        })
        .collect();
    w.m.sheet(SOFT, a, &rows, 0.012);
    // The turned-down edge, thicker.
    let b = a.go(0.0, top + 0.012, from + 0.06);
    w.m.cushion(SOFT, b, wide * 0.99, 0.028, 0.16, 0.1);
    w.m.solid(a.go(0.0, top / 2.0, 0.0), size.x, top, size.z);
    w.m.solid(
        a.go(0.0, size.y / 2.0, -half.y + t / 2.0),
        size.x,
        size.y,
        t,
    );
    if foot > top + 0.08 {
        w.m.solid(a.go(0.0, foot / 2.0, half.y - t / 2.0), size.x, foot, t);
    }
    for k in 0..n {
        let x = wide / n as f64 * (k as f64 + 0.5) - wide / 2.0;
        w.m.spot(
            "lie",
            Use::Lie,
            a.go(x, top, 0.0),
            DVec3::new(wide / n as f64, 0.6, long),
        );
    }
    for s in [-1.0, 1.0] {
        w.m.spot(
            "side",
            Use::Sit,
            a.go(s * (half.x - 0.2), top, 0.1).yaw(s * FRAC_PI_2),
            DVec3::new(0.6, 0.9, 0.4),
        );
    }
    w.front = 0.0;
}
