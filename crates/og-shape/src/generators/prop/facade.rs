//! What hangs on the outside of a building: shop fronts' boards, awnings,
//! window boxes, shutters, gutters, downpipes, letter boxes, lamps, washing lines.
//! Each has its back to the wall at -z and says where it is fixed: a `wall`
//! spot on the wall's face, its +z out of the wall.

use super::maker::{At, curve, rounded};
use super::stuff::{FACE, GLOW, GOODS, MAIN, METAL, SOFT, Stuff, TRIM};
use super::{Kind, Line, Make, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, sin_cos};

const LEAF: DVec3 = DVec3::new(0.07, 0.16, 0.035);

pub(super) fn facade(w: &mut Work<'_>) {
    let (a, size) = (w.origin(), w.size);
    let half = DVec2::new(size.x, size.z) / 2.0;
    match w.d.kind {
        Kind::Fascia => fascia(w, a, size, half),
        Kind::Awning => awning(w, a, size, half),
        Kind::WindowBox => window_box(w, a, size, half),
        Kind::Shutters => shutters(w, a, size, half),
        Kind::Gutter => gutter(w, a, size, half),
        Kind::Downpipe => downpipe(w, a, size, half),
        Kind::Letterbox => letterbox(w, a, size, half),
        Kind::WallLamp => wall_lamp(w, a, size, half),
        _ => clothesline(w, a, size),
    }
}

impl Work<'_> {
    /// Where it is fixed: `room` of the wall about (`x`, `y`).
    fn fixed(&mut self, a: At, x: f64, y: f64, room: DVec2) {
        let z = -self.size.z / 2.0;
        self.m.spot(
            "wall",
            Use::Mount,
            a.go(x, y, z),
            DVec3::new(room.x, room.y, 0.0),
        );
    }

    /// What carries the rain is in: a gutter and a pipe of one seed alike.
    fn rainware(&mut self) {
        match self.make() {
            Make::Classic => self.finish(METAL, Stuff::Copper),
            Make::Modern => self.finish(METAL, Stuff::Steel),
            _ => {
                let paints = [
                    DVec3::splat(0.05),
                    DVec3::splat(0.45),
                    DVec3::new(0.05, 0.1, 0.06),
                ];
                let c = paints[self.d.seed as usize % paints.len()];
                self.coloured(METAL, Stuff::Enamel, c);
            }
        }
    }

    /// Paint of the kind's own on `slot`, by the make: bare wood where it is
    /// rough.
    fn painted(&mut self) {
        if !matches!(self.make(), Make::Rustic) {
            let c = self.dye(0.8);
            self.coloured(MAIN, Stuff::Painted, c);
        }
    }
}

