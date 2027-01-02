//! Shoes built round their wearer's feet: a sole out of the foot's outline,
//! and an upper that rises from it over the instep to a collar.
use super::super::parts::Part;
use super::super::raster::draw;
use super::fit::{Body, mix, smooth};
use super::{Garment, Shoes, Worn};
use crate::generators::{finish, normalize, vertex_normals};
use glam::DVec3;
use og_core::math::double::{atan2, cos, sin};
use std::f64::consts::{PI, TAU};

/// Points round a shoe, from the heel, and rows up its upper.
const ROUND: usize = 112;
const ROWS: usize = 22;
/// The upper's stuff and its padding over the foot.
const PAD: f64 = 0.004;
/// A cell of the foot's height map, and the map's side in cells.
const CELL: f64 = 0.004;
const SIDE: usize = 128;
/// Skin so far under the collar is never seen.
const TUCK: f64 = 0.02;
/// How far ahead of the ankle trousers lie over a shoe, as a share of the way
/// to the ball of the foot: over the upper laces.
const UNDER: f64 = 0.8;
/// Half of the gap that laces cross, and of the stays beside it.
const THROAT: f64 = 0.011;
const STAY: f64 = 0.026;

/// Rings of `ROUND` points, each joined to the next.
#[derive(Default)]
struct Surface {
    at: Vec<DVec3>,
    faces: Vec<[u32; 3]>,
    uvs: Vec<[f64; 2]>,
}

impl Surface {
    /// Adds rings that rise or close in from the first to the last. The seam
    /// at the heel has its points twice.
    fn rings(&mut self, rings: &[Vec<DVec3>], keep: impl Fn(usize, usize) -> bool) {
        let first = self.at.len() as u32;
        let wide = ROUND as u32 + 1;
        let mut up = vec![0.0; ROUND + 1];
        for (r, ring) in rings.iter().enumerate() {
            let mut round = 0.0;
            for j in 0..=ROUND {
                let p = ring[j % ROUND];
                if j > 0 {
                    round += p.distance(rings[0][j - 1]).min(0.03);
                }
                if r > 0 {
                    up[j] += p.distance(rings[r - 1][j % ROUND]);
                }
                self.at.push(p);
                self.uvs.push([round, -up[j]]);
            }
        }
        for r in 0..rings.len() - 1 {
            for j in 0..ROUND {
                if keep(r, j) {
                    let a = first + r as u32 * wide + j as u32;
                    self.faces.push([a, a + 1, a + wide]);
                    self.faces.push([a + 1, a + wide + 1, a + wide]);
                }
            }
        }
    }

    /// A round cord through `line`, `up` off the surface under it.
    fn cord(&mut self, line: &[DVec3], up: &[DVec3], radius: f64) {
        const AROUND: u32 = 6;
        let first = self.at.len() as u32;
        let mut along = 0.0;
        for i in 0..line.len() {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
            let way = normalize(b - a);
            let n = normalize(up[i] - way * up[i].dot(way));
            let side = way.cross(n);
            if i > 0 {
                along += line[i].distance(line[i - 1]);
            }
            for k in 0..AROUND {
                let t = TAU * f64::from(k) / f64::from(AROUND);
                // Flat, as a woven lace is.
                self.at
                    .push(line[i] + (side * cos(t) * 1.7 + n * sin(t) * 0.8) * radius);
                self.uvs.push([radius * t, along]);
            }
        }
        for i in 0..line.len() as u32 - 1 {
            for k in 0..AROUND {
                let (a, b) = (
                    first + i * AROUND + k,
                    first + i * AROUND + (k + 1) % AROUND,
                );
                self.faces.push([a, a + AROUND, b]);
                self.faces.push([b, a + AROUND, b + AROUND]);
            }
        }
    }
}

/// One foot in the frame its shoe is built in.
struct Foot {
    /// Under the ankle, at the height of the foot's sole.
    middle: DVec3,
    ahead: DVec3,
    /// To the right of `-ahead` turned about the vertical.
    aside: DVec3,
    ball: f64,
    /// The top of the foot over a square about `middle`.
    top: Vec<f64>,
    skin: Vec<DVec3>,
}

