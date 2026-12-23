//! The snow lying on a small uneven object, settled as grains settle: an
//! even fall on its upper surface slides off whatever is steeper than snow
//! can stand, comes to rest in the hollows and on the ledges below, and
//! drops off the rim (the relaxation of Fearing, *Computer modelling of
//! fallen snow*, SIGGRAPH 2000, on a grid). The depth is a function of
//! place alone, so facets meeting at hard edges share one surface of snow.
//!
//! A bed depends on the object's shape and turn, never on where it stands,
//! and is kept while the object is drawn. One that turns carries it along
//! ([`Beds::under`]).

use super::top::Top;
use super::*;
use glam::{Mat3, Vec2, Vec3Swizzles};
use std::collections::HashMap;
use std::sync::Arc;

/// The even fall a bed settles from (m); the shader scales it to the
/// snow lying.
pub(super) const FULL: f32 = 0.1;
/// The steepest slope settled snow stands at (rise over run; 50 degrees).
const REPOSE: f32 = 1.2;
/// How much steeper it holds at its edge, where it is packed.
const EDGE: f32 = 1.8;
/// Snow sliding over a face too steep to hold any breaks up and blows off
/// within about this far (m).
const POWDER: f32 = 0.3;
/// The finest grid (m), and the most cells across an object.
const CELL: f32 = 0.016;
const CELLS: f32 = 96.0;
/// The objects small enough for a grid to resolve their snow (m).
const SIZES: std::ops::Range<f32> = 0.15..8.0;
/// Neighbouring cells further apart than this many cells of height are a
/// cliff the snow's surface does not hang across.
const CLIFF: f32 = 1.8;
/// What lies round a point at a straight rim: the snow ends where less does.
const RIM: f32 = 0.5;
/// How many times finer than the grid the object's own surface is looked at,
/// for what the grid steps over: its rims and its ridges.
const PARTS: usize = 4;

pub(super) struct Bed {
    /// From the object's lowest corner: the surface under the snow, the
    /// snow's own normal and its depth, below 0 past the snow's edge: that
    /// passes between the points.
    pub points: Vec<(Vec3, Vec3, f32)>,
    pub indices: Vec<u32>,
}

type Key = (usize, u64, [u32; 9], bool);

/// The faces one frame joins into upper surfaces, past its first object.
const JOINED: usize = 20_000;

/// How many frames an object lies still before its snow settles anew.
const REST: u32 = 8;
/// How upright what was up when its snow settled still stands (the cosine of
/// its lean) for a leaning object to hold it all, and for none.
const HOLDS: f32 = 0.985;
const SHEDS: f32 = 0.82;
/// How much of its snow comes back a frame to an object that shed it.
const REGROWN: f32 = 1.0 / 30.0;

/// How the objects drawn lately carry their snow.
#[derive(Default)]
pub(super) struct Beds {
    kept: HashMap<Key, Kept>,
    /// What each instance was last frame, and is in this one.
    before: HashMap<usize, Key>,
    now: HashMap<usize, Key>,
    /// Whether this frame has settled one.
    settled: bool,
    /// The faces this frame has joined.
    joined: usize,
    /// Whether an object at rest has yet to carry all the snow it will.
    pub waiting: bool,
}

/// The snow of an object at one turn.
#[derive(Clone)]
struct Kept {
    lies: Lies,
    /// The turn it settled at: an object that has turned since carries it.
    at: Mat3,
    /// How much of it is left.
    left: f32,
    /// How many frames the object has lain at this turn.
    still: u32,
    /// Whether this frame used it.
    used: bool,
}

/// How an object carries its snow.
#[derive(Clone)]
pub(super) enum Lies {
    /// Draped over its upper surface.
    OnTop(Arc<Top>),
    /// In a bed, its corner from the object's origin.
    InBed(Arc<Bed>, Vec3),
}

/// An object's snow as it carries it now.
#[derive(Clone)]
pub(super) struct Carried {
    pub lies: Lies,
    /// How the object has turned since the snow settled.
    pub turned: Mat3,
    /// How much of it is left.
    pub left: f32,
}

impl Kept {
    fn carried(&self, turn: Mat3) -> Carried {
        Carried {
            lies: self.lies.clone(),
            turned: if self.at == turn {
                Mat3::IDENTITY
            } else {
                turn * self.at.inverse()
            },
            left: self.left,
        }
    }
}

impl Beds {
    /// A new frame: drops the beds the last one did not use.
    pub fn turn(&mut self) {
        self.settled = false;
        self.joined = 0;
        self.waiting = false;
        self.before = std::mem::take(&mut self.now);
        self.kept
            .retain(|_, k| std::mem::replace(&mut k.used, false));
    }