fn fascia(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    w.painted();
    let back = -half.y;
    let t = (size.z * 0.3).clamp(0.02, 0.06);
    let mid = size.y / 2.0;
    w.m.board(MAIN, a.go(0.0, mid, back + t / 2.0), size.x, size.y, t);
    let face = DVec2::new(size.x * 0.9, size.y * 0.66);
    match make {
        Make::Classic | Make::Country => {
            // A cornice over it and a console at either end.
            let deep = size.z - t;
            for (k, (tall, out)) in [(0.05, 1.0), (0.04, 0.7), (0.03, 0.4)]
                .into_iter()
                .enumerate()
            {
                let y = size.y - 0.025 - 0.042 * k as f64;
                let z = back + t + deep * out / 2.0;
                w.m.board(MAIN, a.go(0.0, y, z), size.x, tall, deep * out);
            }
            w.m.board(
                MAIN,
                a.go(0.0, 0.02, back + t + deep * 0.2),
                size.x,
                0.04,
                deep * 0.4,
            );
            for s in [-1.0, 1.0] {
                let x = s * (half.x - 0.06);
                let o = [
                    DVec2::new(back + t, 0.0),
                    DVec2::new(back + t + deep * 0.35, 0.03),
                    DVec2::new(back + t + deep * 0.5, size.y * 0.45),
                    DVec2::new(back + t + deep * 0.95, size.y * 0.72),
                    DVec2::new(back + t + deep * 0.95, size.y - 0.05),
                    DVec2::new(back + t, size.y - 0.05),
                ];
                w.m.cut(MAIN, a.go(x, 0.0, 0.0), &o, 0.1);
            }
        }
        Make::Rustic => {
            for s in [-1.0, 1.0] {
                let x = s * half.x * 0.8;
                w.m.board(
                    MAIN,
                    a.go(x, mid, back + t + 0.012),
                    0.09,
                    size.y * 0.96,
                    0.024,
                );
                for y in [0.12, 0.88] {
                    w.m.nail(
                        METAL,
                        a.go(x, size.y * y, back + t + 0.025).pitch(FRAC_PI_2),
                        0.012,
                    );
                }
            }
        }
        _ => {
            // A folded frame round a flat panel.
            let deep = size.z - t;
            for s in [-1.0, 1.0] {
                w.m.board(
                    METAL,
                    a.go(0.0, mid + s * (mid - 0.012), back + t + deep / 2.0),
                    size.x,
                    0.024,
                    deep,
                );
                w.m.board(
                    METAL,
                    a.go(s * (half.x - 0.012), mid, back + t + deep / 2.0),
                    0.024,
                    size.y,
                    deep,
                );
            }
        }
    }
    let ground = w.dye(0.7);
    w.coloured(FACE, Stuff::Enamel, ground);
    let wide = if make == Make::Rustic {
        size.x * 0.72
    } else {
        face.x
    };
    let y = if matches!(make, Make::Classic | Make::Country) {
        mid - 0.04
    } else {
        mid
    };
    let face = DVec2::new(wide, face.y);
    w.face(a.go(0.0, y, back + t / 2.0 + 0.003), face, t);
    w.m.spot(
        "face",
        Use::Mount,
        a.go(0.0, y, back + t + 0.004),
        DVec3::new(face.x, face.y, 0.01),
    );
    // Lamps on swan necks light it from above.
    w.finish(GLOW, Stuff::Light);
    if matches!(make, Make::Industrial | Make::Classic) && w.choose(&[true, true, false]) {
        let n = (size.x / 1.1).round().max(1.0);
        for k in 0..n as usize {
            let x = size.x * ((k as f64 + 0.5) / n - 0.5);
            let out = back + 0.42;
            let top = size.y + 0.24;
            let path = curve(
                &[
                    DVec3::new(x, size.y - 0.02, back + t),
                    DVec3::new(x, top, back + 0.16),
                    DVec3::new(x, top + 0.02, out - 0.06),
                    DVec3::new(x, top - 0.08, out),
                ],
                5,
            );
            w.m.rod(METAL, a, &path, 0.009);
            let head = a.go(x, top - 0.17, out).pitch(0.45);
            w.bulb(head.go(0.0, -0.01, 0.0), 0.024, 40.0);
            w.shade(METAL, head, 0.1, 0.022, 0.11);
        }
    }
    w.fixed(a, 0.0, mid, DVec2::new(size.x, size.y));
    w.m.solid(a.go(0.0, mid, 0.0), size.x, size.y, size.z);
    w.up = 2.6;
}

fn awning(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    let (back, front) = (-half.y, half.y);
    let valance = (size.y * 0.24).min(0.26);
    let top = size.y - 0.03;
    let low = valance;
    let bar = 0.014 * w.stout;
    let x = half.x - 0.03;
    if make == Make::Industrial {
        // Ribbed iron on brackets, painted.
        let c = w.dye(0.8);
        w.coloured(SOFT, Stuff::Enamel, c);
        let n = ((size.x / 0.13).round() as usize).max(4);
        let n = if w.m.detail < 0.5 { n / 2 } else { n };
        let row = |u: f64| -> Vec<DVec3> {
            (0..=2 * n)
                .map(|j| {
                    let rib = if j % 2 == 0 { 0.0 } else { 0.035 };
                    DVec3::new(
                        size.x * (j as f64 / (2 * n) as f64 - 0.5),
                        top + (low - top) * u + rib,
                        back + size.z * u,
                    )
                })
                .collect()
        };
        w.m.sheet(SOFT, a, &[row(0.0), row(1.0)], 0.003);
    } else {
        w.coloured(SOFT, Stuff::Canvas, DVec3::ONE);
        let c = w.dye(1.25);
        let plain = make == Make::Rustic || make == Make::Modern;
        let stripes = ((size.x / 0.24).round() as usize).max(3);
        let sag = match make {
            Make::Rustic => 0.09,
            Make::Modern => 0.0,
            _ => 0.02 + 0.03 * w.d.wear,
        };
        let coarse = w.m.detail < 0.5;
        let (rows, cols) = if coarse { (2, 1) } else { (6, 3) };
        for k in 0..stripes {
            let u = |j: usize| (k as f64 + j as f64 / cols as f64) / stripes as f64;
            w.m.tint = if plain || k % 2 == 0 {
                c
            } else {
                DVec3::new(0.68, 0.64, 0.54)
            };
            let mut grid: Vec<Vec<DVec3>> = (0..=rows)
                .map(|i| {
                    let v = i as f64 / rows as f64;
                    (0..=cols)
                        .map(|j| {
                            let q = 2.0 * u(j) - 1.0;
                            let dip = sag * (1.0 - q * q) * sin_cos(PI * v).0;
                            DVec3::new(
                                size.x * (u(j) - 0.5),
                                top + (low - top) * v - dip,
                                back + (size.z - 0.012) * v,
                            )
                        })
                        .collect()
                })
                .collect();
            for i in 1..=2 {
                let row = (0..=cols).map(|j| {
                    // Cut in a scallop to a stripe, or straight.
                    let round = if i < 2 || plain {
                        0.0
                    } else {
                        sin_cos(PI * j as f64 / cols as f64).0 * 0.35 - 0.35
                    };
                    let y = low - valance * (f64::from(i) / 2.0 + round);
                    DVec3::new(size.x * (u(j) - 0.5), y, front - 0.004)
                });
                grid.push(row.collect());
            }
            w.m.sheet(SOFT, a, &grid, 0.003);
        }
        w.m.tint = DVec3::ONE;
    }
    // Its frame: a rail at the wall and at its edge, an arm at either end.
    let slot = if make == Make::Rustic { MAIN } else { METAL };
    let under = 0.03 + if make == Make::Rustic { 0.02 } else { 0.0 };
    for (y, z) in [(top - under, back + 0.02), (low - under, front - 0.03)] {
        w.m.pole(slot, a, DVec3::new(-x, y, z), DVec3::new(x, y, z), bar, bar);
    }
    let arms = ((size.x / 2.2).ceil() as usize).max(1);
    for k in 0..=arms {
        let x = x * (2.0 * k as f64 / arms as f64 - 1.0);
        let edge = DVec3::new(x, low - under, front - 0.03);
        let foot = DVec3::new(x, (low - under - 0.12).max(0.02), back + 0.02);
        w.m.pole(slot, a, foot, edge, bar, bar);
        // Between its ends the cloth sags onto anything under it.
        if make != Make::Modern && (k == 0 || k == arms) {
            let head = DVec3::new(x, top - under, back + 0.02);
            w.m.pole(slot, a, head, edge, bar * 0.8, bar * 0.8);
        }
        w.m.board(slot, a.go(x, foot.y, back + 0.006), 0.06, 0.12, 0.012);
    }
    if make == Make::Modern {
        // It rolls into a case.
        w.m.board(
            METAL,
            a.go(0.0, size.y - 0.06, back + 0.07),
            size.x,
            0.12,
            0.14,
        );
    }
    w.fixed(a, 0.0, top, DVec2::new(size.x, 0.12));
    let long = DVec2::new(size.z, top - low).length();
    let slope = og_core::math::double::atan2(top - low, size.z);
    w.m.solid(
        a.go(0.0, (top + low) / 2.0, 0.0).pitch(slope),
        size.x,
        0.03,
        long,
    );
    w.up = 2.15;
}

