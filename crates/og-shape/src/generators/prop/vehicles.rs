//! Road vehicles: a pressed body drawn over stations along its length, its
//! windows, lamps and seams part of one skin, on four wheels. A street has
//! many of them, so all of a body but its glass is one slot, its paint, trim
//! and lamps in the vertex colours, and its wheels are one wheel four times.

use super::maker::{Grid, Maker, at};
use super::stuff::{GLASS, MAIN, Stuff, WHEEL};
use super::{Kind, Make, Use, Wheels, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, sin_cos};

/// Columns of a half section: from the sill up over the shoulder to the
/// middle of the bonnet or the roof.
const COLUMNS: usize = 10;
/// The column over which a side window lies, and the first of a windscreen.
const PANE: usize = 5;
const SCREEN: usize = 7;

const DARK: DVec3 = DVec3::new(0.018, 0.018, 0.019);
const CHROME: DVec3 = DVec3::new(0.62, 0.63, 0.64);
const LENS: DVec3 = DVec3::new(0.78, 0.8, 0.8);
const RED: DVec3 = DVec3::new(0.42, 0.012, 0.01);
const PLATE: DVec3 = DVec3::new(0.6, 0.6, 0.57);
const AMBER: DVec3 = DVec3::new(0.62, 0.2, 0.015);

/// The lines of a body, heights over the road and places along +z.
struct Lines {
    half: DVec2,
    /// Its shell's ends.
    back: f64,
    front: f64,
    roof: f64,
    sill: f64,
    /// The bonnet at the nose and at the windscreen.
    nose: f64,
    cowl: f64,
    /// The windscreen's foot and head.
    screen: [f64; 2],
    /// The rear window's head and foot, and the boot at it and at the tail;
    /// none where the body ends upright.
    notch: Option<([f64; 2], [f64; 2])>,
    /// The roof's width over the body's.
    lean: f64,
    /// The radius its corners turn on, seen from above.
    corner: f64,
    axles: [f64; 2],
    wheel: f64,
}

/// A quarter circle's fall `d` in from an edge rounded by `r`.
fn fall(d: f64, r: f64) -> f64 {
    let k = 1.0 - (d / r).clamp(0.0, 1.0);
    r * (1.0 - (1.0 - k * k).sqrt())
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

impl Lines {
    /// How far the cabin stands at `z`, 0 on the bonnet to 1 under the roof.
    fn cabin(&self, z: f64) -> f64 {
        let ahead = (self.screen[0] - z) / (self.screen[0] - self.screen[1]);
        let behind = self
            .notch
            .map_or(1.0, |([head, foot], _)| (z - foot) / (head - foot));
        ahead.min(behind).clamp(0.0, 1.0)
    }

    fn top(&self, z: f64) -> f64 {
        let deck = if z > self.screen[1] {
            let t = ((z - self.screen[0]) / (self.front - self.screen[0])).clamp(0.0, 1.0);
            self.cowl + (self.nose - self.cowl) * t * t
        } else if let Some(([_, foot], [boot, tail])) = self.notch {
            lerp(boot, tail, (foot - z) / (foot - self.back))
        } else {
            self.roof
        };
        let c = self.cabin(z);
        let mid = (self.screen[1] + self.back) / 2.0;
        let crown = 0.012 * (z - mid) * (z - mid);
        let ends = fall(self.front - z, 0.13)
            + fall(z - self.back, if self.notch.is_some() { 0.1 } else { 0.07 });
        deck + (self.roof - crown - deck) * c - ends
    }

    /// Half the body's width at `z`.
    fn wide(&self, z: f64) -> f64 {
        let u = 2.0 * (z - (self.front + self.back) / 2.0) / (self.front - self.back);
        let end = (self.front - z).min(z - self.back);
        self.half.x * (1.0 - 0.045 * u * u * u * u) - fall(end, self.corner)
    }

    fn arch(&self) -> f64 {
        self.wheel + 0.055
    }

    /// The half section at `z`: x out and y up.
    fn section(&self, z: f64) -> [DVec2; COLUMNS] {
        let (w, top, c) = (self.wide(z), self.top(z), self.cabin(z));
        let end = (self.front - z).min(z - self.back);
        let mut low = self.sill + fall(end, 0.09);
        let mut flare = 0.0;
        for a in self.axles {
            let d = (z - a).abs();
            if d < self.arch() {
                low = low.max(self.wheel + (self.arch() * self.arch() - d * d).sqrt());
            }
            flare = f64::max(flare, 1.0 - (d / (self.arch() * 1.25)).min(1.0));
        }
        let flare = 0.014 * flare.min(0.4) / 0.4;
        // The shoulder runs on under the windows, between bonnet and boot.
        let belt = if c > 0.0 {
            match self.notch {
                Some(([_, foot], [boot, _])) => {
                    lerp(boot, self.cowl, (z - foot) / (self.screen[0] - foot))
                }
                None => lerp(
                    self.cowl + 0.04,
                    self.cowl,
                    (z - self.back) / (self.screen[0] - self.back),
                ),
            }
        } else {
            top
        } - 0.055;
        let belt = belt.min(top - 0.03);
        let p = DVec2::new;
        let side = [
            p(w - 0.045 + flare, low),
            p(w - 0.012 + flare, low + 0.075_f64.min((belt - low) * 0.3)),
            p(w + flare, low + 0.42 * (belt - low)),
            p(w - 0.006 + flare * 0.5, belt - 0.24 * (belt - low)),
            p(w - 0.035, belt),
        ];
        let roof = w * self.lean;
        let shoulder = w - 0.035;
        let over = [
            (0.975, 0.3),
            (0.91, 0.62),
            (0.82, 0.8),
            (0.45, 0.95),
            (0.0, 1.0),
        ];
        let cab = [
            p(shoulder - 0.028, belt + 0.02),
            p(roof + 0.035, top - 0.105),
            p(roof - 0.012, top - 0.042),
            p(roof * 0.62, top - 0.01),
            p(0.0, top),
        ];
        std::array::from_fn(|j| {
            if j < PANE {
                return side[j];
            }
            let (x, y) = over[j - PANE];
            let deck = p(shoulder * x, belt + (top - belt) * y);
            // The pillars lean in as they rise.
            deck.lerp(cab[j - PANE], if c > 0.0 && c < 1.0 { c.sqrt() } else { c })
        })
    }

    /// How far out the body is at `z`, `y` over the road.
    fn out(&self, z: f64, y: f64) -> f64 {
        let s = self.section(z);
        if y <= s[0].y {
            return s[0].x;
        }
        s.windows(2).find(|w| y <= w[1].y).map_or(0.0, |w| {
            let t = (y - w[0].y) / (w[1].y - w[0].y).max(1e-6);
            w[0].x + (w[1].x - w[0].x) * t
        })
    }

    /// The outline seen from above at height `y`, from the middle of one end
    /// round its +x corner.
    fn outline(&self, y: f64, front: bool) -> Vec<DVec2> {
        let end = if front { self.front } else { self.back };
        let inward = if front { -1.0 } else { 1.0 };
        let steps = [0.0, 0.015, 0.05, 0.1, 0.17, 0.26, 0.4, 0.6];
        std::iter::once(DVec2::new(0.0, end))
            .chain(steps.iter().map(|d| {
                let z = end + inward * d;
                DVec2::new(self.out(z, y), z)
            }))
            .collect()
    }
}

/// The point `s` along a polyline, and which way it runs there.
fn along(line: &[DVec2], s: f64) -> (DVec2, DVec2) {
    let mut left = s;
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let l = d.length();
        if left <= l && l > 1e-9 {
            return (w[0] + d * (left / l), d / l);
        }
        left -= l;
    }
    let d = line[line.len() - 1] - line[line.len() - 2];
    (line[line.len() - 1], d / d.length().max(1e-9))
}