    /// How instance `k`, a mesh under `turn`, its box `span` across, carries
    /// its snow; `None` for one whose snow a later frame settles.
    /// `dense`: a mesh of too many faces to drape; `flat`: shaded by facet.
    ///
    /// Settling one takes milliseconds, so a frame settles one, and an
    /// object that turns settles once: it carries that snow as it turns,
    /// sheds it as it leans, and settles anew when it has come to rest.
    /// (Settled at every turn, one rolling stone took every frame's.)
    #[allow(clippy::too_many_arguments)]
    pub fn under(
        &mut self,
        k: usize,
        (mesh, revision): (usize, u64),
        data: &MeshData,
        turn: Mat3,
        span: Vec3,
        dense: bool,
        flat: bool,
    ) -> Option<Carried> {
        if turn.determinant() == 0.0 {
            return None;
        }
        let key = (mesh, revision, turn.to_cols_array().map(f32::to_bits), flat);
        self.now.insert(k, key);
        if !self.kept.contains_key(&key)
            && let Some(was) = self.before.get(&k)
            && (was.0, was.1, was.3) == (mesh, revision, flat)
            && let Some(kept) = self.kept.get(was)
        {
            let up = (turn * kept.at.inverse() * Vec3::Y).normalize_or_zero().y;
            let holds = ((up - SHEDS) / (HOLDS - SHEDS)).clamp(0.0, 1.0);
            let kept = Kept {
                left: kept.left.min(holds),
                still: 0,
                used: true,
                ..kept.clone()
            };
            self.kept.insert(key, kept);
        }
        let mut left = 1.0;
        if let Some(kept) = self.kept.get_mut(&key) {
            if !std::mem::replace(&mut kept.used, true) {
                kept.still += 1;
                if kept.at == turn {
                    kept.left = (kept.left + REGROWN).min(1.0);
                }
            }
            self.waiting |= kept.still > 0 && (kept.at != turn || kept.left < 1.0);
            if kept.at == turn || kept.still < REST {
                return Some(kept.carried(turn));
            }
            left = kept.left;
        }
        let faces = data.indices.len() / 3;
        if self.settled || (self.joined > 0 && self.joined + faces > JOINED) {
            self.waiting = true;
            return self.kept.get(&key).map(|kept| kept.carried(turn));
        }
        let mut lies = None;
        if SIZES.contains(&span.x.max(span.z)) {
            let faces = self::faces(data, turn);
            if dense || uneven(&faces) {
                self.settled = true;
                lies = settle(&faces).map(|(bed, low)| Lies::InBed(Arc::new(bed), low));
            }
        }
        let lies = lies.unwrap_or_else(|| {
            self.joined += faces;
            // (Its snow is only the material's.)
            let top = if dense {
                Top::weld(&[])
            } else {
                Top::of(data, turn, flat)
            };
            Lies::OnTop(Arc::new(top))
        });
        let kept = Kept {
            lies,
            at: turn,
            left,
            still: 0,
            used: true,
        };
        let carried = kept.carried(turn);
        self.kept.insert(key, kept);
        Some(carried)
    }
}

fn faces(data: &MeshData, turn: Mat3) -> Vec<[Vec3; 3]> {
    let at = |i: u32| Some(turn * Vec3::from(data.vertices.get(i as usize)?.position));
    let faces = data.indices.as_chunks::<3>().0.iter();
    faces
        .filter_map(|&[a, b, c]| Some([at(a)?, at(b)?, at(c)?]))
        .collect()
}

/// Whether the top is chipped or curved: its upward faces meet at more
/// bends than a box's, a table's or a gable's do.
fn uneven(faces: &[[Vec3; 3]]) -> bool {
    let place = |p: Vec3| (p * 2048.0).round().to_array().map(|v| v as i32);
    let mut edges = HashMap::new();
    let mut bends = 0;
    for &[a, b, c] in faces {
        let n = (b - a).cross(c - a).normalize_or_zero();
        // (Either winding: a mirrored mesh turns its faces over.)
        if n.y.abs() < 0.15 {
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let (p, q) = (place(p), place(q));
            match edges.entry((p.min(q), p.max(q))) {
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(n);
                }
                std::collections::hash_map::Entry::Occupied(e) => {
                    bends += u32::from(e.get().dot(n) < 0.996);
                }
            }
        }
    }
    bends >= 8
}

