//! Snow settled on a small uneven object as grains settle: an even fall on
//! its upper surface slides off whatever is steeper than snow can stand,
//! comes to rest in the hollows and on the ledges below, and drops off the
//! rim (the relaxation of Fearing, *Computer modelling of fallen snow*,
//! SIGGRAPH 2000, on a grid). The depth is a function of place alone, so
//! facets meeting at hard edges share one surface of snow.

use super::*;
use glam::{Vec2, Vec3Swizzles};
use std::collections::HashMap;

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
/// Neighbouring cells further apart than this many cells of height are a
/// cliff the snow's surface does not hang across.
const CLIFF: f32 = 1.8;
/// What lies round a point at a straight rim: the snow ends where less does.
const RIM: f32 = 0.5;
/// So little snow is none (m).
const BARE: f32 = 0.02 * FULL;
/// How many times finer than the grid the object's own surface is looked at,
/// for what the grid steps over: its rims and its ridges.
const PARTS: usize = 4;
/// How far a point of the finer grid stands off the line through those beside
/// it (m, twice) where the ground steps: gentler bends the grid follows.
const BEND: f32 = 0.003;
/// Snow this little below the top of a step (m) buries it as good as snow
/// above it: it slumps by so much in the corner of a box, where it was cut off
/// from the snow on both sides of it.
const NEARLY: f32 = 0.015;

pub(super) struct Bed {
    /// From the object's lowest corner: the surface under the snow, the
    /// snow's own normal and its depth, below 0 past the snow's edge: that
    /// passes between the points.
    pub points: Vec<(Vec3, Vec3, f32)>,
    pub indices: Vec<u32>,
}

/// An even fall on the upper surface of an object, on its way to rest. That
/// takes up to tens of milliseconds, so it is done a part at a time.
pub(super) struct Settling {
    faces: Vec<[Vec3; 3]>,
    /// The grid's first corner, how far apart its points are, and how many.
    low: Vec3,
    step: f32,
    wide: usize,
    deep: usize,
    /// The object's surface at the grid's points, that as the snow lies on it
    /// ([`Self::settle_on_bed`]), those it has any at from the highest down, and
    /// the snow there.
    bare: Vec<f32>,
    ground: Vec<f32>,
    order: Vec<usize>,
    snow: Vec<f32>,
    /// The object's surface over the finer grid, that as the sheet the snow
    /// lies on ([`sheet`]), the snow's own, and how far it is too steep there.
    fine: Vec<f32>,
    bed: Vec<f32>,
    laid: Vec<f32>,
    side: Vec<f32>,
    /// How far inside the snow's edge the grid's points are ([`Self::held`]).
    inside: Vec<f32>,
    stage: Stage,
    /// How much of this stage is done.
    next: usize,
}

#[derive(Clone, Copy)]
enum Stage {
    Slide,
    Look,
    Lay,
    Bury,
    Lean,
    Hold,
    Close,
}

/// What each part takes, in about ten nanoseconds: a face and a point it may
/// cover, a point of the finer grid laid, buried near a bend or leaned, and a
/// point of the grid slid from once, held, or done with all else.
const FACE: usize = 6;
const COVER: usize = 1;
const LAY: usize = 1;
const BURY: usize = 12;
const LEAN: usize = 2;
const SLIDE: usize = 6;
const HOLD: usize = 120;
const CLOSE: usize = 50;
/// The most passes the slides take.
const PASSES: usize = 24;

/// Neighbours of a point `wide` to a row, the four nearest first.
fn round(wide: usize) -> [isize; 8] {
    let w = wide as isize;
    [-1, 1, -w, w, -w - 1, -w + 1, w - 1, w + 1]
}

fn steep(rise: f32) -> f32 {
    ((rise - REPOSE) / (CLIFF - REPOSE)).clamp(0.0, 1.0)
}

/// A grid over a box `size` wide: its step, and its points either way with
/// one of nothing all round, so that every point inside has eight neighbours.
fn grid(size: Vec2) -> (f32, usize, usize) {
    let step = (size.max_element() / CELLS).max(CELL);
    let points = |size: f32| (size / step).ceil() as usize + 3;
    (step, points(size.x), points(size.y))
}

