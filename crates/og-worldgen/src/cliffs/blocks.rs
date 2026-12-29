//! A wall of jointed rock, built of its blocks.
//!
//! Rock parts along planes: its beds and its joints. So the wall is a
//! partition of its face, height by strike, into blocks: panels between
//! joints that run through the beds, beds across each panel, blocks along a
//! bed, and, where the wall is shattered, pieces of pieces, each smaller and
//! sunk deeper than the one it broke from. A block's face breaks as one plane.
//! The strips between neighbours are the ledges, undersides and joint sides.
//! No row or column of a grid crosses a face, so a sound wall costs few
//! triangles; its long edges are then cut and the whole worn out of true.

use super::{Beds, CliffMesh, Cliffs, smooth, value};
use og_core::glam::{Vec2, Vec3};
use og_core::hash::{mix64, unit24_of64};
use og_core::noise::perlin3;
use std::collections::BTreeMap;

/// The wall before its rock parts: where it stands at a place along the
/// strike and a height, the level way out of it, and how much of the
/// blocks' relief stands there (0 where it eases into the ground).
pub(super) struct Sheet {
    pub at: Vec3,
    pub out: Vec3,
    pub hold: f32,
    /// How far its joints and beds may bend (0 to 1).
    pub bend: f32,
    /// Which rock it is of: none wears by what stands beside it in another.
    pub rock: u8,
}

/// A stretch of wall whose blocks are counted from `from` towards `to`.
/// Moving `to` moves none but the last of them.
pub(super) struct Arm {
    pub from: f32,
    pub to: f32,
    pub salt: u64,
    /// Where along the strike a fault crosses it, in order, and how far the
    /// beds past it have sunk.
    pub faults: Vec<(f32, f32)>,
}

impl Arm {
    /// How far the beds have sunk at `s` along the strike (m).
    pub(super) fn sunk(&self, s: f32) -> f32 {
        let past = self.faults.partition_point(|f| f.0 <= s);
        past.checked_sub(1).map_or(0.0, |k| self.faults[k].1)
    }
}

/// Places in the partition, in 1/1024 m: neighbours share them exactly.
type Place = [i32; 2];
const FINE: f32 = 1024.0;
/// The longest edge a weathered wall keeps straight, in blocks.
const GRAIN: f32 = 0.5;
/// The shortest piece an arris is cut to (m), and how often it is worn: how
/// broadly it rounds.
const FACET: f32 = 0.16;
const ROUNDS: u32 = 3;
/// The least share of a leaf that the step to the next takes.
const STEP: f32 = 0.14;
/// The least radius that shows (m).
const LEAST: f32 = 0.1;
/// The shortest edge that has room for the round of an arris it runs from (m).
const ROOM: f32 = 0.3;
/// How far a swelling face may lie from its triangles (m).
const TRUE: f32 = 0.04;
/// The thickest a block comes away whole from a crest (m).
const COURSE: f32 = 1.5;
/// The deepest a block's face lies behind the wall, in [`Cliffs::relief`].
pub(super) const DEEPEST: f32 = 1.0;

#[derive(Clone, Copy)]
pub(super) struct Block {
    lo: Place,
    hi: Place,
    /// How far its middle stands out (m), and its face's slope along the
    /// strike and up the wall.
    out: f32,
    lean: Vec2,
    id: u64,
    /// The bed it is of.
    bed: i32,
    /// Nothing much lies on it: it is of the wall's crest.
    free: bool,
    /// It is a slice of a larger block.
    slice: Option<Slice>,
}

/// What a slice has of the block it is of.
#[derive(Clone, Copy)]
struct Slice {
    /// That block's middle, which `out` is measured at: all lie in its plane.
    about: [f32; 2],
    /// The ends along the strike where the next slice carries on: no joint is
    /// there, so nothing has worn or broken.
    runs_on: [bool; 2],
}

fn unit(id: u64, k: u64) -> f32 {
    unit24_of64(mix64(id ^ mix64(k)))
}

/// The slopes of a block's face. Most part along the wall's own joints and lie
/// all but parallel; now and then one breaks along another set.
const SETS: [[f32; 2]; 4] = [[0.3, 0.02], [-0.26, -0.05], [0.05, -0.34], [-0.12, 0.16]];

fn lean(p: &Cliffs, id: u64) -> Vec2 {
    let pick = unit(id, 31) / (0.64 * p.rock.disorder * p.rock.disorder).max(1e-6);
    if pick < 1.0 {
        Vec2::from(SETS[(pick * SETS.len() as f32) as usize % SETS.len()])
            * (0.6 + 0.6 * unit(id, 32))
    } else {
        Vec2::new(unit(id, 33) - 0.5, unit(id, 34) - 0.5) * (0.24 * p.rock.disorder)
    }
}

/// Where a place of the partition lies on the wall. Joints dip and beds
/// roll, so few blocks are square; `loose` is 0 where the wall must keep to
/// its line.
/// How far joints and beds bend, of what they do in rock of middling disorder.
/// Much further and they would cross.
fn bends(p: &Cliffs) -> f32 {
    (2.0 * p.rock.disorder).min(0.6 + 0.8 * p.rock.disorder)
}

fn dipped(p: &Cliffs, salt: u64, q: Vec2, loose: f32) -> Vec2 {
    let (s, y) = (q.x / (2.6 * p.joint), q.y / (2.4 * p.bed));
    let joint = value(s, y, salt ^ 21) + 0.5 * value(2.3 * s, 2.1 * y, salt ^ 22);
    let bed = value(0.8 * s, 0.4 * y, salt ^ 23);
    q + Vec2::new(0.42 * p.joint * joint, 0.45 * p.bed * bed) * (loose * bends(p))
}

impl Block {
    fn size(&self) -> Vec2 {
        Vec2::new(
            (self.hi[0] - self.lo[0]) as f32,
            (self.hi[1] - self.lo[1]) as f32,
        ) / FINE
    }

    /// Its middle: along the strike, and its height.
    pub(super) fn middle(&self) -> [f32; 2] {
        std::array::from_fn(|k| (self.lo[k] + self.hi[k]) as f32 / (2.0 * FINE))
    }

    /// The height of its top.
    pub(super) fn top(&self) -> f32 {
        self.hi[1] as f32 / FINE
    }

    /// Places along the strike from end to end, no further apart than `step`.
    pub(super) fn across(&self, step: f32) -> impl Iterator<Item = f32> + use<> {
        let (from, long) = (self.lo[0] as f32 / FINE, self.size().x);
        let count = (long / step).ceil().max(1.0) as u32;
        (0..=count).map(move |i| from + long * i as f32 / count as f32)
    }

    /// Cuts it off at heights `foot` and `top`; `None` where nothing is left.
    pub(super) fn within(mut self, foot: f32, top: f32) -> Option<Block> {
        self.lo[1] = self.lo[1].max((foot * FINE) as i32);
        self.hi[1] = self.hi[1].min((top * FINE) as i32);
        (self.hi[1] - self.lo[1] > 32).then_some(self)
    }

    /// Cuts it across the strike into pieces no longer than `long`, all in
    /// its own plane, so its edges can follow a line that bends.
    pub(super) fn slices(self, long: f32) -> impl Iterator<Item = Block> {
        let count = (self.size().x / long).ceil().max(1.0) as i32;
        let about = self.middle();
        let at = move |i: i32| self.lo[0] + (self.hi[0] - self.lo[0]) * i / count;
        (0..count).map(move |i| {
            let mut piece = self;
            (piece.lo[0], piece.hi[0]) = (at(i), at(i + 1));
            piece.slice = (count > 1).then_some(Slice {
                about,
                runs_on: [i > 0, i + 1 < count],
            });
            piece
        })
    }

    /// Stands it out about `out` at least, its beds still apart.
    pub(super) fn carried(mut self, out: f32) -> Block {
        self.out = self.out.max(0.8 * out + 0.9 * self.out);
        self
    }

    /// It, or where the rock's `top` slopes through it the pieces it has
    /// broken into along the strike, so the crest steps down by no more than
    /// a piece is wide.
    pub(super) fn stepped(self, p: &Cliffs, top: &impl Fn(f32) -> f32) -> Vec<Block> {
        let [lo, hi] = [self.lo, self.hi].map(|at| at.map(|v| v as f32 / FINE));
        let across = [top(lo[0]), top(0.5 * (lo[0] + hi[0])), top(hi[0])];
        let low = across.into_iter().fold(f32::MAX, f32::min);
        let high = across.into_iter().fold(f32::MIN, f32::max);
        if hi[0] - lo[0] < 1.2 * p.joint.min(p.bed)
            || low > hi[1]
            || high < lo[1]
            || high - low < 0.3 * (hi[1] - lo[1])
        {
            // A thick bed comes away in courses, not all of it or none.
            let mut worn = self;
            let mean = 0.5 * (low + high);
            if hi[1] - lo[1] > COURSE && mean - lo[1] > 0.4 * COURSE && mean < hi[1] {
                worn.hi[1] = (mean * FINE) as i32;
            }
            return vec![worn];
        }
        let cut = 0.35 + 0.3 * unit(self.id, 45);
        let at = self.lo[0] + ((self.hi[0] - self.lo[0]) as f32 * cut) as i32;
        let mut pieces = [self; 2];
        pieces[0].hi[0] = at;
        pieces[1].lo[0] = at;
        let mut all = Vec::new();
        for (k, mut piece) in pieces.into_iter().enumerate() {
            piece.id = mix64(self.id ^ 0x57e9 ^ k as u64);
            piece.out += self.lean.x * (piece.middle()[0] - self.middle()[0]);
            all.extend(piece.stepped(p, top));
        }
        all
    }