/// Settles an even fall on the faces' upper surface.
fn settle(faces: &[[Vec3; 3]]) -> Option<(Bed, Vec3)> {
    let mut low = Vec3::INFINITY;
    let mut high = Vec3::NEG_INFINITY;
    for &p in faces.iter().flatten() {
        low = low.min(p);
        high = high.max(p);
    }
    let size = (high - low).xz();
    let step = (size.max_element() / CELLS).max(CELL);
    // A cell of nothing all round: every cell inside has eight neighbours.
    low -= Vec3::new(step, 0.0, step);
    let wide = (size.x / step).ceil() as usize + 3;
    let deep = (size.y / step).ceil() as usize + 3;
    let ground = upper_surface(faces, low, step, wide, deep);
    let mut order: Vec<usize> = (0..ground.len())
        .filter(|&i| ground[i].is_finite())
        .collect();
    if order.is_empty() {
        return None;
    }
    order.sort_by(|&a, &b| ground[b].total_cmp(&ground[a]).then(a.cmp(&b)));
    let w = wide as isize;
    let round = [-1, 1, -w, w, -w - 1, -w + 1, w - 1, w + 1];
    let stands = |k: usize| REPOSE * step * if k < 4 { 1.0 } else { std::f32::consts::SQRT_2 };
    let mut snow = vec![0.0_f32; ground.len()];
    for &i in &order {
        snow[i] = FULL;
    }
    // From the top down, so what slides reaches where it rests in a pass or two; the rest evens the slopes.
    for _ in 0..24 {
        let mut moved = 0.0_f32;
        for &i in &order {
            if snow[i] <= 0.0 {
                continue;
            }
            let top = ground[i] + snow[i];
            let mut over = [0.0_f32; 8];
            let mut steep = false;
            for (k, d) in round.iter().enumerate() {
                let j = i.wrapping_add_signed(*d);
                let back = i.wrapping_add_signed(-*d);
                // Off the rim the face goes on as it came to it.
                let (under, beside) = if ground[j].is_finite() {
                    (ground[j], ground[j] + snow[j])
                } else if ground[back].is_finite() {
                    let on = ground[i].min(2.0 * ground[i] - ground[back]);
                    (on, on)
                } else {
                    (ground[i], ground[i])
                };
                over[k] = (top - beside - stands(k)).max(0.0);
                steep |= ground[i] - under > stands(k);
            }
            let most = over.iter().copied().fold(0.0, f32::max);
            if most <= 1e-5 {
                continue;
            }
            let (slides, kept) = if steep {
                (snow[i], 1.0 - (step / POWDER).min(1.0))
            } else {
                (snow[i].min(0.5 * most), 1.0)
            };
            let share = slides * kept / over.iter().sum::<f32>();
            snow[i] -= slides;
            moved += slides;
            for (k, d) in round.iter().enumerate() {
                let j = i.wrapping_add_signed(*d);
                if ground[j].is_finite() {
                    snow[j] += over[k] * share;
                }
            }
        }
        if moved < FULL * 0.01 {
            break;
        }
    }
    // Grains bind: ridges between two slides round off into what they join.
    for _ in 0..6 {
        let was = snow.clone();
        for &i in &order {
            for d in &round[..4] {
                let j = i.wrapping_add_signed(*d);
                if was[i] > 0.0 && ground[j].is_finite() && was[j] > 0.0 {
                    let drop = ground[i] + was[i] - ground[j] - was[j];
                    // Each pair is met from both sides: one gives, the other takes.
                    snow[i] -= (0.12 * drop).clamp(-0.2 * was[j], 0.2 * was[i]);
                }
            }
        }
    }
    // Whether the surface goes from a cell to one beside it that stands `rise` higher.
    let near = |i: usize, j: usize, rise: f32| {
        let straight = i.abs_diff(j) == 1 || i.abs_diff(j) == wide;
        rise.abs()
            < CLIFF
                * step
                * if straight {
                    1.0
                } else {
                    std::f32::consts::SQRT_2
                }
    };
    // And its edge is as smooth as a grain is small, whatever steps the grid cuts the rim into.
    for _ in 0..2 {
        let was = snow.clone();
        for &i in &order {
            let beside = |d: &isize| {
                let j = i.wrapping_add_signed(*d);
                was[if near(i, j, ground[i] - ground[j]) {
                    j
                } else {
                    i
                }]
            };
            let around = round.iter().map(beside).sum::<f32>();
            snow[i] = 0.5 * was[i] + around / 16.0;
        }
    }
    let across = (wide - 1) * PARTS + 1;
    let part = step / PARTS as f32;
    let fine = upper_surface(faces, low, part, across, (deep - 1) * PARTS + 1);
    let steep = |rise: f32| ((rise - REPOSE) / (CLIFF - REPOSE)).clamp(0.0, 1.0);
    // The surface of the snow that came to rest, over the finer grid.
    let laid: Vec<f32> = (0..fine.len())
        .map(|i| {
            let [(x, s), (z, t)] = [i % across, i / across].map(|c| {
                let cell = c / PARTS;
                (cell, (c - cell * PARTS) as f32 / PARTS as f32)
            });
            let snow = |x: usize, z: usize| snow.get(z * wide + x).copied().unwrap_or(0.0);
            let row = |z: usize| snow(x, z) * (1.0 - s) + snow(x + 1, z) * s;
            fine[i] + row(z) * (1.0 - t) + row(z + 1) * t
        })
        .collect();
    // How far it is too steep for snow at a point of the finer grid, over
    // `reach` of its cells either way: the object's own surface, but where the
    // snow has buried it.
    let too_steep = |i: usize, reach: usize| {
        let lean = |at: &[f32]| {
            let slope = |by: usize| {
                let beside = |j: Option<usize>| {
                    let h = j.and_then(|j| at.get(j)).filter(|h| h.is_finite());
                    h.map_or((at[i], 0.0), |&h| (h, 1.0))
                };
                let (a, m) = beside(i.checked_sub(by * reach));
                let (b, n) = beside(Some(i + by * reach));
                (b - a) / (part * reach as f32 * f32::max(m + n, 1.0))
            };
            Vec2::new(slope(1), slope(across)).length()
        };
        if fine[i].is_finite() {
            steep(lean(&fine).min(lean(&laid)))
        } else {
            1.0
        }
    };
    let side: Vec<f32> = (0..fine.len()).map(|i| too_steep(i, 1)).collect();
    // It rounds off towards the rim over the last cells before it and ends
    // there, where half of what lies round a point is gone: too steep itself,
    // or below something that is. The rim is looked for between the grid's
    // points and the depth goes on below 0 past it, so the edge is an even line
    // and not the cells the rim is cut into. What climbs steeply beside level
    // ground is a wall, which neither holds snow nor lets it go.
    // `held`: of the point `i` at `height`, 1 well inside to -1 well past it.
    let held = |i: usize, height: f32| {
        let (mut held, mut whole) = (0.0, 0.0);
        let at = [i % wide, i / wide].map(|c| (c * PARTS) as isize);
        let level = 1.0 - too_steep(at[1] as usize * across + at[0] as usize, PARTS / 2);
        // (Half a cell apart, out to two and a half.)
        for dz in -5..=5_isize {
            for dx in -5..=5_isize {
                let share = ((6 - dx.abs()) * (6 - dz.abs())) as f32;
                let x = at[0] + dx * PARTS as isize / 2;
                let z = at[1] + dz * PARTS as isize / 2;
                let within = (0..across as isize).contains(&x) && z >= 0;
                let there = within.then(|| z as usize * across + x as usize);
                let there = there.filter(|&there| there < fine.len());
                let (under, side) =
                    there.map_or((f32::NEG_INFINITY, 1.0), |there| (fine[there], side[there]));
                let far = dx.abs().max(dz.abs()).max(1) as f32 * 0.5;
                let falls = (height - under) / (step * far);
                let on = (1.0 - side) * (1.0 - steep(falls)) * (1.0 - steep(-falls) * level);
                let wall = level * (-falls / REPOSE).clamp(0.0, 1.0);
                held += share * on;
                whole += share * (on + (1.0 - on) * (1.0 - wall));
            }
        }
        if whole <= 0.0 {
            return -1.0;
        }
        ((held / whole - RIM) / (1.0 - RIM)).clamp(-1.0, 1.0)
    };
    // Where the object falls too steeply across the cell for any two beside
    // each other down it to join.
    let sheer: Vec<bool> = (0..ground.len())
        .map(|i| {
            let (at, half) = ((i / wide * across + i % wide) * PARTS, PARTS / 2);
            let row = across;
            let across = |by: usize| {
                let ends = (at.checked_sub(by), fine.get(at + by));
                let (Some(a), Some(b)) = (ends.0.map(|a| fine[a]), ends.1) else {
                    return 0.0;
                };
                (a - b) / step
            };
            Vec2::new(across(half), across(half * row)).length() >= CLIFF * std::f32::consts::SQRT_2
        })
        .collect();
    let mut inside = vec![0.0_f32; ground.len()];
    for &i in &order {
        inside[i] = held(i, ground[i]);
        // (What the slides left of a grain or two is none: the edge runs
        // between the points there too.)
        snow[i] -= 0.02 * FULL;
        if snow[i] > 0.0 {
            snow[i] *= inside[i].max(0.0) * (2.0 - inside[i].max(0.0));
        }
    }
    // It climbs from there no steeper than packed snow holds at an edge.
    for sweep in 0..4 {
        for n in 0..order.len() {
            let i = order[if sweep % 2 == 0 {
                n
            } else {
                order.len() - 1 - n
            }];
            for (k, d) in round.iter().enumerate() {
                let j = i.wrapping_add_signed(*d);
                if snow[i] > 0.0 && near(i, j, ground[i] - ground[j]) {
                    let most = ground[j] + snow[j].max(0.0) + EDGE * stands(k) - ground[i];
                    snow[i] = snow[i].min(most.max(0.0));
                }
            }
        }
    }
    // Past the rim it falls below 0 as it came: between a point inside and one
    // outside it is 0 where the rim passes, however deep it is inside.
    let falls = |snow: &[f32], t: f32, from: &[usize]| {
        let from = from.iter().filter(|&&f| snow[f] > 0.0 && inside[f] > 0.0);
        let (sum, count) = from.fold((0.0, 0.0), |(sum, count), &f| {
            (sum + snow[f] / inside[f], count + 1.0)
        });
        t.min(0.0) * sum / f32::max(count, 1.0)
    };
    let was = snow.clone();
    for &i in &order {
        if inside[i] <= 0.0 {
            let beside = round.map(|d| i.wrapping_add_signed(d));
            snow[i] = falls(&was, inside[i], &beside);
        }
    }
    let ridges = ridges(&fine, &ground, step, wide, deep);
    let mut ground = ground;
    for &i in &order {
        ground[i] += ridges[i] * (snow[i] / (0.1 * FULL)).clamp(0.0, 1.0);
    }
    let past = |j: usize, height: f32, feet: &[usize]| falls(&snow, held(j, height), feet);
    let bed = surface(&ground, &snow, step, wide, &sheer, near, past);
    Some((bed, low))
}

