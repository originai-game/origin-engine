//! Boats and ships: a shell lofted between its keel and its sheer from stern
//! to bow (+z), decked or open, with what stands on it. The keel's lowest
//! point is y = 0; where the water comes to is told apart
//! ([`super::Afloat`]). Every line of a hull is one of [`Lines`]'s numbers.

use super::maker::{At, Grid, at, rounded};
use super::stuff::{GLASS, GOODS, MAIN, METAL, SOFT, Slot, Stuff, TRIM, rgb};
use super::{Afloat, Kind, Make, Shape, Stern, Use, Work};
use glam::{DVec2, DVec3};
use og_core::math::double::{FRAC_PI_2, PI, TAU, atan2, hypot, pow, sin, sin_cos};

struct Lines {
    /// Half its beam, and its ends at the sheer.
    half: f64,
    back: f64,
    front: f64,
    /// How far the keel stops short of either end.
    rake: [f64; 2],
    /// The sheer amidships, and how much higher it runs at stern and bow.
    sheer: f64,
    rise: [f64; 2],
    /// How far the keel comes up toward the ends.
    rocker: f64,
    /// Its section amidships: low for a flat floor and upright sides, 1 a V.
    full: f64,
    /// How far its sides lean in again above the water.
    tumble: f64,
    /// The stern's beam over the greatest, and where that is.
    stern: f64,
    widest: f64,
    /// How bluff its bow is.
    bluff: f64,
    /// Decks raised at the ends: up to or from here, by so much.
    aft: [f64; 2],
    fore: [f64; 2],
    /// The deck's depth under the sheer.
    well: f64,
    thick: f64,
    water: f64,
}

impl Lines {
    fn beam(&self, u: f64) -> f64 {
        let m = self.widest;
        let k = if u > m {
            let v = (u - m) / (1.0 - m);
            1.0 - pow(v, self.bluff)
        } else {
            let v = (m - u) / m;
            1.0 - (1.0 - self.stern) * pow(v, 2.3)
        };
        self.half * k.max(0.0)
    }

    fn keel(&self, u: f64) -> f64 {
        self.rocker * pow(2.0 * u - 1.0, 4.0)
    }

    /// The sheer without its castles, which the section is drawn to.
    fn line(&self, u: f64) -> f64 {
        let v = 2.0 * u - 1.0;
        let rise = if v < 0.0 { self.rise[0] } else { self.rise[1] };
        self.sheer + rise * pow(v.abs(), 2.2)
    }

    /// What the decks are raised by at `u`; `on` settles which side of a step
    /// a station on it belongs to.
    fn raised(&self, u: f64, on: bool) -> f64 {
        let near = 1e-9;
        if u < self.aft[0] - near || on && (u - self.aft[0]).abs() <= near {
            self.aft[1]
        } else if u > self.fore[0] + near || on && (u - self.fore[0]).abs() <= near {
            self.fore[1]
        } else {
            0.0
        }
    }

    /// The point of the shell at `u` along it and `y` up, on the +x side.
    fn point(&self, u: f64, y: f64) -> DVec3 {
        let (k, s) = (self.keel(u), self.line(u));
        let r = ((y - k) / (s - k)).max(0.0);
        let bow = ((u - 0.55) / 0.45).max(0.0);
        let q = self.full + (0.95 - self.full).max(0.0) * pow(bow, 1.6);
        let lean = 1.0 - self.tumble * pow((r - 0.55).max(0.0), 2.0) * (1.0 - bow);
        let x = self.beam(u) * pow(r, q) * lean;
        let low = pow(1.0 - r.min(1.0), 1.5);
        let z0 = self.back + self.rake[0] * low;
        let z1 = self.front - self.rake[1] * low;
        DVec3::new(x, y, z0 + (z1 - z0) * u)
    }

    fn top(&self, u: f64, on: bool) -> f64 {
        self.line(u) + self.raised(u, on)
    }

    fn deck(&self, u: f64, on: bool) -> f64 {
        self.top(u, on) - self.well
    }

    /// Where along it `z` is at height `y`.
    fn along(&self, z: f64, y: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..24 {
            let m = (lo + hi) / 2.0;
            if self.point(m, y).z < z {
                lo = m
            } else {
                hi = m
            }
        }
        (lo + hi) / 2.0
    }

    /// Stations from stern to bow, two at a step; whether each is on its
    /// raised side.
    fn stations(&self, n: usize) -> Vec<(f64, bool)> {
        let mut at: Vec<(f64, bool)> = (0..=n)
            .map(|i| {
                // Closer where the bow closes.
                let t = i as f64 / n as f64;
                (t + 0.09 * sin(PI * t) * t, false)
            })
            .collect();
        at[n].0 = 1.0;
        for (u, by, aft) in [
            (self.aft[0], self.aft[1], true),
            (self.fore[0], self.fore[1], false),
        ] {
            if by > 0.0 {
                at.retain(|(v, _)| (v - u).abs() > 0.012);
                at.push((u, aft));
                at.push((u, !aft));
            }
        }
        // Stable, so that a step's two keep their order.
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        at
    }
}

/// How a shell is painted from the keel up.
struct Coat {
    under: DVec3,
    over: DVec3,
    band: DVec3,
    /// Boards run along it, lapped by this much.
    lapped: f64,
    strakes: usize,
}

