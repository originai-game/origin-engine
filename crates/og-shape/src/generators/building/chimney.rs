//! Chimneys along a pitched roof's ridges: a stack through the slopes, a
//! cap standing out round its head and pots on it, every size the game's.

use glam::{DVec2, DVec3};
use og_core::math::double;
use og_core::rng::Rng;

use super::acc::{Acc, SOLID, at, dir};
use super::rooms::inside;
use super::trim::{self, DRAWN};
use crate::generators::lathe::{Lathe, lathe};

/// The ridge a house wants per stack when the game says no number (m).
const APART: f64 = 9.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Chimneys {
    /// How many, as far as the ridges have room; none: by the ridge's length
    /// on walls of panels, and none on stonework.
    pub count: Option<u32>,
    /// A stack's size along the ridge and across it.
    pub width: f64,
    pub depth: f64,
    /// Metres it stands above the highest roof it comes through.
    pub height: f64,
    /// Metres the outermost stand in from the walls their ridge ends over.
    pub inset: f64,
    /// Its cap's thickness, and how far it stands out (a thickness of 0: none).
    pub cap: f64,
    pub projection: f64,
    /// Pots on each; none: as many as stand clear of each other.
    pub pots: Option<u32>,
    pub pot_height: f64,
    pub pot_radius: f64,
    /// The labels of the stack with its cap, and of the pots.
    pub label: String,
    pub pot_label: String,
}

/// The slopes of a roof, in plan coordinates and height.
struct Slopes(Vec<Vec<DVec3>>);

impl Slopes {
    /// The highest slope over plan point `q`.
    fn at(&self, q: DVec2) -> Option<f64> {
        self.0
            .iter()
            .filter_map(|s| {
                let plan: Vec<DVec2> = s.iter().map(|p| p.truncate()).collect();
                let n = (0..s.len())
                    .map(|i| s[i].cross(s[(i + 1) % s.len()]))
                    .sum::<DVec3>();
                (n.z.abs() > 1e-9 && inside(&plan, q))
                    .then(|| s[0].z - (n.truncate().dot(q - plan[0])) / n.z)
            })
            .max_by(f64::total_cmp)
    }

    /// The level lines no slope beside them rises above, each once.
    fn ridges(&self) -> Vec<[DVec2; 2]> {
        let mut out: Vec<[DVec2; 2]> = Vec::new();
        for s in &self.0 {
            let foot = s.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
            for i in 0..s.len() {
                let (p, q) = (s[i], s[(i + 1) % s.len()]);
                let (a, b) = (p.truncate(), q.truncate());
                if (p.z - q.z).abs() > 1e-6 || p.z < foot + 0.05 || a.distance(b) < 0.05 {
                    continue;
                }
                let across = (b - a).normalize().perp() * 0.05;
                let mid = (a + b) / 2.0;
                let higher = |m: DVec2| self.at(m).is_some_and(|y| y > p.z + 1e-6);
                let same = |r: &[DVec2; 2]| {
                    let near = |x: DVec2, y: DVec2| x.distance(y) < 1e-6;
                    (near(r[0], a) && near(r[1], b)) || (near(r[0], b) && near(r[1], a))
                };
                if !higher(mid + across) && !higher(mid - across) && !out.iter().any(same) {
                    out.push([a, b]);
                }
            }
        }
        out
    }

    fn peak(&self) -> Option<DVec2> {
        (self.0.iter().flatten())
            .max_by(|a, b| a.z.total_cmp(&b.z))
            .map(|p| p.truncate())
    }
}

/// Where stacks can stand along a ridge: the line of their middles, and the
/// way it runs.
struct Run {
    from: DVec2,
    along: DVec2,
    length: f64,
}

impl Chimneys {
    /// A stack's plan about `mid`, counter-clockwise, `more` metres wider all
    /// round.
    fn plan(&self, mid: DVec2, along: DVec2, more: f64) -> [DVec2; 4] {
        let (w, d) = (
            along * (self.width / 2.0 + more),
            along.perp() * (self.depth / 2.0 + more),
        );
        [mid - w - d, mid + w - d, mid + w + d, mid - w + d]
    }

    /// The stretch of a ridge over `walls` with room for a stack, moved in
    /// beside it where the ridge is the walls' own edge (a shed's).
    fn run(&self, walls: &[DVec2], [a, b]: [DVec2; 2]) -> Option<Run> {
        const STEP: f64 = 0.05;
        let along = (b - a).normalize();
        let side = along.perp() * (self.depth / 2.0 + STEP);
        [DVec2::ZERO, side, -side]
            .into_iter()
            .filter_map(|aside| {
                let steps = (a.distance(b) / STEP).floor() as usize;
                let fits = |k: usize| {
                    let mid = a + aside + along * (k as f64 * STEP);
                    (self.plan(mid, along, 0.0).iter()).all(|p| inside(walls, *p))
                };
                let first = (0..=steps).find(|k| fits(*k))?;
                let last = (first..=steps).take_while(|k| fits(*k)).last()?;
                // In from the walls, or as far as a short ridge lets it.
                let length = (last - first) as f64 * STEP;
                let inset = self.inset.min(length / 2.0);
                Some(Run {
                    from: a + aside + along * (first as f64 * STEP + inset),
                    along,
                    length: length - 2.0 * inset,
                })
            })
            .next()
    }