    /// Breaks it in two and those again, while pieces of its size break.
    /// However many times it breaks, no piece sinks past `deep`: the hill
    /// stands close behind.
    fn shatter(self, p: &Cliffs, salt: u64, depth: u32, deep: f32, into: &mut Vec<Block>) {
        let size = self.size();
        let [s, y] = self.middle();
        let fracture = p.rock.fracture;
        let broken = value(s / 4.6, y / 3.4, salt ^ 3) + 0.4 * value(s / 1.3, y, salt ^ 4);
        let broken = broken + 1.4 * (fracture - 0.5);
        // The least piece, and how readily a block this size breaks: large
        // ones have more flaws to break at.
        let least = 0.14 * p.joint.min(1.6 * p.bed);
        let large = smooth(least, 8.0 * least, size.max_element());
        let shattered = smooth(0.0, 0.55, broken);
        let chance = 0.12 * large + shattered * (0.5 + 0.4 * large);
        let chance = chance * (2.0 * fracture).min(1.0);
        let axis = usize::from(size.y > 0.8 * size.x);
        // No block outlasts the joints it lies between. How much rock holds
        // together between two of them differs tenfold: whole panels stand in
        // sound rock, crumbs where it is shattered. What stays large is
        // cracked (`cracks`), so none is left blank.
        let flaws = unit(self.id, 44);
        let sound = (0.45 + 1.5 * flaws * flaws) * (1.0 - 0.8 * shattered) * p.joint * 1.6 * p.bed;
        let sound = sound * og_core::math::pow(4.0, 1.0 - 2.0 * fracture);
        let blank = size.x * size.y > sound;
        let most = 1.3 + (0.5 - fracture).max(0.0);
        let whole = !blank && size.x < most * p.joint && size.y < 1.31 * most * p.bed;
        if depth == 7 || size[axis] < 2.0 * least || (whole && unit(self.id, 40) > chance) {
            into.push(self);
            return;
        }
        // A blank face loses a corner or a slab off one side rather than half.
        let side = unit(self.id, 41);
        let cut = if !blank {
            0.28 + 0.44 * side
        } else if side < 0.5 {
            0.2 + 0.3 * side
        } else {
            0.5 + 0.3 * side
        };
        let at = self.lo[axis] + ((self.hi[axis] - self.lo[axis]) as f32 * cut) as i32;
        for k in 0..2 {
            let mut piece = self;
            if k == 0 {
                piece.hi[axis] = at;
            } else {
                piece.lo[axis] = at;
            }
            piece.id = mix64(self.id ^ 0x9e37 ^ k);
            // It lies in its parent's plane until it has come loose.
            let [ms, my] = piece.middle();
            piece.out += self.lean.dot(Vec2::new(ms - s, my - y));
            if blank || unit(piece.id, 42) < 0.55 {
                let sunk = (0.1 + 0.9 * unit(piece.id, 43)) * 0.42 * piece.size().min_element();
                piece.out = (piece.out - sunk).max(deep.min(piece.out));
                piece.lean = lean(p, piece.id);
            }
            piece.shatter(p, salt, depth + 1, deep, into);
        }
    }
}

/// A line a block's face has broken along, from one side of it to another.
struct Break {
    line: [Place; 2],
    /// What lies past it, counterclockwise from its first end to its second.
    past: Past,
}

enum Past {
    /// A corner that has spalled: the rock falls away from the line this
    /// steeply.
    Falls(f32),
    /// Rock that has parted from the rest along a crack: how far behind what
    /// it was part of it stands at the line's middle (m), and its slope to it.
    Parted(f32, Vec2),
}

impl Block {
    /// Where its face has broken. The lines never cross, and each runs from
    /// side to side.
    fn breaks(&self, p: &Cliffs) -> Vec<Break> {
        // Slices would each break in a way of their own.
        if self.slice.is_some() {
            return Vec::new();
        }
        let size = self.size();
        // Pieces of one block break each in its own way.
        let id = mix64(self.id ^ self.lo[0] as u64);
        let roll = |n: u64| unit(id, 80 + n);
        let large = smooth(0.1, 0.4, size.x * size.y / (p.joint * 1.6 * p.bed));
        let short = size.min_element();
        let often = 2.0 * p.rock.fracture;
        let cracked = (0.25 + 0.75 * large) * often.min(1.0);
        if short > 0.18 * p.joint.min(1.6 * p.bed) && roll(9) < cracked {
            return self.cracks(p, &roll, large);
        }
        // The corners it has lost: one, and now and then the one across from
        // it. Four would round it. The larger the face, the fewer have kept
        // theirs.
        let spall = |k: usize, share: [f32; 2], steep: f32| {
            // How far the corner itself lies from the line.
            let legs = size * Vec2::from(share);
            let far = legs.x * legs.y / legs.length();
            Break {
                line: self.corner(k, share),
                past: Past::Falls((0.3 + 0.6 * steep).min(0.4 * short / far)),
            }
        };
        let mut all = Vec::new();
        if roll(0) < 0.3 * large * often {
            let k = (4.0 * roll(1)) as usize % 4;
            let share = [0.2 + 0.7 * roll(2), 0.2 + 0.7 * roll(3)];
            all.push(spall(k, share, roll(4)));
            // Short of the first along the strike, so the two never cross.
            if roll(5) < 0.25 && share[0] < 0.7 {
                let across = [
                    (1.0 - share[0]) * (0.5 + 0.45 * roll(6)),
                    0.2 + 0.7 * roll(7),
                ];
                all.push(spall(3 - k, across, roll(8)));
            }
        }
        all
    }

    /// The line across its corner `k` (counted along the strike and then up),
    /// `share` of each side from it.
    fn corner(&self, k: usize, share: [f32; 2]) -> [Place; 2] {
        let at = [
            [self.lo[0], self.hi[0]][k & 1],
            [self.lo[1], self.hi[1]][k >> 1],
        ];
        let along = |axis: usize| {
            let other = self.lo[axis] + self.hi[axis] - at[axis];
            let mut end = at;
            end[axis] += ((other - at[axis]) as f32 * share[axis]) as i32;
            end
        };
        // Counterclockwise round the corner.
        if k == 1 || k == 2 {
            [along(0), along(1)]
        } else {
            [along(1), along(0)]
        }
    }

    /// The cracks through its face. Most run with the beds and joints; the
    /// more disordered the rock, the more run aslant, and a large block then
    /// has a second that takes a corner off the part behind the first. Off
    /// the part in front it would leave a slab leant on the wall.
    fn cracks(&self, p: &Cliffs, roll: &impl Fn(u64) -> f32, large: f32) -> Vec<Break> {
        let size = self.size();
        let short = size.min_element().min(p.bed);
        let parted = |n: u64, behind: f32| {
            let back = (0.05 + 0.24 * roll(n)) * short;
            // However thick the block, less than blocks stand apart.
            let back = back.min(0.2 * p.relief);
            // Never past the hill close behind.
            let back = back.min((self.out + DEEPEST * p.relief - behind).max(0.0));
            let turn = Vec2::new(roll(n + 1) - 0.5, roll(n + 2) - 0.5) * 0.36;
            let turn = turn * bends(p);
            (back, Past::Parted(back, turn))
        };
        // From one of its long sides to the other. What sheared the rock did
        // so one way over many joints, and through every bed alike.
        let shear = value(
            self.middle()[0] / (9.0 * p.joint),
            0.5,
            u64::from(p.seed) ^ 0x5ea2,
        );
        let aslant = roll(21) < 0.7 * p.rock.disorder * p.rock.disorder;
        let axis = usize::from(size.y > size.x);
        let wide = (self.hi[axis] - self.lo[axis]) as f32;
        let run = (0.27 + 0.9 * roll(20)) * size[1 - axis] / size[axis];
        let run = if aslant {
            (run * bends(p)).min(0.6) * (6.0 * shear).clamp(-1.0, 1.0)
        } else {
            0.08 * bends(p) * (2.0 * roll(20) - 1.0)
        };
        // Never quite square: a crack is told from a joint by its slant.
        let run = run.abs().max(4.0 / wide).copysign(run);
        let middle = 0.5 + (0.5 - 0.12 - 0.5 * run.abs()) * (2.0 * roll(22) - 1.0);
        let end = |k: usize| {
            let mut at = [self.lo, self.hi][k];
            let share = middle + run * (k as f32 - 0.5);
            at[axis] = self.lo[axis] + (wide * share) as i32;
            at
        };
        // Either side of it may be the one that has moved.
        let turned = roll(23) < 0.5;
        let line = if turned {
            [end(1), end(0)]
        } else {
            [end(0), end(1)]
        };
        let (behind, past) = parted(24, 0.0);
        let mut all = vec![Break { line, past }];
        if aslant && roll(27) < 0.75 * large {
            // The corner with the most rock, of the part past the first.
            let [low, high] = [middle - 0.5 * run, middle + 0.5 * run];
            let rest = [low, 1.0 - low, high, 1.0 - high];
            let a = usize::from((axis == 0) != turned);
            let far = if rest[a + 2] > rest[a] { a + 2 } else { a };
            let mut share = [0.0; 2];
            share[axis] = rest[far] * (0.45 + 0.4 * roll(28));
            share[1 - axis] = 0.3 + 0.55 * roll(29);
            let (along, up) = if axis == 0 {
                (far & 1, far >> 1)
            } else {
                (far >> 1, far & 1)
            };
            all.push(Break {
                line: self.corner(along + 2 * up, share),
                past: parted(30, behind).1,
            });
        }
        all
    }
}

/// What each vertex of the wall has beside its place.
#[derive(Default)]
pub(super) struct Rest {
    /// The level way into the rock.
    inward: Vec<Vec3>,
    /// Where it stood before the rock wore, which tells an arris from a swell.
    pub whole: Vec<Vec3>,
    /// Whether it lies on an arris that has worn round.
    pub round: Vec<bool>,
    /// The edges where no block stands on.
    pub open: Vec<[u32; 2]>,
    /// How many of the mesh's indices make up the wall itself, before what
    /// covers its crest.
    pub wall: usize,
    /// Which place it stands at: a face has vertices of its own at those it
    /// shares with others.
    place: Vec<u32>,
}

/// Numbers the places `positions` stand at.
fn places(positions: &[[f32; 3]]) -> Vec<u32> {
    let bits = |v: u32| positions[v as usize].map(f32::to_bits);
    let mut order: Vec<u32> = (0..positions.len() as u32).collect();
    order.sort_unstable_by_key(|&v| bits(v));
    let mut place = vec![0; positions.len()];
    let mut count = 0;
    for (k, &v) in order.iter().enumerate() {
        count += u32::from(k > 0 && bits(order[k - 1]) != bits(v));
        place[v as usize] = count;
    }
    place
}

