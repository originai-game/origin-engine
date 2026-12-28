//! What moves over soft ground leaves in it: wheels, feet and dragged bodies
//! press it down, stand a rim up beside them, and the mark stays until the
//! ground closes over it.
//!
//! Soft ground is [`Soft::depth`] thick under the ground's surface, which
//! stays what things collide with. A mover presses it by its load over its
//! contact: at [`Soft::firmness`] it stands on the hard bed below. Its way is
//! kept as stretches ([`Mark`]), straight to within a centimetre, so a mark
//! costs the same however fine it is drawn, and every reader makes what it
//! needs of them: the simulation how deep a point is pressed
//! ([`Marks::sunk`]), the renderer the ground near its eye ([`Marks::near`]).
//!
//! At most [`LIMIT`] are kept. The oldest go first, and lose their depth over
//! the last [`FADE`] before they do, so none vanishes from sight at once.

use og_core::glam::{IVec2, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// The most marks kept, and how many of the oldest are on their way out.
pub const LIMIT: usize = 16384;
pub const FADE: usize = 1024;
/// Marks a block, shared between a world and its rollback frames.
const BLOCK: usize = 256;
/// A side of an index cell (m).
const CELL: f32 = 4.0;
/// The longest stretch, and how far its way may leave its first heading (m):
/// four times what a bend's middle lies off the stretch.
const LONGEST: f32 = 4.0;
const STRAYS: f32 = 0.04;
/// How far a mover goes before its mark goes on, a share of its half width:
/// less may be its contact shifting under it.
const MOVES: f32 = 0.25;
/// What each further pass presses of what is left to press.
const AGAIN: f32 = 0.15;
/// How far a tread slides on the spot to dig what is left by a factor e (m),
/// and how much wider a mark all sliding leaves is.
const DIGS: f32 = 4.0;
const SHOVES: f32 = 0.25;
/// How far above or below a mark a point still lies in it (m).
const LEVEL: f32 = 0.75;

/// How a soft ground takes a load.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Soft {
    /// How thick it lies on its bed (m).
    pub depth: f32,
    /// The pressure that presses it down to its bed (kPa).
    pub firmness: f32,
    /// How high the rim beside a mark stands, a share of the mark's depth.
    pub rim: f32,
    /// How long a mark takes to close (s; 0: it stays).
    pub recovery: f32,
    /// How clearly it takes a tread's print, 0 (loose stones) to 1 (packed
    /// snow, damp silt).
    pub print: f32,
    /// How large the lumps are that it breaks into (m).
    pub clods: f32,
    /// How steeply a mark's walls stand in it at the most (degrees).
    pub slope: f32,
    /// How much of it wheels raise into the air while it is dry (1: as a
    /// gravel road's dust), whatever its depth.
    pub dust: f32,
    /// Whether what they raise is snow, which wet does not lay.
    pub powder: bool,
}

/// A wheel on ground that lets go of its dust or its powder ([`Soft::dust`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raised {
    /// Its vehicle and which of its wheels it is.
    pub entity: u64,
    pub wheel: u32,
    /// Where it touches the ground.
    pub at: Vec3,
    /// How fast it goes over it, and how fast its tread slides on it (m/s).
    pub goes: Vec3,
    pub slides: Vec3,
    /// [`Soft::dust`] and [`Soft::powder`] of the ground there.
    pub dust: f32,
    pub powder: bool,
}

/// What a mover's underside prints.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tread {
    /// Its pattern: [`Tread::SMOOTH`] and on.
    pub pattern: u32,
    /// Metres from one bar of it to the next.
    pub pitch: f32,
    /// How deep it is cut (m).
    pub depth: f32,
}

impl Tread {
    pub const SMOOTH: u32 = 0;
    /// Staggered blocks, an off-road tyre's.
    pub const LUGS: u32 = 1;
    /// Bars across the way, a tractor's or a track's.
    pub const BARS: u32 = 2;
    /// A boot: a heel, a waist and a sole with bars.
    pub const SOLE: u32 = 3;
}