impl Foot {
    fn new(b: &Body<'_>, side: usize) -> Self {
        let name = ["left", "right"][side];
        let ankle = b.head(&format!("{name}Foot"));
        let ball = b.head(&format!("{name}Toes"));
        let ahead = normalize(DVec3::new(ball.x - ankle.x, 0.0, ball.z - ankle.z));
        let own = |i: usize| b.feet[side][i] > 0.0;
        let skin: Vec<DVec3> = (0..b.rest.len())
            .filter(|&i| own(i))
            .map(|i| b.rest[i])
            .collect();
        let low = skin.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        let mut foot = Self {
            middle: DVec3::new(ankle.x, low, ankle.z),
            ahead,
            aside: DVec3::Y.cross(-ahead),
            ball: (ball - ankle).dot(ahead),
            top: Vec::new(),
            skin,
        };
        let faces: Vec<[u32; 3]> = b
            .faces
            .iter()
            .filter(|t| t.iter().all(|&i| own(i as usize)))
            .copied()
            .collect();
        let seen = draw(&faces, SIDE, SIDE, |i| {
            let p = b.rest[i as usize];
            let (x, z) = foot.cell(p);
            DVec3::new(x, z, -p.y)
        });
        let height = seen
            .depth
            .iter()
            .map(|d| if d.is_finite() { -d } else { low });
        foot.top = height.collect();
        // Bridges the toes and rounds the map.
        for pass in 0..10 {
            let was = foot.top.clone();
            for z in 1..SIDE - 1 {
                for x in 1..SIDE - 1 {
                    let i = z * SIDE + x;
                    let near = [was[i - 1], was[i + 1], was[i - SIDE], was[i + SIDE]];
                    let mean = (near.iter().sum::<f64>() + was[i] * 2.0) / 6.0;
                    let most = near.iter().copied().fold(was[i], f64::max);
                    foot.top[i] = if pass < 2 { most } else { mean };
                }
            }
        }
        foot
    }

    fn cell(&self, p: DVec3) -> (f64, f64) {
        let o = p - self.middle;
        let half = SIDE as f64 / 2.0;
        // The ankle is a quarter of the foot from its heel.
        (
            o.dot(self.aside) / CELL + half,
            o.dot(self.ahead) / CELL + half * 0.55,
        )
    }

    fn height(&self, p: DVec3) -> f64 {
        let (x, z) = self.cell(p);
        let most = SIDE as f64 - 1.001;
        let (x, z) = ((x - 0.5).clamp(0.0, most), (z - 0.5).clamp(0.0, most));
        let (i, j) = (x as usize, z as usize);
        let (tx, tz) = (x - i as f64, z - j as f64);
        let of = |i: usize, j: usize| self.top[j * SIDE + i];
        mix(
            mix(of(i, j), of(i + 1, j), tx),
            mix(of(i, j + 1), of(i + 1, j + 1), tx),
            tz,
        )
    }

    fn way(&self, turn: f64) -> DVec3 {
        self.aside * sin(turn) - self.ahead * cos(turn)
    }

    /// The outline of the sole, evenly round from the heel, flat.
    fn outline(&self, d: &Shoes) -> Vec<DVec3> {
        const TURNS: usize = 180;
        let low = self.middle.y;
        let ground: Vec<DVec3> = self
            .skin
            .iter()
            .filter(|p| p.y < low + 0.05)
            .copied()
            .collect();
        let length = |p: &DVec3| (*p - self.middle).dot(self.ahead);
        let toe = ground.iter().map(length).fold(0.0, f64::max);
        let heel = ground.iter().map(length).fold(0.0, f64::min);
        let centre = self.middle + self.ahead * (toe + heel) / 2.0;
        let turns: Vec<f64> = (0..TURNS).map(|k| TAU * k as f64 / TURNS as f64).collect();
        let reach: Vec<f64> = turns
            .iter()
            .map(|t| {
                let w = self.way(*t);
                let most = ground
                    .iter()
                    .map(|p| (*p - centre).dot(w))
                    .fold(0.0, f64::max);
                // Toes need room ahead of them.
                let ahead = w.dot(self.ahead).max(0.0);
                most + d.room * 0.5 + d.room * 0.9 * ahead * ahead * ahead
            })
            .collect();
        let round: Vec<DVec3> = turns
            .iter()
            .map(|t| {
                let r = (0..TURNS)
                    .map(|k| (reach[k], cos(turns[k] - t)))
                    .filter(|(_, c)| *c > 0.15)
                    .map(|(h, c)| h / c)
                    .fold(f64::INFINITY, f64::min);
                let mut p = centre + self.way(*t) * r;
                // A pointed toe draws in to the outline's middle.
                let on = smooth((length(&p) - self.ball) / (toe - self.ball));
                let off = (p - centre).dot(self.aside);
                p -= self.aside * (off * on * 0.35 * (1.0 - d.toe));
                p
            })
            .collect();
        let round = relax(round, 6);
        let mut far = vec![0.0];
        for k in 0..TURNS {
            far.push(far[k] + round[k].distance(round[(k + 1) % TURNS]));
        }
        (0..ROUND)
            .map(|j| {
                let to = far[TURNS] * j as f64 / ROUND as f64;
                let k = far.partition_point(|f| *f <= to).clamp(1, TURNS) - 1;
                let t = (to - far[k]) / (far[k + 1] - far[k]);
                round[k].lerp(round[(k + 1) % TURNS], t)
            })
            .collect()
    }

