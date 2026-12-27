//! The waves what is in an og.Water raises on it: one state of the tick's, that
//! floats the bodies, answers og.physics.waterHeight and is drawn.
//!
//! Linear deep water, h'' = -g √(-∇²) (h + p): h stands over the water's own
//! surface (a lake's level, a sea's waves), and p is the head of the water a
//! body pushes aside under each part of its footprint ([`og_env::draft::Draft`]). So a still
//! hull rests in its own dent with no waves, and one that moves, falls in or
//! is lifted out radiates what it does to the water: a bow wave, a wake, a
//! ring. √(-∇²) is a sum of differences from Gaussians, the widest over a
//! grid four times as coarse ([`SMOOTH`], fitted: a wave 1.5 to 60 m long runs
//! within a tenth of deep water's speed), so a point asks the water 14 m round
//! and no more. No face stands steeper than water does: what is over that
//! slides down it.
//!
//! The water is kept in tiles where it moves and nowhere else: a tile wakes as
//! something stirs it or a wave comes in from the next, and goes with its last
//! wave. They lie by the water's own place, so what moves the world
//! (og.WorldOrigin) moves them with it.
//!
//! What bodies feel is h + p, the surface as it would stand without the hole
//! they make, so a hull is not lowered by its own dent. What presses is a
//! body's draft in the water without these waves: one that weighed by its depth
//! in them would press the deeper the more it had raised.

use super::{WaterCut, wakes::Past};
use og_core::glam::{IVec2, Vec2, Vec3};
use og_env::stir::{StirKind, StirPush, WAVE_CELL as CELL, WAVE_POINTS as N, WaveTile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const AREA: usize = N * N;
/// Every how many points the coarse grid has one, and a tile's of them.
const COARSE: usize = 4;
const M: usize = N / COARSE;
/// How far the fine Gaussians reach, and the coarse one with the points
/// between which it is read.
const PAD: usize = 6;
const COARSE_PAD: usize = 8;
const P: usize = N + 2 * PAD;
const Q: usize = M + 2 * COARSE_PAD;
/// The Gaussians (deviation in points, reach) and what each takes part with.
const SMOOTH: [(f32, usize, f32); 3] = [
    (0.7, 2, 2.402_883),
    (2.0, PAD, 0.324_438),
    (2.8, 7, 0.201_081),
];
const G: f32 = og_env::ocean::GRAVITY;
/// The waves' damping (1/s), and what takes those of a cell or two within a
/// few ticks (1/s).
const DAMPING: f32 = 0.07;
const VISCOUS: f32 = 0.6;
/// The steepest water stands (Stokes' limit), how fast it slides past that
/// (1/s) and the most of a difference that crosses in a step.
const BREAK_SLOPE: f32 = 0.44;
const BREAK_RATE: f32 = 12.0;
const BREAK_MOST: f32 = 0.24;
/// The highest crest and the deepest trough (m), and the most a body presses
/// with at a point.
const CREST: f32 = 1.2;
pub(super) const TROUGH: f32 = 2.4;
const DEEPEST: f32 = 1.5;
/// Calm water that stands and moves no further than this from rest (m; m/s)
/// lies still, and so many times it wakes the next tile.
pub(crate) const STILL: f32 = 0.003;
const WAKES: f32 = 2.0;
/// A speed counts as the height it gives in this time (s).
const RISE: f32 = 0.3;
/// The most tiles of one water: 24 000 m² of it.
const MOST: usize = 96;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Tile {
    /// How far the water stands over its own surface (m) and how fast it
    /// rises (m/s), row-major along +z, and the head that presses on it (m).
    height: Vec<f32>,
    speed: Vec<f32>,
    press: Vec<f32>,
    /// How much water stands at each point, 0 to 1: none on dry ground.
    wet: Vec<f32>,
    /// How much of it broke in the last step, for the picture.
    #[serde(skip)]
    white: Vec<f32>,
}

impl Tile {
    fn new(wet: Vec<f32>) -> Tile {
        let calm = || vec![0.0; AREA];
        Tile {
            height: calm(),
            speed: calm(),
            press: calm(),
            wet,
            white: calm(),
        }
    }
}

type Tiles = BTreeMap<(i32, i32), Tile>;

/// See the module documentation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Waves {
    #[serde(with = "tiles")]
    tiles: Arc<Tiles>,
    /// What was in the water after the last step.
    past: Vec<Past>,
}