/// How far the faces stand over the grid's own surface round each of its
/// points: the snow's surface is straight between them, and a ridge that runs
/// there came up through it in a row of teeth.
fn ridges(fine: &[f32], ground: &[f32], step: f32, wide: usize, deep: usize) -> Vec<f32> {
    let across = (wide - 1) * PARTS + 1;
    let mut over = vec![0.0_f32; ground.len()];
    for z in 0..deep - 1 {
        for x in 0..wide - 1 {
            let at = z * wide + x;
            let round = [at, at + 1, at + wide, at + wide + 1];
            let h = round.map(|i| ground[i]);
            let apart = h.iter().copied().fold(f32::NEG_INFINITY, f32::max)
                - h.iter().copied().fold(f32::INFINITY, f32::min);
            // (Nor across a cliff, which the surface does not hang over.)
            if h.iter().any(|h| !h.is_finite()) || apart >= 2.0 * CLIFF * step {
                continue;
            }
            let mut most = 0.0_f32;
            for v in 0..=PARTS {
                for u in 0..=PARTS {
                    let (s, t) = (u as f32 / PARTS as f32, v as f32 / PARTS as f32);
                    // The two triangles `surface` cuts the cell into.
                    let flat = if s > t {
                        h[0] + s * (h[1] - h[0]) + t * (h[3] - h[1])
                    } else {
                        h[0] + t * (h[2] - h[0]) + s * (h[3] - h[2])
                    };
                    most = most.max(fine[(z * PARTS + v) * across + x * PARTS + u] - flat);
                }
            }
            for i in round {
                over[i] = over[i].max(most.min(0.5 * CLIFF * step));
            }
        }
    }
    over
}