/// What is known of the edges between numbered places or vertices, from
/// whichever end. An ordered map of them all is many times slower.
struct Edges<T> {
    /// By the lower number, the last of its edges in `all`, counted from 1.
    last: Vec<u32>,
    /// The higher number, the edge before, and what is known.
    all: Vec<(u32, u32, T)>,
}

impl<T> Edges<T> {
    fn new() -> Self {
        Edges {
            last: Vec::new(),
            all: Vec::new(),
        }
    }

    fn find(&self, [a, b]: [u32; 2]) -> Option<usize> {
        let mut at = *self.last.get(a.min(b) as usize)?;
        while at > 0 {
            let edge = &self.all[at as usize - 1];
            if edge.0 == a.max(b) {
                return Some(at as usize - 1);
            }
            at = edge.1;
        }
        None
    }

    fn get(&self, edge: [u32; 2]) -> Option<&T> {
        self.find(edge).map(|k| &self.all[k].2)
    }

    /// Returns what was known of it before.
    fn insert(&mut self, edge: [u32; 2], known: T) -> Option<T> {
        if let Some(k) = self.find(edge) {
            return Some(std::mem::replace(&mut self.all[k].2, known));
        }
        let [low, high] = [edge[0].min(edge[1]), edge[0].max(edge[1])];
        if self.last.len() <= low as usize {
            self.last.resize(low as usize + 1, 0);
        }
        self.all.push((high, self.last[low as usize], known));
        self.last[low as usize] = self.all.len() as u32;
        None
    }
}

/// Cuts in two every edge that `cuts` gives a share of its length for, and
/// those again, the `open` ones alike. It is asked once of each two places,
/// by their numbers and where they are, and told the number the place between
/// them would have.
fn divide(
    m: &mut CliffMesh,
    mut cuts: impl FnMut([u32; 2], [Vec3; 2], u32) -> Option<f32>,
    sheet: &impl Fn(f32, f32) -> Sheet,
    rest: &mut Rest,
    open: &mut Vec<[u32; 2]>,
) {
    let mut count = rest.place.iter().max().map_or(0, |&k| k + 1);
    // Which rock each vertex is of: cut between two of one, it is of that.
    let mut rock: Vec<u8> = m.uvs.iter().map(|uv| sheet(uv[0], uv[1]).rock).collect();
    // Where each is cut, and the number of the place there.
    let mut asked: Edges<Option<(f32, u32)>> = Edges::new();
    // A triangle none of whose edges is cut stays as it is.
    let mut done = vec![false; m.indices.len() / 3];
    for _ in 0..8 {
        let mut middle: Edges<u32> = Edges::new();
        let mut cut = |m: &mut CliffMesh, a: u32, b: u32| -> Option<u32> {
            if let Some(&at) = middle.get([a, b]) {
                return Some(at);
            }
            if rock[a as usize] != rock[b as usize] {
                return None;
            }
            let [p, q] = [a, b].map(|v| Vec3::from(m.positions[v as usize]));
            // The same share whichever of its ends an edge is met from.
            let turned = p.to_array().map(f32::to_bits) > q.to_array().map(f32::to_bits);
            let (p, q, a, b) = if turned { (q, p, b, a) } else { (p, q, a, b) };
            let [a, b] = [a, b].map(|v| v as usize);
            let ends = [rest.place[a], rest.place[b]];
            let share = if let Some(&share) = asked.get(ends) {
                share
            } else {
                let share = cuts(ends, [p, q], count).map(|share| (share, count));
                count += u32::from(share.is_some());
                asked.insert(ends, share);
                share
            };
            let (share, place) = share?;
            let [s, t] = [a, b].map(|v| Vec2::from(m.uvs[v]));
            m.positions.push(p.lerp(q, share).to_array());
            m.uvs.push(s.lerp(t, share).to_array());
            m.beds.push(m.beds[if share < 0.5 { a } else { b }]);
            let inward = rest.inward[a].lerp(rest.inward[b], share);
            rest.inward.push(inward.normalize_or_zero());
            rest.whole.push(rest.whole[a].lerp(rest.whole[b], share));
            rest.place.push(place);
            rock.push(rock[a]);
            let at = rest.place.len() as u32 - 1;
            middle.insert([a as u32, b as u32], at);
            Some(at)
        };
        let whole = std::mem::take(&mut m.indices);
        let mut indices = Vec::with_capacity(whole.len() * 2);
        let was_done = std::mem::take(&mut done);
        for (&[a, b, c], was_done) in whole.as_chunks::<3>().0.iter().zip(was_done) {
            if was_done {
                indices.extend([a, b, c]);
                done.push(true);
                continue;
            }
            let mids = [cut(m, a, b), cut(m, b, c), cut(m, c, a)];
            // Turned so that the first side is cut and the last, if any, not.
            let turn = (0..3)
                .find(|&k| mids[k].is_some() && mids[(k + 2) % 3].is_none())
                .unwrap_or(0);
            let [a, b, c] = std::array::from_fn(|k| [a, b, c][(k + turn) % 3]);
            match std::array::from_fn(|k| mids[(k + turn) % 3]) {
                [Some(x), Some(y), Some(z)] => {
                    indices.extend([a, x, z, x, b, y, z, y, c, x, y, z]);
                }
                [Some(x), Some(y), _] => {
                    let at = |v: u32| Vec3::from(m.positions[v as usize]);
                    indices.extend([x, b, y]);
                    if at(a).distance_squared(at(y)) < at(x).distance_squared(at(c)) {
                        indices.extend([a, x, y, a, y, c]);
                    } else {
                        indices.extend([a, x, c, x, y, c]);
                    }
                }
                [Some(x), ..] => indices.extend([a, x, c, x, b, c]),
                _ => {
                    indices.extend([a, b, c]);
                    done.push(true);
                }
            }
            done.resize(indices.len() / 3, false);
        }
        m.indices = indices;
        *open = std::mem::take(open)
            .into_iter()
            .flat_map(|[a, b]| match cut(m, a, b) {
                Some(x) => [Some([a, x]), Some([x, b])],
                None => [Some([a, b]), None],
            })
            .flatten()
            .collect();
        if middle.all.is_empty() {
            break;
        }
    }
}

/// The size of a wall's blocks, which what wears them goes by (m).
fn grain(p: &Cliffs) -> f32 {
    p.joint.min(1.6 * p.bed)
}

/// The size of blocks whose edges are worn one by one (m). In thinner beds the
/// wear follows several together: it is millimetres there, and edges as short
/// as such a bed is thick would cost its square in triangles.
const WORN: f32 = 0.56;

/// How far the rock at `q` has strayed as it weathered. The field is one of
/// places in the world, so what meets still meets.
fn strayed(p: &Cliffs, q: Vec3) -> Vec3 {
    let size = grain(p);
    let wave = |q: Vec3| {
        Vec3::from_array(std::array::from_fn(|axis| {
            perlin3(p.seed ^ (0x5a1 + axis as u32), q.x, q.y, q.z)
        }))
    };
    // Longer than the edges are, or each triangle of a face would turn a
    // way of its own and the face look crumpled.
    let broad = size.max(WORN);
    let mut moved = 0.1 * size * wave(q / (1.9 * broad));
    moved += 0.05 * size * wave(q / (0.8 * broad) + Vec3::splat(31.7));
    moved * bends(p)
}

/// The radius an arris at `q` has worn round to (m), broadly here and hardly
/// at all there.
fn rounded(p: &Cliffs, q: Vec3) -> f32 {
    let most = p.rock.wear * p.bed.min(p.joint);
    let q = q / 1.3;
    most * (0.35 + 0.65 * smooth(-0.35, 0.45, perlin3(p.seed ^ 0x71d, q.x, q.y, q.z)))
}

/// For each place on an `open` edge where the rock stands out, the way out of
/// what covers it there. None where one block's top meets the side of the next.
fn brows(m: &CliffMesh, inward: &[Vec3], place: &[u32], open: &[[u32; 2]]) -> BTreeMap<u32, Vec3> {
    // The wall's winding tells which side of the edge is rock.
    let outward: f32 = (m.indices.as_chunks::<3>().0.iter())
        .map(|t| {
            let [a, b, c] = t.map(|v| Vec3::from(m.positions[v as usize]));
            -(b - a).cross(c - a).dot(inward[t[0] as usize])
        })
        .sum();
    // The runs that end at a place and that start there.
    let mut ends: BTreeMap<u32, [Vec3; 2]> = BTreeMap::new();
    let mut into: BTreeMap<u32, Vec3> = BTreeMap::new();
    for edge in open {
        let [a, b] = edge.map(|v| Vec3::from(m.positions[v as usize]));
        for (k, &v) in edge.iter().enumerate() {
            ends.entry(place[v as usize]).or_default()[1 - k] += b - a;
            *into.entry(place[v as usize]).or_default() += inward[v as usize];
        }
    }
    ends.into_iter()
        .filter_map(|(k, [from, to])| {
            let [from, to] = [from, to].map(Vec3::normalize_or_zero);
            let out = |run: Vec3| run.cross(into[&k]).normalize_or_zero() * -outward.signum();
            (out(from).dot(to) < 0.3).then(|| (k, out(from + to)))
        })
        .collect()
}

