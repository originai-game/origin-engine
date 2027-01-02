//! What else a room has: stoves and hearths, rugs, mirrors, books.

use super::maker::{At, Grid, curve, rounded};
use super::stuff::{FACE, GLOW, GOODS, MAIN, METAL, SOFT, Stuff, TRIM};
use super::{Kind, Lamp, Make, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, sin_cos};

impl Work<'_> {
    /// Logs burning on `a` in a heap, in a space `half` its width and depth
    /// and `high`.
    pub(super) fn fire(&mut self, a: At, half: DVec2, high: f64) {
        let r = (half.min_element() * 0.28).clamp(0.02, 0.09);
        for k in 0..6 {
            self.m.tint = DVec3::new(0.13, 0.085, 0.055) * self.m.range(0.5, 1.1);
            // Three, two on them and one on those.
            let (lay, row, of) = [
                (0, 0, 3),
                (0, 1, 3),
                (0, 2, 3),
                (1, 0, 2),
                (1, 1, 2),
                (2, 0, 1),
            ][k];
            let l = half.x * self.m.range(0.7, 0.9);
            let z = (row as f64 - (of as f64 - 1.0) / 2.0) * r * 2.1 + self.m.stray(r * 0.2);
            let b = a
                .go(self.m.stray(half.x * 0.1), r * (1.0 + 1.75 * lay as f64), z)
                .yaw(self.m.stray(0.22));
            let n = self.m.range(0.75, 1.05);
            let end = DVec3::new(l, self.m.stray(r * 0.4), 0.0);
            self.m
                .pole(GOODS, b, DVec3::new(-l, 0.0, 0.0), end, r * n, r * n * 0.88);
        }
        self.m.tint = DVec3::ONE;
        for _ in 0..14 {
            let b = a
                .go(
                    self.m.stray(half.x * 0.6),
                    r * self.m.range(0.1, 0.9),
                    self.m.stray(half.y * 0.6),
                )
                .yaw(self.m.unit() * 6.0);
            let s = r * self.m.range(0.5, 1.0);
            self.m.board(GLOW, b, s * 1.4, s, s);
        }
        let position = a.point(DVec3::new(0.0, r * 3.2, 0.0));
        self.m.lamps.push(Lamp {
            position,
            aim: None,
            color: DVec3::new(1.0, 0.42, 0.13),
            candela: 60.0,
            radius: 0.12,
        });
        self.m.spot(
            "fire",
            Use::Emit,
            a.go(0.0, r * 0.9, 0.0),
            DVec3::new(half.x * 1.4, high - r * 0.9, half.y * 1.4),
        );
    }
}