    /// The collar: closest round the ankle, higher at the heel and the
    /// tongue than at the sides.
    fn collar(&self, d: &Shoes, turn: f64) -> DVec3 {
        let front = smooth((-cos(turn) + 0.1) / 1.0);
        let back = smooth((cos(turn) - 0.55) / 0.45);
        let up = mix(0.056, 0.125, d.collar) + 0.034 * front + 0.014 * back;
        let y = self.middle.y + up;
        let w = self.way(turn);
        let near = self.skin.iter().filter(|p| (p.y - y).abs() < 0.012);
        let r = near
            .map(|p| {
                let o = *p - self.middle;
                let flat = DVec3::new(o.x, 0.0, o.z);
                let r = flat.length();
                let c = flat.dot(w) / r.max(1e-9);
                if c > 0.94 { r * c } else { 0.0 }
            })
            .fold(0.02, f64::max);
        self.middle + w * (r + PAD + 0.003) + DVec3::Y * up
    }
}

/// A closed line rounded.
fn relax(mut line: Vec<DVec3>, passes: usize) -> Vec<DVec3> {
    let n = line.len();
    for _ in 0..passes {
        let next =
            (0..n).map(|i| (line[(i + n - 1) % n] + line[i] * 2.0 + line[(i + 1) % n]) / 4.0);
        line = next.collect();
    }
    line
}

/// What one shoe adds to the pair's parts.
struct Made {
    upper: Surface,
    trim: Surface,
    sole: Surface,
    laces: Surface,
}