/// Wears the whole wall out of true. No edge longer than `GRAIN` blocks is
/// left whole, then the rock swells and sinks as it has weathered: an arris
/// wanders, and a face has a relief of its own. The `open` edges are cut alike.
fn weather(
    m: &mut CliffMesh,
    p: &Cliffs,
    sheet: &impl Fn(f32, f32) -> Sheet,
    rest: &mut Rest,
    open: &mut Vec<[u32; 2]>,
) {
    let size = grain(p);
    let long = |_, [a, b]: [Vec3; 2], _| (a.distance(b) > GRAIN * size.max(WORN)).then_some(0.5);
    rest.place = places(&m.positions);
    divide(m, long, sheet, rest, open);
    // By place, so that what meets is worn alike: the way out of the rock
    // there, and towards the middle of what is near.
    let place = &rest.place;
    let mut around = vec![(Vec3::ZERO, Vec3::ZERO, 0.0f32); m.positions.len()];
    let rock: Vec<u8> = m.uvs.iter().map(|uv| sheet(uv[0], uv[1]).rock).collect();
    for t in m.indices.as_chunks::<3>().0 {
        if t.iter().any(|&v| rock[v as usize] != rock[t[0] as usize]) {
            continue;
        }
        let at = t.map(|v| Vec3::from(m.positions[v as usize]));
        let normal = (at[1] - at[0]).cross(at[2] - at[0]);
        for k in 0..3 {
            let near = &mut around[place[t[k] as usize] as usize];
            near.0 += normal;
            near.1 += at[(k + 1) % 3] + at[(k + 2) % 3] - 2.0 * at[k];
            near.2 += 2.0;
        }
    }
    for (v, at) in m.positions.iter_mut().enumerate() {
        let on = sheet(m.uvs[v][0], m.uvs[v][1]);
        let held = (2.0 * on.bend).min(1.0) * (2.0 * on.hold).min(1.0);
        if held <= 0.0 {
            continue;
        }
        let q = Vec3::from(*at);
        let mut moved = strayed(p, q);
        // An arris wears back unevenly, and here and there a chip has come
        // out of it: some of the way to what is near, or a small block would
        // be left a point. A nook keeps what lies in it.
        let (normal, near, count) = around[place[v] as usize];
        if normal.dot(near) < 0.0 && count > 0.0 {
            let id = at.iter().fold(u64::from(p.seed), |id, c| {
                mix64(id ^ u64::from(c.to_bits()))
            });
            let worn = unit(id, 91);
            let back = near / count * (0.1 + 0.5 * worn * worn * worn);
            moved += back.clamp_length_max(0.14 * size);
        }
        *at = (q + moved * held).to_array();
    }
}

/// Works the relief of weathered rock into the wall's faces: beds standing in
/// shallow steps, and arrises rounded back, here broadly and there hardly at
/// all. All of it is a field of places in the world, so it runs on across
/// joints and cracks. A face is cut along its steps, so what lies between two
/// of them stays flat.
fn dress(
    m: &mut CliffMesh,
    p: &Cliffs,
    sheet: &impl Fn(f32, f32) -> Sheet,
    rest: &mut Rest,
    open: &mut Vec<[u32; 2]>,
) {
    let rock = p.rock;
    let noise = |salt: u32, q: Vec3| perlin3(p.seed ^ salt, q.x, q.y, q.z);
    // Which of the leaves within a bed a place lies in, and how far up it.
    // They are of uneven thickness.
    let layer = |q: Vec3| {
        let even = q.y + 0.1 * noise(0x3e1, q / 2.7);
        let uneven = Vec3::new(q.x / 23.0, q.y / (4.0 * rock.lamina), q.z / 23.0);
        even / rock.lamina + 1.5 * noise(0x6d3, uneven)
    };
    // Each is worn back to a depth of its own that changes along it. Sound
    // rock has fewer to show than shattered rock.
    // What stands far out runs on for longer, or it would cross what lies
    // just behind it.
    let along = 1.9 * (rock.etch / 0.3).max(1.0).sqrt();
    let depth = |q: Vec3, row: f32| {
        let rough = 0.1 + 0.9 * smooth(-0.2, 0.35, noise(0x4f5, q / 3.7));
        rock.etch * rough * noise(0x5b7, Vec3::new(q.x / along, 7.37 * row + 0.5, q.z / along))
    };
    // A worn step is a slope.
    let worn = 0.7 * (rock.wear * p.bed.min(p.joint) - 0.1).max(0.0);
    let riser = STEP.max(0.05 / rock.lamina) + worn / rock.lamina;
    let riser = riser.min(0.6);
    let step = |q: Vec3| {
        let layer = layer(q);
        let (row, up) = (layer.floor(), layer - layer.floor());
        let [on, over] = [depth(q, row), depth(q, row + 1.0)];
        on + (over - on) * smooth(1.0 - riser, 1.0, up)
    };
    let swell = |q: Vec3| {
        let broad = noise(0x2c9, q / (0.8 * p.joint));
        rock.swell * (broad + 0.3 * noise(0x9a3, q / (0.27 * p.joint)))
    };
    let round = |q: Vec3| rounded(p, q);
    rest.place = places(&m.positions);
    let mut beside: Edges<(Vec3, Vec3)> = Edges::new();
    // The arrises, which round.
    let mut arrises: Edges<()> = Edges::new();
    // The places on those that stand out: a nook does not wear.
    let mut proud = vec![false; m.positions.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let at = t.map(|v| Vec3::from(m.positions[v as usize]));
        let normal = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or_zero();
        for k in 0..3 {
            let (a, c) = (at[k], at[(k + 2) % 3]);
            let edge = [t[k], t[(k + 1) % 3]].map(|v| rest.place[v as usize]);
            let Some((other, off)) = beside.insert(edge, (normal, c)) else {
                continue;
            };
            if other.dot(normal) < 0.85 {
                arrises.insert(edge, ());
                if normal.dot(off - a) < 0.0 {
                    for k in edge {
                        proud[k as usize] = true;
                    }
                }
            }
        }
    }
    // A crest's edge rounds as an arris does, over into what covers it.
    for (k, _) in brows(m, &rest.inward, &rest.place, open) {
        proud[k as usize] = true;
    }
    let mut crest: Edges<()> = Edges::new();
    for edge in open.iter() {
        crest.insert(edge.map(|v| rest.place[v as usize]), ());
    }
    let mut rounds: Edges<()> = Edges::new();
    // The layer, swell and round at each place, which many edges ask for.
    let mut felt: Vec<Option<[f32; 3]>> = Vec::new();
    let cuts = |edge: [u32; 2], [a, b]: [Vec3; 2], new: u32| {
        if proud.len() <= new as usize {
            proud.resize(new as usize + 1, false);
        }
        let both = edge.map(|k| proud[k as usize]);
        let along = crest.get(edge).is_some();
        // The round runs across a crest's edge, not along it.
        let stand_out = if along { [false; 2] } else { both };
        felt.resize(proud.len(), None);
        let [at_a, at_b] = [(edge[0], a), (edge[1], b)]
            .map(|(k, q)| *felt[k as usize].get_or_insert_with(|| [layer(q), swell(q), round(q)]));
        let long = a.distance(b);
        // Where it crosses the foot or the head of a step worth the name,
        // the one nearest its middle.
        let [from, to] = [at_a[0], at_b[0]];
        let (low, high) = (from.min(to), from.max(to));
        let near = 0.015 / long;
        let mut best: Option<f32> = None;
        for row in low.floor() as i32..=high.floor() as i32 {
            for line in [row as f32 + 1.0 - riser, row as f32 + 1.0] {
                if line <= low || line >= high {
                    continue;
                }
                // The layers bend, so the straight guess is mended.
                let mut t = (line - from) / (to - from);
                for _ in 0..2 {
                    t = (t + (line - layer(a.lerp(b, t))) / (to - from)).clamp(0.0, 1.0);
                }
                let q = a.lerp(b, t);
                let stands = (depth(q, row as f32) - depth(q, row as f32 + 1.0)).abs();
                if t > near
                    && t < 1.0 - near
                    && stands > 0.035
                    && best.is_none_or(|b| (t - 0.5).abs() < (b - 0.5).abs())
                {
                    best = Some(t);
                }
            }
        }
        if arrises.get(edge).is_some() {
            let t = best.or((long > 2.0 * FACET).then_some(0.5))?;
            for k in edge {
                arrises.insert([k, new], ());
            }
            proud[new as usize] = stand_out[0] && stand_out[1];
            return Some(t);
        }
        // A face begins where the round of its arris ends. What is rounder
        // than the least piece alone is worth the triangles.
        if along {
            let off = swell(a.midpoint(b)) - 0.5 * (at_a[1] + at_b[1]);
            let t = best.or((long > 2.0 * FACET && off.abs() > TRUE).then_some(0.5))?;
            for k in edge {
                crest.insert([k, new], ());
            }
            proud[new as usize] = both[0] && both[1];
            return Some(t);
        }
        if best.is_some() || rounds.get(edge).is_some() {
            return best;
        }
        let [from, to] = [(at_a, stand_out[0]), (at_b, stand_out[1])].map(|(at, proud)| {
            let round = if proud { at[2] } else { 0.0 };
            if round > LEAST { round / long } else { 0.0 }
        });
        // Where two of them leave no face between, they meet.
        let t = if from > 0.0 && long > ROOM {
            Some(from.min(if to > 0.0 { from / (from + to) } else { 0.6 }))
        } else if to > 0.0 && long > ROOM {
            Some(1.0 - to.min(0.6))
        } else {
            let off = swell(a.midpoint(b)) - 0.5 * (at_a[1] + at_b[1]);
            return (long > 2.0 * FACET && off.abs() > TRUE).then_some(0.5);
        }?;
        if from > 0.0 {
            rounds.insert([edge[0], new], ());
        }
        if to > 0.0 && (from == 0.0 || from + to >= 1.0) {
            rounds.insert([new, edge[1]], ());
        }
        Some(t)
    };
    divide(m, cuts, sheet, rest, open);
    let place: Vec<usize> = rest.place.iter().map(|&k| k as usize).collect();
    let count = place.iter().max().map_or(0, |&k| k + 1);
    proud.resize(count, false);
    let mut at = vec![Vec3::ZERO; count];
    let mut held = vec![1.0f32; count];
    let mut rock = vec![None; count];
    for (v, &k) in place.iter().enumerate() {
        let on = sheet(m.uvs[v][0], m.uvs[v][1]);
        at[k] = Vec3::from(m.positions[v]);
        held[k] = held[k].min((2.0 * on.bend).min(1.0) * (2.0 * on.hold).min(1.0));
        if *rock[k].get_or_insert(on.rock) != on.rock {
            held[k] = 0.0;
        }
    }
    let mut edge = vec![false; count];
    for &v in open.iter().flatten() {
        edge[place[v as usize]] = true;
    }
    let faces: Vec<[usize; 3]> = (m.indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(|v| place[v as usize]))
        .filter(|[a, b, c]| a != b && b != c && c != a)
        .collect();
    let out = |at: &[Vec3]| {
        let mut out = vec![Vec3::ZERO; at.len()];
        for t in &faces {
            let [a, b, c] = t.map(|k| at[k]);
            let normal = (b - a).cross(c - a);
            for &k in t {
                out[k] += normal;
            }
        }
        out
    };
    let steps: Vec<f32> = at.iter().map(|&q| step(q)).collect();
    let before = at.clone();
    for _ in 0..ROUNDS {
        let mut near = vec![(Vec3::ZERO, 0.0f32); at.len()];
        for t in &faces {
            for k in 0..3 {
                let [a, b, c] = [0, 1, 2].map(|j| t[(k + j) % 3]);
                near[a].0 += at[b] + at[c];
                near[a].1 += 2.0;
            }
        }
        // A crest's line rounds along itself.
        for (k, near) in near.iter_mut().enumerate() {
            if edge[k] {
                *near = (Vec3::ZERO, 0.0);
            }
        }
        for [a, b] in open.iter().map(|e| e.map(|v| place[v as usize])) {
            if a != b {
                near[a].0 += at[b];
                near[a].1 += 1.0;
                near[b].0 += at[a];
                near[b].1 += 1.0;
            }
        }
        let out = out(&at);
        for k in 0..at.len() {
            if held[k] <= 0.0 || near[k].1 == 0.0 {
                continue;
            }
            let mut to = near[k].0 / near[k].1 - at[k];
            if !edge[k] {
                // Back into the rock alone: what lies flat stays as it is.
                let level = out[k].normalize_or_zero();
                to = level * level.dot(to).min(0.0);
            }
            // An arc's middle lies 0.41 of its radius in from the corner.
            let most = 0.41 * round(at[k]) * held[k] / ROUNDS as f32;
            at[k] += (0.7 * to).clamp_length_max(most);
        }
    }
    // Out of the wall for all alike: along normals of their own, the two sides
    // of a narrow ledge would cross.
    let mut ways = vec![Vec3::ZERO; at.len()];
    for (v, &k) in place.iter().enumerate() {
        ways[k] -= rest.inward[v];
    }
    let worn = at.clone();
    for (k, at) in at.iter_mut().enumerate() {
        let off = steps[k] + swell(*at);
        *at += ways[k].normalize_or_zero() * (off * held[k]);
    }
    // In a nook what is small would turn over; it goes only as far as it can.
    let mut share = vec![1.0f32; at.len()];
    for round in 0..5 {
        let now = |k: usize| before[k].lerp(at[k], share[k]);
        let mut turned = vec![false; at.len()];
        for t in &faces {
            let [was, is] =
                [t.map(|k| before[k]), t.map(now)].map(|[a, b, c]| (b - a).cross(c - a));
            if was.dot(is) < 0.0 {
                for &k in t {
                    turned[k] = true;
                }
            }
        }
        if !turned.contains(&true) {
            break;
        }
        for (share, _) in share.iter_mut().zip(turned).filter(|(_, turned)| *turned) {
            *share = if round < 3 { 0.5 * *share } else { 0.0 };
        }
    }
    for (k, at) in at.iter_mut().enumerate() {
        *at = before[k].lerp(*at, share[k]);
    }
    rest.round = (m.positions.iter().zip(&place))
        .map(|(&q, &k)| proud[k] && round(Vec3::from(q)) > LEAST)
        .collect();
    for (v, &k) in place.iter().enumerate() {
        // The steps are breaks too, and what is worn round is none.
        let out = -rest.inward[v] * (steps[k] * held[k]);
        rest.whole[v] += (worn[k] - before[k] + out) * share[k];
        m.positions[v] = at[k].to_array();
    }
}