impl Work<'_> {
    /// The shell inside and out, its deck, its stern and its rail.
    fn shell(&mut self, l: &Lines, c: &Coat, deck: Slot) {
        let o = at(0.0, 0.0, 0.0);
        let far = self.m.far();
        let n = if self.m.detail < 0.5 { 9 } else { 22 };
        let stations = l.stations(n);
        let main = if far { 5 } else { c.strakes.max(6) };
        // Raised decks have boards of their own over the others, which run on.
        let rows = if l.aft[1] > 0.0 || l.fore[1] > 0.0 {
            main + if far { 1 } else { 3 }
        } else {
            main
        };
        // Heights of a station's seams: closer round the bilge.
        let seam = |(u, on): (f64, bool), j: usize| {
            let (k, s) = (l.keel(u), l.line(u));
            if j <= main {
                k + (s - k) * pow(j as f64 / main as f64, 1.5)
            } else {
                s + l.raised(u, on) * (j - main) as f64 / (rows - main) as f64
            }
        };
        // As many drawn from afar, for what is drawn after them.
        let shades: Vec<f64> = (0..c.strakes.max(6) + 3)
            .map(|_| 0.9 + 0.2 * self.m.unit())
            .collect();
        let lap = if far { 0.0 } else { c.lapped };
        // A board is of one colour all along, as it is amidships.
        let board = |j: usize| {
            let mid = (0.5, false);
            let wet = (seam(mid, j) + seam(mid, j + 1)) / 2.0 < l.water;
            shades[j] * if wet { c.under } else { c.over }
        };
        let paint = |y: f64, j: usize| {
            let over = l.water + 0.05 * (l.sheer - l.water);
            let coat = if y < l.water {
                c.under
            } else if y < over && c.band != c.over {
                c.band
            } else {
                c.over
            };
            coat * if c.lapped > 0.0 { shades[j] } else { 1.0 }
        };
        for side in [1.0, -1.0] {
            let place = |p: DVec3| DVec3::new(p.x * side, p.y, p.z);
            let turn = |mut row: Vec<DVec3>| {
                if side < 0.0 {
                    row.reverse();
                }
                row
            };
            if lap > 0.0 {
                for j in 0..rows {
                    let points: Vec<Vec<DVec3>> = stations
                        .iter()
                        .map(|&s| {
                            let (a, b) = (l.point(s.0, seam(s, j)), l.point(s.0, seam(s, j + 1)));
                            let out = DVec3::new(lap * (1.0 - pow(s.0, 6.0)), -lap * 0.3, 0.0);
                            turn(vec![place(a), place(a + out), place(b)])
                        })
                        .collect();
                    let grid = Grid {
                        points: &points,
                        face: &|_, _| (MAIN, board(j)),
                    };
                    self.m.grids(o, &[grid]);
                }
            } else {
                // A seam lies on the water, for a clean line of paint.
                let levels = |s: (f64, bool)| -> Vec<f64> {
                    let mut y: Vec<f64> = (0..=rows).map(|j| seam(s, j)).collect();
                    let over = l.water + 0.05 * (l.sheer - l.water);
                    for w in [l.water, over] {
                        let near = (1..rows)
                            .min_by(|&a, &b| {
                                (seam((0.5, false), a) - w)
                                    .abs()
                                    .total_cmp(&(seam((0.5, false), b) - w).abs())
                            })
                            .unwrap_or(1);
                        let near = if w == over {
                            near.max(2)
                        } else {
                            near.min(rows - 2)
                        };
                        y[near] = w.clamp(y[0], y[rows]);
                    }
                    y.sort_by(f64::total_cmp);
                    y
                };
                let points: Vec<Vec<DVec3>> = stations
                    .iter()
                    .map(|&s| {
                        turn(
                            levels(s)
                                .into_iter()
                                .map(|y| place(l.point(s.0, y)))
                                .collect(),
                        )
                    })
                    .collect();
                let grid = Grid {
                    points: &points,
                    face: &|i, j| {
                        let y = (points[i][j].y
                            + points[i][j + 1].y
                            + points[i + 1][j].y
                            + points[i + 1][j + 1].y)
                            / 4.0;
                        (MAIN, paint(y, 0))
                    },
                };
                self.m.grids(o, &[grid]);
            }
            // Its inside, from the rail down to the deck.
            let inner: Vec<Vec<DVec3>> = stations
                .iter()
                .map(|&(u, on)| {
                    let (d, s) = (l.deck(u, on), l.top(u, on));
                    let steps = if l.well > l.sheer * 0.5 && !far { 4 } else { 1 };
                    turn(
                        (0..=steps)
                            .map(|j| {
                                let y = s + (d - s) * f64::from(j) / f64::from(steps);
                                let mut p = l.point(u, y);
                                p.x = (p.x - l.thick).max(0.0);
                                p.z = p.z.min(l.front - l.thick * 2.0).max(l.back + l.thick);
                                place(p)
                            })
                            .collect(),
                    )
                })
                .collect();
            let shade = if deck == MAIN {
                c.over * 0.8
            } else {
                DVec3::splat(0.8)
            };
            let inside = Grid {
                points: &inner,
                face: &|_, _| (deck, shade),
            };
            self.m.grids(o, &[inside]);
            // The rail over both.
            let rail: Vec<DVec3> = stations
                .iter()
                .map(|&(u, on)| {
                    let mut p = l.point(u, l.top(u, on));
                    p.x = (p.x - l.thick / 2.0).max(0.0);
                    place(p) + DVec3::Y * l.thick * 0.2
                })
                .collect();
            let section = rounded(DVec2::new(l.thick * 0.95, l.thick * 0.45), l.thick * 0.2, 1);
            self.m
                .swept(TRIM, o, &rail, &section, DVec3::Y, false, &|_| 1.0);
        }
        let across = if far {
            1
        } else {
            ((2.0 * l.half / 0.5) as usize).clamp(2, 10)
        };
        let planks: Vec<Vec<DVec3>> = stations
            .iter()
            .map(|&(u, on)| {
                let y = l.deck(u, on);
                let p = l.point(u, y);
                (0..=across)
                    .map(|i| {
                        let t = 1.0 - 2.0 * i as f64 / across as f64;
                        // Cambered, to shed the water.
                        let up = 0.02 * l.half * (1.0 - t * t);
                        DVec3::new(t * (p.x - l.thick * 0.5).max(0.0), y + up, p.z)
                    })
                    .collect()
            })
            .collect();
        let boards = Grid {
            points: &planks,
            face: &|_, j| (deck, DVec3::splat(if j % 2 == 0 { 1.0 } else { 0.93 })),
        };
        self.m.grids(o, &[boards]);
        if l.stern > 0.0 {
            let (s, d) = (l.top(0.0, true), l.deck(0.0, true));
            for out in [true, false] {
                let levels: Vec<f64> = if out {
                    (0..=rows).map(|j| seam((0.0, true), j)).collect()
                } else {
                    vec![d, s]
                };
                let across: Vec<Vec<DVec3>> = levels
                    .iter()
                    .map(|&y| {
                        let p = l.point(0.0, y);
                        let (x, z) = if out {
                            (p.x + lap, p.z)
                        } else {
                            (l.thick * 0.5 - p.x, p.z + l.thick)
                        };
                        vec![DVec3::new(x, y, z), DVec3::new(-x, y, z)]
                    })
                    .collect();
                let face = |i: usize, _: usize| {
                    let color = if lap > 0.0 && out {
                        board(i)
                    } else {
                        paint((levels[i] + levels[i + 1]) / 2.0, 0)
                    };
                    (MAIN, color)
                };
                let grid = Grid {
                    points: &across,
                    face: &face,
                };
                self.m.grids(o, &[grid]);
            }
            let x = l.point(0.0, s).x;
            self.m.board(
                TRIM,
                at(0.0, s + l.thick * 0.2, l.back + l.thick * 0.5),
                2.0 * x,
                l.thick * 0.9,
                l.thick * 1.6,
            );
        }
    }

    /// It collides as boxes along it up to its deck, which carry its weight,
    /// with ballast on its keel and walls round it; all that stands on them
    /// is hollow.
    fn floats(&mut self, l: &Lines) {
        let n = 5;
        for i in 0..n {
            let (a, b) = (f64::from(i) / f64::from(n), f64::from(i + 1) / f64::from(n));
            let u = (a + b) / 2.0;
            let (y0, y1) = (l.keel(u), l.deck(u, false));
            let mid = l.point(u, (y0 + y1 * 2.0) / 3.0);
            let (z0, z1) = (l.point(a, y1).z, l.point(b, y1).z);
            let wide = 2.0 * mid.x.max(l.thick);
            self.m.density = 1.0;
            self.m.solid(
                at(0.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0),
                wide,
                y1 - y0,
                z1 - z0,
            );
            self.m.density = 0.06;
            let top = l.top(u, false);
            for side in [-1.0, 1.0] {
                let (p, q) = (l.point(a, top), l.point(b, top));
                let d = DVec2::new(q.x - p.x, q.z - p.z);
                // As wide as the hull is amidships, so that it is its size.
                let x = (p.x + q.x) / 2.0 - l.thick / 2.0;
                let turn = atan2(d.x, d.y);
                self.m.solid(
                    at(side * x, (y1 + top) / 2.0, (p.z + q.z) / 2.0).yaw(side * turn),
                    l.thick,
                    top - y1,
                    d.length(),
                );
            }
        }
        // Ballast along the keel, as heavy as all that: its weight lies low, to
        // right it when a wave heels it.
        let hull: f64 = (self.m.solids.iter())
            .filter(|s| s.density == 1.0)
            .map(|s| s.collider.shape.volume())
            .sum();
        let (foot, deck) = (l.keel(0.5), l.deck(0.5, false));
        let (z0, z1) = (l.point(0.2, deck).z, l.point(0.8, deck).z);
        let (wide, high) = (0.6 * l.half, 0.15 * (deck - foot));
        self.m.density = hull / (wide * high * (z1 - z0));
        self.m.solid(
            at(0.0, foot + high / 2.0, (z0 + z1) / 2.0),
            wide,
            high,
            z1 - z0,
        );
        self.m.density = 0.06;
        for (u, by, at_bow) in [(l.aft[0], l.aft[1], false), (l.fore[0], l.fore[1], true)] {
            if by <= 0.0 {
                continue;
            }
            let mid = if at_bow { (u + 1.0) / 2.0 } else { u / 2.0 };
            let y = l.deck(mid, false);
            let (a, b) = if at_bow { (u, 1.0) } else { (0.0, u) };
            let (z0, z1) = (l.point(a, y).z, l.point(b, y).z);
            let wide = 2.0 * (l.point(mid, y).x - l.thick);
            self.m
                .solid(at(0.0, y + by / 2.0, (z0 + z1) / 2.0), wide, by, z1 - z0);
        }
        self.afloat = Some(Afloat {
            waterline: l.water,
            // Known once all that it carries is.
            density: 1.0,
        });
    }

    fn rudder(&mut self, l: &Lines, slot: Slot, tint: DVec3) {
        let (y0, y1) = (l.rocker * 0.6, l.water + 0.5 * (l.sheer - l.water));
        let foot = l.point(0.0, l.water);
        self.m
            .moving("rudder", false, DVec3::new(0.0, y0, foot.z), DVec3::Y, 0.6);
        let chord = (0.05 * (l.front - l.back)).max(0.18);
        // Hung on the stern, whichever way that runs.
        let hung = |y: f64| l.point(0.0, y).z - 0.01;
        let mid = (y0 + l.water) / 2.0;
        let blade = [
            DVec2::new(hung(y0), y0),
            DVec2::new(hung(y0) - chord, y0 + 0.02),
            DVec2::new(hung(l.water) - chord * 0.9, l.water),
            DVec2::new(hung(y1) - chord * 0.4, y1),
            DVec2::new(hung(y1), y1),
            DVec2::new(hung(l.water), l.water),
            DVec2::new(hung(mid), mid),
        ];
        self.m.tint = tint;
        self.m.cut(slot, at(0.0, 0.0, 0.0), &blade, l.thick * 1.2);
        self.m.tint = DVec3::ONE;
        self.m.on = None;
    }

    /// A cabin of `size` on the deck at `a`, its walls leaning in, with a band
    /// of windows and a door behind.
    fn cabin(&mut self, a: At, size: DVec3, wall: DVec3, storeys: u32) {
        let h = size.y / f64::from(storeys.max(1));
        let lean = 0.06;
        for k in 0..storeys.max(1) {
            let s = 1.0 - 0.1 * f64::from(k);
            let half = DVec2::new(size.x * s, size.z * s) / 2.0;
            let b = a.go(0.0, h * f64::from(k), size.z * 0.03 * f64::from(k));
            let ring = |t: f64, out: f64| -> Vec<DVec3> {
                let q = DVec2::new(
                    half.x - lean * h * t * 0.6 + out,
                    half.y - lean * h * t * 0.8 + out,
                );
                rounded(q, (half.min_element() * 0.14).min(0.2), 2)
                    .into_iter()
                    .rev()
                    .map(|p| {
                        // The front leans back furthest.
                        let back = if p.y > 0.0 { 0.2 * h * t } else { 0.0 };
                        DVec3::new(p.x, h * t, p.y - back)
                    })
                    .collect()
            };
            let (lo, hi) = (0.5, 0.84);
            let grain = super::maker::Grain::Axis(DVec3::Y);
            self.m.tint = wall;
            self.m.skin(
                MAIN,
                b,
                &[ring(0.0, 0.0), ring(lo, 0.0)],
                &[],
                [false; 2],
                grain,
            );
            self.m.skin(
                MAIN,
                b,
                &[ring(hi, 0.0), ring(1.0, 0.0)],
                &[],
                [false; 2],
                grain,
            );
            self.m.skin(
                MAIN,
                b,
                &[ring(0.985, 0.07), ring(1.03, 0.08), ring(1.05, 0.02)],
                &[],
                [true; 2],
                grain,
            );
            self.m.tint = DVec3::ONE;
            self.m.skin(
                GLASS,
                b,
                &[ring(lo, -0.015), ring(hi, -0.015)],
                &[],
                [false; 2],
                grain,
            );
            if storeys > 1 {
                // Dark rooms behind them.
                self.m.tint = DVec3::splat(0.03);
                let room = DVec2::new(half.x - 0.35, half.y - 0.5) * 2.0;
                let mid = b.go(0.0, h * (lo + hi) / 2.0, -0.12 * h);
                self.m.board(MAIN, mid, room.x, h * (hi - lo), room.y);
                self.m.tint = DVec3::ONE;
            }
            // Posts between the panes.
            let around = ring(lo, 0.004);
            let above = ring(hi, 0.004);
            self.m.tint = wall;
            let m = around.len();
            for i in 0..m {
                let j = (i + 1) % m;
                let l = (around[j] - around[i]).length();
                let n = (l / 1.1).round().max(1.0) as usize;
                for q in 0..n {
                    let t = q as f64 / n as f64;
                    let (p, r) = (around[i].lerp(around[j], t), above[i].lerp(above[j], t));
                    if l > 0.12 || i % 3 == 0 {
                        self.m
                            .beam(MAIN, b, p, r, DVec2::splat(0.055), DVec2::splat(0.055));
                    }
                }
            }
            self.m.tint = DVec3::ONE;
        }
        self.m.solid(
            a.go(0.0, size.y / 2.0, 0.0),
            size.x * 0.96,
            size.y,
            size.z * 0.96,
        );
        self.m.board(
            TRIM,
            a.go(0.0, h * 0.44, -size.z / 2.0),
            0.62_f64.min(size.x * 0.4),
            h * 0.84,
            0.05,
        );
        self.m.spot(
            "door",
            Use::Stand,
            a.go(0.0, 0.0, -size.z / 2.0 - 0.45),
            DVec3::new(0.6, 1.9, 0.6),
        );
    }

    /// Cloth between four corners (foot left, foot right, head right, head
    /// left as seen from ahead), bellied forward by `belly`.
    fn sail(&mut self, a: At, c: [DVec3; 4], belly: DVec3, tint: DVec3) {
        let n = if self.m.detail < 0.5 { 3 } else { 7 };
        let rows: Vec<Vec<DVec3>> = (0..=n)
            .map(|i| {
                let v = f64::from(i) / f64::from(n);
                (0..=n)
                    .map(|j| {
                        let u = f64::from(j) / f64::from(n);
                        let p = c[0].lerp(c[1], u).lerp(c[3].lerp(c[2], u), v);
                        let k = sin(PI * u).max(0.0).sqrt() * sin(PI * (0.12 + 0.8 * v));
                        p + belly * k
                    })
                    .collect()
            })
            .collect();
        self.m.tint = tint;
        self.m.sheet(SOFT, a, &rows, 0.014);
        self.m.tint = DVec3::ONE;
    }

    fn line(&mut self, from: DVec3, to: DVec3, r: f64) {
        self.m.fine(|m| {
            let o = at(0.0, 0.0, 0.0);
            m.swept(
                METAL,
                o,
                &[from, to],
                &super::maker::circle(r, 3),
                DVec3::ZERO,
                false,
                &|_| 1.0,
            );
        });
    }

    /// A ship's wheel or a car's before who steers at `a`.
    fn helm(&mut self, a: At, r: f64) {
        self.m.beam(
            TRIM,
            a,
            DVec3::ZERO,
            DVec3::new(0.0, 0.98, 0.0),
            DVec2::new(0.16, 0.2),
            DVec2::new(0.12, 0.12),
        );
        let hub = a.go(0.0, 0.98, -0.12);
        let c = hub.point(DVec3::ZERO);
        self.m.moving("helm", false, c, DVec3::Z, TAU);
        self.m.hoop(TRIM, hub.pitch(FRAC_PI_2), r * 0.76, 0.017);
        for i in 0..4 {
            let (s, c) = sin_cos(PI * f64::from(i) / 4.0);
            let e = DVec3::new(c, s, 0.0) * r;
            self.m.pole(TRIM, hub, -e, e, 0.012, 0.012);
        }
        self.m.spot(
            "wheel",
            Use::Hold,
            hub.go(r * 0.76, 0.0, 0.0),
            DVec3::splat(0.08),
        );
        self.m.on = None;
        self.m.spot(
            "helm",
            Use::Stand,
            a.go(0.0, 0.0, -0.62),
            DVec3::new(0.6, 1.9, 0.6),
        );
    }
}