impl Settling {
    /// `None` where the faces have no upper surface. Takes what that was
    /// from `work`.
    pub fn new(faces: Vec<[Vec3; 3]>, work: &mut usize) -> Option<Self> {
        let mut low = Vec3::INFINITY;
        let mut high = Vec3::NEG_INFINITY;
        for &p in faces.iter().flatten() {
            low = low.min(p);
            high = high.max(p);
        }
        if faces.is_empty() {
            return None;
        }
        let (step, wide, deep) = grid((high - low).xz());
        low -= Vec3::new(step, 0.0, step);
        let mut ground = vec![f32::NEG_INFINITY; wide * deep];
        let mut looked = 0;
        for face in &faces {
            looked += cover(&mut ground, face, low, step, wide);
        }
        let cost = faces.len() * FACE + looked * COVER + ground.len() * SLIDE;
        *work = work.saturating_sub(cost);
        let mut order: Vec<usize> = (0..ground.len())
            .filter(|&i| ground[i].is_finite())
            .collect();
        if order.is_empty() {
            return None;
        }
        order.sort_by(|&a, &b| ground[b].total_cmp(&ground[a]).then(a.cmp(&b)));
        let mut snow = vec![0.0_f32; ground.len()];
        for &i in &order {
            snow[i] = FULL;
        }
        let across = (wide - 1) * PARTS + 1;
        let fine = vec![f32::NEG_INFINITY; across * ((deep - 1) * PARTS + 1)];
        Some(Self {
            inside: vec![-1.0; ground.len()],
            laid: Vec::with_capacity(fine.len()),
            side: Vec::with_capacity(fine.len()),
            bed: Vec::new(),
            faces,
            low,
            step,
            wide,
            deep,
            bare: ground.clone(),
            ground,
            order,
            snow,
            fine,
            stage: Stage::Slide,
            next: 0,
        })
    }

    /// About how much work an object of `faces` faces, `span` across, is.
    pub fn toll(span: Vec3, faces: usize) -> usize {
        let (_, wide, deep) = grid(span.xz());
        let parts = PARTS * PARTS;
        let point = parts * (4 * COVER + LAY + BURY / 2 + LEAN) + 8 * SLIDE + HOLD + CLOSE;
        2 * faces * FACE + wide * deep * point
    }

    /// Goes on for about `work`, and takes from it what that was: the snow
    /// once it is at rest, and its lowest corner.
    pub fn go_on(&mut self, work: &mut usize) -> Option<(Bed, Vec3)> {
        while *work > 0 {
            let (from, part) = (self.next, |cost: usize| (*work / cost).max(1));
            let (end, cost, then) = match self.stage {
                Stage::Slide => {
                    self.next += 1;
                    if !self.slide() {
                        self.next = PASSES;
                    }
                    if self.next == PASSES {
                        self.bind();
                    }
                    (PASSES, self.order.len() * SLIDE, Stage::Look)
                }
                Stage::Look => {
                    let (step, across) = (self.step / PARTS as f32, self.across());
                    let mut cost = 0;
                    while let Some(face) = self.faces.get(self.next)
                        && cost < *work
                    {
                        let covered = cover(&mut self.fine, face, self.low, step, across);
                        cost += FACE + covered * COVER;
                        self.next += 1;
                    }
                    if self.next == self.faces.len() {
                        self.bed.clone_from(&self.fine);
                    }
                    (self.faces.len(), cost, Stage::Lay)
                }
                Stage::Lay => {
                    self.next = self.fine.len().min(from + part(LAY));
                    for i in from..self.next {
                        self.laid.push(self.lay(i));
                    }
                    (self.fine.len(), (self.next - from) * LAY, Stage::Bury)
                }
                Stage::Bury => {
                    // Along each row of the finer grid, then down each column.
                    let across = self.across();
                    let down = self.fine.len() / across;
                    let (mut cost, mut line) = (0, Vec::new());
                    while self.next < down + across && cost < *work {
                        let n = self.next;
                        let (first, by, long) = if n < down {
                            (n * across, 1, across)
                        } else {
                            (n - down, across, down)
                        };
                        line.clear();
                        line.extend((0..long).map(|k| {
                            let i = first + k * by;
                            (self.bed[i], self.laid[i])
                        }));
                        cost += long;
                        for (k, h) in sheet(&line, &mut cost).into_iter().enumerate() {
                            self.bed[first + k * by] = h;
                        }
                        self.next += 1;
                    }
                    if self.next == down + across {
                        self.settle_on_bed();
                    }
                    (down + across, cost, Stage::Lean)
                }
                Stage::Lean => {
                    self.next = self.fine.len().min(from + part(LEAN));
                    for i in from..self.next {
                        self.side.push(self.too_steep(i, 1));
                    }
                    (self.fine.len(), (self.next - from) * LEAN, Stage::Hold)
                }
                Stage::Hold => {
                    self.next = self.order.len().min(from + part(HOLD));
                    let mut cost = 0;
                    for n in from..self.next {
                        let i = self.order[n];
                        // (Bare ground among bare ground is on no edge.)
                        let any = |d: &isize| self.snow[i.wrapping_add_signed(*d)] > BARE;
                        if self.snow[i] > BARE || round(self.wide).iter().any(any) {
                            self.inside[i] = self.held(i, self.ground[i]);
                            cost += HOLD;
                        }
                        cost += 1;
                    }
                    (self.order.len(), cost, Stage::Close)
                }
                Stage::Close => {
                    *work = work.saturating_sub(self.order.len() * CLOSE);
                    return Some((self.close(), self.low));
                }
            };
            *work = work.saturating_sub(cost);
            if self.next >= end {
                (self.stage, self.next) = (then, 0);
            }
        }
        None
    }