    /// Stands them on `slopes` (world polygons) over the top storey's
    /// `walls`; `bare` where the game's silence means none.
    pub(super) fn stand(
        &self,
        acc: &mut Acc,
        slopes: Vec<Vec<DVec3>>,
        walls: &[DVec2],
        bare: bool,
        seed: u64,
    ) -> Result<(), String> {
        if self.count.map_or(bare, |n| n == 0) {
            return Ok(());
        }
        for (v, what) in [
            (self.width, "width"),
            (self.depth, "depth"),
            (self.height, "height"),
            (self.pot_radius, "pot's radius"),
        ] {
            super::positive(v, &format!("a chimney's {what}"))?;
        }
        let slopes = Slopes(
            slopes
                .into_iter()
                .map(|s| s.iter().map(|p| DVec3::new(p.x, -p.z, p.y)).collect())
                .collect(),
        );
        let mut runs: Vec<Run> = (slopes.ridges().into_iter())
            .filter_map(|r| self.run(walls, r))
            .collect();
        if runs.is_empty() {
            // A pyramid's point; or, where a ridge falls along its length, as
            // near its high end, which is over a wall, as the walls carry one.
            let mid = walls.iter().copied().sum::<DVec2>() / walls.len() as f64;
            let along = (walls[1] - walls[0]).normalize();
            let carried = |p: &DVec2| {
                (self.plan(*p, along, self.projection).iter()).all(|c| inside(walls, *c))
            };
            runs.extend(slopes.peak().map(|peak| {
                Run {
                    from: (0..=100)
                        .map(|k| peak.lerp(mid, f64::from(k) / 100.0))
                        .find(carried)
                        .unwrap_or(mid),
                    along,
                    length: 0.0,
                }
            }));
        }
        runs.sort_by(|a, b| b.length.total_cmp(&a.length));
        let mut left = self.count.unwrap_or_else(|| {
            let longest = runs.first().map_or(0.0, |r| r.length);
            1 + u32::from(longest >= APART)
        });
        for r in &runs {
            let room = 1 + (r.length / (2.0 * self.width)).floor() as u32;
            let n = left.min(room);
            left -= n;
            for k in 0..n {
                let t = match n {
                    // One stands at either end.
                    1 => (seed >> 7 & 1) as f64,
                    _ => f64::from(k) / f64::from(n - 1),
                };
                let mid = r.from + r.along * (r.length * t);
                let mut rng = Rng::new(seed as u32).fork(&format!("chimney {mid}"));
                self.stack(acc, &slopes, mid, r.along, &mut rng);
            }
        }
        Ok(())
    }

    fn stack(&self, acc: &mut Acc, slopes: &Slopes, mid: DVec2, along: DVec2, rng: &mut Rng) {
        let q = self.plan(mid, along, 0.0);
        let roof: Vec<f64> = (q.iter().chain([&mid]))
            .filter_map(|p| slopes.at(*p))
            .collect();
        let low = roof.iter().copied().fold(f64::INFINITY, f64::min);
        let high = roof.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !low.is_finite() {
            return;
        }
        let head = high + self.height;
        let cap = self.cap.clamp(0.0, self.height);
        if acc.form.is_life() {
            acc.block(&self.label, q, head, low - 0.1, false);
        } else {
            self.stout(acc, mid, along, [low - 0.1, high, head], cap, rng);
        }
        if acc.form.is_life() && cap > 0.0 && self.projection > 0.0 {
            let wide = self.plan(mid, along, self.projection);
            acc.block(&self.label, wide, head + 0.002, head - cap, false);
            let level = |q: &[DVec2]| q.iter().map(|p| at(*p, head - cap)).collect::<Vec<_>>();
            let mut under = level(&wide);
            under.reverse();
            acc.poly(
                &self.label,
                &under,
                &[level(&q)],
                -DVec3::Y,
                &|p| DVec2::new(p.x, p.z),
                SOLID,
            );
        }
        let apart = 2.6 * self.pot_radius;
        let most = (self.width / apart).floor().max(1.0) as u32;
        let pots = if self.pot_height > 0.0 {
            self.pots.unwrap_or(most)
        } else {
            0
        };
        let pitch = self.width / f64::from(pots.max(1));
        for k in 0..pots {
            let s = (f64::from(k) + 0.5) * pitch - self.width / 2.0;
            self.pot(acc, mid + along * s, head);
        }
    }