/// A mast up from `foot`, its yards and square sails down it.
fn square_mast(w: &mut Work<'_>, foot: DVec3, top: f64, yard: f64, r: f64, l: &Lines, set: f64) {
    let o = at(0.0, 0.0, 0.0);
    let tall = top - foot.y;
    w.m.pole(
        TRIM,
        o,
        foot - DVec3::Y * l.well,
        DVec3::new(foot.x, top, foot.z),
        r,
        r * 0.45,
    );
    w.m.collide(
        at(foot.x, foot.y + tall / 2.0, foot.z),
        Shape::Cylinder(r, tall),
    );
    let sails = if tall > 14.0 {
        3
    } else if tall > 7.0 {
        2
    } else {
        1
    };
    let shares: &[f64] = match sails {
        3 => &[0.24, 0.55, 0.78, 0.94],
        2 => &[0.26, 0.64, 0.93],
        _ => &[0.24, 0.92],
    };
    let cloth = w.dye(1.0) * f64::from(w.make() == Make::Rustic);
    for k in 0..sails {
        let (y0, y1) = (foot.y + tall * shares[k], foot.y + tall * shares[k + 1]);
        let half = |i: usize| yard * (1.0 - 0.24 * i as f64);
        let z = foot.z + r * 1.5;
        let spar = |w: &mut Work<'_>, y: f64, half: f64| {
            for s in [-1.0, 1.0] {
                w.m.pole(
                    TRIM,
                    o,
                    DVec3::new(0.0, y, z),
                    DVec3::new(s * half, y, z),
                    r * 0.42,
                    r * 0.2,
                );
            }
        };
        spar(w, y1, half(k + 1) * 1.05);
        let hung = (y1 - y0) * set;
        let (a, b) = (half(k) * (1.0 - 0.1 * (1.0 - set)), half(k + 1));
        let front = z + r * 0.5;
        if set > 0.15 {
            let c = |x: f64, y: f64| DVec3::new(x, y, front);
            // The foot is hauled down to the yard below, or half way.
            let foot_x = b + (a - b) * set;
            let y = y1 - hung * 0.94;
            let striped = w.make() == Make::Rustic && w.d.variation > 0.0;
            let tint = if striped {
                (cloth * 1.8).max(DVec3::splat(0.09))
            } else {
                DVec3::ONE
            };
            w.sail(
                o,
                [c(foot_x, y), c(-foot_x, y), c(-b, y1), c(b, y1)]
                    .map(|p| DVec3::new(-p.x, p.y, p.z)),
                DVec3::Z * (0.16 * (a + b)) * set,
                tint,
            );
        } else {
            w.m.swept(
                SOFT,
                o,
                &[
                    DVec3::new(-b, y1 + r * 0.5, front),
                    DVec3::new(b, y1 + r * 0.5, front),
                ],
                &super::maker::circle(r * 0.75, 6),
                DVec3::Y,
                false,
                &|t| 0.6 + 0.4 * sin(PI * t),
            );
        }
        if k == 0 && sails > 1 {
            // A top to stand in.
            let y = foot.y + tall * (shares[1] + 0.02);
            w.m.lathe(
                TRIM,
                at(foot.x, y, foot.z),
                &[
                    (r, 0.0),
                    (r * 4.0, 0.12),
                    (r * 4.4, 0.9),
                    (r * 4.2, 0.9),
                    (r * 3.8, 0.16),
                    (r, 0.16),
                ],
                10,
                [false; 2],
            );
            w.m.spot(
                "top",
                Use::Stand,
                at(foot.x, y + 0.16, foot.z - r * 2.2),
                DVec3::new(0.6, 1.8, 0.6),
            );
        }
    }
    // Shrouds down to both sides.
    let high = foot.y + tall * if sails > 1 { shares[1] } else { 0.9 };
    for s in [-1.0, 1.0] {
        for i in 0..4 {
            let z = foot.z - 0.25 - f64::from(i) * tall * 0.035;
            let u = l.along(z, l.sheer);
            let p = l.point(u, l.top(u, false));
            w.line(
                DVec3::new(s * r, high, foot.z),
                DVec3::new(s * p.x, p.y, z),
                r * 0.09,
            );
        }
    }
    w.m.spot(
        "masthead",
        Use::Mount,
        at(foot.x, top, foot.z),
        DVec3::splat(0.2),
    );
}

