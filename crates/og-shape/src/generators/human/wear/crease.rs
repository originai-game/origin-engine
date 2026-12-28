//! The folds of cloth at rest. Where a joint or a seam leaves more cloth than
//! there is way for it, the cloth lies in folds across the way it is pressed.
//! Each is laid by itself: a slightly bent plane that cuts the cloth, so one
//! round a sleeve closes on itself and one from the armpit runs straight. They
//! are heights over the smooth cloth, known at any point of it.
use super::fit::{mix, smooth};
use glam::{DMat3, DVec3};
use og_core::math::double::{cos, exp, ln, sin};
use std::f64::consts::TAU;

/// How high the broad folds are, as a share of what their width gives.
const BILLOW: f64 = 0.42;

/// Random numbers from 0 to 1 (splitmix64).
pub(super) struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as f64 / u64::MAX as f64
    }

    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        mix(lo, hi, self.next())
    }
}

/// Smooth unevenness about 0, mostly within 1, from waves of one length.
pub(super) struct Uneven(Vec<(DVec3, f64)>);

impl Uneven {
    pub fn new(seed: u64, length: f64) -> Self {
        let mut dice = Dice::new(seed);
        let wave = |_| {
            let (up, turn) = (dice.within(-1.0, 1.0), dice.next() * TAU);
            let flat = (1.0 - up * up).max(0.0).sqrt();
            let way = DVec3::new(flat * cos(turn), up, flat * sin(turn));
            (
                way * (TAU / (length * dice.within(0.75, 1.25))),
                dice.next() * TAU,
            )
        };
        Self((0..8).map(wave).collect())
    }

    pub fn at(&self, p: DVec3) -> f64 {
        let sum: f64 = self
            .0
            .iter()
            .map(|(way, from)| sin(way.dot(p) + from))
            .sum();
        sum / 2.0
    }
}

/// A point of the cloth that folds can start at.
pub(super) struct Point {
    pub at: DVec3,
    pub out: DVec3,
    /// What the cloth there is longer by in each direction, as a share.
    pub excess: DMat3,
}

/// One fold: `across` it, `half` its width and `long` half its length.
struct Fold {
    at: DVec3,
    out: DVec3,
    across: DVec3,
    half: f64,
    long: f64,
    high: f64,
    /// How much steeper its near side is.
    lean: f64,
    bent: f64,
}

impl Fold {
    fn reach(&self) -> f64 {
        self.long + self.half * 3.0
    }
}

/// Folds of about one width.
struct Size {
    all: Vec<Fold>,
    bend: Uneven,
    width: f64,
}

/// The folds of a garment: those its mesh is bent into, and with them the
/// creases between that only light shows.
pub(super) struct Folds {
    /// Broad and low, they tie the others together.
    billows: Size,
    wide: Size,
    fine: Size,
    /// How sharp a ridge is, 0 to 1.
    crisp: f64,
}

/// The folds near a face, by their places in each size.
pub(super) struct Near([Vec<u32>; 3]);

/// The direction in which `m` is most, and how much that is.
fn most(m: &DMat3, out: DVec3) -> (DVec3, f64) {
    let mut v = m.x_axis + m.y_axis * 0.83 + m.z_axis * 0.61 + out.any_orthogonal_vector() * 1e-6;
    for _ in 0..12 {
        v = (*m * v).normalize_or(v);
    }
    (v, v.dot(*m * v))
}