mod tiles {
    use super::{Arc, Tiles};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(t: &Arc<Tiles>, s: S) -> Result<S::Ok, S::Error> {
        (**t).serialize(s)
    }
    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<Arc<Tiles>, D::Error> {
        Tiles::deserialize(d).map(Arc::new)
    }
}

/// The waves at a point: how far they raise the surface (m), how fast it
/// rises and its slope.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Raised {
    pub height: f32,
    pub speed: f32,
    pub slope: Vec2,
    /// How long ago they stood so (s).
    pub(crate) age: f32,
}

fn split(cell: IVec2) -> ((i32, i32), usize) {
    let n = N as i32;
    let (t, at) = (
        cell.div_euclid(IVec2::splat(n)),
        cell.rem_euclid(IVec2::splat(n)),
    );
    ((t.x, t.y), at.y as usize * N + at.x as usize)
}

impl Waves {
    pub fn is_calm(&self) -> bool {
        self.tiles.is_empty()
    }

    /// The waves at `at` (xz from the water's place).
    pub fn at(&self, at: Vec2) -> Raised {
        if self.tiles.is_empty() || !at.is_finite() {
            return Raised::default();
        }
        let p = at / CELL;
        let lo = p.floor();
        let f = p - lo;
        let lo = lo.as_ivec2();
        let of = |t: &Tile, i: usize| (t.height[i] + t.press[i], t.speed[i]);
        let (tile, i) = split(lo);
        let (a, b, c, d) = if i % N < N - 1 && i / N < N - 1 {
            let Some(t) = self.tiles.get(&tile) else {
                return Raised::default();
            };
            (of(t, i), of(t, i + 1), of(t, i + N), of(t, i + N + 1))
        } else {
            let read = |dx: i32, dz: i32| {
                let (t, i) = split(lo + IVec2::new(dx, dz));
                self.tiles.get(&t).map_or((0.0, 0.0), |t| of(t, i))
            };
            (read(0, 0), read(1, 0), read(0, 1), read(1, 1))
        };
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        Raised {
            height: mix(mix(a.0, b.0, f.x), mix(c.0, d.0, f.x), f.y),
            speed: mix(mix(a.1, b.1, f.x), mix(c.1, d.1, f.x), f.y),
            slope: Vec2::new(
                mix(b.0 - a.0, d.0 - c.0, f.y),
                mix(c.0 - a.0, d.0 - b.0, f.x),
            ) / CELL,
            age: 0.0,
        }
    }

    /// The waves for the picture: each tile's points, their height without the
    /// hole under a hull, which none is seen in, and how much of each breaks.
    pub fn drawn(&self) -> Vec<WaveTile> {
        let tile = |(&at, t): (&(i32, i32), &Tile)| WaveTile {
            at: [at.0, at.1],
            points: (0..AREA)
                .map(|i| {
                    let open = 1.0 - (t.press[i] / 0.2).clamp(0.0, 1.0);
                    let white = t.white.get(i).copied().unwrap_or(0.0);
                    // Nor what a hull just come there has yet to push aside.
                    let height = (t.height[i] + t.press[i]).min(t.height[i].max(0.0));
                    [height, white * open]
                })
                .collect(),
        };
        self.tiles.iter().map(tile).collect()
    }