impl Work<'_> {
    /// Something set into both sides of an end of the body, following it from
    /// `from` to `to` metres round from the middle, between two heights.
    fn inlay(
        &mut self,
        b: &Lines,
        front: bool,
        [from, to]: [f64; 2],
        [low, high]: [f64; 2],
        tint: DVec3,
    ) {
        self.set(b, front, [from, to], [low, high], 0.007, tint);
    }

    /// As [`Work::inlay`], `proud` of the body.
    fn set(
        &mut self,
        b: &Lines,
        front: bool,
        [from, to]: [f64; 2],
        [low, high]: [f64; 2],
        proud: f64,
        tint: DVec3,
    ) {
        let (n, tall) = if self.m.detail < 0.5 { (4, 1) } else { (9, 4) };
        for side in [1.0, -1.0] {
            let rows: Vec<Vec<DVec3>> = (0..=tall)
                .map(|i| {
                    let y = lerp(low, high, f64::from(i) / f64::from(tall));
                    let line = b.outline(y, front);
                    let mut row: Vec<DVec3> = (0..n)
                        .map(|k| {
                            let (p, d) = along(&line, lerp(from, to, k as f64 / (n - 1) as f64));
                            let out = if front {
                                DVec2::new(-d.y, d.x)
                            } else {
                                DVec2::new(d.y, -d.x)
                            };
                            let p = p + out * proud;
                            DVec3::new(p.x * side, y, p.y)
                        })
                        .collect();
                    if front != (side > 0.0) {
                        row.reverse();
                    }
                    row
                })
                .collect();
            self.m.grids(
                at(0.0, 0.0, 0.0),
                &[Grid {
                    points: &rows,
                    face: &|_, _| (MAIN, tint),
                }],
            );
        }
    }

    fn lamps(&mut self, b: &Lines, front: bool, x: f64, y: f64) {
        for s in [1.0, -1.0] {
            let z = if front {
                b.front - 0.02
            } else {
                0.02 - self.size.z / 2.0
            };
            self.m.lamps.push(super::Lamp {
                position: DVec3::new(s * x, y, z),
                aim: Some(DVec3::new(
                    0.0,
                    if front { -0.06 } else { 0.0 },
                    if front { 1.0 } else { -1.0 },
                )),
                color: if front {
                    DVec3::new(1.0, 0.9, 0.75)
                } else {
                    DVec3::new(1.0, 0.04, 0.02)
                },
                candela: if front { 9000.0 } else { 12.0 },
                radius: 0.07,
            });
        }
    }

    /// A wheel at each corner, in the order og.physics.vehicleWheels has them:
    /// one, the same from either side, and where the others stand. They stand
    /// evenly about the middle, as og.Vehicle has its own.
    fn four_wheels(&mut self, axles: [f64; 2], r: f64, half: f64, wide: f64) {
        self.coloured(WHEEL, Stuff::Plastic, DVec3::ONE);
        let first = self.m.moves.len();
        let x = half - wide / 2.0 - 0.012;
        let make = self.make();
        let spokes = self.choose(&[5, 7, 6]);
        let names = ["front-left", "front-right", "rear-left", "rear-right"];
        for (k, name) in names.into_iter().enumerate() {
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            let hub = DVec3::new(s * x, r, axles[k / 2]);
            self.m
                .moving(&format!("wheel-{name}"), false, hub, DVec3::X, TAU);
            if k > 0 {
                self.m.moves[first + k].like = Some(first);
                continue;
            }
            let h = wide / 2.0;
            let rim = r * 0.64;
            // Up to its outer face; the dark of the tyre closes it behind the rim.
            let side = [
                (r, h * 0.72),
                (r * 0.93, h),
                (rim, h * 0.9),
                (rim * 0.94, h * 0.5),
            ];
            let tyre: Vec<(f64, f64)> = (side.iter().rev().map(|&(r, y)| (r, -y)))
                .chain(side)
                .collect();
            let axis = at(hub.x, hub.y, hub.z);
            self.m.tint = DVec3::splat(0.022);
            self.m.turned(WHEEL, axis.roll(-FRAC_PI_2), &tyre);
            self.m.tint = match make {
                Make::Industrial | Make::Rustic => DVec3::splat(0.09),
                Make::Classic => DVec3::new(0.5, 0.5, 0.49),
                _ => DVec3::splat(0.36),
            };
            for a in [axis.roll(-FRAC_PI_2), axis.roll(FRAC_PI_2)] {
                if !matches!(make, Make::Modern | Make::Country) {
                    let pressed = [
                        (rim, h * 0.88),
                        (rim * 0.92, h * 0.86),
                        (rim * 0.8, h * 0.52),
                        (rim * 0.5, h * 0.66),
                        (rim * 0.42, h * 0.84),
                        (0.0, h * 0.92),
                    ];
                    self.m.turned(WHEEL, a, &pressed);
                    continue;
                }
                let lip = [
                    (rim, h * 0.88),
                    (rim * 0.93, h * 0.92),
                    (rim * 0.9, h * 0.52),
                ];
                self.m.lathe(WHEEL, a, &lip, self.m.round(r), [false; 2]);
                let spread = |m: &mut Maker| {
                    for i in 0..spokes {
                        m.beam(
                            WHEEL,
                            a.yaw(TAU * f64::from(i) / f64::from(spokes)),
                            DVec3::new(0.0, h * 0.68, r * 0.08),
                            DVec3::new(0.0, h * 0.8, rim * 0.95),
                            DVec2::new(r * 0.17, h * 0.2),
                            DVec2::new(r * 0.12, h * 0.16),
                        );
                    }
                };
                // From afar the light and the dark between them as one.
                self.m.merged(spread, |m| {
                    m.tint *= 0.55;
                    m.lathe(
                        WHEEL,
                        a,
                        &[(rim * 0.92, h * 0.7), (0.0, h * 0.7)],
                        8,
                        [false; 2],
                    );
                    m.tint /= 0.55;
                });
                let hub = [(r * 0.16, h * 0.5), (r * 0.15, h * 0.8), (0.0, h * 0.84)];
                self.m.turned(WHEEL, a, &hub);
            }
            self.m.tint = DVec3::ONE;
        }
        self.m.on = None;
        self.wheels = Some(Wheels {
            base: axles[0] - axles[1],
            track: 2.0 * x,
            radius: r,
        });
    }

    fn seat(&mut self, x: f64, floor: f64, z: f64, wide: f64, back: f64) {
        let a = at(x, floor, z);
        self.m.tint = DVec3::splat(0.05);
        self.m.fine(|m| {
            m.board(MAIN, a.go(0.0, 0.16, 0.0), wide, 0.2, 0.46);
            m.board(
                MAIN,
                a.go(0.0, 0.22 + back / 2.0, -0.27).pitch(-0.2),
                wide,
                back,
                0.11,
            );
        });
        self.m.tint = DVec3::ONE;
        self.m.spot(
            "seat",
            Use::Sit,
            a.go(0.0, 0.26, 0.0),
            DVec3::new(wide, 0.95, 0.5),
        );
    }
}