impl Size {
    /// Lays folds of about `width` over `cloth`, the most pressed of it first.
    fn lay(cloth: &[Point], width: f64, seed: u64) -> Self {
        let mut dice = Dice::new(seed);
        let mut order: Vec<(f64, usize, DVec3, f64)> = cloth
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let (way, much) = most(&p.excess, p.out);
                (much * dice.within(0.35, 1.0), i, way, much)
            })
            .filter(|o| o.3 > 0.007)
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut all: Vec<Fold> = Vec::new();
        for (_, i, way, much) in order {
            let p = &cloth[i];
            let free = all.iter().all(|f| {
                let d = p.at - f.at;
                let across = d.dot(f.across).abs();
                let along = (d.length_squared() - across * across).max(0.0).sqrt();
                let turned = f.across.dot(way).abs();
                across > (f.half + width * 0.5) * mix(0.55, 0.95, turned) || along > f.long * 0.8
            });
            if !free {
                continue;
            }
            // Folds beside each other lean both ways, so they run together.
            let side = p.out.cross(way);
            let tilt = dice.within(0.08, 0.75) * if dice.next() < 0.5 { -1.0 } else { 1.0 };
            let half = width * 0.5 * dice.within(0.55, 1.5);
            let across = (way + side * tilt).normalize_or(way);
            // It runs both ways until it meets another.
            let run = p.out.cross(across);
            // The body bends away from a long one, however wide.
            let reach = (half * dice.within(4.5, 10.0)).min(dice.within(0.12, 0.2));
            let ends = [1.0, -1.0].map(|sign| {
                let wants = reach * dice.within(0.7, 1.3);
                let step = half * 0.4;
                let mut to = 0.0;
                while to < wants {
                    let q = p.at + run * (sign * (to + step));
                    let meets = all.iter().any(|f| {
                        let d = q - f.at;
                        let x = d.dot(f.across);
                        let y = (d.length_squared() - x * x).max(0.0).sqrt();
                        x.abs() < f.half * 1.1 && y < f.long * 0.95 && p.out.dot(f.out) > 0.2
                    });
                    if meets {
                        break;
                    }
                    to += step;
                }
                to
            });
            let long = (ends[0] + ends[1]) * 0.5;
            if long < half * 1.3 {
                continue;
            }
            all.push(Fold {
                at: p.at + run * ((ends[0] - ends[1]) * 0.5),
                out: p.out,
                across,
                half,
                long,
                // Cloth longer by e lies in waves this high.
                high: half * 2.0 * 0.5 * much.min(0.35).sqrt() * dice.within(0.4, 1.15),
                lean: dice.within(-0.35, 0.35),
                bent: dice.within(0.5, 1.4) * if dice.next() < 0.5 { -1.0 } else { 1.0 },
            });
        }
        Self {
            all,
            bend: Uneven::new(seed ^ 0xB3, width * 3.4),
            width,
        }
    }

    /// How high the cloth stands at a point of it that faces `out`.
    fn height<'a>(
        &self,
        folds: impl Iterator<Item = &'a Fold>,
        crisp: f64,
        p: DVec3,
        out: DVec3,
    ) -> f64 {
        let bend = self.bend.at(p) * self.width * 0.22;
        let mut sum = 0.0;
        for f in folds {
            let d = p - f.at;
            let far = d.length_squared();
            if far > f.reach() * f.reach() {
                continue;
            }
            // It dies out round a limb, or it would be a ring.
            let facing = smooth((out.dot(f.out) + 0.1) / 0.75);
            let x = d.dot(f.across);
            let y = (far - x * x).max(0.0).sqrt() / f.long;
            if y >= 1.0 || facing == 0.0 {
                continue;
            }
            // It is narrow where it ends.
            let taper = 1.0 - y * y;
            let half = f.half * mix(0.6, 1.0, taper);
            let t = (x + bend * f.bent) / half;
            let t = t * (1.0 + f.lean * t.clamp(-1.0, 1.0));
            // A ridge with a hollow on each side.
            let sharp = exp(-((t * t * 5.0 + 0.03).sqrt() - 0.173) * 1.2);
            let ridge = mix(exp(-t * t * 2.6), sharp, 0.1 + 0.4 * crisp);
            let hollow = exp(-t * t * 0.55);
            sum += f.high * facing * taper * taper.sqrt() * (ridge * 1.35 - hollow * 0.62);
        }
        sum
    }
}