/// Fills the convex loop `ring` of vertices standing at `at`, shortest
/// diagonal first. Places in line with their neighbours leave no triangle
/// without an area.
fn fill(indices: &mut Vec<u32>, first: u32, at: &[Place], mut ring: Vec<usize>) {
    let twice = |a: usize, b: usize, c: usize| {
        let d = |k: usize, i: usize| i64::from(at[k][i]) - i64::from(at[a][i]);
        d(b, 0) * d(c, 1) - d(b, 1) * d(c, 0)
    };
    let mut left: i64 = (2..ring.len())
        .map(|k| twice(ring[0], ring[k - 1], ring[k]))
        .sum();
    while ring.len() > 2 {
        let n = ring.len();
        let ear = |k: usize| [ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]];
        let cut = (0..n)
            .filter(|&k| {
                let [a, b, c] = ear(k);
                let area = twice(a, b, c);
                area > 0 && (n == 3 || area < left)
            })
            .min_by_key(|&k| {
                let [a, _, c] = ear(k);
                let d = |i: usize| i64::from(at[a][i]) - i64::from(at[c][i]);
                d(0) * d(0) + d(1) * d(1)
            });
        let Some(k) = cut else { return };
        let [a, b, c] = ear(k);
        left -= twice(a, b, c);
        indices.extend([a, b, c].map(|v| first + v as u32));
        ring.remove(k);
    }
}

/// Parts the wall along `arms`, between heights `span`, into blocks.
pub(super) fn part(p: &Cliffs, salt: u64, arms: &[Arm], span: [f32; 2]) -> Vec<Block> {
    let most = (arms.iter())
        .flat_map(|a| &a.faults)
        .fold(0.0, |most: f32, f| most.max(f.1.abs()));
    let reach = 2.0 * p.bed + most;
    let strata = Beds::new(p, span[0] - reach, span[1] + reach);
    let salt = mix64(salt ^ u64::from(p.seed));
    let fine = |v: f32| (v * FINE).round() as i32;
    let floor = fine(span[0]);
    let roof = fine(span[1]);
    let mut blocks = Vec::new();
    for arm in arms {
        let way = (arm.to - arm.from).signum();
        let length = (arm.to - arm.from).abs();
        let salt = mix64(salt ^ arm.salt);
        // Two to four panels make a section, stepped forward or back.
        let (mut at, mut k, mut section, mut left) = (0.0f32, 0u64, 0u64, 0u32);
        while at < length - 1e-3 {
            let id = mix64(salt ^ k);
            let mut end = at + p.joint * (0.8 + 2.4 * unit(id, 1) * unit(id, 2));
            if length - end < 0.6 * p.joint {
                end = length;
            }
            // A fault is a joint, and a new section stands past it.
            let across = (arm.faults.iter())
                .map(|f| (f.0 - arm.from) * way)
                .filter(|&f| f > at + 1e-3 && f < end)
                .fold(f32::MAX, f32::min);
            let broken = across < end;
            if broken {
                end = across;
            }
            if left == 0 {
                section += 1;
                left = 1 + (3.0 * unit(id, 3)) as u32;
            }
            left = if broken { 0 } else { left - 1 };
            let sid = mix64(salt ^ 0x5ec ^ section << 20);
            let ahead = if section % 2 == 0 { 0.75 } else { 0.0 } + 0.75 * unit(sid, 4);
            let ends = [arm.from + way * at, arm.from + way * end];
            let (lo, hi) = (fine(ends[0].min(ends[1])), fine(ends[0].max(ends[1])));
            // The beds of two sections step across the fault between them.
            let middle = arm.from + way * 0.5 * (at + end);
            let slips = 0.7 * p.bed * (2.0 * p.rock.disorder).min(1.0);
            let throw = (unit(sid, 5) - 0.5) * slips - arm.sunk(middle);
            let mut row = floor;
            let mut under = f32::MAX;
            for (j, &(bottom, thick, hard, stand)) in strata.beds.iter().enumerate() {
                let bed = strata.first + j as i64;
                let bid = mix64(id ^ (bed as u64).rotate_left(17));
                let top = fine(bottom + thick + throw).min(roof);
                // A thin bed goes with the next; so do some of a massive panel's.
                let whole =
                    unit(mix64(id ^ bed.div_euclid(3) as u64), 6) < 0.45 * (1.0 - p.rock.contrast);
                let last = top == roof;
                if !last
                    && ((top - row) < fine(0.22 * p.bed)
                        || (whole && bed.rem_euclid(3) != 2 && (top - row) < fine(1.5 * p.bed)))
                {
                    continue;
                }
                if top <= row {
                    continue;
                }
                // The front of a section has fallen away between two beds.
                let gone = unit(mix64(sid ^ bed.div_euclid(5) as u64), 7) < 0.3;
                let panel = 0.5 * unit(id, 8);
                // Of weak beds in a row every other weathers back further, or
                // the whole run would stand in one plane.
                let ledge = if hard > 0.0 {
                    0.42 * stand
                } else if bed & 1 == 0 {
                    -0.1
                } else {
                    -0.5
                };
                let base = if gone { 0.3 * ahead } else { ahead } + panel + ledge;
                // A bed carries no more past the one below than it can bear.
                let bears = 0.45 * (top - row) as f32 / FINE / p.relief;
                let base = base.min(under + bears.min(0.7));
                let over = base - under;
                under = base;
                // Rock that hangs breaks at every joint.
                let own = &p.within((top - row) as f32 / FINE);
                let long = own.joint * (0.55 + 1.1 * unit(bid, 9));
                let long = if over > 0.15 { 0.45 * long } else { long };
                let count = (((hi - lo) as f32 / FINE / long).round() as i32).max(1);
                // The joints of one bed stand between those of the next.
                let shift = 0.5 * p.rock.contrast * (unit(bid, 16) - 0.5);
                let mut from = lo;
                for i in 0..count {
                    let id = mix64(bid ^ mix64(i as u64 ^ 0xb10c));
                    let to = if i + 1 == count {
                        hi
                    } else {
                        lo + ((hi - lo) as f32 * (i as f32 + 0.75 + 0.5 * unit(id, 10) + shift)
                            / count as f32) as i32
                    };
                    // Now and then one has dropped out whole.
                    let fallen = if unit(id, 11) < 0.24 * p.rock.fracture {
                        0.6
                    } else {
                        0.0
                    };
                    let deepest = -DEEPEST * p.relief;
                    let out = p.relief * (base + 0.5 * (unit(id, 12) - 0.5) - fallen);
                    let mut block = Block {
                        lo: [from, row],
                        hi: [to, top],
                        out: out.max(deepest),
                        lean: lean(p, id),
                        id,
                        bed: bed as i32,
                        free: false,
                        slice: None,
                    };
                    // What hangs over the bed below has come away whole or
                    // shed its underside, each block to a height of its own,
                    // so no eave runs straight on past a joint.
                    let hangs = if over > 0.15 { unit(id, 13) } else { 1.0 };
                    if hangs < 0.4 {
                        block.out = (block.out - p.relief * over).max(deepest);
                    } else if hangs < 0.85 {
                        let mut shed = block;
                        let up = 0.25 + 0.5 * unit(id, 14);
                        shed.hi[1] = row + ((top - row) as f32 * up) as i32;
                        shed.out -= p.relief * over * (0.45 + 0.55 * unit(id, 15));
                        shed.out = shed.out.max(deepest);
                        shed.id = mix64(id ^ 0x5ed);
                        shed.lean = lean(p, shed.id);
                        block.lo[1] = shed.hi[1];
                        let deep = (shed.out - 0.2 * p.relief).max(deepest);
                        shed.shatter(own, salt, 0, deep, &mut blocks);
                    }
                    let deep = (block.out - 0.45 * p.relief).max(deepest);
                    block.shatter(own, salt, 0, deep, &mut blocks);
                    from = to;
                }
                row = top;
                if last {
                    break;
                }
            }
            at = end;
            k += 1;
        }
    }
    blocks
}