pub(super) fn vehicle(w: &mut Work<'_>) {
    let size = w.size;
    let make = w.make();
    let (kind, l) = (w.d.kind, size.z);
    let old = matches!(make, Make::Classic | Make::Rustic);
    // The colour is the vertices', so that trim and lamps share its material.
    w.finish(MAIN, Stuff::Coachwork);
    let last = w.finishes.last_mut().expect("just added");
    let paint = std::mem::replace(&mut last.color, DVec3::ONE);
    w.finish(GLASS, Stuff::Tinted);
    let k = w.about(1.0, 0.035);
    let r = match kind {
        Kind::Truck => 0.17 * size.y,
        Kind::Van => 0.172 * size.y,
        _ => 0.215 * size.y,
    };
    // Bumpers stand out of the shell, within its length.
    let shell = l / 2.0 - if old { 0.1 } else { 0.01 };
    let (front, back) = (shell, -shell);
    let h = size.y;
    let corner = match make {
        Make::Country => 0.13,
        Make::Industrial => 0.1,
        Make::Modern => 0.25,
        _ => 0.27,
    };
    let base = Lines {
        half: DVec2::new(size.x / 2.0, l / 2.0),
        back,
        front,
        roof: h,
        sill: 0.62 * r,
        nose: 0.0,
        cowl: 0.0,
        screen: [0.0; 2],
        notch: None,
        lean: if old { 0.72 } else { 0.76 },
        corner,
        axles: [0.31 * l, -0.31 * l],
        wheel: r,
    };
    let rake = match make {
        Make::Modern => 0.035,
        Make::Industrial => -0.03,
        _ => 0.0,
    };
    let b = match kind {
        Kind::Sedan => Lines {
            nose: h * k * if old { 0.58 } else { 0.5 },
            cowl: h * 0.655,
            screen: [l * (0.2 + rake * 0.6), l * (0.055 - rake)],
            notch: Some((
                [-l * (0.185 + rake), -l * (0.315 + rake)],
                [h * 0.69, h * if old { 0.6 } else { 0.66 }],
            )),
            ..base
        },
        Kind::Hatchback => Lines {
            nose: h * k * if old { 0.56 } else { 0.5 },
            cowl: h * 0.64,
            screen: [l * (0.225 + rake * 0.6), l * (0.06 - rake)],
            notch: Some((
                [-l * (0.36 - rake), -l * (0.465 - rake * 0.3)],
                [h * 0.65, h * 0.63],
            )),
            ..base
        },
        Kind::Van => Lines {
            nose: h * k * 0.48,
            cowl: h * 0.56,
            screen: [l * (0.37 + rake * 0.5), l * (0.245 - rake)],
            lean: 0.86,
            axles: [0.32 * l, -0.32 * l],
            ..base
        },
        _ => Lines {
            nose: h * k * 0.47,
            cowl: h * 0.52,
            back: front - 0.31 * l,
            screen: [front - 0.075 * l, front - 0.125 * l],
            lean: 0.84,
            corner: corner.min(0.16),
            axles: [0.31 * l, -0.31 * l],
            ..base
        },
    };
    body(w, &b, paint);
    w.four_wheels(b.axles, r, b.half.x, r * if old { 0.52 } else { 0.62 });
    if kind == Kind::Truck {
        load(w, &b, paint);
    }
    // It collides as what is below its windows and what is over them.
    let deck = b.cowl;
    let mid = (b.front + b.back) / 2.0;
    let low = b.sill;
    w.m.solid(
        at(0.0, (low + deck) / 2.0, mid),
        size.x,
        deck - low,
        b.front - b.back,
    );
    let tail = b
        .notch
        .map_or(b.back, |([head, foot], _)| (head + foot) / 2.0);
    let head = (b.screen[0] + b.screen[1]) / 2.0;
    w.m.solid(
        at(0.0, (deck + h) / 2.0, (head + tail) / 2.0),
        size.x * b.lean,
        h - deck,
        head - tail,
    );
    w.front = 1.0;
}