pub(super) fn hull(w: &mut Work<'_>) {
    let (make, size, kind) = (w.make(), w.size, w.d.kind);
    let old = matches!(make, Make::Rustic | Make::Classic | Make::Country);
    let given = w.d.hull;
    w.m.ease = 0.004;
    w.m.rough = 0.0;
    let big = kind == Kind::Ship || kind == Kind::Freighter;
    let sails = matches!(kind, Kind::Sailboat | Kind::Ship);
    // How deep the hull itself is.
    let deep = match kind {
        Kind::Rowboat => size.y * 0.8,
        Kind::Motorboat => size.y * 0.56,
        Kind::Sailboat => size.z * 0.17,
        Kind::Ship => size.z * 0.17,
        _ => size.z * 0.125,
    };
    let stern = given.stern.unwrap_or(match (kind, make) {
        (Kind::Ship, Make::Rustic) | (Kind::Rowboat, Make::Rustic) => Stern::Pointed,
        (Kind::Ship, _) => Stern::Castle,
        (Kind::Rowboat, Make::Country) => w.choose(&[Stern::Transom, Stern::Pointed]),
        _ => Stern::Transom,
    });
    let raked = w.about(
        match (kind, make) {
            (Kind::Freighter, _) => 0.35,
            (Kind::Motorboat, _) => 1.1,
            (_, Make::Rustic) => 0.9,
            (_, Make::Modern) => 0.45,
            _ => 0.75,
        },
        0.15,
    );
    let raked = given.rake.unwrap_or(raked);
    // A bowsprit stands out of its length.
    let sprit = match kind {
        Kind::Ship if stern != Stern::Pointed => size.z * 0.13,
        Kind::Sailboat if old => size.z * 0.1,
        _ => 0.0,
    };
    let long = size.z - sprit;
    let castle = f64::from(stern == Stern::Castle);
    let pointed = stern == Stern::Pointed;
    let sunk = given.draught.unwrap_or(match kind {
        Kind::Rowboat => 0.3,
        Kind::Motorboat => 0.34,
        Kind::Freighter => 0.6 - 0.25 * (1.0 - w.d.filled),
        _ => 0.45,
    });
    let l = Lines {
        half: size.x / 2.0,
        back: -size.z / 2.0,
        front: size.z / 2.0 - sprit,
        rake: [
            if pointed { deep * raked } else { deep * 0.22 },
            deep * raked,
        ],
        sheer: deep,
        rise: match (kind, make) {
            (Kind::Freighter, _) => [0.0, deep * 0.12],
            (Kind::Motorboat, _) => [-deep * 0.05, deep * 0.12],
            (_, Make::Rustic) => [deep * 0.7, deep * 0.85],
            (_, Make::Modern) => [0.0, deep * 0.1],
            _ => [deep * 0.2, deep * 0.32],
        },
        rocker: match kind {
            Kind::Freighter => 0.0,
            Kind::Motorboat => 0.0,
            _ => deep * if pointed { 0.2 } else { 0.1 },
        },
        full: match kind {
            Kind::Freighter => 0.1,
            Kind::Motorboat => 0.42,
            Kind::Sailboat => 0.5,
            Kind::Rowboat => 0.4,
            _ => 0.32,
        },
        tumble: if kind == Kind::Ship && !pointed {
            0.32
        } else {
            0.0
        },
        stern: match (stern, kind) {
            (Stern::Pointed, _) => 0.0,
            (_, Kind::Motorboat) => 0.88,
            (_, Kind::Freighter) => 0.8,
            _ => 0.62,
        },
        widest: if kind == Kind::Motorboat { 0.4 } else { 0.48 },
        bluff: match kind {
            Kind::Freighter => 7.0,
            Kind::Ship if !pointed => 3.4,
            _ => 2.3,
        },
        aft: [0.3, castle * deep * 0.42],
        fore: [0.82, castle * deep * 0.3],
        well: match kind {
            Kind::Rowboat => deep * 0.78,
            Kind::Motorboat => deep * 0.42,
            Kind::Sailboat => 0.14 + long * 0.008,
            Kind::Ship => {
                if pointed {
                    deep * 0.42
                } else {
                    0.95
                }
            }
            _ => 1.1,
        },
        thick: match kind {
            Kind::Rowboat => 0.028,
            Kind::Freighter => 0.12,
            _ => 0.03 + size.z * 0.0025,
        },
        water: deep * sunk,
    };
    // Wood is boards, bare or painted; steel and glass fibre are smooth.
    let timber = kind != Kind::Freighter && (old || kind == Kind::Ship);
    let bare = timber && (make == Make::Rustic || w.choose(&[true, false]));
    if bare {
        let of = if make == Make::Rustic {
            Stuff::Weathered
        } else {
            Stuff::Oak
        };
        w.finish(MAIN, of);
    } else if timber {
        w.finish(MAIN, Stuff::Painted);
    } else {
        w.finish(
            MAIN,
            if make == Make::Modern {
                Stuff::Coachwork
            } else {
                Stuff::Enamel
            },
        );
    }
    let asked =
        w.d.finishes
            .iter()
            .any(|f| f.slot == MAIN && f.color.is_some());
    let mut own = std::mem::replace(
        &mut w.finishes.last_mut().expect("just added").color,
        DVec3::ONE,
    );
    if !bare
        && !asked
        && matches!(kind, Kind::Motorboat | Kind::Sailboat)
        && w.choose(&[true, true, false])
    {
        own = DVec3::splat(0.72);
    }
    let under = if bare {
        own * 0.62
    } else {
        w.choose(&[
            rgb(0.26, 0.045, 0.03),
            rgb(0.03, 0.05, 0.1),
            rgb(0.05, 0.1, 0.07),
        ])
    };
    let coat = Coat {
        under,
        over: own,
        band: if bare { own } else { DVec3::splat(0.62) },
        lapped: match (timber, kind) {
            (false, _) => 0.0,
            (_, Kind::Rowboat) => 0.009,
            _ => 0.006 + 0.0007 * size.z,
        },
        strakes: if kind == Kind::Rowboat {
            6
        } else {
            (deep / 0.42).clamp(6.0, 13.0) as usize
        },
    };
    let planks = match make {
        Make::Rustic => Stuff::Weathered,
        Make::Modern | Make::Classic => Stuff::Oak,
        _ => w.choose(&[Stuff::Pine, Stuff::Oak]),
    };
    let steel = kind == Kind::Freighter;
    w.finish(TRIM, if steel { Stuff::Enamel } else { planks });
    if steel {
        w.coloured(TRIM, Stuff::Enamel, rgb(0.16, 0.05, 0.035));
    }
    w.finish(METAL, if old { Stuff::Iron } else { Stuff::Steel });
    w.coloured(SOFT, Stuff::Canvas, rgb(0.62, 0.57, 0.46));
    w.coloured(GLASS, Stuff::Tinted, rgb(0.025, 0.035, 0.04));
    w.shell(&l, &coat, TRIM);
    w.floats(&l);
    match kind {
        Kind::Rowboat => rowboat(w, &l),
        Kind::Motorboat => motorboat(w, &l),
        Kind::Freighter => freighter(w, &l),
        _ => rigged(w, &l, sprit, own),
    }
    if kind != Kind::Motorboat && !(kind == Kind::Rowboat && pointed) {
        w.rudder(&l, MAIN, coat.under);
    }
    if big || sails {
        // Where one comes aboard.
        for s in [-1.0, 1.0] {
            let u = 0.5;
            let p = l.point(u, l.top(u, false));
            w.m.spot(
                "gangway",
                Use::Stand,
                at(s * (p.x - 0.6 - l.thick), l.deck(u, false), p.z).yaw(s * FRAC_PI_2),
                DVec3::new(1.0, 1.9, 0.6),
            );
        }
    }
    w.fit();
}