fn window_box(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    match make {
        Make::Rustic | Make::Country => {}
        Make::Classic => w.finish(MAIN, Stuff::Clay),
        _ => {
            let c = w.dye(0.6);
            w.coloured(MAIN, Stuff::Enamel, c);
        }
    }
    let wood = matches!(make, Make::Rustic | Make::Country);
    let t = if wood { 0.02 * w.stout } else { 0.012 };
    let (h, gap) = (size.y, 0.012);
    // Deeper than a box is, its brackets reach out over a sill.
    let deep = (size.z - gap).min((1.1 * h).max(0.2));
    let z = half.y - deep / 2.0;
    let rows = if wood {
        (h / 0.12).round().max(1.0)
    } else {
        1.0
    };
    for k in 0..rows as usize {
        let (y, tall) = (h * (k as f64 + 0.5) / rows, h / rows - 0.002);
        for s in [-1.0, 1.0] {
            let b = a.go(0.0, y, z + s * (deep - t) / 2.0);
            w.m.board(MAIN, b, size.x, tall, t);
            let b = a.go(s * (half.x - t / 2.0), y, z);
            w.m.board(MAIN, b, t, tall, deep - 2.0 * t);
        }
    }
    if !wood {
        for s in [-1.0, 1.0] {
            let b = a.go(0.0, h - 0.014, z + s * deep / 2.0);
            w.m.board(MAIN, b, size.x + 0.02, 0.026, 0.02);
        }
    }
    let soil = a.go(0.0, h - 0.035, z);
    w.coloured(GOODS, Stuff::Foliage, DVec3::ONE);
    w.m.tint = DVec3::new(0.05, 0.032, 0.02);
    w.m.board(GOODS, soil, size.x - 2.0 * t, 0.02, deep - 2.0 * t);
    // What grows in it.
    let bloom = [
        DVec3::new(0.62, 0.05, 0.05),
        DVec3::new(0.66, 0.2, 0.36),
        DVec3::new(0.72, 0.66, 0.6),
        DVec3::new(0.7, 0.42, 0.04),
        DVec3::new(0.27, 0.16, 0.5),
    ];
    let (first, second) = (w.m.pick(&bloom), w.m.pick(&bloom));
    let full = w.d.filled.max(0.35);
    let n = (size.x / 0.13).round().max(1.0);
    let coarse = w.m.detail < 0.5 || w.m.far();
    for k in 0..n as usize {
        let x = (size.x - 0.1) * ((k as f64 + 0.5) / n - 0.5) + w.m.stray(0.02);
        let b = soil.go(x, 0.0, w.m.stray(deep * 0.16)).yaw(w.m.unit() * PI);
        let tall = w.m.range(0.12, 0.2) * (0.7 + 0.5 * full);
        let shade = w.m.range(0.75, 1.3);
        let leaves = 9;
        for i in 0..leaves {
            let turn = 2.0 * PI * f64::from(i) / f64::from(leaves) + w.m.stray(0.3);
            let (out, up) = (w.m.range(0.05, 0.12), tall * w.m.range(0.45, 1.0));
            let light = shade * w.m.range(0.7, 1.35);
            if coarse && i % 3 > 0 {
                continue;
            }
            let wide = if coarse { 0.045 } else { 0.022 };
            let leaf: Vec<Vec<DVec3>> = [(0.0, 0.0, 0.3), (0.55, 0.75, 1.0), (1.0, 1.0, 0.25)]
                .iter()
                .map(|&(o, u, s)| {
                    [-1.0, 1.0]
                        .map(|e| DVec3::new(e * wide * s, up * u, 0.01 + out * o))
                        .to_vec()
                })
                .collect();
            w.m.tint = LEAF * light;
            w.m.sheet(GOODS, b.yaw(turn), &leaf, 0.002);
        }
        for i in 0..4 {
            let (x, z) = (w.m.stray(0.06), w.m.stray(0.05));
            let y = tall * w.m.range(0.8, 1.15);
            let c = if w.m.chance(0.75) { first } else { second };
            let shown = w.m.chance(full);
            if !shown || coarse && i > 1 {
                continue;
            }
            let r = if coarse { 0.03 } else { 0.021 };
            w.m.tint = c;
            w.m.turned_by(
                GOODS,
                b.go(x, y, z),
                &[
                    (r * 0.2, -r * 0.5),
                    (r, 0.0),
                    (r * 0.7, r * 0.5),
                    (0.0, r * 0.35),
                ],
                6,
            );
        }
    }
    w.m.tint = DVec3::ONE;
    // Brackets under it.
    for s in [-1.0, 1.0] {
        let x = s * half.x * 0.72;
        let path = [
            DVec3::new(x, -0.14, -half.y + 0.006),
            DVec3::new(x, -0.006, -half.y + 0.006),
            DVec3::new(x, -0.006, half.y - 0.01),
        ];
        w.m.rod(METAL, a, &path, 0.006);
        w.m.rod(METAL, a, &[path[0], path[2]], 0.005);
    }
    w.fixed(a, 0.0, h / 2.0, DVec2::new(size.x, h));
    w.m.spot(
        "soil",
        Use::Put,
        a.go(0.0, h - 0.025, z),
        DVec3::new(size.x - 2.0 * t, 0.3, deep - 2.0 * t),
    );
    w.m.solid(a.go(0.0, h / 2.0, 0.0), size.x, h, size.z);
    w.up = 0.75;
}