/// The shell with everything that is part of it.
fn body(w: &mut Work<'_>, b: &Lines, paint: DVec3) {
    let make = w.make();
    let kind = w.d.kind;
    let old = matches!(make, Make::Classic | Make::Rustic);
    let coarse = w.m.detail < 0.5;
    let far = w.m.detail < 0.2;
    let l = b.front - b.back;
    let glazed = kind != Kind::Van || w.choose(&[false, true]);
    let vinyl =
        matches!(make, Make::Industrial) || make == Make::Country && w.choose(&[true, false]);
    let two = !matches!(kind, Kind::Van | Kind::Truck)
        && (kind == Kind::Sedan || w.choose(&[true, false]));
    // Doors: from behind the front wheel to a pillar, and on to the next.
    let ahead = (b.axles[0] - b.arch() - 0.06).max(b.back + 0.12);
    let ahead = if matches!(kind, Kind::Van | Kind::Truck) {
        b.screen[0] - 0.1
    } else {
        ahead
    };
    let behind = match kind {
        Kind::Truck => b.back + 0.14,
        Kind::Van => ahead - 1.05,
        _ => {
            b.axles[1]
                + if two {
                    b.arch() * 0.55
                } else {
                    b.arch() + 0.25
                }
        }
    };
    let pillar = if two {
        (ahead + behind) / 2.0 - 0.02 * l
    } else {
        behind
    };
    let mut seams = vec![ahead, pillar];
    if two {
        seams.push(behind);
    }
    let slide = kind == Kind::Van;
    if slide {
        seams.push(pillar - 1.1);
    }
    let notch = b.notch.map(|n| n.0);
    let rear = notch.map_or(b.back + 0.16, |n| n[0] - 0.02);
    // Panes along the side, from the front on, a pillar between them.
    let mut panes = vec![[
        pillar + 0.05,
        b.screen[0] - 0.4 * (b.screen[0] - b.screen[1]),
    ]];
    if kind != Kind::Truck && glazed {
        if two || kind == Kind::Van {
            let split = if kind == Kind::Van {
                pillar - 1.1
            } else {
                rear + 0.02
            };
            panes.push([split + 0.05, pillar - 0.05]);
            if kind == Kind::Van {
                panes.push([rear, split - 0.05]);
            } else if let Some(n) = notch {
                panes.push([n[0] - 0.45 * (n[0] - n[1]), split - 0.03]);
            }
        } else {
            panes.push([
                notch.map_or(rear, |n| n[0] - 0.4 * (n[0] - n[1])),
                pillar - 0.05,
            ]);
        }
    }
    // Stations: where a line of the body turns, and either side of a seam.
    const SEAM: f64 = 0.004;
    let mut z: Vec<f64> = Vec::new();
    let ends: &[f64] = if far {
        &[0.0, 0.12]
    } else if coarse {
        &[0.0, 0.05, 0.22]
    } else {
        &[0.0, 0.012, 0.045, 0.1, 0.17, 0.27]
    };
    z.extend(ends.iter().flat_map(|d| [b.front - d, b.back + d]));
    z.extend([b.screen[0], b.screen[1], (b.screen[0] + b.front) / 2.0]);
    if !far {
        z.push((b.screen[0] + b.screen[1]) / 2.0);
        z.extend([b.screen[1] - 0.12, (b.screen[1] + rear) / 2.0]);
    }
    if let Some(n) = notch {
        z.extend(n);
        if !far {
            z.extend([(n[0] + n[1]) / 2.0, n[0] + 0.12, (n[1] + b.back) / 2.0]);
        }
    }
    let round: &[f64] = if coarse {
        &[1.003, 0.997, 0.6]
    } else {
        &[1.003, 0.997, 0.92, 0.72, 0.4]
    };
    for a in b.axles.into_iter().filter(|a| *a > b.back + b.arch()) {
        z.push(a);
        z.extend(
            round
                .iter()
                .flat_map(|k| [a + k * b.arch(), a - k * b.arch()]),
        );
    }
    z.extend(panes.iter().flatten());
    if !coarse {
        z.extend(seams.iter().flat_map(|s| [s - SEAM, s + SEAM]));
    }
    z.retain(|z| (b.back..=b.front).contains(z));
    og_core::sort::sort_by(&mut z, |a, b| a.total_cmp(b));
    z.dedup_by(|a, b| (*a - *b).abs() < 0.0015);
    // Columns a coarse level does without.
    let keep: &[usize] = if far {
        &[0, 2, 4, 5, 6, 7, 9]
    } else {
        &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
    };
    let halves: Vec<[DVec2; COLUMNS]> = z.iter().map(|z| b.section(*z)).collect();
    let columns: Vec<(usize, f64)> = keep
        .iter()
        .map(|&j| (j, 1.0))
        .chain(keep.iter().rev().skip(1).map(|&j| (j, -1.0)))
        .collect();
    let points: Vec<Vec<DVec3>> = halves
        .iter()
        .zip(&z)
        .map(|(h, z)| {
            columns
                .iter()
                .map(|&(j, s)| DVec3::new(s * h[j].x, h[j].y, *z))
                .collect()
        })
        .collect();
    let trim = if vinyl { DARK } else { paint };
    let shade = |i: usize, k: usize| {
        let mid = (z[i] + z[i + 1]) / 2.0;
        let j = columns[k].0.min(columns[k + 1].0);
        let hit = |r: &[f64; 2]| (r[0].min(r[1])..r[0].max(r[1])).contains(&mid);
        if j == PANE && panes.iter().any(hit) {
            return (GLASS, DVec3::ONE);
        }
        if j >= SCREEN && (hit(&b.screen) || notch.is_some_and(|n| hit(&n))) {
            return (GLASS, DVec3::ONE);
        }
        if !coarse
            && (1..PANE).contains(&j)
            && z[i + 1] - z[i] < 2.5 * SEAM
            && seams.iter().any(|s| (s - mid).abs() < SEAM)
        {
            return (MAIN, DARK);
        }
        (MAIN, if j == 0 { trim } else { paint })
    };
    let cap = |i: usize, front: bool| -> Vec<Vec<DVec3>> {
        keep.iter()
            .map(|&j| {
                let p = halves[i][j];
                let row = [1.0, 0.5, 0.0, -0.5, -1.0].map(|s| DVec3::new(s * p.x, p.y, z[i]));
                if front {
                    row.into_iter().rev().collect()
                } else {
                    row.to_vec()
                }
            })
            .collect()
    };
    let plain = |i: usize, _: usize| (MAIN, if i == 0 { trim } else { paint });
    let (tail, nose) = (cap(0, false), cap(z.len() - 1, true));
    w.m.grids(
        at(0.0, 0.0, 0.0),
        &[
            Grid {
                points: &points,
                face: &shade,
            },
            Grid {
                points: &tail,
                face: &plain,
            },
            Grid {
                points: &nose,
                face: &plain,
            },
        ],
    );
    inside(w, b);

    // What an end wears, by its age.
    let wide = b.half.x;
    let (low, high) = (b.sill + 0.09, b.nose - 0.13);
    let span = high - low;
    let lamp = [low + span * 0.56, high];
    let grille = w.m.range(0.32, 0.5) * wide;
    let mouth = w.choose(&[0, 1, 2]);
    // A truck's tail is its bed's.
    let tail = kind != Kind::Truck;
    if old {
        let (y, r) = (low + span * 0.68, 0.082);
        w.inlay(
            b,
            true,
            [0.0, wide * 0.5],
            [low + span * 0.38, high - 0.01],
            DARK,
        );
        w.m.tint = CHROME;
        for i in 0..5 {
            let y = low + span * (0.44 + 0.12 * f64::from(i));
            w.m.fine(|m| m.board(MAIN, at(0.0, y, b.front + 0.008), wide * 0.98, 0.012, 0.016));
        }
        for s in [1.0, -1.0] {
            let a = at(s * wide * 0.64, y, b.front - 0.045).pitch(FRAC_PI_2);
            w.m.tint = CHROME;
            w.m.turned(MAIN, a, &[(r * 1.18, 0.0), (r * 1.18, 0.05), (r, 0.062)]);
            w.m.tint = LENS;
            w.m.turned(MAIN, a, &[(r, 0.056), (r * 0.7, 0.078), (0.0, 0.088)]);
        }
        w.lamps(b, true, wide * 0.64, y);
        for (front, z) in [(true, b.front + 0.055), (false, b.back - 0.055)] {
            if !front && !tail {
                continue;
            }
            let y = b.sill + 0.1;
            w.m.tint = CHROME;
            let turn = if front { -0.16 } else { 0.16 };
            let path = [
                DVec3::new(-wide * 0.97, y, z + turn),
                DVec3::new(-wide * 0.86, y, z),
                DVec3::new(wide * 0.86, y, z),
                DVec3::new(wide * 0.97, y, z + turn),
            ];
            w.m.rod(MAIN, at(0.0, 0.0, 0.0), &path, 0.048);
        }
        let y = if b.notch.is_some() {
            b.top(b.back + 0.1) - 0.24
        } else {
            b.cowl - 0.12
        };
        for s in [1.0, -1.0].into_iter().filter(|_| tail) {
            let a = at(s * wide * 0.7, y, b.back + 0.035).pitch(-FRAC_PI_2);
            w.m.tint = RED;
            w.m.turned(MAIN, a, &[(0.06, 0.0), (0.056, 0.055), (0.0, 0.075)]);
        }
        if tail {
            w.lamps(b, false, wide * 0.7, y);
        }
    } else {
        let slim = make == Make::Modern;
        let lamp = if slim {
            [lamp[1] - span * 0.26, lamp[1]]
        } else {
            lamp
        };
        let reach = wide * if slim { 1.22 } else { 1.0 };
        let inner = grille + 0.02;
        let rim = [lamp[0] - 0.014, lamp[1] + 0.008];
        w.inlay(b, true, [inner - 0.014, reach + 0.014], rim, DARK);
        w.set(b, true, [inner, reach.min(wide * 0.94)], lamp, 0.013, LENS);
        if slim {
            w.set(b, true, [wide * 0.94, reach], lamp, 0.013, LENS * 0.8);
        } else {
            w.set(b, true, [reach, reach + 0.12], lamp, 0.013, AMBER);
        }
        match mouth {
            0 => w.inlay(b, true, [0.0, grille], [lamp[0], lamp[1] - 0.01], DARK),
            1 => w.inlay(
                b,
                true,
                [0.0, grille],
                [lamp[0] - span * 0.1, lamp[1] - 0.03],
                DARK,
            ),
            _ => w.inlay(
                b,
                true,
                [0.0, grille],
                [lamp[1] - 0.05, lamp[1] - 0.02],
                DARK,
            ),
        }
        w.inlay(
            b,
            true,
            [0.0, wide * 0.72],
            [low - 0.02, low + span * 0.2],
            DARK,
        );
        if vinyl {
            for front in [true, false] {
                w.inlay(
                    b,
                    front,
                    [0.0, wide * 1.3],
                    [low + span * 0.24, low + span * 0.4],
                    DARK,
                );
            }
        }
        // Behind: high and upright on a van, else in the corners of the boot.
        let (y, tall) = if b.notch.is_some() {
            (b.top(b.back) - 0.015, if slim { 0.11 } else { 0.17 })
        } else {
            (b.cowl + 0.02, 0.34)
        };
        let from = if b.notch.is_some() {
            wide * 0.55
        } else {
            wide * 0.84
        };
        w.lamps(b, true, wide * 0.72, (lamp[0] + lamp[1]) / 2.0);
        if tail {
            w.inlay(b, false, [from, wide * 1.12], [y - tall, y], RED);
            let clear = [y - tall, y - tall * 0.62];
            w.set(
                b,
                false,
                [from, from + wide * 0.13],
                clear,
                0.01,
                LENS * 0.7,
            );
            w.lamps(b, false, wide * 0.8, y - tall / 2.0);
        }
        if b.notch.is_none() && kind == Kind::Van {
            // Two rear doors, their panes and the seam between them.
            w.inlay(b, false, [0.0, 0.006], [b.sill + 0.12, b.roof - 0.1], DARK);
            w.inlay(
                b,
                false,
                [0.09, wide * 0.68],
                [b.cowl + 0.12, b.roof - 0.2],
                DVec3::splat(0.012),
            );
        } else if kind == Kind::Truck {
            w.inlay(
                b,
                false,
                [0.0, wide * 0.6],
                [b.cowl + 0.12, b.roof - 0.25],
                DVec3::splat(0.012),
            );
        }
    }
    for front in [true, false] {
        let y = if front {
            b.sill + 0.13
        } else if old {
            b.sill + 0.24
        } else {
            b.sill + 0.25
        };
        if front || tail {
            w.set(b, front, [0.0, 0.25], [y, y + 0.11], 0.014, PLATE);
        }
    }
    // Handles, mirrors, a pipe.
    let y = b.cowl - 0.14;
    let handle = if old {
        CHROME
    } else if make == Make::Modern {
        paint
    } else {
        DARK
    };
    let mut grips = vec![pillar + 0.13];
    if two {
        grips.push(behind + 0.13);
    }
    if slide {
        grips.push(pillar - 0.13);
    }
    for s in [1.0, -1.0] {
        for &z in &grips {
            let x = b.out(z, y) + 0.012;
            w.m.tint = handle;
            w.m.fine(|m| m.board(MAIN, at(s * x, y, z), 0.022, 0.026, 0.15));
            w.m.spot(
                "handle",
                Use::Hold,
                at(s * (x + 0.03), y, z).yaw(-s * FRAC_PI_2),
                DVec3::splat(0.1),
            );
        }
        let z = b.screen[0] - 0.62 * (b.screen[0] - b.screen[1]);
        let y = b.cowl + 0.09;
        let x = b.out(z, y);
        w.m.tint = if vinyl || old { DARK } else { paint };
        let tall = if matches!(kind, Kind::Van | Kind::Truck) {
            0.24
        } else {
            0.13
        };
        w.m.cushion(
            MAIN,
            at(s * (x + 0.13), y + tall * 0.2, z),
            0.19,
            tall,
            0.09,
            0.3,
        );
        w.m.fine(|m| m.board(MAIN, at(s * (x + 0.03), y, z), 0.1, 0.03, 0.04));
        // Where one stands to get in.
        for (i, &z) in grips.iter().enumerate() {
            let name = if i == 0 { "door" } else { "rear-door" };
            w.m.spot(
                name,
                Use::Stand,
                at(s * (b.half.x + 0.4), 0.0, z).yaw(-s * FRAC_PI_2),
                DVec3::new(0.6, 1.8, 0.6),
            );
        }
    }
    w.m.tint = DVec3::splat(0.1);
    let pipe = at(-wide * 0.55, b.sill + 0.02, b.back);
    w.m.fine(|m| {
        m.pole(
            MAIN,
            pipe,
            DVec3::new(0.0, 0.0, 0.3),
            DVec3::new(0.0, 0.0, -0.035),
            0.028,
            0.028,
        )
    });
    w.m.tint = DVec3::ONE;
    w.m.spot(
        "exhaust",
        Use::Emit,
        pipe.go(0.0, 0.0, -0.04).yaw(PI),
        DVec3::splat(0.06),
    );
    if b.notch.is_some() {
        w.m.spot(
            "boot",
            Use::Stand,
            at(0.0, 0.0, b.back - 0.45),
            DVec3::new(1.0, 1.8, 0.6),
        );
        w.m.spot(
            "boot",
            Use::Put,
            at(0.0, b.sill + 0.15, b.back + 0.55),
            DVec3::new(b.half.x * 1.3, 0.4, 0.7),
        );
    }
    let rack = kind != Kind::Truck && w.d.variation > 0.0 && w.m.chance(0.22);
    if rack {
        w.m.tint = DARK;
        let (za, zb) = (b.screen[1] - 0.12, rear + 0.1);
        for s in [1.0, -1.0] {
            let x = b.half.x * b.lean - 0.09;
            let (ya, yb) = (b.top(za), b.top(zb));
            w.m.rod(
                MAIN,
                at(s * x, 0.0, 0.0),
                &[
                    DVec3::new(0.0, ya - 0.03, za),
                    DVec3::new(0.0, ya + 0.045, za - 0.08),
                    DVec3::new(0.0, yb + 0.045, zb + 0.08),
                    DVec3::new(0.0, yb - 0.03, zb),
                ],
                0.014,
            );
        }
        w.m.tint = DVec3::ONE;
        w.m.spot(
            "roof",
            Use::Put,
            at(0.0, b.roof + 0.05, (za + zb) / 2.0),
            DVec3::new(b.half.x * 1.2, 0.5, za - zb),
        );
    }
}