/// Clears the crest of what could not stay on it and lets the rest down onto
/// the rock below: with little or nothing above to hold it, a block that hung
/// out past what bears it, or stood up there alone, has long fallen. What
/// `holds` stays wherever it stands.
pub(super) fn settle(p: &Cliffs, blocks: &mut Vec<Block>, holds: impl Fn(&Block) -> bool) {
    let shared = |a: &Block, b: &Block, axis: usize| {
        (a.hi[axis].min(b.hi[axis]) - a.lo[axis].max(b.lo[axis])).max(0)
    };
    // Which blocks end, and which begin, at each line of the partition.
    let lines = |blocks: &[Block], axis: usize| {
        let mut ends: BTreeMap<i32, [Vec<usize>; 2]> = BTreeMap::new();
        for (i, b) in blocks.iter().enumerate() {
            ends.entry(b.hi[axis]).or_default()[0].push(i);
            ends.entry(b.lo[axis]).or_default()[1].push(i);
        }
        ends
    };
    // One that falls bares those it lay on. What stood tall with nothing
    // beside it on one hand went first; the one it leaned on has borne that.
    let mut first = true;
    loop {
        let beds = lines(blocks, 1);
        // The share of `b`'s top (1) or foot (0) that lies against others.
        let met = |b: &Block, k: usize| {
            let line = [b.lo, b.hi][k][1];
            let near = beds.get(&line).into_iter().flat_map(|l| &l[k]);
            let sum: i32 = near.map(|&i| shared(b, &blocks[i], 0)).sum();
            sum as f32 / (b.hi[0] - b.lo[0]) as f32
        };
        let crest = |b: &Block| met(b, 1) <= 0.6;
        // The highest rock over each stretch between two joints.
        let joints: Vec<i32> = lines(blocks, 0).into_keys().collect();
        let mut sky = vec![i32::MIN; joints.len()];
        for b in blocks.iter() {
            let on = joints.partition_point(|&s| s < b.lo[0]);
            for (top, _) in (sky[on..].iter_mut().zip(&joints[on..])).take_while(|v| *v.1 < b.hi[0])
            {
                *top = (*top).max(b.hi[1]);
            }
        }
        // How wide the crest under `b` is, so far down from its top.
        let wide = |b: &Block, down: f32| {
            let level = b.hi[1] - (down * FINE) as i32;
            let on = joints.partition_point(|&s| s < b.lo[0]);
            let from = (0..on).rev().find(|&i| sky[i] < level).map(|i| i + 1);
            let to = (on..joints.len()).find(|&i| sky[i] < level);
            match (from, to) {
                (Some(from), Some(to)) => (joints[to] - joints[from]) as f32 / FINE,
                // It runs on to the wall's end.
                _ => f32::MAX,
            }
        };
        let falls: Vec<bool> = (blocks.iter())
            .map(|b| {
                if holds(b)
                    || !crest(b)
                    || !beds[&b.lo[1]][0]
                        .iter()
                        .any(|&i| shared(b, &blocks[i], 0) > 0)
                {
                    return false;
                }
                let bare = |k: usize| {
                    let on = joints.partition_point(|&s| s < [b.lo, b.hi][k][0]);
                    let beside = (on + k).checked_sub(1).and_then(|i| sky.get(i));
                    let top = beside.map_or(b.hi[1], |&top| top.max(b.lo[1]));
                    (b.hi[1] - top) as f32 / FINE
                };
                // It overhangs what bears it, or tops a pillar.
                met(b, 0) < 0.75
                    || (first && bare(0).max(bare(1)) > 0.7 * b.size().x)
                    || (1..=18).any(|k| {
                        let down = 0.1 * k as f32 * p.joint.min(1.6 * p.bed).min(2.0);
                        wide(b, down) < 4.0 * down
                    })
            })
            .collect();
        if !falls.contains(&true) {
            let free: Vec<bool> = blocks.iter().map(|b| !holds(b) && crest(b)).collect();
            for (b, free) in blocks.iter_mut().zip(free) {
                b.free = free;
            }
            break;
        }
        first = false;
        let mut fell = falls.into_iter();
        blocks.retain(|_| !fell.next().unwrap_or(false));
    }
    let beds = lines(blocks, 1);
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by_key(|&i| (blocks[i].lo[1], i));
    for i in order {
        let b = blocks[i];
        let near = |y: i32, k: usize| {
            let on = beds.get(&y).into_iter().flat_map(|l| &l[k]);
            on.map(|&k| (shared(&b, &blocks[k], 0), blocks[k].out))
                .filter(|v| v.0 > 0)
                .collect::<Vec<_>>()
        };
        let load: i32 = near(b.hi[1], 1).iter().map(|v| v.0).sum();
        if load as f32 > 0.6 * (b.hi[0] - b.lo[0]) as f32 {
            continue;
        }
        let rest = near(b.lo[1], 0).iter().map(|v| v.1).reduce(f32::min);
        if let Some(rest) = rest {
            let b = &mut blocks[i];
            b.out = b.out.min(rest + 0.05 * p.relief);
            b.lean = b.lean.clamp(Vec2::splat(-0.06), Vec2::splat(0.06));
        }
    }
}