fn build(foot: &Foot, d: &Shoes) -> (Made, Vec<DVec3>) {
    let outline = foot.outline(d);
    let flat = |p: DVec3| p - DVec3::Y * p.y;
    let ankle = flat(foot.middle);
    let turn_of = |p: DVec3| {
        let o = flat(p) - ankle;
        let t = atan2(o.dot(foot.aside), -o.dot(foot.ahead));
        if t < 0.0 { t + TAU } else { t }
    };
    let ends: Vec<DVec3> = (0..ROUND)
        .map(|j| {
            // The heel's point starts the round whichever side of it lies.
            let mut t = turn_of(outline[j]);
            if j < ROUND / 4 && t > PI {
                t -= TAU;
            } else if j > ROUND * 3 / 4 && t < PI {
                t += TAU;
            }
            foot.collar(d, mix(t, TAU * j as f64 / ROUND as f64, 0.45))
        })
        .collect();
    let ends = relax(ends, 4);
    // The upper starts a little inside the sole's edge and above its top.
    let low = foot.middle.y;
    let seat = low + 0.004;
    let mut rows: Vec<Vec<DVec3>> = Vec::with_capacity(ROWS);
    for r in 0..ROWS {
        let x = r as f64 / (ROWS - 1) as f64;
        let row = (0..ROUND)
            .map(|j| {
                let (from, to) = (flat(outline[j]), flat(ends[j]));
                let whole = from.distance(to);
                // Rows crowd where the wall turns over.
                let w = mix(x * x, x, smooth((whole - 0.02) / 0.1) * 0.4);
                let p = from.lerp(to, w);
                let turn = (whole * 0.85).min(0.026);
                let over = 1.0 - (w * whole / turn).min(1.0);
                let rise = (1.0 - over * over).max(0.0).sqrt();
                let foot_top = foot.height(p).max(low + 0.036) + PAD;
                let top = mix(foot_top.min(ends[j].y), ends[j].y, smooth((w - 0.6) / 0.4));
                let y = seat + (top - seat) * rise;
                DVec3::new(p.x, if r + 1 == ROWS { ends[j].y } else { y }, p.z)
            })
            .collect();
        rows.push(row);
    }
    for _ in 0..6 {
        let was = rows.clone();
        for r in 1..ROWS - 1 {
            for j in 0..ROUND {
                let near = was[r - 1][j]
                    + was[r + 1][j]
                    + was[r][(j + 1) % ROUND]
                    + was[r][(j + ROUND - 1) % ROUND];
                rows[r][j] = (near / 4.0 + was[r][j]) / 2.0;
            }
        }
    }
    let off = |p: DVec3| (p - foot.middle).dot(foot.aside);
    let ahead = |p: DVec3| (p - foot.middle).dot(foot.ahead);
    let tip = outline.iter().map(|p| ahead(*p)).fold(0.0, f64::max);
    let back = outline.iter().map(|p| ahead(*p)).fold(0.0, f64::min);
    // The throat runs from the collar's front to short of the toes.
    let throat_end = mix(foot.ball, tip, 0.12);
    let mouth = ends.iter().map(|p| ahead(*p)).fold(0.0, f64::max);
    let throat = |p: DVec3, half: f64| {
        d.laces > 0 && ahead(p) > mouth * 0.7 && ahead(p) < throat_end && off(p).abs() < half
    };
    let flat_rows: Vec<DVec3> = rows.iter().flatten().copied().collect();
    let mut grid = Surface::default();
    grid.rings(&rows, |_, _| true);
    let normals = {
        let n = vertex_normals(&grid.at, grid.faces.as_flattened());
        move |r: usize, j: usize| n[r * (ROUND + 1) + j % ROUND]
    };
    // The tongue lies lower than the stays that lace over it.
    for r in 1..ROWS - 1 {
        for j in 0..ROUND {
            let p = flat_rows[r * ROUND + j];
            let ends_at = smooth((throat_end - ahead(p)) / 0.015);
            if d.laces > 0 && ahead(p) > 0.0 {
                let side = off(p).abs();
                let deep = 1.0 - smooth((side - THROAT) / 0.004);
                let stay = smooth((side - THROAT) / 0.004) * (1.0 - smooth((side - STAY) / 0.004));
                rows[r][j] += normals(r, j) * (ends_at * (0.0016 * stay - 0.0012 * deep));
            }
        }
    }
    let mut made = Made {
        upper: Surface::default(),
        trim: Surface::default(),
        sole: Surface::default(),
        laces: Surface::default(),
    };
    let stay = |r: usize, j: usize| {
        let p = flat_rows[r * ROUND + j];
        let heel = ahead(p) < mix(back, 0.0, 0.62) && r < ROWS * 3 / 4;
        heel || (throat(p, STAY) && !throat(p, THROAT))
    };
    made.upper.rings(&rows, |r, j| !stay(r, j));
    made.trim.rings(&rows, stay);
    // The collar's padded roll, and its lining.
    let inward = |j: usize, by: f64, up: f64| {
        let o = flat(ends[j]) - ankle;
        ends[j] - normalize(o) * by + DVec3::Y * up
    };
    let roll: Vec<Vec<DVec3>> = [
        (0.0, 0.0),
        (0.002, 0.003),
        (0.005, 0.003),
        (0.006, -0.002),
        (0.005, -0.03),
    ]
    .map(|(by, up)| (0..ROUND).map(|j| inward(j, by, up)).collect())
    .to_vec();
    made.trim.rings(&roll, |_, _| true);
    // The sole: a tread, a wall that swells a little and a lip.
    let ground = low - d.sole;
    let spring = |p: DVec3| {
        let toe = smooth((ahead(p) - foot.ball) / (tip - foot.ball));
        let heel = smooth((ahead(p) - back) / 0.02);
        (0.4 * d.sole).min(0.008) * toe * toe + 0.002 * (1.0 - heel)
    };
    let centre = flat(outline.iter().sum::<DVec3>() / ROUND as f64);
    let ring = |grow: f64, y: f64, bottom: f64| -> Vec<DVec3> {
        (0..ROUND)
            .map(|j| {
                let p = flat(outline[j]);
                let (a, b) = (outline[(j + ROUND - 1) % ROUND], outline[(j + 1) % ROUND]);
                let out = normalize(flat(b - a).cross(DVec3::Y));
                p + out * grow + DVec3::Y * (y + spring(p) * bottom)
            })
            .collect()
    };
    let wall = d.sole + 0.01;
    let mut layers: Vec<Vec<DVec3>> = vec![
        ring(-0.006, ground, 1.0)
            .iter()
            .map(|p| centre + DVec3::Y * p.y + (flat(*p) - centre) * 0.02)
            .collect(),
        ring(-0.006, ground, 1.0)
            .iter()
            .map(|p| centre + DVec3::Y * p.y + (flat(*p) - centre) * 0.6)
            .collect(),
        ring(-0.005, ground, 1.0),
    ];
    for (grow, up) in [
        (-0.001, 0.0015),
        (0.002, 0.005),
        (0.0035, wall * 0.5),
        (0.003, wall * 0.85),
        (0.002, wall),
        (-0.002, wall + 0.0005),
        (-0.006, wall - 0.004),
    ] {
        layers.push(ring(grow, ground + up, 1.0 - (up / wall).min(1.0)));
    }
    made.sole.rings(&layers, |_, _| true);
    if d.laces > 0 {
        // Where the upper is at a distance ahead and aside, on its top.
        let find = |x: f64, z: f64| -> (DVec3, DVec3) {
            let mut best = (f64::INFINITY, DVec3::ZERO, DVec3::Y);
            let front = ROUND / 4..ROUND * 3 / 4;
            for (r, row) in rows.iter().enumerate().skip(2) {
                for (j, &p) in front.clone().zip(&row[front.clone()]) {
                    let gap = (off(p) - x) * (off(p) - x) + (ahead(p) - z) * (ahead(p) - z);
                    if gap < best.0 {
                        best = (gap, p, normals(r, j));
                    }
                }
            }
            // The rest of the way lies in the surface there.
            let (_, p, n) = best;
            let step = foot.aside * (x - off(p)) + foot.ahead * (z - ahead(p));
            (p + step - DVec3::Y * (step.dot(n) / n.y.max(0.2)), n)
        };
        let half = THROAT + 0.006;
        let (near, far) = (mouth + 0.002, throat_end - 0.012);
        let count = d.laces;
        for k in 0..count {
            let t = if count > 1 {
                f64::from(k) / f64::from(count - 1)
            } else {
                0.5
            };
            let z = mix(far, near, t);
            let step = (near - far) / f64::from(count.max(2) - 1);
            // Bars under, then the two that cross to the next eyelets.
            let mut runs = vec![(0.0, 0.0, 0.0025)];
            if k + 1 < count {
                runs.push((0.0, step, 0.0042));
            }
            for (from, to, up) in runs {
                for flip in if to == 0.0 {
                    vec![1.0]
                } else {
                    vec![1.0, -1.0]
                } {
                    let (line, ups): (Vec<DVec3>, Vec<DVec3>) = (0..9)
                        .map(|i| {
                            let s = f64::from(i) / 8.0;
                            let (p, n) = find(flip * mix(-half, half, s), z + mix(from, to, s));
                            let arch = sin(PI * s);
                            (p + n * (up * (0.25 + 0.75 * arch.max(0.0).sqrt())), n)
                        })
                        .unzip();
                    made.laces.cord(&relax_open(line), &ups, 0.0021);
                }
            }
        }
    }
    (made, ends)
}