/// Floor, wheel houses, seats, a dash and a wheel: what its windows show.
fn inside(w: &mut Work<'_>, b: &Lines) {
    let kind = w.d.kind;
    w.m.tint = DARK;
    let floor = b.sill + 0.05;
    let l = b.front - b.back;
    let mid = (b.front + b.back) / 2.0;
    let tread = b.wheel * 0.75;
    w.m.board(
        MAIN,
        at(0.0, floor, mid),
        2.0 * (b.half.x - tread),
        0.03,
        l - 0.2,
    );
    let ra = b.arch();
    for a in b.axles.into_iter().filter(|a| *a > b.back + ra) {
        for s in [1.0, -1.0] {
            let n = if w.m.detail < 0.5 { 4 } else { 8 };
            let (out, inn) = (b.section(a)[0].x, b.half.x - tread);
            let rows: Vec<Vec<DVec3>> = (0..=n)
                .map(|i| {
                    let (y, z) = sin_cos(PI * i as f64 / n as f64);
                    // Over the tyre, and down its inner side to the hub.
                    let hub = DVec3::new(s * inn, b.wheel, a);
                    vec![
                        DVec3::new(s * out, b.wheel + y * ra, a + z * ra),
                        DVec3::new(s * inn, b.wheel + y * ra, a + z * ra),
                        hub,
                    ]
                })
                .collect();
            w.m.sheet(MAIN, at(0.0, 0.0, 0.0), &rows, 0.008);
        }
    }
    // Ahead of, between and behind the wheels the underside meets the shell all
    // round: through a gap the sun would shine in at a window and out below.
    let rear = b.axles[1] - ra;
    let mut spans = vec![(b.axles[0] + ra, b.front)];
    if rear > b.back {
        spans.extend([(b.axles[1] + ra, b.axles[0] - ra), (b.back, rear)]);
    } else {
        spans.push((b.back, b.axles[0] - ra));
    }
    for (from, to) in spans {
        let round = [0.0, 0.03, 0.1, 0.2];
        let ends = round
            .iter()
            .map(|d| b.back + d)
            .chain(round.iter().rev().map(|d| b.front - d))
            .filter(|z| *z > from + 0.01 && *z < to - 0.01);
        let rows: Vec<Vec<DVec3>> = [from + 1e-4]
            .into_iter()
            .chain(ends)
            .chain([to - 1e-4])
            .map(|z| {
                let p = b.section(z)[0];
                vec![DVec3::new(-p.x, p.y, z), DVec3::new(p.x, p.y, z)]
            })
            .collect();
        w.m.sheet(MAIN, at(0.0, 0.0, 0.0), &rows, 0.006);
    }
    let dash = b.screen[0] - 0.18;
    let width = 2.0 * b.half.x * 0.9;
    w.m.tint = DVec3::splat(0.03);
    w.m.board(MAIN, at(0.0, b.cowl - 0.14, dash), width, 0.2, 0.34);
    let first = match kind {
        Kind::Truck => b.back + 0.62,
        _ => dash - 0.78,
    };
    let x = b.half.x * 0.46;
    let height = b.cowl - 0.52_f64.min(b.cowl - floor);
    let height = height.max(floor);
    w.m.tint = DARK;
    let wheel = at(x, b.cowl - 0.02, first + 0.42).pitch(-FRAC_PI_2 + 0.45);
    w.m.fine(|m| m.hoop(MAIN, wheel, 0.18, 0.013));
    w.m.tint = DVec3::ONE;
    w.m.spot(
        "steering",
        Use::Hold,
        at(x, b.cowl - 0.02, first + 0.38),
        DVec3::splat(0.36),
    );
    for s in [1.0, -1.0] {
        w.seat(s * x, height - 0.1, first, 0.5, 0.58);
    }
    if matches!(kind, Kind::Sedan | Kind::Hatchback) {
        let z = first - 0.82;
        for s in [1.0, -1.0] {
            w.seat(s * x, height - 0.1, z, 0.62, 0.4);
        }
    }
    if kind == Kind::Van {
        let end = first - 0.6;
        w.m.spot(
            "load",
            Use::Put,
            at(0.0, floor + 0.02, (end + b.back) / 2.0),
            DVec3::new(width * 0.85, b.roof - floor - 0.2, end - b.back - 0.1),
        );
    }
}