impl Folds {
    /// Lays the folds of `cloth` that is `stiff`, 0 to 1: board has none.
    pub fn lay(cloth: &[Point], stiff: f64, seed: u64) -> Self {
        let cloth = if stiff < 1.0 { cloth } else { &[] };
        // Stiffness goes with the cube of the thickness, the folds' width
        // with less: soft cloth is all small folds, stiff cloth has a few.
        let width = mix(0.03, 0.2, exp(1.7 * ln(stiff.max(1e-6))));
        Self {
            billows: Size::lay(cloth, width * 2.3, seed ^ 0x3C),
            wide: Size::lay(cloth, width, seed),
            fine: Size::lay(cloth, width * 0.42, seed ^ 0x77),
            crisp: stiff,
        }
    }

    /// How high the mesh stands over the smooth cloth. Its ridges are round:
    /// a sharp one that crosses the mesh's grain would be a saw's edge.
    pub fn wide(&self, p: DVec3, out: DVec3) -> f64 {
        self.billows.height(self.billows.all.iter(), 0.0, p, out) * BILLOW
            + self.wide.height(self.wide.all.iter(), 0.0, p, out)
    }

    pub fn none(&self) -> bool {
        [&self.billows, &self.wide, &self.fine]
            .iter()
            .all(|s| s.all.is_empty())
    }

    /// The folds that reach within `by` of `p`.
    pub fn near(&self, p: DVec3, by: f64) -> Near {
        Near([&self.billows, &self.wide, &self.fine].map(|s| {
            let own = s.all.iter().enumerate();
            own.filter(|(_, f)| f.at.distance(p) < f.reach() + by)
                .map(|(i, _)| i as u32)
                .collect()
        }))
    }

    /// How high the cloth stands with every crease, by the folds near `p`.
    pub fn whole(&self, near: &Near, p: DVec3, out: DVec3) -> f64 {
        let of = |s: &Size, near: &[u32], crisp: f64| {
            let folds = near.iter().map(|&i| &s.all[i as usize]);
            s.height(folds, crisp, p, out)
        };
        // Stiff cloth has few small ones.
        of(&self.billows, &near.0[0], 0.0) * BILLOW
            + of(&self.wide, &near.0[1], self.crisp)
            + of(&self.fine, &near.0[2], self.crisp) * mix(0.8, 0.15, self.crisp)
    }
}

/// The creases of a garment as a normal map over its unrolled cloth.
#[derive(Clone, Debug, PartialEq)]
pub struct Creases {
    /// Texels a side, and RGBA rows from the top.
    pub side: u32,
    pub rgba: Vec<u8>,
}

/// A height that comes to rest `deep` under the smooth cloth.
pub(super) fn sunk(high: f64, deep: f64) -> f64 {
    if high >= 0.0 {
        high
    } else {
        high * deep / (deep - high)
    }
}

/// A corner of a face to bake.
#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub uv: [f64; 2],
    /// The smooth cloth, its way out, how far it can sink and is held.
    pub laid: DVec3,
    pub out: DVec3,
    pub deep: f64,
    pub held: f64,
    /// The mesh's normal, and the way u runs there.
    pub normal: DVec3,
    pub along: DVec3,
}