fn shutters(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    w.painted();
    let t = (size.z * 0.7).clamp(0.018, 0.045);
    let wide = half.x - 0.003;
    let louvred =
        !matches!(make, Make::Rustic | Make::Industrial) && w.choose(&[true, true, false]);
    let mid = size.y / 2.0;
    for s in [-1.0, 1.0] {
        let hinge = DVec3::new(s * half.x, 0.0, 0.0);
        w.m.moving("leaf", false, hinge, DVec3::Y * s, PI);
        let b = a.go(s * (half.x - wide / 2.0), mid, 0.0);
        if make == Make::Rustic || make == Make::Industrial {
            // Boards on two ledges, or a sheet on two straps.
            let n = (wide / 0.13).round().max(1.0);
            for k in 0..n as usize {
                let x = wide * ((k as f64 + 0.5) / n - 0.5);
                w.m.board(
                    MAIN,
                    b.go(x, 0.0, -t * 0.2),
                    wide / n - 0.003,
                    size.y,
                    t * 0.6,
                );
            }
            for y in [-0.33, 0.33] {
                let c = b.go(0.0, size.y * y, t * 0.3);
                w.m.board(MAIN, c, wide * 0.94, 0.09, t * 0.4);
            }
        } else {
            let rail = 0.055;
            for e in [-1.0, 1.0] {
                w.m.board(
                    MAIN,
                    b.go(e * (wide - rail) / 2.0, 0.0, 0.0),
                    rail,
                    size.y,
                    t,
                );
            }
            for y in [-1.0, 0.0, 1.0] {
                let y = y * (size.y - rail) / 2.0;
                w.m.board(MAIN, b.go(0.0, y, 0.0), wide - 2.0 * rail, rail, t);
            }
            for y in [-0.25, 0.25] {
                let tall = size.y / 2.0 - 1.5 * rail;
                let c = b.go(0.0, size.y * y * (1.0 - rail / size.y), 0.0);
                if louvred {
                    let n = (tall / 0.045).floor().max(1.0);
                    let slats = |m: &mut super::maker::Maker| {
                        for k in 0..n as usize {
                            let y = tall * ((k as f64 + 0.5) / n - 0.5);
                            let d = c.go(0.0, y, 0.0).pitch(0.75);
                            m.board(MAIN, d, wide - 2.0 * rail, 0.006, t * 1.15);
                        }
                    };
                    w.m.merged(slats, |m| {
                        m.board(MAIN, c, wide - 2.0 * rail, tall, t * 0.5);
                    });
                } else {
                    w.m.board(MAIN, c, wide - 2.0 * rail, tall, t * 0.45);
                    let inner = DVec2::new(wide - 2.0 * rail - 0.07, tall - 0.07);
                    w.m.board(MAIN, c, inner.x, inner.y, t * 0.8);
                }
            }
        }
        for y in [-1.0, 1.0] {
            let y = y * (size.y / 2.0 - 0.0275);
            let c = b.go(s * wide * 0.2, y, t / 2.0 + 0.002);
            w.m.board(METAL, c, wide * 0.6, 0.03, 0.004);
        }
        w.m.solid(b, wide, size.y, t);
    }
    w.m.on = None;
    for s in [-1.0, 1.0] {
        for y in [0.0275, size.y - 0.0275] {
            let at = a.go(s * half.x, y, -half.y / 2.0);
            w.m.board(METAL, at, 0.018, 0.05, half.y);
        }
    }
    w.fixed(a, 0.0, mid, DVec2::new(size.x, size.y));
    w.up = 0.9;
    w.front = half.x;
}