/// Thwarts to sit on, oars in their locks.
fn rowboat(w: &mut Work<'_>, l: &Lines) {
    let long = l.front - l.back;
    let seats = if w.d.count > 0 {
        w.d.count
    } else {
        ((long / 1.25).round() as u32).clamp(1, 12)
    };
    let y = l.sheer * 0.66;
    let oars = w.d.arms.unwrap_or(true);
    // Its ends hold air up to the seats: with so low a floor a wave would
    // else put its bow under for good.
    for (from, to) in [(0.0, 0.16), (0.84, 1.0)] {
        let u = (from + to) / 2.0;
        let floor = l.deck(u, false);
        if floor > y - 0.05 {
            continue;
        }
        let (z0, z1) = (l.point(from, y).z, l.point(to, y).z);
        w.m.solid(
            at(0.0, (floor + y) / 2.0, (z0 + z1) / 2.0),
            2.0 * (l.point(u, y).x - l.thick),
            y - floor,
            z1 - z0,
        );
    }
    for i in 0..seats {
        let u = 0.2
            + 0.56
                * if seats > 1 {
                    f64::from(i) / f64::from(seats - 1)
                } else {
                    0.5
                };
        let p = l.point(u, y);
        // As long as the narrower of its edges has room for.
        let edge = |z: f64| l.point(l.along(p.z + z, y), y - 0.02).x;
        let half = edge(-0.12).min(edge(0.12)) - l.thick;
        w.m.board(TRIM, at(0.0, y, p.z), 2.0 * half, 0.026, 0.23);
        w.m.spot(
            "seat",
            Use::Sit,
            // Who rows faces the stern.
            at(0.0, y + 0.013, p.z).yaw(if i > 0 || seats == 1 { PI } else { 0.0 }),
            DVec3::new(0.5, 0.95, 0.35),
        );
        if i == 0 && seats > 1 || seats > 2 && i == seats - 1 {
            continue;
        }
        let v = l.along(p.z - 0.3, l.sheer);
        let gun = l.point(v, l.top(v, false));
        for s in [-1.0, 1.0] {
            let lock = DVec3::new(s * (gun.x - l.thick / 2.0), gun.y + 0.06, gun.z);
            w.m.rod(
                METAL,
                at(lock.x, lock.y, lock.z),
                &[
                    DVec3::new(0.0, 0.03, -0.035),
                    DVec3::new(0.0, -0.02, -0.028),
                    DVec3::new(0.0, -0.035, 0.0),
                    DVec3::new(0.0, -0.02, 0.028),
                    DVec3::new(0.0, 0.03, 0.035),
                ],
                0.006,
            );
            let name = if s < 0.0 { "oar-right" } else { "oar-left" };
            w.m.moving(name, false, lock, DVec3::Y, 0.7);
            if oars {
                // Shipped: lying along the boat, blade aft.
                let reach = (long * 0.52).clamp(1.2, 3.2);
                let dir = DVec3::new(-s * 0.16, 0.035, -1.0).normalize();
                let (a, b) = (lock - dir * reach * 0.3, lock + dir * reach * 0.52);
                let o = at(0.0, 0.0, 0.0);
                w.m.pole(TRIM, o, a, b, 0.017, 0.02);
                let e = lock + dir * reach * 0.7;
                w.m.beam(
                    TRIM,
                    o,
                    b,
                    e,
                    DVec2::new(0.05, 0.02),
                    DVec2::new(0.14, 0.012),
                );
                w.m.spot("oar", Use::Hold, at(a.x, a.y, a.z), DVec3::splat(0.08));
            }
            w.m.on = None;
        }
    }
    // Ribs up its inside.
    w.m.fine(|m| {
        for i in 1..8 {
            let u = f64::from(i) / 8.5;
            for s in [-1.0, 1.0] {
                let path: Vec<DVec3> = (0..=4)
                    .map(|j| {
                        let y = l.deck(u, false)
                            + (l.top(u, false) - l.deck(u, false)) * f64::from(j) / 4.0;
                        let p = l.point(u, y);
                        DVec3::new(s * (p.x - l.thick * 1.3).max(0.0), y, p.z)
                    })
                    .collect();
                let bar = rounded(DVec2::new(0.014, 0.01), 0.0, 1);
                m.swept(
                    TRIM,
                    at(0.0, 0.0, 0.0),
                    &path,
                    &bar,
                    DVec3::Z,
                    false,
                    &|_| 1.0,
                );
            }
        }
    });
}