/// A stretch of a mark: `half` to either side of the line from `from` to
/// `to`, on the ground's surface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub from: Vec3,
    pub to: Vec3,
    pub half: f32,
    /// How deep it is pressed at either end (m).
    pub sink: [f32; 2],
    /// How high its rim stands (m).
    pub rim: f32,
    pub tread: Tread,
    /// The way its mover had come at `from` (m), so that its tread runs on
    /// from one stretch to the next.
    pub run: f32,
    /// Which way the tread slid over the ground at either end (xz), as long
    /// as the share of its way it slid: 0 rolling, 1 locked, spinning or
    /// swept sideways. It smears the print and heaps the rim before it.
    pub slide: [Vec2; 2],
    /// Its ground's ([`Soft`]).
    pub print: f32,
    pub clods: f32,
    pub slope: f32,
    /// Whether the mark begins at `from` and ends at `to`, or another
    /// stretch goes on there.
    pub ends: [bool; 2],
    /// When it was last pressed (s), and how long it takes to close (0: it
    /// stays).
    pub laid: f64,
    pub recovery: f32,
    /// How much snow had fallen by then ([`Marks::snow`]).
    pub snowed: f32,
}

impl Mark {
    /// How much of its depth is left at `now`, 1 to 0, with `snowed` metres
    /// of snow fallen: what falls fills it to its brim.
    pub fn kept(&self, now: f64, snowed: f32) -> f32 {
        let deep = self.sink[0].max(self.sink[1]).max(1e-3);
        let open = 1.0 - ((snowed - self.snowed) / deep).clamp(0.0, 1.0);
        if self.recovery <= 0.0 {
            return open;
        }
        let t = ((now - self.laid) as f32 / self.recovery).clamp(0.0, 1.0);
        open * (1.0 - t * t * (3.0 - 2.0 * t))
    }

    /// How deep it is pressed at `p`, as it was laid.
    fn depth(&self, p: Vec3) -> f32 {
        let (a, way) = (self.from.xz(), (self.to - self.from).xz());
        let long = way.length();
        let ahead = way.normalize_or(Vec2::Y);
        let off = p.xz() - a;
        let (along, across) = (off.dot(ahead), off.dot(ahead.perp()).abs());
        if across >= self.half || along < 0.0 || along > long {
            return 0.0;
        }
        let t = if long > 0.0 { along / long } else { 0.0 };
        let level = self.from.y + (self.to.y - self.from.y) * t;
        if (p.y - level).abs() > LEVEL {
            return 0.0;
        }
        // Its walls lean over the last fifth.
        let wall = ((1.0 - across / self.half) * 5.0).min(1.0);
        (self.sink[0] + (self.sink[1] - self.sink[0]) * t) * wall
    }

    /// The square of ground it lies in (xz).
    fn bounds(&self) -> (Vec2, Vec2) {
        let reach = Vec2::splat(self.half);
        let (a, b) = (self.from.xz(), self.to.xz());
        (a.min(b) - reach, a.max(b) + reach)
    }
}

/// A mover bearing on soft ground in a tick.
#[derive(Clone, Copy, Debug)]
pub struct Press {
    /// Who, and which part of it: a mark goes on from its last.
    pub mover: (u64, u32),
    /// The middle of its contact, on the ground's surface.
    pub at: Vec3,
    /// Which way it faces (xz, unit), and half its contact across and along
    /// that (m).
    pub ahead: Vec2,
    pub half: Vec2,
    /// What it weighs on the ground (N).
    pub load: f32,
    /// Which way it slides over the ground (xz), as [`Mark::slide`], and how
    /// far in this tick (m).
    pub slide: Vec2,
    pub rubs: f32,
    pub tread: Tread,
    /// A foot: one print, that nothing goes on from.
    pub print: bool,
    pub soft: Soft,
}

/// Where a mover's mark goes on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Way {
    /// Its growing stretch, and those before it that it still stands over:
    /// it sinks no deeper into them for having just made them.
    mark: u64,
    under: Vec<u64>,
    at: Vec3,
    /// The heading its stretch began with.
    heading: Vec2,
    now: f64,
}

/// [`BLOCK`] marks and where they lie. A world and its rollback frames share
/// a block until one of them writes to it.
#[derive(Clone, Debug)]
struct Block {
    marks: Vec<Mark>,
    lo: Vec2,
    hi: Vec2,
    /// The cells its marks lie over, each with a mark's place here, in order.
    cells: Vec<(IVec2, u8)>,
}