/// The highest point of the faces over each cell of the grid; minus
/// infinity where there is none.
fn upper_surface(faces: &[[Vec3; 3]], low: Vec3, step: f32, wide: usize, deep: usize) -> Vec<f32> {
    let mut ground = vec![f32::NEG_INFINITY; wide * deep];
    for face in faces {
        let [a, b, c] = face.map(|p| p - low);
        let [u, v] = [(b - a).xz(), (c - a).xz()];
        let det = u.perp_dot(v);
        if det.abs() < 1e-10 {
            continue;
        }
        let from = (a.min(b).min(c).xz() / step).ceil().as_uvec2();
        let to = (a.max(b).max(c).xz() / step).as_uvec2();
        for z in from.y..=to.y {
            for x in from.x..=to.x {
                let q = Vec2::new(x as f32, z as f32) * step - a.xz();
                let s = q.perp_dot(v) / det;
                let t = u.perp_dot(q) / det;
                if s >= -1e-4 && t >= -1e-4 && s + t <= 1.0001 {
                    let h = &mut ground[z as usize * wide + x as usize];
                    *h = h.max(a.y + s * (b.y - a.y) + t * (c.y - a.y));
                }
            }
        }
    }
    ground
}

/// The snow's surface over the cells it lies in and the bare ones round
/// them, where it thins to nothing. It runs on a cell further than what it lies
/// on: past a rim, so that its depth passes 0 at the rim itself (`past`: the
/// depth at a cell, for the height the snow's ground would have there and the
/// cells it comes from), and level into a wall, which hides its end. Stopped
/// at the last cell before either, it ended in a row of teeth.
fn surface(
    ground: &[f32],
    snow: &[f32],
    step: f32,
    wide: usize,
    sheer: &[bool],
    near: impl Fn(usize, usize, f32) -> bool,
    past: impl Fn(usize, f32, &[usize]) -> f32,
) -> Bed {
    let top = |i: usize| ground[i] + snow[i].max(0.0);
    // (Or by the snow's surface: a crack it has filled does not part it.) A
    // cliff's own cells join nothing: here and there one stands near enough the
    // rim to join it, and the edge ran down the cliff to each of those.
    let joined = |i: usize, j: usize| {
        ground[i].is_finite()
            && ground[j].is_finite()
            && ((near(i, j, ground[i] - ground[j]) && !sheer[i] && !sheer[j])
                || (snow[i].min(snow[j]) > 0.0 && near(i, j, top(i) - top(j))))
    };
    let mut bed = Bed {
        points: Vec::new(),
        indices: Vec::new(),
    };
    let mut ids = vec![u32::MAX; ground.len()];
    let mut id = |bed: &mut Bed, i: usize| {
        if ids[i] == u32::MAX {
            ids[i] = bed.points.len() as u32;
            let slope = |a: usize, b: usize| {
                let (a, b) = (
                    if joined(i, a) { a } else { i },
                    if joined(i, b) { b } else { i },
                );
                let run = f32::from(u8::from(a != i) + u8::from(b != i)) * step;
                if run > 0.0 {
                    (top(a) - top(b)) / run
                } else {
                    0.0
                }
            };
            let n = Vec3::new(slope(i - 1, i + 1), 1.0, slope(i - wide, i + wide));
            let (x, z) = ((i % wide) as f32, (i / wide) as f32);
            let at = Vec3::new(x * step, ground[i], z * step);
            bed.points.push((at, n.normalize(), snow[i]));
        }
        ids[i]
    };
    // The corner `j` of the surface that `from` is on. Where the cells round `j`
    // join the two, however far round, that is the cell itself; else the snow
    // round it gone on to `j`, one point for all that is joined there. Told
    // from each triangle's own cell, triangles side by side ended apart.
    let mut ends = HashMap::new();
    let mut corner = |bed: &mut Bed, j: usize, from: usize| {
        if j == from || joined(j, from) {
            return id(bed, j);
        }
        let (x, z) = (j % wide, j / wide);
        let cell =
            |x: usize, z: usize| (x < wide && z * wide < ground.len()).then_some(z * wide + x);
        let round = [0, 1, 2, 3, 5, 6, 7, 8]
            .map(|k| cell((x + k % 3).checked_sub(1)?, (z + k / 3).checked_sub(1)?));
        let mut feet = vec![from];
        let mut next = 0;
        while let Some(&at) = feet.get(next) {
            next += 1;
            for f in round.into_iter().flatten() {
                let beside = (f % wide)
                    .abs_diff(at % wide)
                    .max((f / wide).abs_diff(at / wide))
                    == 1;
                if beside && !feet.contains(&f) && joined(f, at) {
                    feet.push(f);
                }
            }
        }
        if feet.iter().any(|&f| joined(f, j)) {
            return id(bed, j);
        }
        // (In one order whichever of them asks.)
        feet.sort_unstable();
        *ends.entry((j, feet[0])).or_insert_with(|| {
            let count = feet.len() as f32;
            let wall = ground[j] > feet.iter().map(|&f| ground[f]).sum::<f32>() / count;
            let height = feet.iter().map(|&f| {
                // On past a rim it falls or climbs as it came there.
                let back = cell(
                    (2 * (f % wide)).wrapping_sub(x),
                    (2 * (f / wide)).wrapping_sub(z),
                );
                let back = back.filter(|&b| !wall && joined(b, f));
                ground[f] + back.map_or(0.0, |b| ground[f] - ground[b])
            });
            let height = height.sum::<f32>() / count;
            let depth = if wall {
                feet.iter().map(|&f| snow[f]).sum::<f32>() / count
            } else {
                past(j, height, &feet)
            };
            let at = Vec3::new(x as f32 * step, height, z as f32 * step);
            bed.points.push((at, Vec3::Y, depth));
            bed.points.len() as u32 - 1
        })
    };
    for i in wide + 1..ground.len() {
        if i % wide == 0 {
            continue;
        }
        for face in [[i - wide - 1, i - 1, i], [i - wide - 1, i, i - wide]] {
            // Snow at two heights beside a cliff has a face each.
            let first = bed.indices.len();
            for from in face {
                if !ground[from].is_finite() || snow[from] <= 0.0 {
                    continue;
                }
                let at = face.map(|j| corner(&mut bed, j, from));
                if !bed.indices[first..].as_chunks::<3>().0.contains(&at) {
                    bed.indices.extend(at);
                }
            }
        }
    }
    bed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square roof `side` across, its ridge `rise` over its eaves.
    fn gable(side: f32, rise: f32) -> Vec<[Vec3; 3]> {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * side, y * rise, z * side);
        let slab = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| [[a, b, c], [a, c, d]];
        [
            slab(p(0., 0., 0.), p(0., 0., 1.), p(0.5, 1., 1.), p(0.5, 1., 0.)),
            slab(p(0.5, 1., 0.), p(0.5, 1., 1.), p(1., 0., 1.), p(1., 0., 0.)),
        ]
        .concat()
    }

    /// The most snow the bed has over `at` below `under`, from its lowest corner.
    fn over(bed: &Bed, at: Vec3, under: f32) -> f32 {
        let faces = bed.indices.as_chunks::<3>().0.iter();
        let depths = faces.filter_map(|face| {
            let [a, b, c] = face.map(|i| bed.points[i as usize]);
            let [u, v, q] = [b.0 - a.0, c.0 - a.0, at - a.0].map(|p| p.xz());
            let s = q.perp_dot(v) / u.perp_dot(v);
            let t = u.perp_dot(q) / u.perp_dot(v);
            let of = |a: f32, b: f32, c: f32| a + s * (b - a) + t * (c - a);
            let inside = s >= -1e-3 && t >= -1e-3 && s + t <= 1.001;
            (inside && of(a.0.y, b.0.y, c.0.y) < under).then_some(of(a.2, b.2, c.2))
        });
        depths.fold(f32::NEG_INFINITY, f32::max)
    }

    /// A lumpy stone a metre across.
    fn stone() -> MeshData {
        let n = 9;
        let at = |i: usize| {
            let (x, z) = ((i % n) as f32 / 8.0 - 0.5, (i / n) as f32 / 8.0 - 0.5);
            [x, 0.3 - x * x - z * z + 0.04 * (i * i % 7) as f32 / 7.0, z]
        };
        let vertex = |i| crate::Vertex {
            position: at(i),
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            color: [1.0; 4],
            tangent: [0.0; 4],
        };
        let corners = (0..n * n).filter(|i| i % n < n - 1 && i / n < n - 1);
        let faces = corners.flat_map(|i| [i, i + n, i + 1, i + 1, i + n, i + n + 1]);
        MeshData {
            vertices: (0..n * n).map(vertex).collect(),
            indices: faces.map(|i| i as u32).collect(),
        }
    }

    #[test]
    fn a_turning_stone_leaves_the_others_their_snow() {
        let stone = stone();
        let mut beds = Beds::default();
        // The first stone rolls; the others lie still, each its own way round.
        let mut frame = |roll: f32| {
            beds.turn();
            let snow: Vec<_> = (0..4)
                .map(|k| {
                    let turn = match k {
                        0 => Mat3::from_rotation_x(roll),
                        _ => Mat3::from_rotation_y(k as f32),
                    };
                    beds.under(k, (0, 1), &stone, turn, Vec3::ONE, false, false)
                })
                .collect();
            (snow, beds.waiting)
        };
        let mut roll = 0.0;
        for n in 0..60 {
            roll = 0.03 * n as f32;
            let (snow, waiting) = frame(roll);
            if n >= 4 {
                assert!(!waiting, "frame {n}");
                for (k, snow) in snow.iter().enumerate() {
                    let left = snow.as_ref().expect("snow").left;
                    assert!(k == 0 || left == 1.0, "frame {n}, stone {k}: {left}");
                }
            }
            // It carries its snow along while it hardly leans, and no more
            // once it lies on its side.
            let first = snow[0].as_ref().expect("snow");
            assert!(n > 3 || first.left > 0.99, "frame {n}: {}", first.left);
            assert!(n < 30 || first.left == 0.0, "frame {n}: {}", first.left);
        }
        // At rest it is waited for, until it carries what settles there.
        let mut frames = 0;
        let snow = loop {
            let (mut snow, waiting) = frame(roll);
            frames += 1;
            if !waiting {
                break snow.remove(0).unwrap();
            }
            assert!(frames < 60);
        };
        assert!(frames > 1 && snow.left == 1.0 && snow.turned == Mat3::IDENTITY);
    }

    #[test]
    fn snow_lies_on_what_it_can_stand_on_and_slides_off_the_rest() {
        let (gentle, _) = settle(&gable(1.0, 0.25)).unwrap();
        let ridge = |bed: &Bed| {
            let mid =
                |p: &&(Vec3, Vec3, f32)| (p.0.x - 0.5).abs() < 0.1 && (p.0.z - 0.5).abs() < 0.2;
            let held: Vec<f32> = bed.points.iter().filter(mid).map(|p| p.2).collect();
            held.iter().sum::<f32>() / held.len().max(1) as f32
        };
        assert!(ridge(&gentle) > 0.8 * FULL, "{}", ridge(&gentle));
        let (steep, _) = settle(&gable(1.0, 1.0)).unwrap();
        let most = steep.points.iter().map(|p| p.2).fold(0.0, f32::max);
        assert!(most < 0.5 * FULL, "{most}");
    }

    #[test]
    fn a_ridge_between_the_grids_points_stays_under_its_snow() {
        // The ridge runs across the grid at an angle, and little snow lies yet.
        let turn = Mat3::from_rotation_y(0.3);
        let roof = gable(1.0, 0.45);
        let roof: Vec<_> = roof.iter().map(|f| f.map(|p| turn * p)).collect();
        let (bed, low) = settle(&roof).unwrap();
        let mut checked = 0;
        for face in bed.indices.as_chunks::<3>().0 {
            let p = face.map(|i| bed.points[i as usize]);
            if p.iter().any(|p| p.2 < 0.1 * FULL) {
                continue;
            }
            for (s, t) in [(0.5, 0.5), (0.5, 0.0), (0.0, 0.5), (0.33, 0.33), (0.2, 0.6)] {
                let top = |k: usize| p[k].0 + Vec3::Y * 0.02 * p[k].2;
                let at = top(0) + s * (top(1) - top(0)) + t * (top(2) - top(0)) + low;
                let x = (turn.transpose() * at).x;
                let roof = 0.45 * (1.0 - 2.0 * (x - 0.5).abs());
                assert!(at.y > roof - 0.001, "{at} under the roof's {roof}");
                checked += 1;
            }
        }
        assert!(checked > 1000, "{checked}");
    }

    #[test]
    fn snow_at_the_foot_of_a_wall_reaches_the_wall() {
        // A floor against a block, turned against the grid.
        let turn = Mat3::from_rotation_y(0.4);
        let p = |x: f32, y: f32, z: f32| turn * Vec3::new(x, y, z);
        let flat = |from: f32, to: f32, y: f32| {
            [
                [p(from, y, 0.), p(from, y, 1.), p(to, y, 1.)],
                [p(from, y, 0.), p(to, y, 1.), p(to, y, 0.)],
            ]
        };
        let (bed, low) = settle(&[flat(0., 1., 0.), flat(1., 1.6, 0.5)].concat()).unwrap();
        for n in 0..200 {
            let at = p(0.999, 0.0, 0.2 + 0.003 * n as f32) - low;
            let most = over(&bed, at, 0.25);
            assert!(most > 0.5 * FULL, "{at}: {most}");
        }
    }

    #[test]
    fn a_bed_thins_to_nothing_at_the_rim() {
        // A flat top turned against the grid, its side falling away: from as
        // steep as a face the grid still joins to the top, to a cliff.
        for run in [0.5, 0.33, 0.2] {
            let turn = Mat3::from_rotation_y(0.4);
            let p = |x: f32, y: f32, z: f32| turn * Vec3::new(x, y, z);
            let faces = [
                [p(0., 1., 0.), p(0., 1., 1.), p(1., 1., 1.)],
                [p(0., 1., 0.), p(1., 1., 1.), p(1., 1., 0.)],
                [p(1., 1., 0.), p(1., 1., 1.), p(1.0 + run, 0., 1.)],
                [p(1., 1., 0.), p(1.0 + run, 0., 1.), p(1.0 + run, 0., 0.)],
            ];
            let (bed, low) = settle(&faces).unwrap();
            let most = bed.points.iter().map(|p| p.2).fold(0.0, f32::max);
            assert!(most > 0.9 * FULL, "{most}");
            // An edge of one face alone, by where it lies.
            let mut edges = HashMap::new();
            let place = |i: u32| {
                (bed.points[i as usize].0.xz() * 1e4)
                    .round()
                    .as_ivec2()
                    .to_array()
            };
            for &[a, b, c] in bed.indices.as_chunks::<3>().0 {
                for (i, j) in [(a, b), (b, c), (c, a)] {
                    let key = (place(i).min(place(j)), place(i).max(place(j)));
                    let depth = bed.points[i as usize].2.max(bed.points[j as usize].2);
                    edges.entry(key).or_insert((0, depth)).0 += 1;
                }
            }
            for (count, left) in edges.into_values() {
                assert!(count > 1 || left < 1e-4, "{run}: {left}");
            }
            // (A cell is 16 mm.)
            for n in 0..200 {
                let z = 0.2 + 0.003 * n as f32;
                let [on, off] = [0.99, 1.016].map(|x| over(&bed, p(x, 1., z) - low, f32::INFINITY));
                assert!(
                    on > 0.0 && off <= 0.0,
                    "{run}, {z}: {on} on the rim, {off} past it"
                );
            }
        }
    }

    #[test]
    fn settled_snow_is_steeper_than_it_can_stand_nowhere() {
        // A pit between two peaks: what slides in stays in.
        let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let faces = [
            [p(0., 0.4, 0.), p(0., 0.4, 1.), p(0.4, 0., 1.)],
            [p(0., 0.4, 0.), p(0.4, 0., 1.), p(0.4, 0., 0.)],
            [p(0.4, 0., 0.), p(0.4, 0., 1.), p(1., 0.9, 1.)],
            [p(0.4, 0., 0.), p(1., 0.9, 1.), p(1., 0.9, 0.)],
        ];
        let (bed, low) = settle(&faces).unwrap();
        let at = |x: f32| {
            let near = bed
                .points
                .iter()
                .filter(|q| ((q.0 + low).z - 0.5).abs() < 0.02);
            near.min_by(|a, b| {
                ((a.0 + low).x - x)
                    .abs()
                    .total_cmp(&((b.0 + low).x - x).abs())
            })
            .unwrap()
        };
        assert!(at(0.4).2 > 1.05 * FULL, "{}", at(0.4).2);
        for (_, n, depth) in &bed.points {
            assert!(depth.abs() < 1.0);
            assert!(*depth < 0.02 || n.xz().length() / n.y < 2.0 * REPOSE);
        }
    }
}