    /// The points of the finer grid in a row.
    fn across(&self) -> usize {
        (self.wide - 1) * PARTS + 1
    }

    /// Whether the surface goes from a point to one beside it that stands
    /// `rise` higher.
    fn near(&self, i: usize, j: usize, rise: f32) -> bool {
        let straight = i.abs_diff(j) == 1 || i.abs_diff(j) == self.wide;
        let far = if straight {
            1.0
        } else {
            std::f32::consts::SQRT_2
        };
        rise.abs() < CLIFF * self.step * far
    }

    /// How much higher snow at rest stands than at neighbour `k`.
    fn stands(&self, k: usize) -> f32 {
        REPOSE * self.step * if k < 4 { 1.0 } else { std::f32::consts::SQRT_2 }
    }

    /// One pass of slides; `false` once next to nothing moves. From the top
    /// down, so what slides reaches where it rests in a pass or two; the rest
    /// evens the slopes.
    fn slide(&mut self) -> bool {
        let round = round(self.wide);
        let stands: [f32; 8] = std::array::from_fn(|k| self.stands(k));
        let (ground, snow, step) = (&self.ground, &mut self.snow, self.step);
        let mut moved = 0.0_f32;
        for &i in &self.order {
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
                over[k] = (top - beside - stands[k]).max(0.0);
                steep |= ground[i] - under > stands[k];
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
        moved >= FULL * 0.01
    }

    fn bind(&mut self) {
        let round = round(self.wide);
        // Grains bind: ridges between two slides round off into what they join.
        for _ in 0..6 {
            let was = self.snow.clone();
            let ground = &self.ground;
            for &i in &self.order {
                for d in &round[..4] {
                    let j = i.wrapping_add_signed(*d);
                    if was[i] > 0.0 && ground[j].is_finite() && was[j] > 0.0 {
                        let drop = ground[i] + was[i] - ground[j] - was[j];
                        // Each pair is met from both sides: one gives, the other takes.
                        self.snow[i] -= (0.12 * drop).clamp(-0.2 * was[j], 0.2 * was[i]);
                    }
                }
            }
        }
        self.round_off();
    }

    /// Its edge is as smooth as a grain is small, whatever steps the grid cuts
    /// the rim into.
    fn round_off(&mut self) {
        let round = round(self.wide);
        for _ in 0..2 {
            let was = self.snow.clone();
            for n in 0..self.order.len() {
                let i = self.order[n];
                let beside = |d: &isize| {
                    let j = i.wrapping_add_signed(*d);
                    let near = self.near(i, j, self.ground[i] - self.ground[j]);
                    was[if near { j } else { i }]
                };
                let around = round.iter().map(beside).sum::<f32>();
                self.snow[i] = 0.5 * was[i] + around / 16.0;
            }
        }
    }

    /// The surface of the snow that came to rest, at a point of the finer grid.
    fn lay(&self, i: usize) -> f32 {
        let across = self.across();
        let [(x, s), (z, t)] = [i % across, i / across].map(|c| {
            let cell = c / PARTS;
            (cell, (c - cell * PARTS) as f32 / PARTS as f32)
        });
        let mix = |of: &dyn Fn(usize) -> f32| {
            let row = |z: usize| {
                let at = z * self.wide + x;
                of(at) * (1.0 - s) + of(at + 1) * s
            };
            row(z) * (1.0 - t) + row(z + 1) * t
        };
        let snow = |i: usize| self.snow.get(i).copied().unwrap_or(0.0);
        // Snow that joins over all the cell has one surface, whatever it buries.
        let corner = z * self.wide + x;
        let round = [0, 1, self.wide, self.wide + 1].map(|d| corner + d);
        if round.iter().all(|&i| snow(i) > BARE) {
            let tops = round.map(|i| self.ground[i] + self.snow[i]);
            let most = tops.into_iter().fold(f32::NEG_INFINITY, f32::max);
            let least = tops.into_iter().fold(f32::INFINITY, f32::min);
            if most - least < CLIFF * self.step * std::f32::consts::SQRT_2 {
                return mix(&|i| self.ground[i] + self.snow[i]).max(self.fine[i]);
            }
        }
        self.fine[i] + mix(&snow)
    }

    /// Lets the snow lie on the sheet it makes of what it buries, its surface
    /// where it was.
    fn settle_on_bed(&mut self) {
        let across = self.across();
        for &i in &self.order {
            let at = (i / self.wide * across + i % self.wide) * PARTS;
            let raised = self.bed[at] - self.ground[i];
            if self.snow[i] > 0.0 && raised > 0.0 {
                self.ground[i] += raised;
                self.snow[i] = (self.snow[i] - raised).max(BARE);
            }
        }
        self.round_off();
    }

    /// How far it is too steep for snow at a point of the finer grid, over
    /// `reach` of its cells either way: the object's own surface, but where
    /// the snow has buried it.
    fn too_steep(&self, i: usize, reach: usize) -> f32 {
        let part = self.step / PARTS as f32;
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
            Vec2::new(slope(1), slope(self.across())).length()
        };
        if self.fine[i].is_finite() {
            steep(lean(&self.bed).min(lean(&self.laid)))
        } else {
            1.0
        }
    }