impl Block {
    fn new() -> Block {
        Block {
            marks: Vec::with_capacity(BLOCK),
            lo: Vec2::INFINITY,
            hi: Vec2::NEG_INFINITY,
            cells: Vec::new(),
        }
    }

    fn of(marks: Vec<Mark>) -> Block {
        let mut block = Block {
            marks,
            ..Block::new()
        };
        for i in 0..block.marks.len() {
            block.enter(i);
        }
        block
    }

    fn order((cell, i): &(IVec2, u8)) -> (i32, i32, u8) {
        (cell.x, cell.y, *i)
    }

    /// Lists mark `i` where it lies now.
    fn enter(&mut self, i: usize) {
        let (lo, hi) = self.marks[i].bounds();
        (self.lo, self.hi) = (self.lo.min(lo), self.hi.max(hi));
        let [lo, hi] = [lo, hi].map(|p| (p / CELL).floor().as_ivec2());
        for x in lo.x..=hi.x {
            for z in lo.y..=hi.y {
                let one = (IVec2::new(x, z), i as u8);
                let at = |c: &(IVec2, u8)| Block::order(c).cmp(&Block::order(&one));
                if let Err(at) = self.cells.binary_search_by(at) {
                    self.cells.insert(at, one);
                }
            }
        }
    }

    /// The marks whose cells hold `p`, and their places.
    fn at(&self, p: Vec2) -> impl Iterator<Item = (usize, &Mark)> {
        let inside = p.cmpge(self.lo).all() && p.cmple(self.hi).all();
        let cell = (p / CELL).floor().as_ivec2();
        let first = match inside {
            true => (self.cells).partition_point(|c| Block::order(c) < (cell.x, cell.y, 0)),
            false => self.cells.len(),
        };
        let here = self.cells[first..].iter().take_while(move |c| c.0 == cell);
        here.map(|&(_, i)| (usize::from(i), &self.marks[usize::from(i)]))
    }
}

/// Every mark in a world's soft ground.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Marks {
    /// The marks from number `first` on, oldest first, every block but the
    /// last one full.
    #[serde(with = "blocks")]
    blocks: VecDeque<Arc<Block>>,
    first: u64,
    ways: BTreeMap<(u64, u32), Way>,
    /// When they last were gone over ([`Marks::close`]).
    now: f64,
    /// The snow that lies, and all that has fallen (m).
    lying: f32,
    snowed: f32,
}

/// The blocks as one list of marks.
mod blocks {
    use super::{Arc, BLOCK, Block, Deserialize, Mark, VecDeque};
    use serde::{Deserializer, Serializer};

    type Blocks = VecDeque<Arc<Block>>;