    /// A stack as a style draws it, stopping a body as life's: stout, wider
    /// where it leaves the roof, its cap a thick slab on a collar, a few of
    /// its bricks standing out. `y`: its foot, the highest roof round it and
    /// its head.
    fn stout(
        &self,
        acc: &mut Acc,
        mid: DVec2,
        along: DVec2,
        [foot, roof, head]: [f64; 3],
        cap: f64,
        rng: &mut Rng,
    ) {
        let form = acc.form;
        acc.solid(None, self.plan(mid, along, 0.0), head, foot, false);
        let more = form.push(0.05, 0.25) * self.width.min(self.depth);
        let slab = |acc: &mut Acc, more: f64, y: [f64; 2]| {
            let [w, d] = [self.width, self.depth].map(|v| v / 2.0 + more);
            let span = [[-w, w], [-d, d], y];
            trim::soft_block(acc, &self.label, [mid, along, along.perp()], span, 0.0);
        };
        slab(acc, more, [foot, head - 0.5 * cap]);
        slab(acc, 2.0 * more + 0.05, [foot, roof + form.push(0.1, 0.35)]);
        let mut top = head - 0.5 * cap;
        if cap > 0.0 && self.projection > 0.0 {
            let out = more + self.projection;
            let under = top - 0.5 * cap - form.push(0.5, 1.0) * cap;
            slab(acc, 0.55 * out, [under, head - 0.5 * cap]);
            top = under;
            slab(acc, out, [head - form.push(1.0, 1.8) * cap, head]);
        }
        let q = self.plan(mid, along, more);
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            let (len, e) = (a.distance(b), (b - a).normalize());
            let y = [roof + form.push(0.1, 0.35), top];
            trim::bricks(acc, &self.label, [a, e, -e.perp()], len, y, &[], true, rng);
        }
    }

    /// A pot: tapering up to an open mouth.
    fn pot(&self, acc: &mut Acc, mid: DVec2, foot: f64) {
        const SIDES: usize = 10;
        let (r, h) = (self.pot_radius, self.pot_height);
        if !acc.form.is_life() {
            // Bellied, with a thick lip, and dark inside.
            let wide = acc.form.push(1.05, 1.5) * r;
            let points = [
                [0.9, -0.02],
                [1.0, 0.3],
                [0.84, 0.68],
                [1.06, 0.76],
                [1.08, 0.94],
                [0.92, 1.0],
                [0.66, 0.96],
                [0.6, 0.45],
                [0.0, 0.45],
            ]
            .map(|[x, y]| DVec2::new(x * wide, y * h));
            let mut m = lathe(&Lathe {
                points: points.to_vec(),
                segments: SIDES as u32,
                ..Lathe::default()
            });
            for p in &mut m.positions {
                let q = at(mid, foot + f64::from(p[1]));
                *p = [p[0] + q.x as f32, q.y as f32, p[2] + q.z as f32];
            }
            for uv in &mut m.uvs {
                *uv = [uv[0] * (6.0 * wide) as f32, uv[1] * (2.5 * h) as f32];
            }
            acc.add(&self.pot_label, &m);
            return;
        }
        let ring = |radius: f64, y: f64| -> Vec<DVec3> {
            (0..SIDES)
                .map(|k| {
                    let a = std::f64::consts::TAU * k as f64 / SIDES as f64;
                    at(mid + DVec2::new(double::cos(a), double::sin(a)) * radius, y)
                })
                .collect()
        };
        let head = foot + h;
        // Outside, the lip, and down inside to the dark.
        let rings = [
            ring(r, foot),
            ring(0.8 * r, head),
            ring(0.62 * r, head),
            ring(0.6 * r, head - 0.6 * h),
        ];
        for (i, w) in rings.windows(2).enumerate() {
            for k in 0..SIDES {
                let j = (k + 1) % SIDES;
                let quad = [w[0][k], w[0][j], w[1][j], w[1][k]];
                let a = std::f64::consts::TAU * (k as f64 + 0.5) / SIDES as f64;
                let out = dir(DVec2::new(double::cos(a), double::sin(a)));
                let n = [out, DVec3::Y, -out][i];
                let round = r * std::f64::consts::TAU * k as f64 / SIDES as f64;
                acc.poly(
                    &self.pot_label,
                    &quad,
                    &[],
                    n,
                    &|p| DVec2::new(round + (p - quad[0]).length().min(r), p.y - foot),
                    DRAWN,
                );
            }
        }
        acc.poly(
            &self.pot_label,
            &rings[3],
            &[],
            DVec3::Y,
            &|p| DVec2::new(p.x, p.z),
            DRAWN,
        );
    }
}