    /// How far inside the snow's edge the point `i` is at `height`: 1 well
    /// inside to -1 well past it.
    ///
    /// The snow rounds off towards the rim over the last cells before it and
    /// ends there, where half of what lies round a point is gone: too steep
    /// itself, or below something that is. The rim is looked for between the
    /// grid's points and the depth goes on below 0 past it, so the edge is an
    /// even line and not the cells the rim is cut into. What climbs steeply
    /// beside level ground is a wall, which neither holds snow nor lets it go;
    /// a step the snow below has filled to its top is no rim.
    fn held(&self, i: usize, height: f32) -> f32 {
        let across = self.across();
        let (mut held, mut whole) = (0.0, 0.0);
        let at = [i % self.wide, i / self.wide].map(|c| (c * PARTS) as isize);
        let level = 1.0 - self.too_steep(at[1] as usize * across + at[0] as usize, PARTS / 2);
        // (Half a cell apart, out to two and a half.)
        for dz in -5..=5_isize {
            let row = at[1] + dz * PARTS as isize / 2;
            let row = usize::try_from(row).map_or(self.fine.len(), |row| row * across);
            let [fine, laid, side] = [&self.bed, &self.laid, &self.side]
                .map(|of| of.get(row..row + across).unwrap_or(&[]));
            for dx in -5..=5_isize {
                let share = ((6 - dx.abs()) * (6 - dz.abs())) as f32;
                let x = (at[0] + dx * PARTS as isize / 2) as usize;
                let (under, laid, side) = match (fine.get(x), laid.get(x), side.get(x)) {
                    (Some(&under), Some(&laid), Some(&side)) => (under, laid, side),
                    _ => (f32::NEG_INFINITY, f32::NEG_INFINITY, 1.0),
                };
                let far = dx.abs().max(dz.abs()).max(1) as f32 * 0.5;
                let [falls, climbs] =
                    [height - laid, under - height].map(|h| h / (self.step * far));
                let on = (1.0 - side) * (1.0 - steep(falls)) * (1.0 - steep(climbs) * level);
                let wall = level * (climbs / REPOSE).clamp(0.0, 1.0);
                held += share * on;
                whole += share * (on + (1.0 - on) * (1.0 - wall));
            }
        }
        if whole <= 0.0 {
            return -1.0;
        }
        ((held / whole - RIM) / (1.0 - RIM)).clamp(-1.0, 1.0)
    }