pub(super) fn household(w: &mut Work<'_>) {
    let a = w.origin();
    let (size, make) = (w.size, w.make());
    let half = DVec2::new(size.x, size.z) / 2.0;
    match w.d.kind {
        Kind::Rug => {
            let pick = w.dye(1.0);
            w.coloured(SOFT, Stuff::Cloth, pick);
            let round = w.d.top.outline.is_some_and(|o| o != super::Outline::Rect);
            let shape = w.d.top.outline.unwrap_or(super::Outline::Rect);
            let (soft, n) = if w.m.detail < 0.5 {
                (0.0, 16)
            } else {
                (0.01, 40)
            };
            // As many points at every size, counter-clockwise from above.
            let edge = |by: f64, y: f64| -> Vec<DVec3> {
                let o = super::tables::outline(shape, half - DVec2::splat(by), soft, n);
                (o.iter().rev().chain(o.last()))
                    .map(|p| DVec3::new(p.x, y, p.y))
                    .collect()
            };
            let t = 0.012;
            // Borders woven in, side by side: one face from the floor up over
            // the edge and in to the middle.
            let rings = if w.d.count > 0 {
                w.d.count.min(6) as usize
            } else {
                w.choose(&[3, 2, 4])
            };
            let (mut rows, mut tints) = (vec![edge(0.0, 0.0)], vec![DVec3::ONE]);
            let mut by = 0.0;
            for k in 0..rings {
                let c = w.m.pick(&[
                    DVec3::ONE,
                    DVec3::new(1.9, 1.7, 1.3),
                    DVec3::new(0.45, 0.45, 0.5),
                    DVec3::new(1.2, 0.9, 0.6),
                ]);
                rows.push(edge(by, t));
                tints.push(if k == 0 { DVec3::ONE } else { c });
                let least = half.min_element();
                by = (by + least * w.m.range(0.07, 0.2)).min(least * 0.9);
            }
            rows.push(vec![DVec3::new(0.0, t, 0.0); rows[0].len()]);
            w.m.grids(
                a,
                &[Grid {
                    points: &rows,
                    face: &|i, _| (SOFT, tints[i]),
                }],
            );
            w.m.tint = DVec3::new(1.5, 1.4, 1.15);
            if !round && make != Make::Modern {
                w.m.fine(|m| {
                    let n = (size.z / 0.035) as usize;
                    for s in [-1.0, 1.0] {
                        for k in 0..n {
                            let z = size.z * ((k as f64 + 0.5) / n as f64 - 0.5);
                            let b = a.go(s * (half.x + 0.024), 0.004, z).yaw(m.stray(0.25));
                            m.board(SOFT, b, 0.05, 0.005, 0.011);
                        }
                    }
                });
            }
            w.m.tint = DVec3::ONE;
            w.size.y = 0.0;
        }
        Kind::Mirror => {
            w.coloured(FACE, Stuff::Mirror, DVec3::splat(0.9));
            let oval =
                w.d.top
                    .outline
                    .map_or(w.choose(&[false, true]), |o| o != super::Outline::Rect);
            let b = a.go(0.0, size.y / 2.0, -half.y);
            let r = DVec2::new(size.x, size.y) / 2.0;
            let frame = 0.05 * w.stout;
            let n = w.m.round(r.x).max(24);
            // Outlines lie in the wall's plane, seen from the room.
            let flat = b.pitch(FRAC_PI_2);
            if oval {
                w.m.plate(
                    FACE,
                    flat,
                    &super::maker::oval(r - DVec2::splat(frame * 0.6), n),
                    0.012,
                );
                let path: Vec<DVec3> = super::maker::oval(r - DVec2::splat(frame / 2.0), n)
                    .iter()
                    .map(|p| DVec3::new(p.x, p.y, size.z * 0.5))
                    .collect();
                let o = [
                    DVec2::new(-0.5, -0.5),
                    DVec2::new(0.5, -0.5),
                    DVec2::new(0.42, 0.2),
                    DVec2::new(0.1, 0.5),
                    DVec2::new(-0.36, 0.3),
                    DVec2::new(-0.5, 0.1),
                ]
                .map(|p| p * DVec2::new(frame, size.z));
                w.m.swept(MAIN, b, &path, &o, DVec3::Z, true, &|_| 1.0);
            } else {
                w.m.plate(
                    FACE,
                    flat,
                    &rounded(r - DVec2::splat(frame * 0.6), 0.0, 1),
                    0.012,
                );
                for s in [-1.0, 1.0] {
                    w.m.board(
                        MAIN,
                        b.go(s * (r.x - frame / 2.0), 0.0, size.z / 2.0),
                        frame,
                        size.y,
                        size.z,
                    );
                    w.m.board(
                        MAIN,
                        b.go(0.0, s * (r.y - frame / 2.0), size.z / 2.0),
                        size.x - 2.0 * frame,
                        frame,
                        size.z,
                    );
                }
            }
            w.up = 1.1;
        }
        Kind::Book => {
            let c = w.dye(1.0);
            w.coloured(MAIN, Stuff::Leather, c);
            w.coloured(TRIM, Stuff::Paper, DVec3::new(0.7, 0.62, 0.47));
            let t = 0.003;
            let (x, y, z) = (size.x, size.y, size.z);
            for s in [0.0, 1.0] {
                w.m.board(MAIN, a.go(0.0, t / 2.0 + s * (y - t), 0.0), x, t, z);
            }
            w.m.board(
                TRIM,
                a.go(0.004, y / 2.0, 0.0),
                x - 0.014,
                y - 2.0 * t,
                z - 0.012,
            );
            let spine: Vec<_> = (0..=6)
                .map(|k| {
                    let (s, c) = sin_cos(PI * k as f64 / 6.0);
                    DVec2::new(-x / 2.0 + 0.004 - s * 0.008, y / 2.0 - c * y / 2.0)
                })
                .collect();
            let rings = [-z / 2.0, z / 2.0].map(|z| {
                spine
                    .iter()
                    .rev()
                    .map(|p| DVec3::new(p.x, p.y, z))
                    .collect::<Vec<_>>()
            });
            w.m.skin(MAIN, a, &rings, &[], [true; 2], super::maker::Grain::Rings);
            w.m.solid(a.go(0.0, y / 2.0, 0.0), x, y, z);
            w.m.spot("grip", Use::Hold, a.go(0.0, y / 2.0, 0.0), size);
        }
        Kind::Stove => stove(w, a, size, half),
        _ => hearth(w, a, size, half),
    }
}