    /// One step of `dt`: `cuts` press on the water and it moves. `wet` says how much
    /// water stands at a place (xz from the water's), 0 to 1. What moves it no
    /// further than `still` is nothing.
    pub(crate) fn step(
        &mut self,
        cuts: &[WaterCut],
        dt: f32,
        still: f32,
        wet: impl Fn(Vec2) -> f32,
    ) {
        if (cuts.is_empty() && self.tiles.is_empty()) || dt <= 0.0 {
            self.past.clear();
            return;
        }
        let mut tiles = std::mem::take(Arc::make_mut(&mut self.tiles));
        let mut pressed = Pressed::default();
        for c in cuts {
            pressed.cut(c, &self.past, dt);
        }
        self.past = Past::of(cuts);
        // What moves wakes the tiles next to it.
        let mut woken: BTreeSet<(i32, i32)> = pressed.tiles.keys().copied().collect();
        for (&at, t) in &tiles {
            wakes(at, t, WAKES * still, &mut woken);
        }
        for at in woken {
            if tiles.len() >= MOST {
                break;
            }
            tiles
                .entry(at)
                .or_insert_with(|| Tile::new(shore(at, &wet)));
        }
        let mut stirred: BTreeMap<(i32, i32), Vec<f32>> = BTreeMap::new();
        for (at, t) in &mut tiles {
            let Some(p) = pressed.tiles.remove(at) else {
                t.press.fill(0.0);
                continue;
            };
            t.press[..p.rows.0 * N].fill(0.0);
            t.press[p.rows.1 * N..].fill(0.0);
            for i in p.rows.0 * N..p.rows.1 * N {
                let head = p.head[i].min(DEEPEST) * t.wet[i];
                t.height[i] -= p.settled[i].min(head);
                // Water struck where it was open takes the blow's speed, all of
                // it when what struck it is only just in.
                if t.press[i] <= 0.0 && head > 0.0 {
                    let just = (2.0 * p.strike[i].abs() * dt / head).min(1.0);
                    t.speed[i] += 0.25 * p.strike[i] * just;
                }
                t.speed[i] += p.speed[i] * t.wet[i];
                t.press[i] = head;
            }
            stirred.insert(*at, p.bears);
        }
        let keep = og_core::math::exp(-DAMPING * dt);
        // Each tile from the tiles as they were, so their order is nothing to it.
        let grid = Grid::of(&tiles, &stirred, still);
        let mut next: Vec<((i32, i32), Option<Tile>)> =
            tiles.keys().map(|at| (*at, None)).collect();
        og_lanes::for_each_mut(og_lanes::Site::Physics, &mut next, 2, |(at, out)| {
            *out = grid.step(*at, &tiles, stirred.get(at), dt, keep);
        });
        self.tiles = Arc::new(
            next.into_iter()
                .filter_map(|(at, t)| Some((at, t?)))
                .collect(),
        );
    }
}

/// How much water stands at the points of tile `at`, asked every other point.
fn shore(at: (i32, i32), wet: &impl Fn(Vec2) -> f32) -> Vec<f32> {
    const EVERY: usize = 2;
    let n = N / EVERY;
    let corner = Vec2::new(at.0 as f32, at.1 as f32) * (N as f32);
    let coarse: Vec<f32> = (0..n * n)
        .map(|i| {
            let p = Vec2::new((i % n) as f32, (i / n) as f32) + 0.25;
            wet((corner + p * EVERY as f32) * CELL).clamp(0.0, 1.0)
        })
        .collect();
    (0..AREA)
        .map(|i| coarse[i / N / EVERY * n + i % N / EVERY])
        .collect()
}

/// Adds to `woken` the neighbours of `t` a wave stands at the edge to.
fn wakes((x, z): (i32, i32), t: &Tile, least: f32, woken: &mut BTreeSet<(i32, i32)>) {
    let moves =
        |i: usize| (t.height[i] + t.press[i]).abs() > least || t.speed[i].abs() * RISE > least;
    let any = |f: &dyn Fn(usize) -> usize| (0..N).any(|k| moves(f(k)));
    let edges = [
        ((x - 1, z), any(&|k| k * N)),
        ((x + 1, z), any(&|k| k * N + N - 1)),
        ((x, z - 1), any(&|k| k)),
        ((x, z + 1), any(&|k| (N - 1) * N + k)),
    ];
    woken.extend(edges.into_iter().filter(|e| e.1).map(|e| e.0));
}

/// What the cuts of a step do over a tile's points.
struct Pushed {
    /// The rows any of it lies in, from and to.
    rows: (usize, usize),
    /// The head bodies press with (m), and how much of it rests there already.
    head: Vec<f32>,
    settled: Vec<f32>,
    /// The speed bodies come down with (m/s, down).
    strike: Vec<f32>,
    /// The head an og.WaterStir bears with (m) and the speed it gives (m/s).
    bears: Vec<f32>,
    speed: Vec<f32>,
}

#[derive(Default)]
struct Pressed {
    tiles: BTreeMap<(i32, i32), Pushed>,
}