/// Builds the wall of `blocks` on `sheet`. Returns what its vertices have.
pub(super) fn build(
    m: &mut CliffMesh,
    p: &Cliffs,
    blocks: &[Block],
    sheet: &impl Fn(f32, f32) -> Sheet,
) -> Rest {
    // Every corner, by the line of the partition it lies on.
    let mut upright: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    let mut level: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for b in blocks {
        for s in [b.lo[0], b.hi[0]] {
            for y in [b.lo[1], b.hi[1]] {
                upright.entry(s).or_default().push(y);
                level.entry(y).or_default().push(s);
            }
        }
        for [s, y] in b.breaks(p).into_iter().flat_map(|b| b.line) {
            if y == b.lo[1] || y == b.hi[1] {
                level.entry(y).or_default().push(s);
            } else {
                upright.entry(s).or_default().push(y);
            }
        }
    }
    for line in upright.values_mut().chain(level.values_mut()) {
        line.sort_unstable();
        line.dedup();
    }
    let between = |line: &[i32], lo: i32, hi: i32| {
        let (a, b) = (
            line.partition_point(|&v| v <= lo),
            line.partition_point(|&v| v < hi),
        );
        line[a..b].to_vec()
    };
    // The block in each quarter round a place, counterclockwise from up and
    // along, and the vertex it has there; and who has each edge on its left.
    let mut corners: BTreeMap<Place, [Option<u32>; 4]> = BTreeMap::new();
    let mut edges: BTreeMap<(Place, Place), [u32; 2]> = BTreeMap::new();
    let mut rest = Rest::default();
    let sheet_at = |q: Vec2, loose: f32| {
        let q = dipped(p, u64::from(p.seed), q, loose);
        sheet(q.x, q.y)
    };
    for b in blocks {
        let ([s0, y0], [s1, y1]) = (b.lo, b.hi);
        let mut round = vec![[s0, y0]];
        round.extend(between(&level[&y0], s0, s1).into_iter().map(|s| [s, y0]));
        round.push([s1, y0]);
        round.extend(between(&upright[&s1], y0, y1).into_iter().map(|y| [s1, y]));
        round.push([s1, y1]);
        round.extend(
            between(&level[&y1], s0, s1)
                .into_iter()
                .rev()
                .map(|s| [s, y1]),
        );
        round.push([s0, y1]);
        round.extend(
            between(&upright[&s0], y0, y1)
                .into_iter()
                .rev()
                .map(|y| [s0, y]),
        );
        let size = b.size();
        let short = size.min_element();
        let about = Vec2::from(b.slice.map_or(b.middle(), |of| of.about));
        let runs_on = b.slice.map_or([false; 2], |of| of.runs_on);
        // Where a place of its plane stands.
        let stand =
            |q: Vec2, on: &Sheet| on.at + on.out * ((b.out + b.lean.dot(q - about)) * on.hold);
        let breaks = b.breaks(p);
        // Its corners have worn in by a little, and some have come off: none
        // of a block that has cracked, or what stands between the two would
        // look like a slab leant on the wall.
        let cracks = breaks.iter().any(|b| matches!(b.past, Past::Parted(..)));
        let corner = |k: u64| -> (Vec3, Vec2, Sheet) {
            let chip = |n: u64| {
                if runs_on[(k & 1) as usize] {
                    return 0.0;
                }
                let wear = 0.02 + 0.07 * unit(b.id, 50 + n);
                // The top of a crest's block would be left a tooth.
                let tooth = b.free && k & 2 != 0 && n & 1 == 0;
                let off = if !tooth && !cracks && unit(b.id, 60 + k) < 0.16 {
                    0.12 + 0.2 * unit(b.id, 70 + n)
                } else {
                    0.0
                };
                // However thick the block: a corner a metre off is a wedge.
                ((wear + off) * short).clamp(0.006, 0.5 * p.relief.max(0.02))
            };
            let q = Vec2::new(
                if k & 1 == 0 {
                    s0 as f32 / FINE + chip(2 * k)
                } else {
                    s1 as f32 / FINE - chip(2 * k)
                },
                if k & 2 == 0 {
                    y0 as f32 / FINE + chip(2 * k + 1)
                } else {
                    y1 as f32 / FINE - chip(2 * k + 1)
                },
            );
            let loose = sheet(q.x, q.y).bend;
            let mut on = sheet_at(q, loose);
            if b.free && k & 2 != 0 && !runs_on[(k & 1) as usize] {
                // Nothing stands beside it up there, so it is as wide at the
                // top as at its foot.
                let foot = Vec2::new(q.x, y0 as f32 / FINE);
                let at = |q: Vec2| dipped(p, u64::from(p.seed), q, loose);
                on = sheet(at(foot).x, at(q).y);
            }
            (stand(q, &on), q, on)
        };
        let mut four: [(Vec3, Vec2, Sheet); 4] = std::array::from_fn(|k| corner(k as u64));
        // One plane through the four, whatever the wall behind it does.
        let normal = (four[3].0 - four[0].0)
            .cross(four[2].0 - four[1].0)
            .normalize_or_zero();
        let centre = four.iter().map(|c| c.0).sum::<Vec3>() * 0.25;
        for (k, c) in four.iter_mut().enumerate() {
            let along = c.2.out.dot(normal);
            // Two slices of one block meet in the same place.
            if along.abs() > 0.4 && c.2.hold > 0.0 && !runs_on[k & 1] {
                let off = (centre - c.0).dot(normal) / along;
                c.0 += c.2.out * off.clamp(-0.3 * short, 0.3 * short);
            }
        }
        // The face, and what has parted from it: each goes round by places
        // of `round`, and lies so far behind the block's own plane there.
        let place = |q: Place| round.iter().position(|&r| r == q).unwrap_or(0);
        let n = round.len();
        let past = |line: [Place; 2]| {
            let [from, to] = line.map(place);
            (0..=(to + n - from) % n).map(move |k| (from + k) % n)
        };
        let flat = |v: usize| Vec2::new(round[v][0] as f32, round[v][1] as f32) / FINE;
        let mut pieces: Vec<(Vec<usize>, [f32; 3])> = vec![((0..n).collect(), [0.0; 3])];
        let mut spalled = Vec::new();
        let mut cracked = Vec::new();
        for Break { line, past: how } in breaks {
            let ring: Vec<usize> = past(line).collect();
            let inside = |v: &usize| ring[1..ring.len() - 1].contains(v);
            match how {
                Past::Falls(slope) => spalled.push((ring, slope)),
                Past::Parted(back, turn) => {
                    // Off the piece that has all of the line's far side.
                    let Some(of) = pieces
                        .iter()
                        .position(|(all, _)| ring.iter().all(|v| all.contains(v)))
                    else {
                        continue;
                    };
                    cracked.extend([ring[0], ring[ring.len() - 1]]);
                    let middle = (flat(ring[0]) + flat(ring[ring.len() - 1])) * 0.5;
                    pieces[of].0.retain(|v| !inside(v));
                    let [from, along, up] = pieces[of].1;
                    let plane = [from + back - turn.dot(middle), along + turn.x, up + turn.y];
                    pieces.push((ring, plane));
                }
            }
        }
        for (n, (ring, [back, along, up])) in pieces.into_iter().enumerate() {
            let first = m.positions.len() as u32;
            let mut behind: Vec<f32> = (ring.iter())
                .map(|&v| (back + Vec2::new(along, up).dot(flat(v))).max(-0.02 * short))
                .collect();
            let mut kept = vec![true; ring.len()];
            let on = |v: usize| ring.iter().position(|&r| r == v).unwrap_or(0);
            let at: Vec<Place> = ring.iter().map(|&v| round[v]).collect();
            // Each spalled corner is a plane of its own; the rest is the face.
            for (corner, slope) in &spalled {
                let [a, c] = [corner[0], corner[corner.len() - 1]].map(flat);
                let line = (c - a).normalize_or_zero();
                for &v in &corner[1..corner.len() - 1] {
                    behind[on(v)] = slope * line.perp_dot(flat(v) - a).abs();
                    kept[on(v)] = false;
                }
                let corner = corner.iter().map(|&v| on(v)).collect();
                fill(&mut m.indices, first, &at, corner);
            }
            for (k, behind) in behind.into_iter().enumerate() {
                let mut q = Vec2::new(at[k][0] as f32, at[k][1] as f32);
                if cracked.contains(&ring[k]) {
                    // Worn back from the crack along the side it ends on.
                    let sides = [(k + 1) % at.len(), (k + at.len() - 1) % at.len()];
                    let side = sides
                        .map(|k| at[k])
                        .into_iter()
                        .find(|to| to[0] == at[k][0] || to[1] == at[k][1]);
                    if let Some(to) = side {
                        let along = Vec2::new(to[0] as f32, to[1] as f32) - q;
                        let worn = (0.02 * short * FINE).max(6.0) * (1.0 + 0.7 * n as f32);
                        q += along.clamp_length_max(worn.min(0.4 * along.length()));
                    }
                }
                let u = (q.x - s0 as f32) / (s1 - s0) as f32;
                let v = (q.y - y0 as f32) / (y1 - y0) as f32;
                let mix = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| a.lerp(b, u).lerp(c.lerp(d, u), v);
                let mut q = four[0]
                    .1
                    .lerp(four[1].1, u)
                    .lerp(four[2].1.lerp(four[3].1, u), v);
                let back = -mix(four[0].2.out, four[1].2.out, four[2].2.out, four[3].2.out);
                let hold = four.iter().map(|c| c.2.hold).sum::<f32>() * 0.25;
                let mut on = mix(four[0].0, four[1].0, four[2].0, four[3].0) + back * behind * hold;
                if (at[k][0] == s0 && runs_on[0]) || (at[k][0] == s1 && runs_on[1]) {
                    // The next slice may end at another height: what both
                    // have there lies in the plane, not between two ends.
                    q = Vec2::new(at[k][0] as f32, at[k][1] as f32) / FINE;
                    on = stand(q, &sheet_at(q, sheet(q.x, q.y).bend));
                }
                m.positions.push(on.to_array());
                m.uvs.push(q.to_array());
                m.beds.push(b.bed);
                rest.inward.push(back);
                rest.whole.push(on);
            }
            let face = (0..ring.len()).filter(|&v| kept[v]).collect();
            fill(&mut m.indices, first, &at, face);
            for (k, &here) in at.iter().enumerate() {
                let (next, last) = ((k + 1) % at.len(), (k + at.len() - 1) % at.len());
                edges.insert((here, at[next]), [first + k as u32, first + next as u32]);
                let quarters = corners.entry(here).or_default();
                for (q, [up, along]) in [[true, true], [true, false], [false, false], [false, true]]
                    .into_iter()
                    .enumerate()
                {
                    let inside_s = if along { here[0] < s1 } else { here[0] > s0 };
                    let inside_y = if up { here[1] < y1 } else { here[1] > y0 };
                    // Where a crack ends each piece has the quarter on its own
                    // side of it.
                    let mine = [at[next], at[last]].iter().any(|&to| {
                        (to[1] == here[1] && (to[0] > here[0]) == along)
                            || (to[0] == here[0] && (to[1] > here[1]) == up)
                    });
                    if inside_s && inside_y && mine {
                        quarters[q] = Some(first + k as u32);
                    }
                }
            }
        }
    }
    let mut open: Vec<[u32; 2]> = Vec::new();
    for (&(a, b), &[l0, l1]) in &edges {
        match edges.get(&(b, a)) {
            Some(&[r1, r0]) if a < b => {
                m.indices.extend([l1, l0, r0, l1, r0, r1]);
            }
            Some(_) => {}
            None => open.push([l0, l1]),
        }
    }
    for quarters in corners.values() {
        // Runs of blocks round the place; a whole ring is one run.
        let gap = quarters.iter().position(Option::is_none);
        let start = gap.map_or(0, |g| g + 1);
        let mut run: Vec<u32> = Vec::new();
        let mut close = |run: &mut Vec<u32>, m: &mut CliffMesh, ring: bool| {
            if ring && run.len() > 1 && run.first() == run.last() {
                run.pop();
            }
            for k in 2..run.len() {
                m.indices.extend([run[0], run[k - 1], run[k]]);
            }
            if !ring && run.len() > 1 {
                open.push([run[run.len() - 1], run[0]]);
            }
            run.clear();
        };
        for k in 0..4 {
            match quarters[(start + k) % 4] {
                Some(v) if run.last() != Some(&v) => run.push(v),
                Some(_) => {}
                None => close(&mut run, m, false),
            }
        }
        close(&mut run, m, gap.is_none());
    }
    weather(m, p, sheet, &mut rest, &mut open);
    dress(m, p, sheet, &mut rest, &mut open);
    // Where a chip has met its neighbour a strip has no width. One that is
    // merely thin stays, or it would leave a hole.
    let all = std::mem::take(&mut m.indices);
    let parts = |t: &&[u32; 3]| {
        let [a, b, c] = t.map(|v| m.positions[v as usize]);
        a != b && b != c && c != a
    };
    m.indices = (all.as_chunks::<3>().0.iter())
        .filter(parts)
        .flatten()
        .copied()
        .collect();
    rest.open = open;
    rest.wall = m.indices.len();
    rest
}

/// How many times what covers a crest bends on its way back, and the triangles
/// it has for each open edge: the last two run into the ground.
const ROWS: u32 = 8;
pub(super) const COVER: usize = 2 * ROWS as usize + 2;