fn stove(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    let cooker = make == Make::Modern;
    if cooker {
        w.coloured(MAIN, Stuff::Enamel, DVec3::new(0.62, 0.62, 0.6));
        w.finish(METAL, Stuff::Steel);
    } else {
        w.finish(MAIN, Stuff::Iron);
    }
    let foot = if cooker { 0.06 } else { 0.14 };
    let top = 0.03;
    let body = size.y - foot - top;
    if cooker {
        w.m.board(
            METAL,
            a.go(0.0, foot / 2.0, -0.03),
            size.x - 0.04,
            foot,
            size.z - 0.1,
        );
    } else {
        for p in super::corners(half - DVec2::splat(0.06)) {
            let s = DVec2::new(p.x.signum(), p.y.signum());
            let path = curve(
                &[
                    DVec3::new(p.x, foot + 0.01, p.y),
                    DVec3::new(p.x + s.x * 0.02, foot * 0.6, p.y + s.y * 0.02),
                    DVec3::new(p.x, foot * 0.2, p.y),
                    DVec3::new(p.x + s.x * 0.03, 0.01, p.y + s.y * 0.03),
                ],
                3,
            );
            w.m.swept(
                MAIN,
                a,
                &path,
                &rounded(DVec2::splat(0.02), 0.006, 1),
                DVec3::X,
                false,
                &|k| 1.2 - 0.4 * k,
            );
        }
    }
    w.m.board(
        MAIN,
        a.go(0.0, foot + body / 2.0, -0.012),
        size.x - 0.03,
        body,
        size.z - 0.04,
    );
    w.m.slab(
        if cooker { METAL } else { MAIN },
        a.go(0.0, size.y - top, 0.0),
        &rounded(half, 0.012, 2),
        top,
        1,
    );
    // Plates on top.
    for (i, p) in super::corners(DVec2::new(size.x * 0.24, size.z * 0.2))
        .into_iter()
        .enumerate()
    {
        let r = if i % 3 == 0 { 0.1 } else { 0.08 } * (size.x / 0.8).min(1.2);
        let b = a.go(p.x, size.y, p.y);
        w.m.turned(
            METAL,
            b,
            &[
                (r, -0.002),
                (r, 0.003),
                (r * 0.94, 0.005),
                (r * 0.9, 0.003),
                (r * 0.4, 0.003),
                (r * 0.36, 0.005),
                (0.0, 0.005),
            ],
        );
        w.m.spot(
            "hob",
            Use::Put,
            b.go(0.0, 0.005, 0.0),
            DVec3::new(2.0 * r, 0.35, 2.0 * r),
        );
    }
    let leaves = w.m.solids.len();
    let face = half.y - 0.032;
    let door = |w: &mut Work<'_>, name: &str, x: f64, y: f64, d: DVec2, down: bool| {
        let (pivot, axis) = if down {
            (DVec3::new(x, y - d.y / 2.0, face), DVec3::X)
        } else {
            (DVec3::new(x - d.x / 2.0, y, face), -DVec3::Y)
        };
        let pivot = a.point(pivot);
        w.m.moving(name, false, pivot, axis, if down { FRAC_PI_2 } else { 1.8 });
        let b = a.go(x, y, face + 0.012);
        w.m.board(MAIN, b, d.x, d.y, 0.024);
        if down {
            let g = d * DVec2::new(0.72, 0.5);
            w.coloured(TRIM, Stuff::Enamel, DVec3::splat(0.012));
            w.m.board(TRIM, b.go(0.0, -d.y * 0.05, 0.011), g.x, g.y, 0.006);
            let y = d.y * 0.38;
            w.m.rod(
                METAL,
                b,
                &[
                    DVec3::new(-d.x * 0.42, y, 0.045),
                    DVec3::new(d.x * 0.42, y, 0.045),
                ],
                0.008,
            );
            for s in [-1.0, 1.0] {
                w.m.rod(
                    METAL,
                    b,
                    &[
                        DVec3::new(s * d.x * 0.36, y, 0.01),
                        DVec3::new(s * d.x * 0.36, y, 0.046),
                    ],
                    0.006,
                );
            }
        } else {
            w.m.board(MAIN, b.go(0.0, 0.0, 0.014), d.x * 0.7, d.y * 0.62, 0.008);
            w.m.rod(
                METAL,
                b,
                &[
                    DVec3::new(d.x * 0.36, -0.03, 0.03),
                    DVec3::new(d.x * 0.36, 0.05, 0.034),
                ],
                0.007,
            );
            for s in [-1.0, 1.0] {
                w.m.pole(
                    METAL,
                    b,
                    DVec3::new(-d.x / 2.0, s * d.y * 0.32 - 0.02, 0.006),
                    DVec3::new(-d.x / 2.0, s * d.y * 0.32 + 0.02, 0.006),
                    0.009,
                    0.009,
                );
            }
        }
        let h = if down {
            b.go(0.0, d.y * 0.38, 0.06)
        } else {
            b.go(d.x * 0.36, 0.0, 0.05)
        };
        w.m.spot("handle", Use::Hold, h.yaw(PI), DVec3::splat(0.1));
        w.m.solid(b, d.x, d.y, 0.03);
        w.m.on = None;
    };
    if cooker {
        let strip = 0.1;
        for k in 0..5 {
            let x = size.x * ((k as f64 + 0.5) / 5.0 - 0.5) * 0.86;
            w.m.turned(
                METAL,
                a.go(x, foot + body - strip / 2.0, face).pitch(FRAC_PI_2),
                &[(0.02, 0.0), (0.018, 0.022), (0.0, 0.023)],
            );
        }
        door(
            w,
            "door",
            0.0,
            foot + (body - strip) / 2.0,
            DVec2::new(size.x - 0.06, body - strip - 0.03),
            true,
        );
        w.m.spot(
            "inside",
            Use::Put,
            a.go(0.0, foot + 0.1, 0.0),
            DVec3::new(size.x * 0.7, body * 0.5, size.z * 0.7),
        );
    } else {
        // A fire door and an oven beside it, and a flue out of the back.
        let fire = size.x * 0.32;
        let left = -half.x + 0.05 + fire / 2.0;
        door(
            w,
            "fire-door",
            left,
            foot + body * 0.62,
            DVec2::new(fire - 0.03, body * 0.44),
            false,
        );
        w.m.board(
            METAL,
            a.go(left, foot + body * 0.2, face + 0.008),
            fire - 0.05,
            body * 0.16,
            0.016,
        );
        let oven = size.x - 0.1 - fire;
        door(
            w,
            "oven-door",
            half.x - 0.05 - oven / 2.0,
            foot + body * 0.5,
            DVec2::new(oven - 0.03, body * 0.72),
            false,
        );
        let r = 0.07;
        let up = w.about(1.5, 0.1);
        w.m.turned(
            MAIN,
            a.go(half.x * 0.5, size.y, -half.y + r + 0.03),
            &[
                (r * 1.3, 0.0),
                (r * 1.25, 0.02),
                (r, 0.03),
                (r, up * 0.5 - 0.02),
                (r * 1.08, up * 0.5 - 0.01),
                (r * 1.08, up * 0.5 + 0.02),
                (r, up * 0.5 + 0.03),
                (r, up),
            ],
        );
        w.m.spot(
            "flue",
            Use::Emit,
            a.go(half.x * 0.5, size.y + up, -half.y + r + 0.03),
            DVec3::splat(2.0 * r),
        );
        w.m.rod(
            METAL,
            a,
            &[
                DVec3::new(-half.x * 0.94, size.y - 0.06, half.y + 0.03),
                DVec3::new(half.x * 0.94, size.y - 0.06, half.y + 0.03),
            ],
            0.009,
        );
        for s in [-1.0, 1.0] {
            w.m.rod(
                METAL,
                a,
                &[
                    DVec3::new(s * half.x * 0.86, size.y - 0.06, half.y - 0.04),
                    DVec3::new(s * half.x * 0.86, size.y - 0.06, half.y + 0.03),
                ],
                0.007,
            );
        }
        if w.d.open > 0.0 || w.d.filled > 0.0 {
            w.finish(GLOW, Stuff::Light);
            w.m.board(
                GLOW,
                a.go(left, foot + body * 0.5, face + 0.001),
                fire * 0.7,
                body * 0.12,
                0.004,
            );
        }
    }
    w.m.shell(a.go(0.0, size.y / 2.0, 0.0), size, leaves);
    w.m.spot(
        "cook",
        Use::Stand,
        a.go(0.0, 0.0, half.y + 0.4).yaw(PI),
        DVec3::new(0.7, 1.8, 0.7),
    );
    w.front = 0.8;
}