/// A trough along the eaves' board, open above, with an outlet near its +x end.
fn gutter(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    w.rainware();
    let square = matches!(make, Make::Classic | Make::Modern);
    // The stub of its outlet hangs under it.
    let stub = size.y * 0.35;
    let (r, tall) = (half.y - 0.004, size.y - stub);
    let round = if w.m.detail < 0.5 { 4 } else { 8 };
    let trough = |r: f64, foot: f64| -> Vec<DVec2> {
        if square {
            let toe = -r + 1.55 * r;
            return vec![
                DVec2::new(-r, size.y),
                DVec2::new(-r, foot),
                DVec2::new(toe, foot),
                DVec2::new(r, foot + tall * 0.55),
                DVec2::new(r, size.y),
            ];
        }
        (0..=round)
            .map(|i| {
                let (s, c) = sin_cos(PI * f64::from(i) / f64::from(round));
                DVec2::new(-c * r, size.y - (size.y - foot) * s)
            })
            .collect()
    };
    let (skin, foot) = (0.005, stub);
    let ring = |out: f64| {
        let mut o = trough(r + out, foot - out);
        o.extend(trough(r - skin, foot + skin).into_iter().rev());
        o
    };
    if w.m.far() {
        w.m.cut(METAL, a, &trough(r, foot), size.x);
    } else {
        w.m.cut(METAL, a, &ring(0.0), size.x);
    }
    let ends = trough(r, foot);
    w.m.fine(|m| {
        for s in [-1.0, 1.0] {
            m.cut(METAL, a.go(s * (half.x - 0.003), 0.0, 0.0), &ends, 0.006);
        }
        // Brackets under it, and a tie across it at each.
        let n = (size.x / 0.9).round().max(1.0);
        for k in 0..n as usize {
            let b = a.go(size.x * ((k as f64 + 0.5) / n - 0.5), 0.0, 0.0);
            m.cut(METAL, b, &ring(0.004), 0.025);
            m.board(METAL, b.go(0.0, size.y - 0.004, 0.0), 0.02, 0.004, 2.0 * r);
        }
    });
    let x = half.x - (0.3_f64).min(size.x * 0.2);
    let bore = (r * 0.55).max(0.02);
    w.m.pole(
        METAL,
        a,
        DVec3::new(x, 0.0, 0.0),
        DVec3::new(x, stub + 0.012, 0.0),
        bore,
        bore,
    );
    let mount = DVec2::new(size.x, tall);
    w.fixed(a, 0.0, stub + tall / 2.0, mount);
    w.m.spot(
        "outlet",
        Use::Emit,
        a.go(x, 0.0, 0.0).pitch(FRAC_PI_2),
        DVec3::splat(2.0 * bore),
    );
    w.up = 5.2;
}