/// Bakes what `folds` have that the mesh lacks.
pub(super) fn bake(folds: &Folds, faces: &[[Corner; 3]], side: u32, span: f64) -> Creases {
    let n = side as usize;
    #[derive(Clone, Copy)]
    struct Texel {
        at: DVec3,
        out: DVec3,
        normal: DVec3,
        along: DVec3,
        high: f64,
    }
    let mut seen: Vec<Option<Texel>> = vec![None; n * n];
    for f in faces {
        let uv = f.map(|c| c.uv.map(|x| x * n as f64));
        let side_of = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
            (a[0] - p[0]) * (b[1] - p[1]) - (a[1] - p[1]) * (b[0] - p[0])
        };
        let area = side_of(uv[1], uv[2], uv[0]);
        if area.abs() < 1e-9 {
            continue;
        }
        let bound = |k: usize| {
            let (lo, hi) = uv
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), c| {
                    (a.min(c[k]), b.max(c[k]))
                });
            (
                (lo - 1.0).max(0.0) as usize,
                ((hi + 1.0).max(0.0) as usize).min(n - 1),
            )
        };
        let middle = (f[0].laid + f[1].laid + f[2].laid) / 3.0;
        let far = f
            .iter()
            .map(|c| c.laid.distance(middle))
            .fold(0.0, f64::max);
        let near = folds.near(middle, far);
        for y in bound(1).0..=bound(1).1 {
            for x in bound(0).0..=bound(0).1 {
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let w = [
                    side_of(uv[1], uv[2], p) / area,
                    side_of(uv[2], uv[0], p) / area,
                    side_of(uv[0], uv[1], p) / area,
                ];
                if w.iter().any(|w| *w < -1e-6) {
                    continue;
                }
                let sum = |of: &dyn Fn(&Corner) -> DVec3| -> DVec3 {
                    f.iter().zip(w).map(|(c, w)| of(c) * w).sum()
                };
                let one = |of: &dyn Fn(&Corner) -> f64| -> f64 {
                    f.iter().zip(w).map(|(c, w)| of(c) * w).sum()
                };
                let at = sum(&|c| c.laid);
                let out = sum(&|c| c.out).normalize_or(f[0].out);
                let high = folds.whole(&near, at, out) * (1.0 - one(&|c| c.held));
                seen[y * n + x] = Some(Texel {
                    at,
                    out,
                    normal: sum(&|c| c.normal).normalize_or(out),
                    along: sum(&|c| c.along),
                    high: sunk(high, one(&|c| c.deep)),
                });
            }
        }
    }
    let mut rgba = [128u8, 128, 255, 255].repeat(n * n);
    let mut done = vec![false; n * n];
    for y in 0..n {
        for x in 0..n {
            let Some(own) = seen[y * n + x] else { continue };
            // Texels beside it on the same cloth; the far ends of a chart
            // that lie by each other are not.
            let step = |a: Option<usize>, b: Option<usize>| -> Option<(DVec3, f64)> {
                let find = |i: Option<usize>| {
                    let t = i.and_then(|i| seen[i]);
                    t.filter(|t| t.at.distance(own.at) < 12.0 * span / n as f64)
                };
                let (a, b) = (find(a).unwrap_or(own), find(b).unwrap_or(own));
                let d = b.at - a.at;
                (d.length_squared() > 1e-14).then_some((d, b.high - a.high))
            };
            let i = y * n + x;
            let u = step((x > 0).then(|| i - 1), (x + 1 < n).then_some(i + 1));
            let v = step((y > 0).then(|| i - n), (y + 1 < n).then_some(i + n));
            let (Some((u, hu)), Some((v, hv))) = (u, v) else {
                continue;
            };
            // The slope of the height over the smooth cloth.
            let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
            let all = uu * vv - uv * uv;
            if all < uu * vv * 0.02 {
                continue;
            }
            let slope = (u * (hu * vv - hv * uv) + v * (hv * uu - hu * uv)) / all;
            let slope = slope / (slope.length() / 1.3).max(1.0);
            let fold = (own.out - slope).normalize_or(own.out);
            let across = (own.along - own.normal * own.along.dot(own.normal)).normalize_or_zero();
            let up = own.normal.cross(across);
            // The maps' v runs down and their green up.
            let up = if up.dot(v) > 0.0 { -up } else { up };
            let t = [
                fold.dot(across),
                fold.dot(up),
                fold.dot(own.normal).max(0.05),
            ];
            for (k, x) in t.iter().enumerate() {
                rgba[i * 4 + k] = ((x * 0.5 + 0.5) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            }
            done[i] = true;
        }
    }
    // What lies past the cloth's edges goes on as it, for the smaller mips.
    for _ in 0..6 {
        let was = done.clone();
        for i in 0..n * n {
            if was[i] {
                continue;
            }
            let (x, y) = (i % n, i / n);
            let beside = [
                (x > 0).then(|| i - 1),
                (x + 1 < n).then_some(i + 1),
                (y > 0).then(|| i - n),
                (y + 1 < n).then_some(i + n),
            ];
            if let Some(k) = beside.into_iter().flatten().find(|&k| was[k]) {
                rgba.copy_within(k * 4..k * 4 + 4, i * 4);
                done[i] = true;
            }
        }
    }
    Creases { side, rgba }
}