fn hearth(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    let stuff = match make {
        Make::Rustic | Make::Country => w.choose(&[Stuff::Stone, Stuff::Brick, Stuff::Stone]),
        Make::Classic => w.choose(&[Stuff::Marble, Stuff::Walnut]),
        Make::Industrial => Stuff::Brick,
        Make::Modern => Stuff::Concrete,
    };
    w.finish(MAIN, stuff);
    let inside = super::stuff::INSIDE;
    w.coloured(inside, Stuff::Brick, DVec3::splat(0.16));
    let wood = super::stuff::wood(make, &mut w.m);
    w.finish(TRIM, wood);
    let slab = 0.06;
    let deep = size.z * 0.72;
    let back = -half.y;
    let mantel = if make == Make::Modern {
        0.0
    } else {
        0.07 * w.stout
    };
    let pier = size.x * w.m.range(0.17, 0.22);
    let open = size.x - 2.0 * pier;
    let rise = (size.y - mantel) * w.m.range(0.6, 0.68);
    let ease = w.m.ease;
    w.m.slab(MAIN, a, &rounded(half, 0.01, 1), slab, 1);
    let z = back + deep / 2.0;
    let blocks = matches!(
        w.finishes.iter().find(|f| f.slot == MAIN).map(|f| f.stuff),
        Some(Stuff::Stone)
    );
    if blocks {
        // Courses of dressed stone, long and short by turns.
        w.m.ease = 0.012;
        let n = ((size.y - mantel - slab) / 0.17).round().max(2.0);
        let each = (size.y - mantel - slab) / n;
        for k in 0..n as usize {
            let y = slab + each * (k as f64 + 0.5);
            let over = y - each / 2.0 >= rise - 0.02;
            if over {
                let m = (size.x / 0.42).round();
                let shift = if k % 2 == 0 { 0.0 } else { 0.5 };
                let mut x = -half.x;
                let mut i = 0.0;
                while x < half.x - 0.01 {
                    let next =
                        (-half.x + size.x * (i + 1.0 - shift) / m + w.m.stray(0.03)).min(half.x);
                    let next = if half.x - next < 0.1 { half.x } else { next };
                    if next > x + 0.02 {
                        let b = a.go((x + next) / 2.0, y, z + w.m.unit() * 0.012);
                        w.m.board(MAIN, b, next - x - 0.004, each - 0.004, deep);
                    }
                    x = next.max(x);
                    i += 1.0;
                }
            } else {
                for s in [-1.0, 1.0] {
                    let out = w.m.unit() * 0.012;
                    if k % 2 == 0 {
                        w.m.board(
                            MAIN,
                            a.go(s * (half.x - pier / 2.0), y, z + out),
                            pier - 0.004,
                            each - 0.004,
                            deep,
                        );
                    } else {
                        let cut = pier * w.m.range(0.4, 0.62);
                        w.m.board(
                            MAIN,
                            a.go(s * (half.x - cut / 2.0), y, z + out),
                            cut - 0.004,
                            each - 0.004,
                            deep,
                        );
                        w.m.board(
                            MAIN,
                            a.go(s * (half.x - cut - (pier - cut) / 2.0), y, z),
                            pier - cut - 0.004,
                            each - 0.004,
                            deep,
                        );
                    }
                }
            }
        }
        w.m.ease = ease;
    } else {
        let y = (slab + size.y - mantel) / 2.0;
        for s in [-1.0, 1.0] {
            w.m.board(
                MAIN,
                a.go(s * (half.x - pier / 2.0), y, z),
                pier,
                size.y - mantel - slab,
                deep,
            );
            if make == Make::Classic {
                // Pilasters: a foot, a field and a cap.
                let b = a.go(s * (half.x - pier / 2.0), 0.0, back + deep);
                w.m.board(MAIN, b.go(0.0, slab + 0.07, 0.012), pier * 1.04, 0.14, 0.04);
                w.m.board(
                    MAIN,
                    b.go(0.0, (slab + rise) / 2.0 + 0.07, 0.008),
                    pier * 0.62,
                    rise - slab - 0.2,
                    0.022,
                );
                w.m.board(
                    MAIN,
                    b.go(0.0, rise + 0.05, 0.012),
                    pier * 1.04,
                    0.06,
                    0.045,
                );
            }
        }
        w.m.board(
            MAIN,
            a.go(0.0, (rise + size.y - mantel) / 2.0, z),
            open,
            size.y - mantel - rise,
            deep,
        );
        if make == Make::Classic {
            w.m.board(
                MAIN,
                a.go(0.0, (rise + size.y - mantel) / 2.0, back + deep + 0.006),
                open * 0.42,
                (size.y - mantel - rise) * 0.56,
                0.02,
            );
        }
    }
    // The firebox.
    w.m.board(
        inside,
        a.go(0.0, (slab + rise) / 2.0, back + 0.02),
        open,
        rise - slab,
        0.03,
    );
    for s in [-1.0, 1.0] {
        w.m.board(
            inside,
            a.go(s * (open / 2.0 + 0.004), (slab + rise) / 2.0, z - 0.03),
            0.03,
            rise - slab,
            deep - 0.07,
        );
    }
    w.m.board(
        inside,
        a.go(0.0, rise + 0.006, z - 0.03),
        open,
        0.03,
        deep - 0.07,
    );
    if mantel > 0.0 {
        let slot = if make == Make::Classic { MAIN } else { TRIM };
        let o = rounded(DVec2::new(half.x + 0.06, deep / 2.0 + 0.045), 0.006, 1);
        w.m.slab(
            slot,
            a.go(0.0, size.y - mantel, back + deep / 2.0 + 0.045),
            &o,
            mantel,
            1,
        );
        w.m.spot(
            "mantel",
            Use::Put,
            a.go(0.0, size.y, back + deep * 0.6),
            DVec3::new(size.x, 0.4, deep * 0.6),
        );
    }
    // Firedogs, and what they bear.
    for s in [-1.0, 1.0] {
        let x = s * open * 0.24;
        w.m.rod(
            METAL,
            a,
            &[
                DVec3::new(x, slab + 0.09, back + 0.06),
                DVec3::new(x, slab + 0.09, back + deep * 0.82),
            ],
            0.009,
        );
        w.m.rod(
            METAL,
            a,
            &[
                DVec3::new(x, slab, back + deep * 0.82),
                DVec3::new(x, slab + 0.24, back + deep * 0.82),
            ],
            0.01,
        );
        w.m.turned(
            METAL,
            a.go(x, slab + 0.24, back + deep * 0.82),
            &[(0.0, -0.002), (0.02, 0.012), (0.02, 0.028), (0.0, 0.042)],
        );
    }
    let lit = w.d.filled > 0.0 || w.d.open > 0.0;
    if lit {
        w.finish(GLOW, Stuff::Light);
        w.coloured(GLOW, Stuff::Light, DVec3::new(1.0, 0.24, 0.05));
        w.fire(
            a.go(0.0, slab + 0.1, back + deep * 0.48),
            DVec2::new(open * 0.36, deep * 0.3),
            rise - slab - 0.1,
        );
    } else {
        w.m.spot(
            "fire",
            Use::Put,
            a.go(0.0, slab + 0.1, back + deep * 0.48),
            DVec3::new(open * 0.7, 0.4, deep * 0.6),
        );
    }
    w.m.spot(
        "flue",
        Use::Emit,
        a.go(0.0, size.y, back + deep * 0.3),
        DVec3::new(open * 0.5, 0.1, 0.2),
    );
    for s in [-1.0, 1.0] {
        w.m.solid(
            a.go(s * (half.x - pier / 2.0), size.y / 2.0, z),
            pier,
            size.y,
            deep,
        );
    }
    w.m.solid(
        a.go(0.0, (rise + size.y) / 2.0, z),
        open,
        size.y - rise,
        deep,
    );
    w.m.solid(a.go(0.0, size.y / 2.0, back + 0.02), open, size.y, 0.04);
    w.m.solid(a.go(0.0, slab / 2.0, 0.0), size.x, slab, size.z);
    w.m.spot(
        "warm",
        Use::Stand,
        a.go(0.0, 0.0, half.y + 0.6).yaw(PI),
        DVec3::new(1.2, 1.8, 0.8),
    );
    w.front = 0.9;
}