fn relax_open(line: Vec<DVec3>) -> Vec<DVec3> {
    let last = line.len() - 1;
    (0..=last)
        .map(|i| {
            if i == 0 || i == last {
                line[i]
            } else {
                (line[i - 1] + line[i] * 2.0 + line[i + 1]) / 4.0
            }
        })
        .collect()
}

/// The pair, and which of the body's vertices it hides.
pub(super) fn shoes(b: &mut Body<'_>, g: &Garment, d: &Shoes) -> (Worn, Vec<bool>) {
    let mut hidden = vec![false; b.rest.len()];
    let mut parts =
        ["upper", "trim", "sole", "laces"].map(|n| (n, Surface::default(), Vec::<[f64; 2]>::new()));
    let mut solids = Vec::new();
    let bones = ["left", "right"].map(|s| ["Foot", "Toes"].map(|j| b.bone(&format!("{s}{j}"))));
    for side in 0..2 {
        let foot = Foot::new(b, side);
        let (made, ends) = build(&foot, d);
        for (s, uv) in [&made.upper, &made.trim, &made.laces].map(|s| (&s.at, &s.faces)) {
            for t in uv {
                let t = t.map(|i| s[i as usize]);
                let near = |p: &DVec3| {
                    let o = *p - foot.middle;
                    DVec3::new(o.x, 0.0, o.z).length() < foot.ball * UNDER && o.y > 0.03
                };
                if t.iter().all(near) {
                    solids.push(t);
                }
            }
        }
        for (i, h) in hidden.iter_mut().enumerate() {
            if b.feet[side][i] > 0.05 {
                let p = b.rest[i];
                let nearest = ends.iter().min_by(|x, y| {
                    let far = |e: &DVec3| (DVec3::new(e.x, p.y, e.z)).distance_squared(p);
                    far(x).total_cmp(&far(y))
                });
                *h |= nearest.is_some_and(|e| p.y < e.y - TUCK);
            }
        }
        // The front of the shoe turns with the toes.
        let toes = |p: DVec3| {
            let s = (p - foot.middle).dot(foot.ahead);
            smooth((s - foot.ball + 0.015) / 0.045)
        };
        for (to, from) in parts
            .iter_mut()
            .zip([made.upper, made.trim, made.sole, made.laces])
        {
            let first = to.1.at.len() as u32;
            to.2.extend(from.at.iter().map(|p| [side as f64, toes(*p)]));
            to.1.at.extend(from.at);
            to.1.uvs
                .extend(from.uvs.iter().map(|uv| uv.map(|x| x / g.tile)));
            to.1.faces
                .extend(from.faces.iter().map(|t| t.map(|i| i + first)));
        }
    }
    b.solids = solids;
    let parts = parts
        .into_iter()
        .filter(|p| !p.1.faces.is_empty())
        .map(|(name, s, held)| pack(name, &s, &held, &bones))
        .collect();
    let worn = Worn {
        name: g.name.clone(),
        parts,
        pieces: Vec::new(),
        bends: Vec::new(),
        span: 0.0,
        creases: None,
    };
    (worn, hidden)
}