fn downpipe(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    w.rainware();
    // Its bore stands off the wall by its straps; deeper than that, its head
    // reaches out under the eaves.
    let r = (size.x * 0.36).min(half.y * 0.8);
    let z = -half.y + r + 0.025;
    let out = (half.y - r * 1.4).max(z);
    let head = size.y - 0.2;
    let bend = if out > z + 0.03 {
        (out - z).max(0.25).min(size.y * 0.3)
    } else {
        0.0
    };
    let foot = 0.12_f64.min(size.y * 0.2);
    let path = curve(
        &[
            DVec3::new(0.0, 0.04, z + r * 1.8),
            DVec3::new(0.0, foot * 0.6, z + r * 0.3),
            DVec3::new(0.0, foot * 1.4, z),
        ],
        4,
    );
    w.m.rod(METAL, a, &path, r);
    let straight = head - bend;
    w.m.pole(
        METAL,
        a,
        DVec3::new(0.0, foot * 1.3, z),
        DVec3::new(0.0, straight, z),
        r,
        r,
    );
    if bend > 0.0 {
        let path = curve(
            &[
                DVec3::new(0.0, straight - 0.01, z),
                DVec3::new(0.0, straight + bend * 0.25, z + (out - z) * 0.15),
                DVec3::new(0.0, straight + bend * 0.75, z + (out - z) * 0.85),
                DVec3::new(0.0, head + 0.01, out),
            ],
            5,
        );
        w.m.rod(METAL, a, &path, r);
    }
    // A hopper, square or round.
    let k = size.x / 2.0;
    let hopper = a.go(0.0, head, out);
    let profile = [
        (r * 1.05, 0.0),
        (k, 0.1),
        (k, 0.18),
        (k * 1.08, 0.2),
        (k * 0.9, 0.2),
        (k * 0.85, 0.12),
        (0.0, 0.12),
    ];
    if matches!(make, Make::Classic | Make::Industrial) {
        w.m.turned_by(METAL, hopper.yaw(PI / 4.0), &profile, 4);
    } else {
        w.m.turned(METAL, hopper, &profile);
    }
    let n = if w.d.count > 0 {
        f64::from(w.d.count)
    } else {
        (straight / 1.7).ceil().max(2.0)
    };
    for i in 0..n as usize {
        let y = foot * 2.0 + (straight - foot * 2.0 - 0.08) * i as f64 / (n - 1.0).max(1.0);
        w.m.band(METAL, a.go(0.0, y, z), r, 0.05, 0.007, 0.0, 0);
        w.m.board(
            METAL,
            a.go(0.0, y, (z - r - half.y) / 2.0),
            r * 2.6,
            0.035,
            (z - r + half.y).max(0.004),
        );
        w.m.spot(
            "wall",
            Use::Mount,
            a.go(0.0, y, -half.y),
            DVec3::new(r * 2.6, 0.035, 0.0),
        );
    }
    w.m.spot(
        "inlet",
        Use::Mount,
        a.go(0.0, size.y, out),
        DVec3::splat(size.x),
    );
    w.m.spot(
        "outlet",
        Use::Emit,
        a.go(0.0, 0.03, z + r * 2.0),
        DVec3::splat(2.0 * r),
    );
    w.m.solid(a.go(0.0, straight / 2.0, z), 2.0 * r, straight, 2.0 * r);
}

fn letterbox(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    match make {
        Make::Rustic => {}
        Make::Classic => w.finish(MAIN, Stuff::Brass),
        Make::Modern => w.finish(MAIN, Stuff::Steel),
        _ => {
            let c = w.dye(1.0);
            w.coloured(MAIN, Stuff::Enamel, c);
        }
    }
    if let Some(f) = w.finishes.iter().find(|f| f.slot == MAIN).copied() {
        w.coloured(TRIM, f.stuff, f.color);
    }
    let lid = 0.05_f64.min(size.y * 0.2);
    let tall = size.y - lid;
    w.m.board(
        MAIN,
        a.go(0.0, tall / 2.0, -0.006),
        size.x - 0.02,
        tall,
        size.z - 0.012,
    );
    // A lid that sheds the rain, hinged at the wall.
    w.m.moving(
        "lid",
        false,
        DVec3::new(0.0, size.y - 0.012, -half.y + 0.01),
        -DVec3::X,
        1.1,
    );
    let slope = [
        DVec2::new(-half.y, tall + 0.001),
        DVec2::new(half.y, tall + 0.001),
        DVec2::new(half.y, tall + 0.014),
        DVec2::new(-half.y, size.y),
    ];
    w.m.cut(MAIN, a, &slope, size.x);
    w.m.on = None;
    let front = half.y - 0.012;
    w.m.tint = DVec3::splat(0.05);
    let slit = a.go(0.0, tall * 0.8, front + 0.001);
    w.m.board(MAIN, slit, size.x * 0.66, 0.022, 0.003);
    w.m.tint = DVec3::ONE;
    if matches!(make, Make::Classic | Make::Country) {
        // A raised panel and a keyhole.
        let o = rounded(DVec2::new(size.x * 0.32, tall * 0.26), 0.02, 3);
        w.m.plate(
            TRIM,
            a.go(0.0, tall * 0.4, front).pitch(FRAC_PI_2),
            &o,
            0.006,
        );
    }
    let lock = a.go(0.0, tall * 0.4, front + 0.007).pitch(FRAC_PI_2);
    w.m.fine(|m| m.turned(METAL, lock, &[(0.014, 0.0), (0.012, 0.004), (0.0, 0.005)]));
    if make == Make::Rustic {
        for s in [-1.0, 1.0] {
            let c = a.go(s * size.x * 0.32, tall / 2.0, front + 0.002);
            w.m.board(METAL, c, 0.03, tall, 0.004);
        }
    }
    w.fixed(a, 0.0, size.y / 2.0, DVec2::new(size.x, size.y));
    w.m.spot(
        "slot",
        Use::Put,
        slit.go(0.0, 0.0, 0.01).yaw(PI),
        DVec3::new(size.x * 0.66, 0.022, 0.05),
    );
    w.m.solid(a.go(0.0, size.y / 2.0, 0.0), size.x, size.y, size.z);
    w.up = 1.15;
}