fn motorboat(w: &mut Work<'_>, l: &Lines) {
    let long = l.front - l.back;
    let deck = l.deck(0.4, false);
    let house = w.size.y - deck;
    let shut = w.d.arms.map_or_else(
        || matches!(w.make(), Make::Country | Make::Industrial | Make::Rustic),
        |open| !open,
    );
    let pale = DVec3::splat(0.68);
    if shut {
        // A wheelhouse forward of the middle.
        let z = l.back + long * 0.56;
        let room = l.point(l.along(z + long * 0.125, deck), deck).x - l.thick;
        let wide = (l.half * 1.3).min(2.0 * room);
        w.cabin(
            at(0.0, deck, z),
            DVec3::new(wide, house / 1.05, long * 0.25),
            pale,
            1,
        );
        w.m.spot(
            "helm",
            Use::Stand,
            at(0.25, deck, z),
            DVec3::new(0.6, 1.8, 0.6),
        );
    } else {
        // Decked forward, a windscreen, and seats behind it.
        let z = l.back + long * 0.55;
        let u = l.along(z, l.sheer);
        let stations = 7;
        let rows: Vec<Vec<DVec3>> = (0..=stations)
            .map(|i| {
                let v = u + (1.0 - u) * f64::from(i) / f64::from(stations);
                let p = l.point(v, l.top(v, false));
                let y = p.y + 0.02;
                (0..=4)
                    .map(|j| {
                        let t = 1.0 - f64::from(j) / 2.0;
                        DVec3::new(t * p.x, y + 0.14 * (1.0 - t * t) * l.sheer.min(1.0), p.z)
                    })
                    .collect()
            })
            .collect();
        let fore = Grid {
            points: &rows,
            face: &|_, _| (MAIN, pale),
        };
        w.m.grids(at(0.0, 0.0, 0.0), &[fore]);
        let p = l.point(u, l.top(u, false));
        w.m.tint = pale;
        w.m.board(
            MAIN,
            at(0.0, (deck + p.y) / 2.0 + 0.05, z),
            2.0 * (l.point(u, deck).x - l.thick),
            p.y - deck + 0.1,
            0.06,
        );
        w.m.tint = DVec3::ONE;
        let top = p.y + 0.46;
        let n = 8;
        let bent = |y: f64, k: f64| -> Vec<DVec3> {
            (0..=n)
                .map(|i| {
                    let t = 2.0 * f64::from(i) / f64::from(n) - 1.0;
                    DVec3::new(
                        t * p.x * 0.86 * k,
                        y,
                        z + 0.45 - 0.55 * t * t - (y - p.y) * 0.7,
                    )
                })
                .collect()
        };
        w.m.sheet(
            GLASS,
            at(0.0, 0.0, 0.0),
            &[bent(p.y + 0.08, 1.0), bent(top, 0.92)],
            0.008,
        );
        w.m.rod(METAL, at(0.0, 0.0, 0.0), &bent(top, 0.92), 0.013);
        // The wheel stands on the bulkhead.
        w.m.moving(
            "helm",
            false,
            DVec3::new(0.42 * p.x, p.y, z - 0.14),
            DVec3::Z,
            TAU,
        );
        w.m.hoop(
            METAL,
            at(0.42 * p.x, p.y, z - 0.14).pitch(FRAC_PI_2 - 0.4),
            0.17,
            0.013,
        );
        w.m.spot(
            "wheel",
            Use::Hold,
            at(0.42 * p.x + 0.17, p.y, z - 0.14),
            DVec3::splat(0.08),
        );
        w.m.on = None;
        w.finish(SOFT, Stuff::Leather);
        let rows = if w.d.count > 0 {
            w.d.count.min(6)
        } else {
            ((long * 0.4 / 1.1) as u32).max(1)
        };
        for i in 0..rows {
            for s in [1.0, -1.0] {
                let a = at(s * 0.42 * p.x, deck, z - 0.85 - 1.05 * f64::from(i));
                w.m.tint = pale;
                w.m.board(MAIN, a.go(0.0, 0.16, 0.0), 0.44, 0.32, 0.42);
                w.m.tint = DVec3::ONE;
                w.m.cushion(SOFT, a.go(0.0, 0.32, 0.0), 0.5, 0.11, 0.5, 0.3);
                w.m.cushion(
                    SOFT,
                    a.go(0.0, 0.4, -0.2).pitch(-FRAC_PI_2 - 0.14),
                    0.5,
                    0.1,
                    0.52,
                    0.3,
                );
                w.m.spot(
                    "seat",
                    Use::Sit,
                    a.go(0.0, 0.42, 0.0),
                    DVec3::new(0.5, 0.95, 0.5),
                );
            }
        }
        w.m.solid(at(0.0, top - 0.24, z + 0.1), 1.7 * p.x, 0.48, 0.3);
    }
    // Its engine hangs behind.
    let z = l.back;
    let head = l.top(0.0, false) + 0.22;
    w.m.moving(
        "engine",
        false,
        DVec3::new(0.0, head, z - 0.12),
        DVec3::Y,
        0.6,
    );
    w.m.tint = DVec3::splat(0.05);
    w.m.cushion(MAIN, at(0.0, head - 0.12, z - 0.16), 0.34, 0.42, 0.52, 0.5);
    w.m.beam(
        MAIN,
        at(0.0, 0.0, z - 0.16),
        DVec3::new(0.0, head - 0.1, 0.0),
        DVec3::new(0.0, -0.06, -0.02),
        DVec2::new(0.13, 0.2),
        DVec2::new(0.05, 0.16),
    );
    w.m.tint = DVec3::ONE;
    w.m.on = None;
    screw(w, DVec3::new(0.0, 0.05, z - 0.27), 0.17);
}

/// Blades about a shaft along z.
fn screw(w: &mut Work<'_>, c: DVec3, r: f64) {
    w.m.moving("propeller", false, c, DVec3::Z, TAU);
    let a = at(c.x, c.y, c.z);
    w.m.pole(
        METAL,
        a,
        DVec3::new(0.0, 0.0, -r * 0.35),
        DVec3::new(0.0, 0.0, r * 0.4),
        r * 0.12,
        r * 0.2,
    );
    for i in 0..4 {
        w.m.beam(
            METAL,
            a.roll(TAU * f64::from(i) / 4.0)
                .go(0.0, r * 0.1, 0.0)
                .yaw(0.6),
            DVec3::ZERO,
            DVec3::new(0.0, r * 0.88, 0.0),
            DVec2::new(r * 0.24, r * 0.05),
            DVec2::new(r * 0.46, r * 0.03),
        );
    }
    w.m.on = None;
}