    pub fn serialize<S: Serializer>(blocks: &Blocks, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(blocks.iter().flat_map(|b| &b.marks).collect::<Vec<_>>())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Blocks, D::Error> {
        let marks = Vec::<Mark>::deserialize(d)?;
        let blocks = marks.chunks(BLOCK).map(|b| Arc::new(Block::of(b.to_vec())));
        Ok(blocks.collect())
    }
}

impl PartialEq for Marks {
    fn eq(&self, o: &Marks) -> bool {
        self.first == o.first && self.iter().eq(o.iter()) && self.ways == o.ways
    }
}

impl Marks {
    pub fn len(&self) -> usize {
        let last = self.blocks.back().map_or(0, |b| b.marks.len());
        self.blocks.len().saturating_sub(1) * BLOCK + last
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Every mark, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Mark> {
        self.blocks.iter().flat_map(|b| &b.marks)
    }

    fn get(&self, id: u64) -> Option<&Mark> {
        let i = id.checked_sub(self.first)? as usize;
        self.blocks.get(i / BLOCK)?.marks.get(i % BLOCK)
    }

    /// Changes mark `id`, and lists it where it lies then.
    fn change(&mut self, id: u64, to: impl FnOnce(&mut Mark)) {
        let i = (id - self.first) as usize;
        let block = Arc::make_mut(&mut self.blocks[i / BLOCK]);
        to(&mut block.marks[i % BLOCK]);
        block.enter(i % BLOCK);
    }

    /// What of its depth mark `id` still has: by its age, and by how near it
    /// is to making room for a new one.
    fn kept(&self, id: u64, mark: &Mark, now: f64) -> f32 {
        let left = (id - self.first) as usize + LIMIT.saturating_sub(self.len());
        mark.kept(now, self.snowed) * (left as f32 / FADE as f32).min(1.0)
    }

    /// Lets go of the oldest block.
    fn drop_block(&mut self) {
        if let Some(block) = self.blocks.pop_front() {
            self.first += block.marks.len() as u64;
        }
    }

    fn push(&mut self, mark: Mark) -> u64 {
        if self.len() >= LIMIT {
            self.drop_block();
        }
        if (self.blocks.back()).is_none_or(|b| b.marks.len() == BLOCK) {
            self.blocks.push_back(Arc::new(Block::new()));
        }
        let id = self.first + self.len() as u64;
        let last = self.blocks.back_mut().expect("pushed above");
        let last = Arc::make_mut(last);
        last.marks.push(mark);
        last.enter(last.marks.len() - 1);
        id
    }

    /// The time they are as of (s).
    pub fn now(&self) -> f64 {
        self.now
    }

    /// `lying` metres of snow lie on the ground now. What has fallen since the
    /// last time settles into the marks.
    pub fn snow(&mut self, lying: f32) {
        self.snowed += (lying - self.lying).max(0.0);
        self.lying = lying;
    }

    /// Lets go of what has closed and of the movers that have gone.
    pub fn close(&mut self, now: f64) {
        self.now = now;
        let snowed = self.snowed;
        let closed = |b: &Arc<Block>| {
            b.marks.len() == BLOCK && b.marks.iter().all(|m| m.kept(now, snowed) <= 0.0)
        };
        while self.blocks.front().is_some_and(closed) {
            self.drop_block();
        }
        self.ways.retain(|_, w| now - w.now < 1.0);
    }

    /// How deep the ground at `p` (on its surface) is pressed at `now` (m).
    pub fn sunk(&self, p: Vec3, now: f64) -> f32 {
        self.sunk_but(p, now, &[])
    }

    fn sunk_but(&self, p: Vec3, now: f64, but: &[u64]) -> f32 {
        let blocks = self.blocks.iter().enumerate();
        let here = blocks.flat_map(|(b, block)| {
            let first = self.first + (b * BLOCK) as u64;
            (block.at(p.xz())).map(move |(i, m)| (first + i as u64, m))
        });
        here.filter(|(id, _)| !but.contains(id))
            .map(|(id, m)| m.depth(p) * self.kept(id, m, now))
            .fold(0.0, f32::max)
    }

    /// The marks within `reach` of `at` (m, xz), oldest first: each with what is
    /// left of it at `now` and its number, which it keeps.
    pub fn near(&self, at: Vec2, reach: f32, now: f64) -> Vec<(Mark, f32, u64)> {
        let touches =
            |(lo, hi): (Vec2, Vec2)| lo.cmple(at + reach).all() && hi.cmpge(at - reach).all();
        let mut near = Vec::new();
        for (b, block) in self.blocks.iter().enumerate() {
            if !touches((block.lo, block.hi)) {
                continue;
            }
            for (i, m) in block.marks.iter().enumerate() {
                if touches(m.bounds()) {
                    let id = self.first + (b * BLOCK + i) as u64;
                    let kept = self.kept(id, m, now);
                    if kept > 0.0 {
                        near.push((*m, kept, id));
                    }
                }
            }
        }
        near
    }

    /// `mover` leaves the ground: its next mark begins anew.
    pub fn lift(&mut self, mover: (u64, u32)) {
        self.ways.remove(&mover);
    }

    /// `p` presses the ground at `now`; how deep it stands in it (m).
    pub fn press(&mut self, p: &Press, now: f64) -> f32 {
        let soft = p.soft;
        if !(soft.depth > 0.0 && p.load > 0.0 && p.half.min_element() > 0.0 && p.at.is_finite()) {
            return 0.0;
        }
        let way = (self.ways.get(&p.mover).cloned()).filter(|w| {
            let (gone, since) = ((p.at - w.at).length(), now - w.now);
            // A foot put down again where it stood is the same print.
            (since < 0.1 && !p.print && gone < LONGEST) || (p.print && gone < p.half.x)
        });
        let own = way.as_ref().map_or(vec![], |w| {
            let mut own = w.under.clone();
            own.push(w.mark);
            own
        });
        let slide = p.slide.clamp_length_max(1.0);
        let slip = slide.length();
        let pressure = p.load / (4.0 * p.half.x * p.half.y) * 1e-3;
        // What slides digs besides.
        let share = (pressure / soft.firmness.max(1e-3) * (1.0 + slip)).min(1.0);
        let before = self.sunk_but(p.at, now, &own);
        let sink = (soft.depth * share)
            .max(before + (soft.depth - before) * AGAIN * share)
            .min(soft.depth);
        self.lay(p, sink, slide, way, now)
    }

    /// Lays its mark, `sink` deep; how deep it stands, its own print's depth
    /// where it has not moved.
    fn lay(&mut self, p: &Press, sink: f32, slide: Vec2, way: Option<Way>, now: f64) -> f32 {
        let snowed = self.snowed;
        let gone = way.as_ref().map_or(Vec2::ZERO, |w| (p.at - w.at).xz());
        // Where it has not moved, the print it stands in only deepens.
        let old = way.and_then(|w| self.get(w.mark).copied().map(|m| (w, m)));
        if let Some((w, m)) = &old
            && (p.print || gone.length() < (MOVES * p.half.min_element()).max(0.01))
        {
            // Spinning on the spot it digs itself in.
            let digs = (p.rubs.max(0.0) / DIGS).min(1.0);
            let sink = sink.max(m.sink[1] + (p.soft.depth - m.sink[1]).max(0.0) * digs);
            if sink > m.sink[1] + 1e-4 || now - m.laid > 1.0 {
                self.change(w.mark, |mark| {
                    mark.sink[1] = mark.sink[1].max(sink);
                    mark.rim = mark.rim.max(sink * p.soft.rim.max(0.0));
                    mark.slide[1] = slide;
                    mark.laid = now;
                    mark.snowed = snowed;
                });
            }
            let way = Way { now, ..w.clone() };
            self.ways.insert(p.mover, way);
            return sink.max(m.sink[1]);
        }
        let ahead = if p.print {
            p.ahead
        } else {
            gone.normalize_or(p.ahead)
        };
        // What it covers across and along its way, turned as it is.
        let (with, over) = (p.ahead.dot(ahead).abs(), p.ahead.perp().dot(ahead).abs());
        // What slides shoves the ground aside.
        let half = (p.half.x * with + p.half.y * over) * (1.0 + SHOVES * slide.length());
        let long = p.half.y * with + p.half.x * over;
        let reach = Vec3::new(ahead.x, 0.0, ahead.y) * long;
        let to = p.at + reach;
        if let Some((w, m)) = &old {
            let from = m.from.xz();
            let off = to.xz() - from;
            let goes_on = off.length() <= LONGEST
                && off.perp_dot(w.heading).abs() <= STRAYS
                && off.dot(w.heading) > 0.0
                && (half - m.half).abs() < 0.15 * m.half
                && (slide - m.slide[1]).length() < 0.25
                && p.soft.print == m.print
                && p.soft.clods == m.clods
                && p.soft.slope == m.slope
                && (sink - m.sink[1]).abs() < 0.25 * p.soft.depth
                && p.tread == m.tread
                && p.soft.recovery == m.recovery;
            if goes_on {
                self.change(w.mark, |mark| {
                    mark.to = to;
                    mark.sink[1] = sink;
                    mark.slide[1] = slide;
                    mark.rim = mark.rim.max(sink * p.soft.rim.max(0.0));
                    mark.laid = now;
                    mark.snowed = snowed;
                });
                let at = p.at;
                let way = Way {
                    at,
                    now,
                    ..w.clone()
                };
                self.ways.insert(p.mover, way);
                return sink;
            }
            // Another stretch goes on from where this one ends.
            self.change(w.mark, |mark| mark.ends[1] = false);
        }
        let from = old.as_ref().map_or(p.at - reach, |(_, m)| m.to);
        let id = self.push(Mark {
            from,
            to,
            half,
            sink: [old.as_ref().map_or(sink, |(_, m)| m.sink[1]), sink],
            rim: sink * p.soft.rim.max(0.0),
            tread: p.tread,
            run: old.as_ref().map_or(0.0, |(_, m)| {
                // Whole pitches change nothing of the print.
                let run = m.run + (m.to - m.from).xz().length();
                run % (64.0 * p.tread.pitch.max(0.01))
            }),
            slide: [old.as_ref().map_or(slide, |(_, m)| m.slide[1]), slide],
            print: p.soft.print.clamp(0.0, 1.0),
            clods: p.soft.clods.max(0.0),
            slope: p.soft.slope,
            ends: [old.is_none(), true],
            laid: now,
            recovery: p.soft.recovery.max(0.0),
            snowed: self.snowed,
        });
        let heading = (to - from).xz().normalize_or(ahead);
        let mut under = old.map_or(vec![], |(w, _)| {
            let mut under = w.under;
            under.push(w.mark);
            under
        });
        let over = |m: &Mark| (m.to - p.at).xz().length() < 2.0 * long + half;
        under.retain(|&id| self.get(id).is_some_and(over));
        let way = Way {
            mark: id,
            under,
            at: p.at,
            heading,
            now,
        };
        self.ways.insert(p.mover, way);
        sink
    }

    /// Moves them all as `moved` does a point: the world's origin moved.
    pub fn shift(&mut self, moved: impl Fn(Vec3) -> Vec3) {
        for block in &mut self.blocks {
            let mut marks = block.marks.clone();
            for m in &mut marks {
                (m.from, m.to) = (moved(m.from), moved(m.to));
            }
            *block = Arc::new(Block::of(marks));
        }
        for w in self.ways.values_mut() {
            w.at = moved(w.at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNOW: Soft = Soft {
        depth: 0.2,
        firmness: 100.0,
        rim: 0.3,
        recovery: 0.0,
        print: 1.0,
        clods: 0.05,
        slope: 65.0,
        dust: 1.0,
        powder: true,
    };

    /// A wheel of 0.2 × 0.2 m under `load`, `x` metres on at 60 ticks a second.
    fn wheel(mover: u64, x: f32, load: f32, soft: Soft) -> Press {
        Press {
            mover: (mover, 0),
            at: Vec3::new(x, 1.0, 0.0),
            ahead: Vec2::X,
            half: Vec2::splat(0.1),
            load,
            slide: Vec2::ZERO,
            rubs: 0.0,
            tread: Tread::default(),
            print: false,
            soft,
        }
    }

    fn drive(marks: &mut Marks, mover: u64, load: f32, from: f64, soft: Soft) -> f64 {
        let mut now = from;
        for i in 0..60 {
            marks.press(&wheel(mover, i as f32 * 0.25, load, soft), now);
            now += 1.0 / 60.0;
        }
        now
    }

    #[test]
    fn a_load_sinks_by_its_pressure_and_another_pass_presses_on() {
        let mut marks = Marks::default();
        // 2 kN on 0.04 m²: 50 kPa, half of what reaches the bed.
        let now = drive(&mut marks, 1, 2000.0, 0.0, SNOW);
        let at = Vec3::new(7.0, 1.0, 0.0);
        assert!((marks.sunk(at, now) - 0.1).abs() < 1e-4);
        assert_eq!(marks.sunk(at + Vec3::Z * 0.11, now), 0.0);
        assert_eq!(marks.sunk(at + Vec3::Y * 3.0, now), 0.0, "a bridge above");
        // Straight on for 15 m: a few long stretches, not one a tick.
        assert!(marks.len() <= 5, "{}", marks.len());
        let now = drive(&mut marks, 2, 2000.0, now, SNOW);
        let twice = marks.sunk(at, now);
        assert!((0.105..0.11).contains(&twice), "{twice}");
        // Heavier than it bears: to the bed and no further.
        let now = drive(&mut marks, 3, 9000.0, now, SNOW);
        assert_eq!(marks.sunk(at, now), 0.2);
    }

    #[test]
    fn a_bend_is_followed_to_a_centimetre() {
        let mut marks = Marks::default();
        let way = |a: f32| {
            let (sin, cos) = og_core::math::sin_cos(a);
            Vec2::new(cos, sin)
        };
        let on = |a: f32| Vec3::new(way(a).x, 0.0, way(a).y) * 12.0;
        for i in 0..200 {
            let a = i as f32 * 0.01;
            let mut p = wheel(1, 0.0, 9000.0, SNOW);
            (p.at, p.ahead) = (on(a), way(a).perp());
            marks.press(&p, f64::from(i) / 60.0);
        }
        for i in 2..198 {
            let p = on(i as f32 * 0.01 + 0.005);
            // The walls begin 8 cm from the middle.
            assert_eq!(marks.sunk(p, 3.4), 0.2, "at {i}");
        }
    }

    #[test]
    fn a_mark_closes_over_its_recovery_and_goes() {
        let soft = Soft {
            recovery: 10.0,
            ..SNOW
        };
        let mut marks = Marks::default();
        marks.press(&wheel(1, 0.0, 9000.0, soft), 0.0);
        let at = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(marks.sunk(at, 0.0), 0.2);
        assert!((marks.sunk(at, 5.0) - 0.1).abs() < 1e-4);
        assert_eq!(marks.sunk(at, 10.0), 0.0);
    }

    #[test]
    fn what_slides_digs_deeper_wider_and_says_which_way() {
        let laid = |slide: Vec2| {
            let mut marks = Marks::default();
            for i in 0..60 {
                let at = wheel(1, i as f32 * 0.05, 2000.0, SNOW);
                marks.press(&Press { slide, ..at }, i as f64 / 60.0);
            }
            *marks.iter().last().unwrap()
        };
        let (rolls, locked) = (laid(Vec2::ZERO), laid(Vec2::X));
        assert!(locked.sink[1] > 1.5 * rolls.sink[1]);
        assert!(locked.half > 1.1 * rolls.half);
        assert_eq!(locked.slide[1], Vec2::X);
        // Spinning on the spot it digs down to the bed, resting it does not.
        let stood = |rubs: f32| {
            let mut marks = Marks::default();
            let spins = Press {
                rubs,
                ..wheel(1, 0.0, 800.0, SNOW)
            };
            (0..600).fold(0.0, |_, i| marks.press(&spins, i as f64 / 60.0))
        };
        assert!(
            stood(0.1) > 0.19 && stood(0.0) < 0.05,
            "{} {}",
            stood(0.1),
            stood(0.0)
        );
    }

    #[test]
    fn fresh_snow_fills_a_print_before_a_rut() {
        let mut marks = Marks::default();
        marks.snow(0.3);
        let (print, rut) = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(9.0, 1.0, 0.0));
        marks.press(&wheel(1, 0.0, 800.0, SNOW), 0.0);
        marks.press(&wheel(2, 9.0, 8000.0, SNOW), 0.0);
        let deep = marks.sunk(print, 0.0);
        assert!(deep < 0.1 && marks.sunk(rut, 0.0) == 0.2, "{deep}");
        // What lay already fills nothing, nor does what melts.
        marks.snow(0.25);
        assert_eq!(marks.sunk(print, 0.0), deep);
        marks.snow(0.35);
        assert_eq!(marks.sunk(print, 0.0), 0.0);
        assert!((marks.sunk(rut, 0.0) - 0.1).abs() < 1e-3);
    }

    #[test]
    fn the_oldest_fade_before_they_make_room() {
        let mut marks = Marks::default();
        let mut deepest = 0.2f32;
        for i in 0..LIMIT + 2 * BLOCK {
            let mut p = wheel(1, i as f32, 9000.0, SNOW);
            p.print = true;
            marks.press(&p, 0.0);
            let first = marks.sunk(Vec3::new(0.0, 1.0, 0.0), 0.0);
            assert!(deepest - first < 0.2 / FADE as f32 * 1.01 * BLOCK as f32);
            deepest = first;
        }
        assert_eq!(deepest, 0.0);
        assert!(marks.len() <= LIMIT);
    }

    #[test]
    fn what_was_saved_goes_on_as_what_was_not() {
        let mut a = Marks::default();
        drive(&mut a, 1, 2000.0, 0.0, SNOW);
        let mut b = Marks {
            blocks: (a.blocks.iter())
                .map(|b| Arc::new(Block::of(b.marks.clone())))
                .collect(),
            ..a.clone()
        };
        for m in [&mut a, &mut b] {
            drive(m, 2, 3000.0, 1.0, SNOW);
        }
        assert_eq!(a, b);
    }
}