fn wall_lamp(w: &mut Work<'_>, a: At, size: DVec3, half: DVec2) {
    let make = w.make();
    let back = -half.y;
    let r = half.x;
    let (h, mid) = (size.y, half.y - r);
    let plate = if make == Make::Rustic { MAIN } else { METAL };
    w.finish(GLOW, Stuff::Light);
    let y = match make {
        Make::Modern => h / 2.0,
        Make::Industrial => h * 0.62,
        _ => h * 0.82,
    };
    if make != Make::Modern {
        w.m.board(
            plate,
            a.go(0.0, y, back + 0.008),
            0.075,
            0.2_f64.min(h * 0.4),
            0.016,
        );
    }
    match make {
        Make::Modern => {
            // A plain case that lights the wall above and below it.
            let deep = (size.z * 0.3).max(0.05);
            let z = back + deep / 2.0;
            w.m.board(METAL, a.go(0.0, y, z), size.x * 0.5, h * 0.8, deep);
            for s in [-1.0, 1.0] {
                let b = a.go(0.0, y + s * h * 0.4, z);
                w.m.board(GLOW, b, size.x * 0.36, 0.01, deep * 0.7);
                let p = b.point(DVec3::new(0.0, s * 0.03, 0.0));
                w.lamp(p, Some(DVec3::Y * s), super::lights::WARM, 45.0, 0.03);
            }
        }
        Make::Industrial => {
            let top = h - 0.03;
            let path = curve(
                &[
                    DVec3::new(0.0, y, back + 0.016),
                    DVec3::new(0.0, y + 0.02, back + size.z * 0.3),
                    DVec3::new(0.0, top, mid - 0.05),
                    DVec3::new(0.0, top - 0.02, mid),
                    DVec3::new(0.0, h * 0.62, mid),
                ],
                5,
            );
            w.m.rod(METAL, a, &path, 0.011);
            let b = a.go(0.0, h * 0.2, mid);
            w.shade(METAL, b, r, r * 0.25, h * 0.45);
            w.bulb(b.go(0.0, 0.0, 0.0), 0.03, 60.0);
        }
        _ => {
            // A lantern hung from an arm.
            let hook = DVec3::new(0.0, h * 0.88, mid);
            let arm = [
                DVec3::new(0.0, y - 0.02, back + 0.016),
                DVec3::new(0.0, h * 0.97, back + size.z * 0.4),
                DVec3::new(0.0, h * 0.99, mid - 0.02),
                hook,
            ];
            w.m.rod(METAL, a, &curve(&arm, 5), 0.009 * w.stout);
            let sides = w.choose(&[4, 6]);
            let flare = if make == Make::Rustic { 1.0 } else { 1.35 };
            w.lantern(
                a.go(0.0, h * 0.06, mid),
                r / 1.2,
                h * 0.8,
                sides,
                flare,
                30.0,
            );
            w.m.rod(METAL, a, &[DVec3::new(0.0, h * 0.85, mid), hook], 0.006);
        }
    }
    w.fixed(a, 0.0, y, DVec2::new(0.075, 0.2));
    w.m.solid(a.go(0.0, h / 2.0, 0.0), size.x, h, size.z);
    w.up = 1.95;
}

/// Where a piece of washing is pegged, as a share of its width.
const PEG: f64 = 0.42;