/// Runs a wall's open edges `back` to the `ground` behind (as it lies now, as
/// the hill lay before any face was cut, and as this face alone has cut it;
/// `None` past the terrain's end), so many metres and down no further than so
/// many, and then into it.
pub(super) fn cover(
    m: &mut CliffMesh,
    p: &Cliffs,
    rest: &Rest,
    back: &impl Fn(f32) -> [f32; 2],
    ground: &impl Fn(Vec3, f32) -> Option<[f32; 3]>,
) {
    let inward = &rest.inward;
    let brows = brows(m, inward, &rest.place, &rest.open);
    // Which way each place of the edge runs on.
    let mut runs: BTreeMap<u32, Vec3> = BTreeMap::new();
    for edge in &rest.open {
        let [a, b] = edge.map(|v| Vec3::from(m.positions[v as usize]));
        for &v in edge {
            *runs.entry(v).or_default() += b - a;
        }
    }
    // The wall's winding tells which side of the edge is rock.
    let outward: f32 = (m.indices.as_chunks::<3>().0.iter())
        .map(|t| {
            let [a, b, c] = t.map(|v| Vec3::from(m.positions[v as usize]));
            -(b - a).cross(c - a).dot(inward[t[0] as usize])
        })
        .sum();
    let mut behind: BTreeMap<u32, u32> = BTreeMap::new();
    for &[a, b] in &rest.open {
        let [a1, b1] = [a, b].map(|v| {
            *behind.entry(v).or_insert_with(|| {
                let at = Vec3::from(m.positions[v as usize]);
                let into = inward[v as usize];
                let [s, uv] = m.uvs[v as usize];
                let [far, most] = back(s);
                // Over the hill as it was, to where the ground still lies so
                // or the hill begins to fall away: a face on its far side may
                // have cut the ground between the two.
                // Where that hangs in the air because the face's own hill has
                // come down, it runs down to where that lies now.
                let mut past = 1.0;
                // Whether the ground there climbs on towards the edge, faster
                // than one can walk: the side of the step behind the rock,
                // which what covers it must reach the top of.
                let climbs = |step: f32| {
                    let on = |step: f32| Some(ground(at + into * step, s)?[0]);
                    let (Some(here), Some(next)) = (on(step), on(step + 0.2)) else {
                        return false;
                    };
                    here < at.y - 0.1 && next > here + 0.2
                };
                let mut over = |down_hill: bool| {
                    let (mut run, mut on, mut high, mut hangs) = (far, at.y, f32::MIN, false);
                    for k in 0..=(far / 0.2) as u32 {
                        let step = (0.4 + 0.2 * k as f32).min(far);
                        let Some([now, was, down]) = ground(at + into * step, s) else {
                            // Nothing lies past the end of the terrain.
                            if high == f32::MIN {
                                run = 0.0;
                            }
                            past = 0.0;
                            return (run, on, false);
                        };
                        let hill = now.max(if down_hill { down } else { was }).min(at.y);
                        // By a cut that is half its own at least, not another's.
                        let own = hill - down;
                        hangs |= own > 4.0 * p.bed && hill - now < 2.0 * own;
                        if hill > high + 0.02 {
                            (run, on, high) = (step, hill, hill);
                        }
                        if now > hill - 0.1 && !climbs(step) {
                            // Not down the far side of a narrow ridge.
                            if high - hill <= 1.5 * (step - run) {
                                (run, on) = (step, hill);
                            }
                            return (run, on, hangs);
                        }
                    }
                    (run, on, hangs)
                };
                let (mut run, mut on, hangs) = over(false);
                if hangs {
                    (run, on, _) = over(true);
                }
                // Nor on over the hill's top just to end level: it slopes down
                // to it where that is some metres nearer.
                let slopes = (0..=(run / 0.2) as u32).find_map(|k| {
                    let step = 0.4 + 0.2 * k as f32;
                    let [now, ..] = ground(at + into * step, s)?;
                    (now > at.y - step && !climbs(step)).then_some((step, now.min(at.y)))
                });
                if let Some(nearer) = slopes.filter(|&(step, _)| run > step + 2.0) {
                    (run, on) = nearer;
                }
                if ground(at + into * (run + past), s).is_none() {
                    past = 0.0;
                }
                let first = m.positions.len() as u32;
                let end = (on + 0.03).min(at.y).max(at.y - most);
                // The beds run on round the corner of the last block, and
                // joints part them there as they do in the face.
                let bed = (uv / (0.8 * p.bed)).floor() as i64 as u64;
                let block = mix64(bed ^ mix64((s / p.joint).floor() as i64 as u64));
                // Only a side has them: a step's tread lies in one bed.
                let sunk = runs[&v].cross(into).normalize_or_zero().with_y(0.0)
                    * outward.signum()
                    * (0.45 * p.relief).min(0.3 * run);
                let joints = [0.15 + 0.3 * unit(block, 90), 0.55 + 0.3 * unit(block, 91)];
                // The brow has worn round: it stands in from where the two
                // would meet, and what covers it begins past the round.
                let brow = brows.get(&rest.place[v as usize]);
                let worn = rounded(p, at).min(joints[0] * run);
                let round = brow.filter(|_| worn > LEAST);
                if let Some(&out) = round {
                    m.positions[v as usize] = (at + 0.29 * worn * (into - out)).to_array();
                }
                // Nor is a joint beside a round as deep as one in fresh rock.
                let sunk = if round.is_some() { 0.3 * sunk } else { sunk };
                let [near, next] = [92, 93].map(|k| unit(block, k));
                let rows = [
                    (round.map_or(joints[0], |_| worn / run), 0.0),
                    (joints[0] + 0.04, near),
                    (0.5 * (joints[0] + joints[1]) + 0.02, near),
                    (joints[1], near),
                    (joints[1] + 0.04, next),
                    (joints[1] + 0.35 * (0.96 - joints[1]), next),
                    (joints[1] + 0.7 * (0.96 - joints[1]), 0.5 * next),
                    // The hill is met where it lies.
                    (1.0, 0.0),
                ];
                // It has weathered as the face has, down to the hill.
                let on = strayed(p, at);
                for (part, off) in rows {
                    let q = at + into * (run * part);
                    let q = q.with_y(at.y + (end - at.y) * part) + sunk * off;
                    // What lies on it has slumped and washed out unevenly, so
                    // its edges run as no block's do.
                    let loose = (4.0 * part * (1.0 - part)).min(0.6 * run).min(1.0);
                    let wander = |salt: u64, long: f32| {
                        let at = (Vec2::new(q.x, q.z) + 0.7 * q.y) / long;
                        super::value(at.x, at.y, salt)
                    };
                    let slumped = Vec3::new(
                        0.22 * wander(0x5b1, 0.9),
                        0.06 * wander(0x5b2, 1.3),
                        0.22 * wander(0x5b3, 0.9),
                    );
                    let q = if part < 1.0 {
                        q + strayed(p, q) - on + loose * slumped
                    } else {
                        q
                    };
                    m.positions.push(q.to_array());
                    m.uvs.push([s, uv + run * part + at.y - q.y]);
                }
                // Where it ends a step above the ground it lies down to that
                // as loose earth does, or it would stand there as a slab.
                let mut low = end - 1.2;
                let hill = |step: f32| ground(at + into * step, s).map(|[now, ..]| now);
                let drop = hill(run).map_or(0.0, |now| end - now);
                if past > 0.0 && (0.15..2.5).contains(&drop) {
                    let toe = (1.8 * drop).max(1.0);
                    // Unless the hill falls away there.
                    if let Some(now) = hill(run + toe).filter(|now| end - now < drop + 0.5) {
                        (past, low) = (toe, now.min(end) - 0.3);
                    }
                }
                let q = at + into * (run + past);
                m.positions.push(q.with_y(low).to_array());
                m.uvs.push([s, uv + run + past + at.y - low]);
                let of = m.beds[v as usize];
                m.beds.resize(m.positions.len(), of);
                first
            })
        });
        m.indices.extend([b, a, a1, b, a1, b1]);
        for k in 0..ROWS {
            let [a1, a2, b1, b2] = [a1 + k, a1 + k + 1, b1 + k, b1 + k + 1];
            m.indices.extend([b1, a1, a2, b1, a2, b2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cliffs::Rock;

    /// `fracture` says how many blocks crack and `disorder` how many of the
    /// cracks run aslant; those near each other lean one way in every bed.
    #[test]
    fn cracks_follow_fracture_and_lean_with_disorder() {
        // The blocks of a long wall, and the first crack of each that has one:
        // where along the strike, how far off square, and which way.
        let cracks = |fracture: f32, disorder: f32| {
            let p = Cliffs {
                slope: 50.0,
                height: 4.0,
                step: 0.5,
                relief: 0.8,
                bed: 1.4,
                hard: 0.5,
                joint: 2.0,
                batter: 8.0,
                ledges: None,
                talus: 0.0,
                layer: None,
                apron: None,
                rock: Rock {
                    fracture,
                    disorder,
                    ..Rock::default()
                },
                strata: Default::default(),
                seed: 9,
            };
            let arm = Arm {
                from: 0.0,
                to: 300.0,
                salt: 0,
                faults: Vec::new(),
            };
            let blocks = part(&p, 3, &[arm], [0.0, 20.0]);
            let found: Vec<(f32, f32, bool)> = (blocks.iter())
                .filter_map(|b| {
                    let mut all = b.breaks(&p).into_iter();
                    let [from, to] = all.find(|b| matches!(b.past, Past::Parted(..)))?.line;
                    let run = [0, 1].map(|k| (to[k] - from[k]) as f32);
                    let [s, y] = run.map(f32::abs);
                    let off = s.min(y) / s.max(y);
                    Some((b.middle()[0], off, run[0] * run[1] > 0.0))
                })
                .collect();
            let share = found.len() as f32 / blocks.len() as f32;
            (share, found)
        };
        let aslant = |found: &[(f32, f32, bool)]| {
            found.iter().filter(|c| c.1 > 0.18).count() as f32 / found.len() as f32
        };
        for disorder in [0.0, 0.5, 1.0] {
            assert_eq!(cracks(0.0, disorder).0, 0.0, "disorder {disorder}");
            let [few, many] = [0.1, 0.5].map(|f| cracks(f, disorder).0);
            assert!(few > 0.0 && many > 2.0 * few, "{few} to {many}");
        }
        let [square, low, high] = [0.0, 0.25, 1.0].map(|d| aslant(&cracks(0.5, d).1));
        assert_eq!(square, 0.0);
        assert!(low < 0.1, "{low} aslant in orderly rock");
        assert!(high > 0.4, "{high} aslant in disordered rock");
        // Half a joint of the strike at a time, through all the beds.
        let mut near: BTreeMap<i32, [u32; 2]> = BTreeMap::new();
        for (s, off, up) in cracks(0.5, 1.0).1 {
            if off > 0.18 {
                near.entry(s as i32).or_default()[usize::from(up)] += 1;
            }
        }
        let [with, against] = (near.values()).fold([0, 0], |[with, against], n| {
            [with + n[0].max(n[1]), against + n[0].min(n[1])]
        });
        assert!(20 * against < with, "{against} of {with} lean across");
        assert!((0..2).all(|k| near.values().any(|n| n[k] > n[1 - k])));
    }
}