impl Pressed {
    fn at(&mut self, cell: IVec2) -> (&mut Pushed, usize) {
        let (tile, i) = split(cell);
        let none = || vec![0.0; AREA];
        let t = self.tiles.entry(tile).or_insert_with(|| Pushed {
            rows: (N, 0),
            head: none(),
            settled: none(),
            strike: none(),
            bears: none(),
            speed: none(),
        });
        t.rows = (t.rows.0.min(i / N), t.rows.1.max(i / N + 1));
        (t, i)
    }

    /// Calls `each` with every point within `reach` of `centre` and its place
    /// from it.
    fn over(&mut self, centre: Vec2, reach: f32, mut each: impl FnMut(&mut Self, IVec2, Vec2)) {
        // No footprint is wider than the tiles a water may have.
        let reach = Vec2::splat(reach.min(N as f32 * CELL * 4.0));
        let lo = ((centre - reach) / CELL).ceil().as_ivec2();
        let hi = ((centre + reach) / CELL).floor().as_ivec2();
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let cell = IVec2::new(x, z);
                each(self, cell, cell.as_vec2() * CELL - centre);
            }
        }
    }

    fn cut(&mut self, c: &WaterCut, past: &[Past], dt: f32) {
        if !(c.centre.is_finite() && c.half.is_finite()) {
            return;
        }
        if let Some(push) = &c.stir {
            return self.stir(c, push, dt);
        }
        let count = c.draft.count();
        let cells = Vec2::new(f32::from(count[0]), f32::from(count[1]));
        // Cells finer than the grid's fall between its points: as wide as
        // one, they press with their share.
        let half = c.half.max(0.5 * CELL * cells);
        let share = c.half.x * c.half.y / (half.x * half.y);
        let heads = c.draft.heads();
        let mean = heads.iter().sum::<f32>() / heads.len() as f32;
        // One that was not there, deeper in than it can have come in a tick,
        // was put there: the water has made room for it.
        let came = Past::near(past, c, dt).is_none();
        let rests = came && mean > 3.0 * c.speed.abs() * dt + 0.03;
        let strike = c.speed.clamp(-8.0, 0.0) * share;
        let axis = c.axis;
        self.over(c.centre, (half + CELL).length(), |s, cell, d| {
            let g = (Vec2::new(d.dot(axis), d.dot(axis.perp())) / (2.0 * half) + 0.5) * cells - 0.5;
            let head = share * press(heads, count, g);
            if head > 0.0 {
                let (t, i) = s.at(cell);
                t.head[i] += head;
                t.strike[i] = t.strike[i].min(strike);
                if rests {
                    t.settled[i] += head;
                }
            }
        });
    }

    /// An og.WaterStir: down it bears as a hull does, but with the water still over
    /// it; along the water it piles it up ahead and sinks it behind.
    fn stir(&mut self, c: &WaterCut, push: &StirPush, dt: f32) {
        // One under a cell bears with its share of it.
        let share = (2.0 * c.half.min_element() / CELL).min(1.0);
        let band = push.band.min(c.half.x);
        let soft = (1.5 * CELL).max(0.3 * c.half.min_element());
        let cover = |d: Vec2| match push.kind {
            StirKind::Disc => 1.0 - smoothstep(-soft, soft, d.length() - c.half.x),
            StirKind::Ring => {
                let edge = CELL.max(0.25 * band);
                let off = (d.length() - c.half.x + 0.5 * band).abs() - 0.5 * band;
                1.0 - smoothstep(-edge, edge, off)
            }
            StirKind::Strip => {
                let local = Vec2::new(d.dot(c.axis), d.dot(c.axis.perp())).abs();
                let round = c.half.min_element() * 0.5;
                let q = local - c.half + round;
                let off = q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - round;
                1.0 - smoothstep(-soft, soft, off)
            }
        };
        let along = Vec2::new(push.press.x, push.press.z) * share;
        let way = along.normalize_or_zero() * CELL;
        self.over(c.centre, c.half.length() + soft + CELL, |s, cell, d| {
            let covers = cover(d);
            let mut speed = -push.blow * covers * share;
            if along != Vec2::ZERO {
                let rise = (cover(d + way) - cover(d - way)) / (2.0 * CELL);
                speed -= dt * G * along.length() * rise;
            }
            if covers > 0.0 || speed != 0.0 {
                let (t, i) = s.at(cell);
                t.bears[i] = (t.bears[i] - push.press.y * share * covers).clamp(-2.0, 2.0);
                t.speed[i] += speed;
            }
        });
    }
}