/// A line between two walls, or two hooks, at ±x, with what dries on it.
fn clothesline(w: &mut Work<'_>, a: At, size: DVec3) {
    let x = size.x / 2.0;
    let top = size.y;
    let dip = (size.x * 0.035).min(top * 0.4);
    let hung = Line {
        half: x,
        top,
        dip,
        slot: SOFT,
    };
    w.line = Some(hung);
    let line = |x: f64| hung.at(x);
    let n = if w.m.detail < 0.5 { 4 } else { 12 };
    let path: Vec<DVec3> = (0..=n)
        .map(|i| {
            let x = size.x * (f64::from(i) / f64::from(n) - 0.5);
            DVec3::new(x, line(x), 0.0)
        })
        .collect();
    w.coloured(TRIM, Stuff::Rope, DVec3::splat(1.3));
    w.m.rod(TRIM, a, &path, 0.004);
    for s in [-1.0, 1.0] {
        let b = a.go(s * x, top, 0.0).yaw(-s * FRAC_PI_2);
        w.m.board(METAL, b.go(0.0, 0.0, 0.004), 0.05, 0.09, 0.008);
        w.m.rod(METAL, b, &[DVec3::ZERO, DVec3::Z * 0.05], 0.006);
        w.m.spot("wall", Use::Mount, b, DVec3::new(0.05, 0.09, 0.0));
    }
    w.coloured(SOFT, Stuff::Cloth, DVec3::ONE);
    let full = w.d.filled.max(0.75);
    let mut at = -x + 0.3;
    let coarse = w.m.detail < 0.5;
    while at < x - 0.4 {
        let what = w.m.pick(&[0, 1, 2, 3, 4, 2]);
        let wide: f64 = [0.62, 0.42, 0.5, 1.1, 0.12][what];
        let tall = [0.68, 0.85, 0.6, 0.95, 0.26][what] * w.m.range(0.9, 1.1);
        let tall = tall.min(top - dip - 0.02);
        let c = if w.m.chance(0.45) {
            DVec3::new(0.7, 0.68, 0.63)
        } else {
            w.dye(1.3)
        };
        let (phase, gap) = (w.m.unit() * 6.0, w.m.range(0.05, 0.22));
        let shown = w.m.chance(full);
        if at + wide > x - 0.25 {
            // No room for this one: perhaps for a smaller.
            at += 0.12;
            continue;
        }
        let mid = at + wide / 2.0;
        at += wide + gap;
        if !shown {
            continue;
        }
        // Pieces of cloth by where they hang: x from and to, and how far down.
        let pieces: &[[f64; 4]] = match what {
            // A shirt with its sleeves, trousers with two legs.
            0 => &[
                [-0.27, 0.27, 0.0, 1.0],
                [-0.5, -0.27, 0.0, 0.62],
                [0.27, 0.5, 0.0, 0.62],
            ],
            1 => &[
                [-0.5, 0.5, 0.0, 0.3],
                [-0.5, -0.04, 0.3, 1.0],
                [0.04, 0.5, 0.3, 1.0],
            ],
            _ => &[[-0.5, 0.5, 0.0, 1.0]],
        };
        w.m.tint = c;
        // It hangs from two pegs: slack between them, in pleats that open
        // towards a hem no two of which are level.
        let slack = 0.05 * wide.sqrt();
        let pleats = PI * (2.0 * wide / 0.17).round().max(2.0);
        let hang = |u: f64, v: f64| {
            let q = u / PEG;
            let droop = slack
                * if q.abs() < 1.0 {
                    1.0 - q * q
                } else {
                    q.abs() - 1.0
                };
            // Sleeves hang in from the shoulder; all of it draws in below.
            let drift = if what == 0 && u.abs() > 0.27 {
                -u.signum() * 0.35 * (u.abs() - 0.27) * v
            } else {
                0.0
            };
            let waist = 1.0 - 0.09 * sin_cos(PI * v * 0.8).0;
            let (pleat, cross) = sin_cos(u * pleats + phase + 0.5 * v);
            let deep = (0.006 + 0.034 * v) * (0.6 + 0.4 * sin_cos(u * 5.0 + 2.0 * phase).0);
            let px = mid + wide * (u + drift) * waist + 0.2 * deep * cross;
            let hem = 0.01 * v * (pleat + sin_cos(u * 4.0 + phase).0);
            DVec3::new(
                px,
                line(px) - droop * (1.0 - 0.4 * v) - (tall - 1.6 * slack - 0.02) * v - hem,
                deep * pleat,
            )
        };
        for &[x0, x1, y0, y1] in pieces {
            let across = (wide * (x1 - x0) / 0.034).ceil().clamp(4.0, 28.0) as usize;
            let (rows, cols) = match () {
                () if w.m.far() => (1, 2),
                () if coarse => (2, across.div_ceil(3)),
                () => (((y1 - y0) * 8.0).ceil() as usize, across),
            };
            let grid: Vec<Vec<DVec3>> = (0..=rows)
                .map(|i| {
                    let v = y0 + (y1 - y0) * i as f64 / rows as f64;
                    let at = |j: usize| x0 + (x1 - x0) * j as f64 / cols as f64;
                    (0..=cols).map(|j| hang(at(j), v)).collect()
                })
                .collect();
            w.m.sheet(SOFT, a, &grid, 0.003);
        }
        for s in [-PEG, PEG] {
            let px = mid + wide * s;
            let peg = a.go(px, line(px), 0.0);
            w.m.fine(|m| m.board(MAIN, peg, 0.012, 0.07, 0.016));
        }
        w.m.tint = DVec3::ONE;
    }
    w.m.tint = DVec3::ONE;
    w.m.solid(a.go(0.0, top - 0.02, 0.0), size.x, 0.04, 0.04);
    w.up = 3.4;
}