/// What a truck carries behind its cab: a box or a flat bed with sides.
fn load(w: &mut Work<'_>, b: &Lines, paint: DVec3) {
    let (l, x) = (w.size.z, b.half.x);
    let back = -l / 2.0;
    let front = b.back - 0.08;
    let deck = 2.0 * b.wheel + 0.11;
    let mid = (front + back) / 2.0;
    let long = front - back;
    w.m.tint = DARK;
    for s in [1.0, -1.0] {
        w.m.board(
            MAIN,
            at(s * 0.36, deck - 0.14, mid + 0.25),
            0.07,
            0.15,
            long + 0.5,
        );
        w.m.board(
            MAIN,
            at(s * (x - 0.12), deck - 0.26, back + 0.09),
            0.2,
            0.16,
            0.03,
        );
        // Guards ahead of the rear wheels, and what hangs behind them.
        let ahead = b.axles[1] + b.arch() + 0.1;
        w.m.fine(|m| {
            m.board(
                MAIN,
                at(s * (x - 0.05), deck * 0.5, (ahead + front) / 2.0),
                0.03,
                0.22,
                front - ahead,
            )
        });
        w.m.board(
            MAIN,
            at(s * (x - 0.16), b.wheel * 0.95, b.axles[1] - b.arch() - 0.02),
            0.26,
            b.wheel * 1.2,
            0.012,
        );
        w.m.tint = RED;
        w.m.board(
            MAIN,
            at(s * (x - 0.17), deck - 0.24, back - 0.004),
            0.24,
            0.09,
            0.03,
        );
        w.m.tint = DARK;
    }
    w.m.tint = PLATE;
    w.m.board(MAIN, at(0.0, deck - 0.24, back + 0.01), 0.5, 0.11, 0.012);
    w.m.tint = DARK;
    w.lamps(b, false, x - 0.17, deck - 0.24);
    w.m.board(
        MAIN,
        at(0.0, b.wheel, b.axles[1]),
        2.0 * x - 0.5,
        0.09,
        0.09,
    );
    w.m.board(MAIN, at(0.0, deck - 0.03, mid), 2.0 * x, 0.06, long);
    let boxed = w.choose(&[true, false]);
    let tall = w.size.y - deck;
    if boxed {
        let white = w.choose(&[
            DVec3::new(0.62, 0.62, 0.6),
            paint,
            DVec3::new(0.34, 0.36, 0.38),
        ]);
        w.m.tint = white;
        w.m.board(
            MAIN,
            at(0.0, deck + tall / 2.0, mid),
            2.0 * x - 0.03,
            tall,
            long - 0.03,
        );
        w.m.tint = white * 0.55;
        for s in [1.0, -1.0] {
            for y in [deck + 0.03, w.size.y - 0.025] {
                w.m.board(MAIN, at(s * (x - 0.02), y, mid), 0.05, 0.05, long);
            }
            for z in [front - 0.02, back + 0.02] {
                w.m.board(
                    MAIN,
                    at(s * (x - 0.02), deck + tall / 2.0, z),
                    0.052,
                    tall,
                    0.052,
                );
            }
        }
        w.m.fine(|m| {
            m.board(
                MAIN,
                at(0.0, deck + tall / 2.0, back + 0.012),
                0.014,
                tall - 0.1,
                0.02,
            );
            for s in [1.0, -1.0] {
                m.pole(
                    MAIN,
                    at(s * 0.09, deck, back - 0.004),
                    DVec3::new(0.0, 0.08, 0.0),
                    DVec3::new(0.0, tall - 0.08, 0.0),
                    0.012,
                    0.012,
                );
            }
        });
        w.m.tint = DVec3::ONE;
        w.m.spot(
            "load",
            Use::Put,
            at(0.0, deck, mid),
            DVec3::new(2.0 * x - 0.15, tall - 0.1, long - 0.15),
        );
        w.m.solid(at(0.0, deck + tall / 2.0, mid), 2.0 * x, tall, long);
    } else {
        let side = 0.42;
        for y in [0.12, 0.27, 0.4] {
            w.m.tint = paint * 0.92;
            for s in [1.0, -1.0] {
                w.m.board(
                    MAIN,
                    at(s * (x - 0.02), deck + y - 0.02, mid),
                    0.03,
                    0.12,
                    long,
                );
            }
            for z in [front - 0.02, back + 0.02] {
                w.m.board(
                    MAIN,
                    at(0.0, deck + y - 0.02, z),
                    2.0 * x - 0.04,
                    0.12,
                    0.03,
                );
            }
        }
        w.m.tint = DARK;
        let posts = 4;
        for i in 0..=posts {
            let z = lerp(back + 0.03, front - 0.03, f64::from(i) / f64::from(posts));
            for s in [1.0, -1.0] {
                w.m.board(
                    MAIN,
                    at(s * x, deck + side / 2.0, z),
                    0.03,
                    side + 0.06,
                    0.06,
                );
            }
        }
        // A frame behind the cab keeps the load off it.
        for s in [1.0, -1.0] {
            w.m.board(MAIN, at(s * (x - 0.05), deck + 0.6, front), 0.05, 1.2, 0.05);
        }
        for y in [0.6, 0.9, 1.18] {
            w.m.board(MAIN, at(0.0, deck + y, front), 2.0 * x - 0.1, 0.05, 0.04);
        }
        w.m.tint = DVec3::ONE;
        w.m.spot(
            "load",
            Use::Put,
            at(0.0, deck, mid),
            DVec3::new(2.0 * x - 0.15, 1.2, long - 0.15),
        );
        w.m.solid(at(0.0, deck - 0.05, mid), 2.0 * x, 0.12, long);
        for s in [1.0, -1.0] {
            w.m.solid(at(s * (x - 0.02), deck + side / 2.0, mid), 0.05, side, long);
        }
        for z in [front - 0.02, back + 0.02] {
            w.m.solid(at(0.0, deck + side / 2.0, z), 2.0 * x, side, 0.05);
        }
    }
    w.m.tint = DVec3::ONE;
}