fn rigged(w: &mut Work<'_>, l: &Lines, sprit: f64, paint: DVec3) {
    let long = l.front - l.back;
    let o = at(0.0, 0.0, 0.0);
    let ship = w.d.kind == Kind::Ship;
    let set = w.d.hull.sails.unwrap_or(1.0);
    let pointed = l.stern == 0.0;
    let masts = if w.d.count > 0 {
        w.d.count.min(5)
    } else if ship && !pointed {
        w.choose(if w.make() == Make::Country {
            &[2, 1, 2]
        } else {
            &[3, 3, 2]
        })
    } else {
        1
    };
    let top = w.size.y;
    if sprit > 0.0 {
        let p = l.point(1.0, l.top(1.0, true));
        let r = 0.006 * long;
        let to = DVec3::new(0.0, p.y + sprit * 0.45, l.front + sprit);
        w.m.pole(
            TRIM,
            o,
            DVec3::new(0.0, p.y - 0.1, p.z - sprit * 0.7),
            to,
            r * 1.2,
            r * 0.6,
        );
        w.m.solid(
            at(0.0, p.y + sprit * 0.2, l.front + sprit / 2.0),
            2.0 * r,
            2.0 * r,
            sprit,
        );
    }
    if ship {
        for i in 0..masts {
            let t = if masts == 1 {
                0.5
            } else {
                f64::from(i) / f64::from(masts - 1)
            };
            // From the stern on; the greatest is the one amidships.
            let u = if masts == 1 { 0.5 } else { 0.17 + 0.61 * t };
            let share = 1.0 - 0.34 * (t - 0.52).abs() * 2.0 * f64::from(masts > 1);
            let foot = DVec3::new(0.0, l.deck(u, false), l.point(u, l.sheer).z);
            let high = foot.y + (top - foot.y) * share;
            let yard = l.half * if pointed { 1.7 } else { 1.5 } * share.sqrt();
            square_mast(w, foot, high, yard, 0.0085 * long * share.sqrt(), l, set);
        }
        if sprit > 0.0 && masts > 1 {
            // A jib from the foremast to the bowsprit.
            let z = l.point(0.78, l.sheer).z;
            let y = l.deck(0.78, false);
            let head = DVec3::new(0.0, y + (top - y) * 0.5, z + 0.3);
            let tack = DVec3::new(0.0, l.top(1.0, true) + sprit * 0.4, l.front + sprit * 0.92);
            w.line(head, tack, 0.02);
            if set > 0.15 {
                let clew = DVec3::new(0.0, l.top(0.95, true) + 0.8, z + (l.front - z) * 0.55);
                w.sail(
                    o,
                    [clew, tack, head, head],
                    DVec3::X * 0.5 * set,
                    DVec3::ONE,
                );
            }
        }
        if pointed {
            // Benches for those who row.
            for i in 0..8 {
                let u = 0.2 + 0.075 * f64::from(i);
                let y = l.deck(u, false) + 0.42;
                let p = l.point(u, y);
                w.m.board(TRIM, at(0.0, y, p.z), 2.0 * (p.x - l.thick), 0.05, 0.28);
                for s in [-1.0, 1.0] {
                    w.m.spot(
                        "seat",
                        Use::Sit,
                        at(s * p.x * 0.55, y + 0.025, p.z).yaw(PI),
                        DVec3::new(0.6, 0.95, 0.4),
                    );
                }
            }
        } else {
            ports(w, l);
        }
        let u = 0.12;
        let p = l.point(u, l.sheer);
        w.helm(at(0.0, l.deck(u, false) + 0.02 * l.half, p.z), 0.55);
        // Down to the main deck from those raised.
        for (u, by, way) in [(l.aft[0], l.aft[1], 1.0), (l.fore[0], l.fore[1], -1.0)] {
            if by <= 0.0 {
                continue;
            }
            let z = l.point(u, l.sheer).z;
            let y = l.sheer - l.well;
            let steps = (by / 0.24).ceil() as u32;
            for s in [-1.0, 1.0] {
                for i in 0..steps {
                    let t = (f64::from(i) + 0.5) / f64::from(steps);
                    w.m.board(
                        TRIM,
                        at(s * l.half * 0.5, y + by * t, z + way * (1.0 - t) * by * 0.8),
                        0.8,
                        0.05,
                        0.26,
                    );
                }
                let run = by * 0.8;
                w.m.solid(
                    at(s * l.half * 0.5, y + by / 2.0, z + way * run / 2.0)
                        .pitch(way * atan2(by, run)),
                    0.8,
                    0.05,
                    hypot(by, run),
                );
            }
        }
        return;
    }
    // A yacht or a smack: a main on its boom, and a jib.
    let u = 0.58;
    let foot = DVec3::new(0.0, l.deck(u, false), l.point(u, l.sheer).z);
    let r = 0.0075 * long;
    w.m.pole(TRIM, o, foot, DVec3::new(0.0, top, foot.z), r, r * 0.6);
    let tall = top - foot.y;
    w.m.collide(
        at(0.0, foot.y + tall / 2.0, foot.z),
        Shape::Cylinder(r, tall),
    );
    w.m.spot(
        "masthead",
        Use::Mount,
        at(0.0, top, foot.z),
        DVec3::splat(0.1),
    );
    let deck = l.deck(0.4, false);
    let head = 0.62 + long * 0.035;
    let cabin_z = l.point(0.5, l.sheer).z;
    let wide = l.half * 1.05;
    let wall = if w.make() == Make::Rustic {
        paint
    } else {
        DVec3::splat(0.68)
    };
    w.m.tint = wall;
    let house = DVec3::new(wide, head, long * 0.3);
    let ring = |t: f64| -> Vec<DVec3> {
        rounded(
            DVec2::new(house.x * (1.0 - 0.16 * t), house.z * (1.0 - 0.1 * t)) / 2.0,
            0.12,
            2,
        )
        .into_iter()
        .rev()
        .map(|p| DVec3::new(p.x, head * t, p.y))
        .collect()
    };
    let grain = super::maker::Grain::Axis(DVec3::Y);
    let c = at(0.0, deck, cabin_z);
    w.m.skin(
        MAIN,
        c,
        &[ring(0.0), ring(0.94), ring(1.0)],
        &[],
        [false, true],
        grain,
    );
    w.m.tint = DVec3::ONE;
    for s in [-1.0, 1.0] {
        for i in 0..3 {
            w.m.board(
                GLASS,
                c.go(
                    s * wide * 0.468,
                    head * 0.58,
                    house.z * 0.27 * (f64::from(i) - 1.0),
                )
                .roll(s * 0.13),
                0.02,
                head * 0.3,
                house.z * 0.17,
            );
        }
    }
    w.m.solid(c.go(0.0, head / 2.0, 0.0), wide, head, house.z);
    let gooseneck = DVec3::new(0.0, deck + head + 0.35, foot.z - r);
    let boom = (foot.z - l.back) * 0.86;
    w.m.moving("boom", false, gooseneck, DVec3::Y, 1.2);
    let end = gooseneck - DVec3::Z * boom;
    w.m.pole(TRIM, o, gooseneck, end, r * 0.7, r * 0.55);
    let gaff = matches!(w.make(), Make::Rustic | Make::Country);
    let high = DVec3::new(0.0, top - tall * if gaff { 0.24 } else { 0.03 }, foot.z - r);
    let peak = if gaff {
        DVec3::new(0.0, top - tall * 0.05, foot.z - boom * 0.55)
    } else {
        high - DVec3::Z * 0.12
    };
    if set > 0.15 {
        let up = DVec3::Y * 0.08;
        let k = |p: DVec3| gooseneck + (p - gooseneck) * DVec3::new(1.0, set, 1.0);
        w.sail(
            o,
            [end + up, gooseneck + up, k(high), k(peak)],
            DVec3::X * 0.07 * boom,
            DVec3::ONE,
        );
        if gaff {
            w.m.pole(
                TRIM,
                o,
                k(high),
                k(peak) + DVec3::Y * 0.04,
                r * 0.5,
                r * 0.4,
            );
        }
    } else {
        w.m.swept(
            SOFT,
            o,
            &[gooseneck + DVec3::Y * 0.12, end + DVec3::Y * 0.1],
            &super::maker::circle(0.12, 7),
            DVec3::Y,
            false,
            &|t| 1.0 - 0.4 * t,
        );
    }
    w.m.on = None;
    let tack = DVec3::new(
        0.0,
        l.top(1.0, true) + sprit * 0.45 + 0.05,
        l.front + sprit * 0.95 - 0.1,
    );
    let hounds = DVec3::new(0.0, top - tall * 0.13, foot.z + r);
    w.line(hounds, tack, 0.006);
    if set > 0.15 {
        let clew = DVec3::new(0.0, l.top(0.7, false) + 0.35, foot.z + 0.25);
        let head = tack.lerp(hounds, 0.9 * set);
        w.sail(
            o,
            [clew, tack, head, head],
            DVec3::X * 0.05 * long,
            DVec3::ONE,
        );
    }
    w.line(
        DVec3::new(0.0, top, foot.z),
        DVec3::new(0.0, l.top(0.0, true), l.back + 0.05),
        0.006,
    );
    for s in [-1.0, 1.0] {
        let p = l.point(u - 0.03, l.top(u - 0.03, false));
        w.line(
            DVec3::new(0.0, top - tall * 0.1, foot.z),
            DVec3::new(s * p.x, p.y, p.z),
            0.006,
        );
        // Benches either side of the well.
        let q = l.point(0.2, deck);
        let a = at(s * q.x * 0.55, deck, q.z);
        w.m.board(TRIM, a.go(0.0, 0.2, 0.0), q.x * 0.42, 0.4, long * 0.2);
        w.m.spot(
            "seat",
            Use::Sit,
            a.go(0.0, 0.4, 0.0).yaw(-s * FRAC_PI_2),
            DVec3::new(long * 0.2, 0.95, 0.4),
        );
    }
    // The tiller.
    let z = l.back + 0.12;
    let y = l.top(0.0, false) + 0.12;
    w.m.moving("tiller", false, DVec3::new(0.0, y, z), DVec3::Y, 0.6);
    w.m.beam(
        TRIM,
        o,
        DVec3::new(0.0, y - 0.1, z),
        DVec3::new(0.0, y + 0.1, z + 0.12 * long),
        DVec2::splat(0.05),
        DVec2::splat(0.032),
    );
    w.m.spot(
        "tiller",
        Use::Hold,
        at(0.0, y + 0.09, z + 0.11 * long),
        DVec3::splat(0.08),
    );
    w.m.on = None;
}