    /// The highest the object stands within half a cell of the point `i`.
    fn crest(&self, i: usize) -> f32 {
        let (row, half) = (self.across(), (PARTS / 2) as isize);
        let [x, z] = [i % self.wide, i / self.wide].map(|c| (c * PARTS) as isize);
        let near = |c: isize| (c - half).max(0)..=c + half;
        let round = near(z).flat_map(|z| near(x).map(move |x| (x as usize, z as usize)));
        round
            .filter(|&(x, _)| x < row)
            .filter_map(|(x, z)| self.fine.get(z * row + x))
            .fold(f32::NEG_INFINITY, |top, &h| top.max(h))
    }

    /// Whether the object falls too steeply across the cell for any two
    /// beside each other down it to join.
    fn sheer(&self, i: usize) -> bool {
        let row = self.across();
        let (at, half) = ((i / self.wide * row + i % self.wide) * PARTS, PARTS / 2);
        let across = |by: usize| {
            let ends = (at.checked_sub(by), self.bed.get(at + by));
            let (Some(a), Some(b)) = (ends.0.map(|a| self.bed[a]), ends.1) else {
                return 0.0;
            };
            (a - b) / self.step
        };
        Vec2::new(across(half), across(half * row)).length() >= CLIFF * std::f32::consts::SQRT_2
    }