/// A surface as a part, without the points no face uses.
fn pack(name: &'static str, s: &Surface, held: &[[f64; 2]], bones: &[[u16; 2]; 2]) -> Part {
    let mut normals = vertex_normals(&s.at, s.faces.as_flattened());
    // The heel's seam is no edge.
    let mut first: std::collections::BTreeMap<[u64; 3], usize> = std::collections::BTreeMap::new();
    let mut sums = normals.clone();
    for (i, p) in s.at.iter().enumerate() {
        let k = *first.entry(p.to_array().map(f64::to_bits)).or_insert(i);
        if k != i {
            let n = normals[i];
            sums[k] += n;
        }
    }
    for (i, p) in s.at.iter().enumerate() {
        normals[i] = normalize(sums[first[&p.to_array().map(f64::to_bits)]]);
    }
    let mut place = vec![u32::MAX; s.at.len()];
    let mut from = Vec::new();
    let indices = s
        .faces
        .as_flattened()
        .iter()
        .map(|&i| {
            let at = &mut place[i as usize];
            if *at == u32::MAX {
                *at = from.len() as u32;
                from.push(i as usize);
            }
            *at
        })
        .collect();
    let pick = |v: &[DVec3]| -> Vec<DVec3> { from.iter().map(|&i| v[i]).collect() };
    let uvs: Vec<[f64; 2]> = from.iter().map(|&i| s.uvs[i]).collect();
    let (joints, weights) = from
        .iter()
        .map(|&i| {
            let [side, toe] = held[i];
            let [foot, toes] = bones[side as usize];
            if toe > 0.5 {
                (
                    [toes, foot, 0, 0],
                    [toe as f32, (1.0 - toe) as f32, 0.0, 0.0],
                )
            } else {
                (
                    [foot, toes, 0, 0],
                    [(1.0 - toe) as f32, toe as f32, 0.0, 0.0],
                )
            }
        })
        .unzip();
    Part {
        name,
        mesh: finish(&pick(&s.at), &pick(&normals), &uvs, indices),
        joints,
        weights,
        expressions: Vec::new(),
    }
}