/// What the cells of a draft bear with at place `g` of them, between their
/// centres; nothing past them, so all of it together is what they hold.
fn press(heads: &[f32], count: [u8; 2], g: Vec2) -> f32 {
    let (nx, nz) = (i32::from(count[0]), i32::from(count[1]));
    let lo = g.floor();
    let f = g - lo;
    let lo = lo.as_ivec2();
    let mut sum = 0.0;
    for (dx, dz, w) in [
        (0, 0, (1.0 - f.x) * (1.0 - f.y)),
        (1, 0, f.x * (1.0 - f.y)),
        (0, 1, (1.0 - f.x) * f.y),
        (1, 1, f.x * f.y),
    ] {
        let (x, z) = (lo.x + dx, lo.y + dz);
        if x >= 0 && z >= 0 && x < nx && z < nz {
            sum += w * heads[(z * nx + x) as usize];
        }
    }
    sum
}

/// `v`, or nothing where it is too small to matter: a wave's foot fades into
/// numbers that take a processor a hundred times as long.
fn tiny(v: f32) -> f32 {
    if v.abs() < 1e-7 { 0.0 } else { v }
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The water's head (what stands and what presses) as a step finds it, on the
/// fine grid by the tiles and on the coarse one.
struct Grid {
    coarse: BTreeMap<(i32, i32), [f32; M * M]>,
    /// The tiles nothing moves in.
    still: BTreeSet<(i32, i32)>,
    kernels: [Vec<f32>; 3],
}

impl Grid {
    fn of(tiles: &Tiles, stirred: &BTreeMap<(i32, i32), Vec<f32>>, least: f32) -> Grid {
        let coarse = tiles.iter().map(|(at, t)| {
            let bears = stirred.get(at);
            let mut sum = [0.0; M * M];
            for i in 0..AREA {
                let head = t.height[i] + t.press[i] + bears.map_or(0.0, |b| b[i]);
                sum[i / N / COARSE * M + i % N / COARSE] += head;
            }
            (*at, sum.map(|s| s / (COARSE * COARSE) as f32))
        });
        let still = tiles.iter().filter(|(at, t)| {
            let moves = |h: &[f32], p: &[f32], v: &[f32]| {
                h.iter().zip(p).zip(v).fold(false, |m, ((h, p), v)| {
                    m | ((h + p).abs() > least) | (v.abs() * RISE > least)
                })
            };
            let (heights, presses) = (t.height.as_chunks::<N>().0, t.press.as_chunks::<N>().0);
            let rows = heights.iter().zip(presses);
            let borne = stirred.get(at).is_some_and(|b| b.iter().any(|b| *b != 0.0));
            !borne
                && !rows
                    .zip(t.speed.as_chunks::<N>().0)
                    .any(|((h, p), v)| moves(h, p, v))
        });
        Grid {
            still: still.map(|(at, _)| *at).collect(),
            coarse: coarse.collect(),
            kernels: SMOOTH.map(|(deviation, reach, _)| {
                let r = reach as i32;
                let w: Vec<f32> = (-r..=r)
                    .map(|x| og_core::math::exp(-((x * x) as f32) / (2.0 * deviation * deviation)))
                    .collect();
                let sum: f32 = w.iter().sum();
                w.into_iter().map(|w| w / sum).collect()
            }),
        }
    }

    /// Tile `at` a step on; `None` once it lies still with nothing in it.
    fn step(
        &self,
        at: (i32, i32),
        tiles: &Tiles,
        bears: Option<&Vec<f32>>,
        dt: f32,
        keep: f32,
    ) -> Option<Tile> {
        let t = &tiles[&at];
        let round =
            |r: i32| (-r..=r).flat_map(move |z| (-r..=r).map(move |x| (at.0 + x, at.1 + z)));
        if self.still.contains(&at) {
            // What presses lies in its dent.
            if t.press.iter().all(|p| *p <= 0.0) {
                return None;
            }
            let mut rests = t.clone();
            rests.speed.fill(0.0);
            rests.white = vec![0.0; AREA];
            for (h, p) in rests.height.iter_mut().zip(&t.press) {
                *h = -p;
            }
            // Unless a wave comes in.
            let edge = |a: (i32, i32)| tiles.contains_key(&a) && !self.still.contains(&a);
            if !round(1).any(edge) {
                return Some(rests);
            }
        }
        // The heads, with the tiles round it.
        let mut head = [0.0f32; P * P];
        let mut speed = [0.0f32; P * P];
        for (k, a) in round(1).enumerate() {
            let Some(t) = tiles.get(&a) else { continue };
            let bears = bears.filter(|_| a == at);
            // The points of the next tiles that lie round this one.
            let span = |side: usize| match side {
                0 => (N - PAD..N, 0),
                1 => (0..N, PAD),
                _ => (0..PAD, PAD + N),
            };
            let ((xs, ox), (zs, oz)) = (span(k % 3), span(k / 3));
            for (row, z) in zs.enumerate() {
                let from = z * N + xs.start..z * N + xs.end;
                let to = (oz + row) * P + ox..(oz + row) * P + ox + xs.len();
                speed[to.clone()].copy_from_slice(&t.speed[from.clone()]);
                let stands = t.height[from.clone()].iter().zip(&t.press[from.clone()]);
                for (o, (h, p)) in head[to.clone()].iter_mut().zip(stands) {
                    *o = h + p;
                }
                if let Some(b) = bears {
                    for (o, b) in head[to].iter_mut().zip(&b[from]) {
                        *o += b;
                    }
                }
            }
        }
        let fine = [0, 1].map(|k| blur::<P, N>(&head, &self.kernels[k], PAD));
        let mut wide = [0.0f32; Q * Q];
        for (k, a) in round(1).enumerate() {
            if let Some(t) = self.coarse.get(&a) {
                for z in 0..M {
                    let o = ((k / 3) * M + z) * Q + (k % 3) * M;
                    wide[o..o + M].copy_from_slice(&t[z * M..(z + 1) * M]);
                }
            }
        }
        const W: usize = M + 2;
        let wide = blur::<Q, W>(&wide, &self.kernels[2], COARSE_PAD - 1);
        let (mut height, mut rises, mut white) =
            (vec![0.0; AREA], vec![0.0; AREA], vec![0.0; AREA]);
        let slides = (BREAK_RATE * dt).min(BREAK_MOST);
        let viscous = VISCOUS * dt;
        // Where the coarse grid's points lie between: a row's places and shares.
        let between = std::array::from_fn::<(usize, f32), N, _>(|x| {
            let c = (x as f32 + 0.5) / COARSE as f32 + 0.5;
            (c as usize, c.fract())
        });
        for z in 0..N {
            let (jz, fz) = between[z];
            let c = |x: usize| {
                let (low, high) = (wide[jz * W + x], wide[(jz + 1) * W + x]);
                low + (high - low) * fz
            };
            let coarse: [f32; W] = std::array::from_fn(c);
            let soft: [f32; N] = std::array::from_fn(|x| {
                let (j, f) = between[x];
                coarse[j] + (coarse[j + 1] - coarse[j]) * f
            });
            // A row of the padded grid beside each side of this one.
            let row = |g: &[f32; P * P], dx: usize, dz: usize| -> [f32; N] {
                let o = (z + PAD - 1 + dz) * P + PAD - 1 + dx;
                g[o..o + N].try_into().expect("a row")
            };
            let (h, v) = (row(&head, 1, 1), row(&speed, 1, 1));
            let heads = [
                row(&head, 2, 1),
                row(&head, 0, 1),
                row(&head, 1, 2),
                row(&head, 1, 0),
            ];
            let speeds = [
                row(&speed, 2, 1),
                row(&speed, 0, 1),
                row(&speed, 1, 2),
                row(&speed, 1, 0),
            ];
            let (f0, f1) = (&fine[0][z * N..][..N], &fine[1][z * N..][..N]);
            let mut v1 = [0.0f32; N];
            let mut steep = [0.0f32; N];
            for x in 0..N {
                let pull = SMOOTH[0].2 * (h[x] - f0[x])
                    + SMOOTH[1].2 * (h[x] - f1[x])
                    + SMOOTH[2].2 * (h[x] - soft[x]);
                let round = speeds[0][x] + speeds[1][x] + speeds[2][x] + speeds[3][x];
                v1[x] = (v[x] - dt * G / CELL * pull) * keep + viscous * (round - 4.0 * v[x]);
                let (along, down) = (heads[0][x] - heads[1][x], heads[2][x] - heads[3][x]);
                let (a, b) = (
                    heads[0][x] + heads[1][x] - 2.0 * h[x],
                    heads[2][x] + heads[3][x] - 2.0 * h[x],
                );
                // The most any face rises: half the slope and half the bend.
                steep[x] = (0.5 * (along.abs() + a.abs())).max(0.5 * (down.abs() + b.abs()));
            }
            let mut fell = [0.0f32; N];
            for x in (0..N).filter(|x| steep[*x] > 0.5 * BREAK_SLOPE * CELL) {
                // What stands too steep slides down its face, from point to
                // point, so none is lost: both read the same face.
                let o = (z + PAD) * P + x + PAD;
                let rise = heads.map(|r| r[x] - h[x]);
                let corner = [o + P + 1, o + P - 1, o - P + 1, o - P - 1].map(|o| head[o] - h[x]);
                let (down, along) = (rise[2] - rise[3], rise[0] - rise[1]);
                let across = [
                    down + corner[0] - corner[2],
                    down + corner[1] - corner[3],
                    along + corner[0] - corner[1],
                    along + corner[2] - corner[3],
                ];
                let mut slid = 0.0;
                for k in 0..4 {
                    let slope = (rise[k] * rise[k] + across[k] * across[k] * 0.0625).sqrt() / CELL;
                    let share = slides * (1.0 - BREAK_SLOPE / slope.max(BREAK_SLOPE));
                    fell[x] += share * rise[k];
                    slid += share * rise[k].abs();
                    v1[x] += share * (speeds[k][x] - v[x]);
                }
                white[z * N + x] = (slid / CELL / 0.04).min(1.0);
            }
            let i = z * N;
            let (stands, wet) = (&t.height[i..i + N], &t.wet[i..i + N]);
            let (height, rises) = (&mut height[i..i + N], &mut rises[i..i + N]);
            for x in 0..N {
                // On dry ground there is none, and next to it the wave ends.
                let h1 = (stands[x] + dt * v1[x] + fell[x]).clamp(-TROUGH, CREST);
                height[x] = tiny(h1 * wet[x]);
                rises[x] = tiny(v1[x] * wet[x]);
            }
        }
        Some(Tile {
            height,
            speed: rises,
            press: t.press.clone(),
            wet: t.wet.clone(),
            white,
        })
    }
}

/// `grid` (`A` points a side) smoothed by `kernel` along both axes, the `B`
/// points a side from `pad` in.
fn blur<const A: usize, const B: usize>(grid: &[f32], kernel: &[f32], pad: usize) -> Vec<f32> {
    let r = kernel.len() / 2;
    let mut rows = vec![0.0f32; A * B];
    for z in 0..A {
        let row = &grid[z * A..(z + 1) * A];
        let out = &mut rows[z * B..(z + 1) * B];
        for (k, w) in kernel.iter().enumerate() {
            let from = &row[pad + k - r..pad + k - r + B];
            for (o, v) in out.iter_mut().zip(from) {
                *o += w * v;
            }
        }
    }
    let mut out = vec![0.0f32; B * B];
    for z in 0..B {
        let line = &mut out[z * B..(z + 1) * B];
        for (k, w) in kernel.iter().enumerate() {
            let from = (z + pad + k - r) * B;
            for (o, v) in line.iter_mut().zip(&rows[from..from + B]) {
                *o += w * v;
            }
        }
    }
    out
}

impl Raised {
    /// `surface` with these waves on it.
    pub(crate) fn on(self, surface: &mut og_env::ocean::SurfacePoint) {
        surface.height += self.height;
        surface.velocity.y += self.speed;
        surface.acceleration += self.falls();
    }

    /// Water that slopes falls down its slope (m/s²), and takes with it what
    /// floats.
    pub(crate) fn falls(self) -> Vec3 {
        -G * Vec3::new(self.slope.x, 0.0, self.slope.y)
    }
}