    /// Ends the snow at its edge, and makes its surface.
    fn close(&mut self) -> Bed {
        let round = round(self.wide);
        let mut snow = std::mem::take(&mut self.snow);
        let (order, inside) = (&self.order, &self.inside);
        for &i in order {
            // (What the slides left of a grain or two is none: the edge runs
            // between the points there too.)
            snow[i] -= BARE;
            if snow[i] > 0.0 {
                snow[i] *= inside[i].max(0.0) * (2.0 - inside[i].max(0.0));
            }
        }
        // It climbs from there no steeper than packed snow holds at an edge.
        let ground = &self.ground;
        for sweep in 0..4 {
            for n in 0..order.len() {
                let i = order[if sweep % 2 == 0 {
                    n
                } else {
                    order.len() - 1 - n
                }];
                for (k, d) in round.iter().enumerate() {
                    let j = i.wrapping_add_signed(*d);
                    if snow[i] > 0.0 && self.near(i, j, ground[i] - ground[j]) {
                        let climb = self.stands(k) * EDGE;
                        let most = ground[j] + snow[j].max(0.0) + climb - ground[i];
                        snow[i] = snow[i].min(most.max(0.0));
                    }
                }
            }
        }
        let mut raised = ground.clone();
        let ridges = ridges(&self.fine, &raised, self.step, self.wide, self.deep);
        for &i in order {
            raised[i] += ridges[i] * (snow[i] / (0.1 * FULL)).clamp(0.0, 1.0);
        }
        // Where it runs out its depth is over the object itself: over the sheet it
        // was 0 while its surface still stood a centimetre clear of the lip
        // there, and the eye saw in under it.
        let ends = |i: usize, d: &isize| snow[i.wrapping_add_signed(*d)] <= 0.0;
        let mut clear = vec![0.0; ground.len()];
        for &i in order {
            if snow[i] <= 0.0 || round.iter().any(|d| ends(i, d)) {
                clear[i] = (raised[i] - self.crest(i)).max(0.0);
            }
        }
        for &i in order {
            if snow[i] > 0.0 {
                snow[i] += clear[i];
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
        for &i in order {
            if inside[i] <= 0.0 {
                let beside = round.map(|d| i.wrapping_add_signed(d));
                snow[i] = falls(&was, inside[i], &beside);
            }
        }
        let sheer: Vec<bool> = (0..ground.len()).map(|i| self.sheer(i)).collect();
        let near = |i: usize, j: usize, rise: f32| self.near(i, j, rise);
        let past = |j: usize, height: f32, feet: &[usize]| falls(&snow, self.held(j, height), feet);
        surface(
            &self.bare, &raised, &snow, &clear, self.step, self.wide, &sheer, near, past,
        )
    }
}

/// A line of the finer grid, each point the height of the ground and of the
/// snow on it: the ground as the sheet the snow lies on. What one sheet of snow
/// buries, a lip, a step or a crack, it lies on as on a drift against it: evened
/// out over a cell either way, nowhere under the ground, and a slope as it was.
/// On the ground itself the grid's points were on a narrow lip here and beside
/// it there, and the snow between came up in teeth and sank under the lip.
/// Adds to `cost` what that took.
fn sheet(line: &[(f32, f32)], cost: &mut usize) -> Vec<f32> {
    let (long, reach) = (line.len(), PARTS);
    let ground = |i: usize| line[i].0;
    // How far each point is from a bend: beyond where one is felt the sheet
    // is the ground.
    let mut far = vec![usize::MAX; long];
    for i in 1..long.saturating_sub(1) {
        if (ground(i - 1) - ground(i) + (ground(i + 1) - ground(i))).abs() > BEND {
            let from = i.saturating_sub(4 * reach);
            for (j, far) in (from..=i + 4 * reach).zip(&mut far[from..]) {
                *far = j.abs_diff(i).min(*far);
            }
        }
    }
    // How far the snow buries each point and those up to `reach` on from each
    // other.
    let mut buries = vec![[0.0_f32; PARTS]; long];
    for i in (0..long).filter(|&i| far[i] <= 4 * reach && ground(i).is_finite()) {
        for (&(other, over), buries) in line[i + 1..].iter().zip(&mut buries[i]) {
            let under = |top: f32, h: f32| ((top - h + NEARLY) * (10.0 / FULL)).clamp(0.0, 1.0);
            if other.is_finite() {
                *buries = under(line[i].1, other) * under(over, ground(i));
            }
        }
    }
    *cost += far.iter().filter(|&&far| far <= 4 * reach).count() * BURY;
    let shared = |i: usize, j: usize| buries[i.min(j)][i.abs_diff(j) - 1];
    // (Both sides alike, so that a slope stays one.)
    let even: Vec<f32> = (0..long)
        .map(|i| {
            let (mut sum, mut whole) = (ground(i), 1.0);
            if far[i] <= reach {
                for d in 1..=reach.min(i).min(long - 1 - i) {
                    let share = shared(i, i - d) * shared(i, i + d);
                    if share > 0.0 {
                        sum += share * (ground(i - d) + ground(i + d));
                        whole += 2.0 * share;
                    }
                }
            }
            sum / whole
        })
        .collect();
    let beside = |i: usize| {
        let round = i.saturating_sub(reach)..long.min(i + reach + 1);
        let share = move |j| if i == j { 1.0 } else { shared(i, j) };
        round.map(move |j| (j, share(j))).filter(|b| b.1 > 0.0)
    };
    let over: Vec<f32> = (0..long)
        .map(|i| {
            if far[i] > 2 * reach || !ground(i).is_finite() {
                return 0.0;
            }
            let stands = beside(i).map(|(j, share)| share * (ground(j) - even[j]));
            stands.fold(0.0, f32::max)
        })
        .collect();
    (0..long)
        .map(|i| {
            if far[i] > 3 * reach || !ground(i).is_finite() {
                return ground(i);
            }
            let (mut sum, mut whole, mut most) = (0.0, 0.0, ground(i));
            for (j, share) in beside(i) {
                sum += share * over[j];
                whole += share;
                most = most.max(ground(i) + share * (ground(j) - ground(i)));
            }
            // (At a rim, where only one side is there to even out, it would
            // stand over what it buries.)
            (even[i] + sum / whole).clamp(ground(i), most)
        })
        .collect()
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

/// Raises the points of a grid that lie under a face to it, and says how
/// many it looked at.
fn cover(ground: &mut [f32], face: &[Vec3; 3], low: Vec3, step: f32, wide: usize) -> usize {
    let [a, b, c] = face.map(|p| p - low);
    let [u, v] = [(b - a).xz(), (c - a).xz()];
    let det = u.perp_dot(v);
    if det.abs() < 1e-10 {
        return 0;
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
    let looked = (to + 1).saturating_sub(from);
    (looked.x * looked.y) as usize
}

/// The snow's surface over the cells it lies in and the bare ones round
/// them, where it thins to nothing. It runs on a cell further than what it lies
/// on: past a rim, so that its depth passes 0 at the rim itself (`past`: the
/// depth at a cell, for the height the snow's ground would have there and the
/// cells it comes from), and level into a wall, which hides its end. Stopped
/// at the last cell before either, it ended in a row of teeth.
#[allow(clippy::too_many_arguments)]
fn surface(
    bare: &[f32],
    ground: &[f32],
    snow: &[f32],
    clear: &[f32],
    step: f32,
    wide: usize,
    sheer: &[bool],
    near: impl Fn(usize, usize, f32) -> bool,
    past: impl Fn(usize, f32, &[usize]) -> f32,
) -> Bed {
    let top = |i: usize| ground[i] + (snow[i] - clear[i]).max(0.0);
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
            let at = Vec3::new(x * step, ground[i] - clear[i], z * step);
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
                // On past a rim it falls or climbs as it came there; onto a
                // lip it only stepped up.
                let back = |n: usize| {
                    let on = |f: usize, j: usize| ((n + 1) * f).wrapping_sub(n * j);
                    cell(on(f % wide, x), on(f / wide, z))
                };
                let before = back(1).filter(|&b| !wall && joined(b, f));
                let came = before.map_or(0.0, |b| {
                    let past = back(2).map_or(0.0, |a| bare[b] - bare[a]);
                    (bare[f] - bare[b]).min(past.max(0.0))
                });
                ground[f] + came
            });
            let height = height.sum::<f32>() / count;
            let depth = if wall {
                feet.iter().map(|&f| snow[f]).sum::<f32>() / count
            } else {
                past(j, height, &feet)
            };
            let clear = feet.iter().map(|&f| clear[f]).sum::<f32>() / count;
            let at = Vec3::new(x as f32 * step, height - clear, z as f32 * step);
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
    use glam::Mat3;

    fn settle(faces: &[[Vec3; 3]]) -> Option<(Bed, Vec3)> {
        let mut work = usize::MAX;
        Settling::new(faces.to_vec(), &mut work)?.go_on(&mut work)
    }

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
    fn a_step_the_snow_has_filled_stays_under_it() {
        // Two levels, the upper on the left, turned against the grid.
        let turn = Mat3::from_rotation_y(0.3);
        let p = |x: f32, y: f32, z: f32| turn * Vec3::new(x, y, z);
        let flat = |from: f32, to: f32, y: f32| {
            [
                [p(from, y, 0.), p(from, y, 1.), p(to, y, 1.)],
                [p(from, y, 0.), p(to, y, 1.), p(to, y, 0.)],
            ]
        };
        let (bed, low) = settle(&[flat(0., 0.6, 0.07), flat(0.6, 1.2, 0.)].concat()).unwrap();
        for n in 0..200 {
            let at = p(0.599, 0.0, 0.2 + 0.003 * n as f32) - low;
            // The highest of the snow's surface there, when it is all laid and
            // when a fifth of it is.
            for laid in [1.0, 0.2] {
                let faces = bed.indices.as_chunks::<3>().0.iter();
                let tops = faces.filter_map(|face| {
                    let [a, b, c] = face.map(|i| {
                        let (at, _, depth) = bed.points[i as usize];
                        at + Vec3::Y * laid * depth.max(0.0)
                    });
                    let [u, v, q] = [b - a, c - a, at - a].map(|p| p.xz());
                    let s = q.perp_dot(v) / u.perp_dot(v);
                    let t = u.perp_dot(q) / u.perp_dot(v);
                    let inside = s >= -1e-3 && t >= -1e-3 && s + t <= 1.001;
                    inside.then_some(a.y + s * (b.y - a.y) + t * (c.y - a.y))
                });
                let top = tops.fold(f32::NEG_INFINITY, f32::max) + low.y;
                assert!(top > 0.07, "{at}: {top} at {laid}");
            }
        }
    }

    #[test]
    fn a_narrow_lip_lies_under_its_snow() {
        // A tray of thin boards, their tops 20 mm wide (a cell is 16 mm) and
        // some way over its floor, turned against the grid.
        for (lip, angle) in [(0.03, 0.4), (0.06, 0.4), (0.03, 0.15)] {
            let turn = Mat3::from_rotation_y(angle);
            let p = |x: f32, y: f32, z: f32| turn * Vec3::new(x, y, z);
            let flat = |x: [f32; 2], z: [f32; 2], y: f32| {
                let c = [(0, 0), (0, 1), (1, 1), (1, 0)].map(|(i, j)| p(x[i], y, z[j]));
                [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
            };
            let faces = [
                flat([0.0, 0.8], [0.0, 0.5], 0.0),
                flat([0.0, 0.8], [0.0, 0.02], lip),
                flat([0.0, 0.8], [0.48, 0.5], lip),
                flat([0.0, 0.02], [0.0, 0.5], lip),
                flat([0.78, 0.8], [0.0, 0.5], lip),
            ];
            let (bed, low) = settle(&faces.concat()).unwrap();
            // It ends on the lip, not in the air over it.
            for face in bed.indices.as_chunks::<3>().0 {
                for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                    let [a, b] = [i, j].map(|k| bed.points[face[k] as usize]);
                    if (a.2 > 0.0) != (b.2 > 0.0) {
                        let end = a.0.y + (b.0.y - a.0.y) * a.2 / (a.2 - b.2) + low.y;
                        assert!(end < lip + 0.001, "{lip}, {angle}: ends at {end}");
                    }
                }
            }
            for n in 0..200 {
                for z in [0.01, 0.018, 0.482, 0.49] {
                    let at = p(0.1 + 0.003 * n as f32, 0.0, z) - low;
                    let faces = bed.indices.as_chunks::<3>().0.iter();
                    let tops = faces.filter_map(|face| {
                        let [a, b, c] = face.map(|i| bed.points[i as usize]);
                        let [u, v, q] = [b.0 - a.0, c.0 - a.0, at - a.0].map(|p| p.xz());
                        let s = q.perp_dot(v) / u.perp_dot(v);
                        let t = u.perp_dot(q) / u.perp_dot(v);
                        let of = |a: f32, b: f32, c: f32| a + s * (b - a) + t * (c - a);
                        let inside = s >= -1e-3 && t >= -1e-3 && s + t <= 1.001;
                        let depth = of(a.2, b.2, c.2);
                        (inside && depth > 0.0).then(|| of(a.0.y, b.0.y, c.0.y) + depth)
                    });
                    let top = tops.fold(f32::NEG_INFINITY, f32::max) + low.y;
                    assert!(top > lip, "{lip}, {angle}: {top} at {at}");
                }
            }
        }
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
        let deep = at(0.4).0.y + at(0.4).2;
        assert!(deep > 1.05 * FULL, "{deep}");
        for (_, n, depth) in &bed.points {
            assert!(depth.abs() < 1.0);
            assert!(*depth < 0.02 || n.xz().length() / n.y < 2.0 * REPOSE);
        }
    }
}