/// Gunports with their lids along both sides, and lights across the stern.
fn ports(w: &mut Work<'_>, l: &Lines) {
    let long = l.front - l.back;
    let n = ((long / 3.4) as u32).clamp(2, 14);
    let side = 0.62_f64.min(l.sheer * 0.16);
    for i in 0..n {
        let u = 0.17 + 0.6 * f64::from(i) / f64::from(n - 1);
        let y = l.line(u) - l.well * 0.9 - side * 0.6;
        let y = y.max(l.water + side);
        let (p, q) = (l.point(u, y), l.point(u, y + 0.1));
        let fore = l.point(u + 0.01, y);
        let turn = atan2(fore.x - p.x, fore.z - p.z);
        let lean = atan2(q.x - p.x, 0.1);
        for s in [-1.0, 1.0] {
            let a = at(s * p.x, y, p.z).yaw(s * turn).roll(-s * lean);
            w.m.tint = DVec3::splat(0.16);
            w.m.board(METAL, a, 0.05, side, side);
            w.m.tint = DVec3::ONE;
            w.m.fine(|m| {
                m.board(
                    TRIM,
                    a.go(s * side * 0.36, side * 0.56, 0.0).roll(s * 0.35),
                    side * 0.8,
                    0.06,
                    side * 1.04,
                );
            });
            w.m.spot(
                "gun",
                Use::Mount,
                at(s * (p.x - l.thick - 1.1), l.deck(u, false), p.z).yaw(s * FRAC_PI_2),
                DVec3::new(1.4, 1.2, 2.2),
            );
        }
    }
    // Wales: heavy bands under and over the ports.
    for k in [-1.05, 0.9] {
        for s in [-1.0, 1.0] {
            let path: Vec<DVec3> = (0..=14)
                .map(|i| {
                    let u = 0.985 * f64::from(i) / 14.0;
                    let y = l.line(u) - l.well * 0.9 - side * 0.6 + side * k;
                    let p = l.point(u, y);
                    DVec3::new(s * p.x, y, p.z)
                })
                .collect();
            let band = rounded(DVec2::new(0.07, 0.09), 0.02, 1);
            w.m.swept(
                TRIM,
                at(0.0, 0.0, 0.0),
                &path,
                &band,
                DVec3::Y,
                false,
                &|_| 1.0,
            );
        }
    }
    let rows = if l.aft[1] > 1.6 { 2 } else { 1 };
    for r in 0..rows {
        let y = l.line(0.0) - 0.5 + f64::from(r) * l.aft[1] * 0.56;
        let p = l.point(0.0, y);
        let n = 5;
        for i in 0..n {
            let x = p.x * 1.6 * ((f64::from(i) + 0.5) / f64::from(n) - 0.5);
            let a = at(x, y, p.z - 0.02);
            let (wide, tall) = (p.x * 0.22, l.aft[1] * 0.34);
            w.m.board(TRIM, a, wide * 1.2, tall * 1.16, 0.06);
            w.m.board(GLASS, a.go(0.0, 0.0, -0.025), wide, tall, 0.03);
        }
    }
}

fn freighter(w: &mut Work<'_>, l: &Lines) {
    let long = l.front - l.back;
    let deck = l.deck(0.5, false);
    let up = w.size.y - deck;
    // The house stands aft.
    let z = l.back + long * 0.13;
    let floors = ((up * 0.72 / 2.8).round() as u32).max(1);
    let tall = up * 0.74;
    let house = DVec3::new(l.half * 1.5, tall, (long * 0.13).max(4.0));
    w.cabin(at(0.0, deck, z), house, DVec3::splat(0.66), floors);
    w.m.spot(
        "helm",
        Use::Stand,
        at(
            0.0,
            deck + tall * (1.0 - 1.0 / f64::from(floors)),
            z + house.z * 0.2,
        ),
        DVec3::new(0.8, 1.9, 0.8),
    );
    let band = w.dye(1.0);
    let stack = at(0.0, deck + tall * 0.8, l.back + long * 0.055);
    let r = l.half * 0.17;
    w.m.beam(
        METAL,
        stack.go(0.0, -tall * 0.8, 0.0),
        DVec3::ZERO,
        DVec3::new(0.0, tall * 0.62, 0.0),
        DVec2::new(r * 2.6, r * 3.0),
        DVec2::new(r * 2.6, r * 3.0),
    );
    for (y, h, c) in [
        (-0.2, 0.14, DVec3::splat(0.6)),
        (-0.06, 0.12, band),
        (0.06, 0.05, DVec3::splat(0.03)),
    ] {
        w.m.tint = c;
        w.m.turned(
            MAIN,
            stack.go(0.0, tall * y, 0.0),
            &[(r, 0.0), (r * 0.97, tall * h)],
        );
    }
    w.m.tint = DVec3::ONE;
    w.m.spot(
        "funnel",
        Use::Emit,
        stack.go(0.0, tall * 0.12, 0.0),
        DVec3::splat(r),
    );
    // A mast on the house makes up the height.
    let roof = deck + tall;
    w.m.pole(
        METAL,
        at(0.0, 0.0, z),
        DVec3::new(0.0, roof, 0.0),
        DVec3::new(0.0, w.size.y, 0.0),
        0.16,
        0.07,
    );
    w.m.collide(
        at(0.0, (roof + w.size.y) / 2.0, z),
        Shape::Cylinder(0.16, w.size.y - roof),
    );
    // Holds, or boxes stacked over them.
    let (from, to) = (z + house.z / 2.0 + 2.0, l.point(0.86, l.sheer).z);
    let bays = (((to - from) / 13.4) as u32).max(1);
    let each = (to - from) / f64::from(bays);
    w.coloured(GOODS, Stuff::Enamel, DVec3::ONE);
    let high = 4;
    let paints = [
        rgb(0.3, 0.05, 0.035),
        rgb(0.03, 0.1, 0.25),
        rgb(0.42, 0.2, 0.03),
        rgb(0.06, 0.18, 0.1),
        rgb(0.45, 0.45, 0.43),
        rgb(0.12, 0.13, 0.15),
    ];
    for b in 0..bays {
        let mid = from + each * (f64::from(b) + 0.5);
        let lid = deck + 0.9;
        let bow = l.along(mid + each * 0.45, deck);
        let room = (l.point(bow, deck).x - 0.7).min(l.half * 0.86);
        w.m.board(
            TRIM,
            at(0.0, deck + 0.45, mid),
            l.half * 1.72,
            0.9,
            each * 0.9,
        );
        w.m.solid(at(0.0, deck + 0.45, mid), 2.0 * room, 0.9, each * 0.9);
        w.m.spot(
            "hold",
            Use::Put,
            at(0.0, lid, mid),
            DVec3::new(2.0 * room, up * 0.6, each * 0.9),
        );
        let across = (2.0 * room / 2.5) as i32;
        let box_long = 12.2_f64.min(each * 0.92);
        let mut most = 0.0_f64;
        for i in 0..across {
            let full = (w.d.filled * f64::from(high) + w.m.stray(0.9)).round();
            let layers = if w.d.filled > 0.0 {
                full.clamp(0.0, f64::from(high))
            } else {
                0.0
            };
            let x = 2.5 * (f64::from(i) - f64::from(across - 1) / 2.0);
            for k in 0..layers as i32 {
                w.m.tint = w.m.pick(&paints);
                w.m.board(
                    GOODS,
                    at(x, lid + 2.6 * (f64::from(k) + 0.5), mid),
                    2.42,
                    2.56,
                    box_long,
                );
            }
            most = most.max(layers);
        }
        w.m.tint = DVec3::ONE;
        if most > 0.0 {
            w.m.solid(
                at(0.0, lid + 1.3 * most, mid),
                2.5 * f64::from(across),
                2.6 * most,
                box_long,
            );
        }
    }
    // Two cranes to work the holds of one that carries no boxes.
    if w.d.filled == 0.0 {
        for k in [0.34, 0.68] {
            let c = l.back + long * k;
            let post = up * 0.5;
            w.m.pole(
                METAL,
                at(0.0, deck, c),
                DVec3::ZERO,
                DVec3::new(0.0, post, 0.0),
                0.55,
                0.45,
            );
            w.m.moving(
                "crane",
                false,
                DVec3::new(0.0, deck + post, c),
                DVec3::Y,
                PI,
            );
            w.m.board(MAIN, at(0.0, deck + post + 0.7, c), 2.0, 1.6, 2.4);
            w.m.beam(
                METAL,
                at(0.0, deck + post + 0.6, c),
                DVec3::new(0.0, 0.0, 1.0),
                DVec3::new(0.0, up * 0.12, each * 1.1),
                DVec2::new(0.7, 0.6),
                DVec2::new(0.35, 0.3),
            );
            w.m.on = None;
        }
    }
    screw(
        w,
        DVec3::new(0.0, l.water * 0.4, l.back + l.rake[0] * 0.25),
        l.water * 0.3,
    );
}
