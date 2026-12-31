//! Hydraulic adjustment of the authored discharge. Each continuous reach
//! has its own bed and end stages: never put the lip and the pool in one
//! column. Physics advances the grid; drawing reads a tick snapshot.

use super::mesh::{ACROSS, Mesh};
use super::shallow::{Bed, Cell, Face, Grid, Transfer};
use super::{River, RiverPoint, bank_profile};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

/// The least column with a surface of its own (m). A thinner one only wets
/// the ground it drains from.
const FILM: f32 = 1e-3;

/// How much of a surface of its own a column of `depth` has. It comes and goes
/// over a few films: all at once, a bank that drained would jump to what
/// stands beside it.
fn surfaced(depth: f32) -> f32 {
    ((depth - FILM) / (3.0 * FILM)).clamp(0.0, 1.0)
}

/// A bed's drag at the least, a smooth channel's under a metre of water, and
/// at the most, a boulder cascade's (Manning's 0.018 and 0.32 s/m^⅓).
const DRAG: [f32; 2] = [0.003, 1.0];

/// A change where a reach ends too small to wake it (m and m²/s).
const STAGE: f32 = 1e-4;

/// The stretches either side that a stretch's drag is found together with.
const SHARED: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Channel {
    pub segments: Range<usize>,
    mesh: Arc<Mesh>,
    pub(super) grid: Grid,
    initial_depth: Arc<[f32]>,
    terrain: bool,
    inlet: Vec<(usize, f32)>,
    outlet: Vec<(usize, f32)>,
    pub(super) flight_time: f32,
    pub(super) airborne: Vec<(f32, Transfer)>,
    pub(super) discharge: Option<f32>,
    /// What a tick that moved nothing took and gave: so does the next.
    pub(super) still: Option<(f32, Transfer)>,
}

/// A cell that reads at a point, how it weighs in and how that changes there.
pub(super) type Share = (usize, f32, Vec2);

/// One cell as the water over it is read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reading {
    bed: f32,
    depth: f32,
    velocity: Vec2,
    /// The surface over the reach's datum on terrain, elsewhere over the
    /// course's own, and how much of one it is: 0 on ground with no water
    /// near.
    rise: (f32, f32),
    /// How far a surface beside it goes down to its bed where it has none of
    /// its own. Not at a wall: no water gets into one, however high it stands
    /// beside it, so a dry one has not drained.
    ground: f32,
}

pub(super) fn solve(river: &River, bed: Option<&dyn Fn(Vec3) -> f32>) -> Vec<Channel> {
    let mut start = 0;
    let mut channels = Vec::new();
    for end in river
        .falls()
        .iter()
        .map(|f| f.point)
        .chain([river.points.len() - 1])
    {
        if end > start
            && let Some(channel) = Channel::new(river, start..end, bed)
        {
            channels.push(channel);
        }
        start = end + 1;
    }
    // A pair of fixed stages would create water at the foot independently
    // of the lip. Replace both together, only across a resolved fall.
    for i in 1..channels.len() {
        let (before, after) = channels.split_at_mut(i);
        let upper = &mut before[i - 1];
        let lower = &mut after[0];
        if upper.segments.end + 1 != lower.segments.start
            || lower.inlet.is_empty()
            || upper.outlet.is_empty()
        {
            continue;
        }
        let lip = upper.segments.end;
        let strips = upper
            .outlet
            .iter()
            .map(|&(j, _)| river.widths[lip] / upper.mesh.size(j))
            .fold(1.0, f32::max)
            .round() as usize;
        upper.grid.escaped.resize(strips, 0.0);
        upper
            .grid
            .set_outfalls(upper.outlet.iter().map(|&(j, across)| {
                let strip = (0.5 * (across + 1.0) * strips as f32) as usize;
                (j, strip.min(strips - 1))
            }));
        // It goes over the lip as high as the course has the bed there. Ground
        // sampled too coarsely for the edge of a cliff starts down it before
        // the lip, and the whole pool would run out through the notch.
        let datum = river.points[upper.segments.start].y;
        for &(j, across) in &upper.outlet {
            let bed = river.points[lip].y - river.depths[lip] * bank_profile(across);
            let cell = &mut upper.grid.cells[j];
            let level = cell.bed + cell.depth;
            cell.bed = cell.bed.max(bed - datum);
            cell.depth = (level - cell.bed).max(0.0);
        }
        lower.grid.set_fluid(lower.inlet.iter().map(|&(j, _)| j));
        lower.initial_depth = gather(&mut lower.grid, &lower.mesh, &lower.initial_depth);
        upper.flight_time = (2.0 * (river.points[lip].y - river.points[lip + 1].y) / 9.81).sqrt();
    }
    channels
}

/// Gather the cells too small to be solved ([`Grid::gather`]), and the depth
/// each began with as their water is.
fn gather(grid: &mut Grid, mesh: &Mesh, depth: &[f32]) -> Arc<[f32]> {
    let areas: Vec<f32> = (0..mesh.len()).map(|i| grid.area(i)).collect();
    grid.gather(|i| mesh.size(i) * mesh.size(i));
    let mut sums = vec![[0.0f32; 2]; mesh.len()];
    for (i, (depth, area)) in depth.iter().zip(&areas).enumerate() {
        let sum = &mut sums[grid.owner(i)];
        sum[0] += depth * area;
        sum[1] += area;
    }
    (0..mesh.len())
        .map(|i| {
            let [volume, area] = sums[grid.owner(i)];
            if area > 0.0 { volume / area } else { depth[i] }
        })
        .collect()
}

/// For each of `count` cells one that stands for all the water it is joined to
/// through `faces`.
fn bodies(count: usize, faces: &[Face]) -> Vec<usize> {
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut of: Vec<usize> = (0..count).collect();
    for face in faces {
        let [a, b] = [face.low, face.high].map(|i| root(&mut of, i as usize));
        of[a.max(b)] = a.min(b);
    }
    (0..count).map(|i| root(&mut of, i)).collect()
}

/// Whether `flow` gets from the cells of `from` to those of `to` (m³/s), each
/// of `faces` between two of them letting through no more than it says.
fn carries(
    count: usize,
    faces: &[(usize, usize, f32)],
    from: &[usize],
    to: &[bool],
    flow: f32,
) -> bool {
    let mut beside = vec![Vec::new(); count];
    // What each edge has left to give, there and back.
    let mut left = Vec::with_capacity(2 * faces.len());
    for &(low, high, most) in faces {
        for (i, j) in [(low, high), (high, low)] {
            beside[i].push((j, left.len()));
            left.push(most);
        }
    }
    let mut carried = 0.0;
    while carried < flow {
        let mut came = vec![None; count];
        let mut next: VecDeque<usize> = from.iter().copied().collect();
        let mut start = vec![false; count];
        for &i in from {
            start[i] = true;
        }
        let end = loop {
            let Some(i) = next.pop_front() else {
                return false;
            };
            if to[i] {
                break i;
            }
            for &(j, edge) in &beside[i] {
                if left[edge] > 0.0 && came[j].is_none() && !start[j] {
                    came[j] = Some((i, edge));
                    next.push_back(j);
                }
            }
        };
        let way = || std::iter::successors(came[end], |&(i, _)| came[i]);
        let share = way().fold(f32::INFINITY, |least, (_, edge)| least.min(left[edge]));
        if share == f32::INFINITY {
            return true;
        }
        let way: Vec<usize> = way().map(|(_, edge)| edge).collect();
        for edge in way {
            left[edge] -= share;
            left[edge ^ 1] += share;
        }
        carried += share;
    }
    true
}

impl Channel {
    pub(super) fn same_bed(&self, other: &Self) -> bool {
        self.segments == other.segments
            && self.terrain == other.terrain
            && (Arc::ptr_eq(&self.initial_depth, &other.initial_depth)
                || self.initial_depth == other.initial_depth)
    }

    /// The water between banks that go up from its course's level. Where what
    /// they leave open is too narrow for what the river carries, that goes
    /// over the rock it can: ground no higher over the course's level than the
    /// head it takes there.
    fn new(
        river: &River,
        segments: Range<usize>,
        bed: Option<&dyn Fn(Vec3) -> f32>,
    ) -> Option<Self> {
        let head = (segments.start..=segments.end)
            .filter_map(|i| river.head(i))
            .fold(0.0, |most, (head, _)| head.max(most));
        match Self::laid(river, segments.clone(), bed, head, 0.0)? {
            (channel, true) => Some(channel),
            _ => Some(Self::laid(river, segments, bed, head, head)?.0),
        }
    }

    /// The reach with ground up to `over` its course's level (m) as its bed,
    /// and whether what the river carries gets through it standing no more
    /// than `head` higher. What does not is held at its level.
    fn laid(
        river: &River,
        segments: Range<usize>,
        bed: Option<&dyn Fn(Vec3) -> f32>,
        head: f32,
        over: f32,
    ) -> Option<(Self, bool)> {
        let (a, b) = (segments.start, segments.end);
        let points = &river.points[a..=b];
        let direction = (points[1] - points[0]).xz().normalize();
        // A uniform straight channel already has its prescribed solution.
        if a == 0
            && b + 1 == river.points.len()
            && bed.is_none()
            && segments.clone().all(|i| {
                let tangent = (river.points[i + 1] - river.points[i]).xz().normalize();
                tangent.dot(direction) > 1.0 - 1e-6
                    && river.widths[i + 1] == river.widths[a]
                    && river.depths[i + 1] == river.depths[a]
                    && river.speeds[i + 1] == river.speeds[a]
                    && river.points[i + 1].y == river.points[a].y
            })
        {
            return None;
        }
        let width = river.widths[a..=b]
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min);
        // The bed's height and the water's depth over it, None beyond the
        // channel's edge.
        let column = |p: Vec2| {
            let (i, water) = river.project(p, segments.clone())?;
            let ground = bed.map(|height| {
                let at = |level: f32| height(Vec3::new(p.x, level, p.y));
                let ground = at(water.level);
                // Rock the water stands under says no more than that it does.
                if over > 0.0 && ground >= water.level {
                    at(water.level + over)
                } else {
                    ground
                }
            });
            let depth = ground.map_or(water.depth, |ground| (water.level - ground).max(0.0));
            Some((i, water, ground, depth))
        };
        let mesh = Mesh::new(river, segments.clone(), &|p| {
            let (i, water, ground, depth) = column(p)?;
            Some(ground.unwrap_or(water.level - depth) / river.depths[i].max(FILM))
        });
        // Where the course's water lies, and the bed under it from the datum.
        let open = |p: Vec2| {
            let (_, water, ground, depth) = column(p + river.grid_origin)?;
            if depth > 0.0 {
                return Some(water.level - depth - points[0].y);
            }
            let ground = ground.filter(|ground| *ground < water.level + over)?;
            Some(ground - points[0].y)
        };
        let ends = river.widths[a].max(river.widths[b]) / ACROSS;
        let resolved = river.along[b] - river.along[a] > 3.0 * f64::from(ends);
        let mut cells = Vec::with_capacity(mesh.len());
        let mut beds = Vec::with_capacity(mesh.len());
        let mut initial_depth = Vec::with_capacity(mesh.len());
        let mut inlet = Vec::new();
        let mut outlet = Vec::new();
        let mut walls = Vec::new();
        let mut held = vec![false; mesh.len()];
        let mut ends_in = vec![false; mesh.len()];
        let mut levels = Vec::with_capacity(mesh.len());
        let mut within = Vec::new();
        let mut back = Vec::new();
        let mut speed = 0.0_f32;
        // Where the water it carries is known, a river begins with that much,
        // not with a pool that never empties.
        let known = river.flows[a..=b].iter().all(Option::is_some);
        let source = a == 0 && known;
        let parts: Vec<_> = (0..mesh.len()).map(|i| mesh.part(i, &open)).collect();
        for (i, held) in held.iter_mut().enumerate() {
            let size = mesh.size(i);
            let part = parts[i];
            let at = part.map_or_else(
                || mesh.within(i, &|p| column(p + river.grid_origin).is_some()),
                |p| p.at,
            );
            let (at, water, ground, _) =
                column(at + river.grid_origin).expect("a cell lies in the channel");
            let level = water.level - points[0].y;
            let depth = part.map_or(0.0, |part| (level - part.bed).max(0.0));
            initial_depth.push(depth);
            beds.push(Bed {
                area: part.map_or(0.0, |p| p.area),
                middle: part.map_or(mesh.centre(i), |p| p.middle),
                span: part.map_or(Vec2::ZERO, |p| p.span),
                drag: 0.0,
                gain: 0.0,
            });
            within.push(at);
            back.push((river.along[b] - water.along) as f32);
            levels.push(level);
            if depth == 0.0 && part.is_none_or(|part| part.bed >= level + over) {
                walls.push(i);
                cells.push(Cell {
                    bed: ground.map_or(level, |ground| ground - points[0].y),
                    ..Cell::default()
                });
                continue;
            }
            cells.push(Cell {
                bed: match part {
                    Some(part) if depth == 0.0 => part.bed,
                    _ => level - depth,
                },
                depth,
                // What the course carries, however deep the bed lies under it.
                momentum: water.velocity * depth.min(water.depth),
            });
            if !source && water.along - river.along[a] < f64::from(size) {
                *held = true;
                if resolved {
                    inlet.push((i, depth));
                }
            } else if river.along[b] - water.along < f64::from(size) {
                *held = true;
                ends_in[i] = true;
                if resolved {
                    outlet.push((i, water.across));
                }
            }
            speed = speed.max(water.velocity.length() + (9.81 * depth).sqrt());
        }
        // It begins no deeper than the bed downstream holds it up: ground cut
        // far under a chute would else start full to the chute's own level and
        // pour out of it.
        let bin = |back: f32| (back / ends) as usize;
        let mut held_up = vec![f32::INFINITY; bin((river.along[b] - river.along[a]) as f32) + 1];
        for (i, cell) in cells.iter().enumerate().filter(|(_, c)| c.depth > 0.0) {
            let lowest = &mut held_up[bin(back[i])];
            *lowest = lowest.min(cell.bed);
        }
        let mut top = points[b - a].y - points[0].y;
        if b + 1 < river.points.len() {
            top -= river.depths[b];
        }
        for bed in &mut held_up {
            if bed.is_finite() {
                top = top.max(*bed);
            }
            *bed = top;
        }
        // A chute runs shallower than its channel is deep, by how much less it
        // carries than would fill it, a parabola's two thirds of width by
        // depth: as that to the power 3/5 (Manning's for a wide channel).
        let runs_at = |i: usize| {
            let full = river.widths[i] * river.depths[i] * river.speeds[i] * (2.0 / 3.0);
            let filled = river.flows[i].map_or(1.0, |flow| flow / full);
            river.depths[i]
                * if filled < 1.0 {
                    og_core::math::pow(filled, 0.6)
                } else {
                    1.0
                }
        };
        for (i, cell) in cells.iter_mut().enumerate() {
            let most = (held_up[bin(back[i])] + runs_at(within[i]) - cell.bed).max(0.0);
            if cell.depth > most {
                cell.momentum *= most / cell.depth;
                cell.depth = most;
            }
        }
        // Stretches about as long as the river is wide, each with cells.
        let mut stretch = Vec::with_capacity(b - a);
        let mut from = 0.0;
        let mut count = 0;
        for i in a..b {
            if river.along[i] - from > f64::from(river.widths[i]) || i == a {
                from = river.along[i];
                count += 1;
            }
            stretch.push(count - 1);
        }
        let tangent = |i: usize| (river.points[i + 1] - river.points[i]).xz().normalize();
        let area = |i: usize| beds[i].area;
        // Where the water it carries is known, it is that water at the
        // course's level, however fast it has to run.
        if known {
            let flow = |i: usize| river.flows[i].unwrap_or(0.0);
            let mut carried = vec![[0.0f32; 2]; count];
            for i in a..b {
                let length = (river.along[i + 1] - river.along[i]) as f32;
                carried[stretch[i - a]][0] += 0.5 * (flow(i) + flow(i + 1)) * length;
            }
            for (i, cell) in cells.iter().enumerate() {
                let at = within[i];
                carried[stretch[at - a]][1] += cell.momentum.dot(tangent(at)) * area(i);
            }
            for (i, cell) in cells.iter_mut().enumerate() {
                let [asked, laid] = carried[stretch[within[i] - a]];
                if laid > 0.0 {
                    cell.momentum *= (asked / laid).clamp(0.0, 4.0);
                }
            }
        }
        // What it gains along each stretch rises through the water there, or
        // in the next that has any.
        let mut rises = vec![[0.0f32; 2]; count];
        let gained = |i: usize| match (river.flows[i], river.flows[i + 1]) {
            (Some(p), Some(q)) => (q - p).max(0.0),
            _ => 0.0,
        };
        for i in a..b {
            rises[stretch[i - a]][0] += gained(i);
        }
        if a > 0 {
            rises[0][0] += gained(a - 1);
        } else if source {
            rises[0][0] += river.flows[a].unwrap_or(0.0);
        }
        // Neither that nor what falls in goes to water the ground cuts off from
        // the reach's end: with no way out it would rise for ever.
        let faces = mesh.faces(&parts, &open);
        let body = bodies(cells.len(), &faces);
        let mut leads = vec![false; cells.len()];
        for i in (0..cells.len()).filter(|&i| ends_in[i]) {
            leads[body[i]] = true;
        }
        inlet.retain(|&(i, _)| leads[body[i]]);
        // The most that gets over an edge of a metre by a head `h` is what
        // falls free over it, √g (2h/3)^1.5 (Chow 1959, §3-3).
        let fits = if !(known && resolved) {
            !resolved || !inlet.is_empty()
        } else {
            let gives: Vec<_> = (faces.iter())
                .map(|face| {
                    let (i, j) = (face.low as usize, face.high as usize);
                    let stands = levels[i].max(levels[j]) + over + head;
                    let h = (stands - face.bed.unwrap_or(stands)).max(0.0) * (2.0 / 3.0);
                    (i, j, face.length * h * (9.81 * h).sqrt())
                })
                .collect();
            let from: Vec<usize> = if source {
                let springs = |i: usize| cells[i].depth > 0.0 && !held[i] && leads[body[i]];
                let near = |i: usize| stretch[within[i] - a];
                let first = (0..cells.len()).filter(|&i| springs(i)).map(near).min();
                (0..cells.len())
                    .filter(|&i| springs(i) && Some(near(i)) == first)
                    .collect()
            } else {
                inlet.iter().map(|&(i, _)| i).collect()
            };
            let flow = river.flows[a..=b]
                .iter()
                .flatten()
                .copied()
                .fold(0.0, f32::max);
            carries(cells.len(), &gives, &from, &ends_in, flow)
        };
        if !fits {
            leads.fill(false);
            inlet.clear();
            if b + 1 < river.points.len() {
                outlet.clear();
            }
        }
        let mut areas = vec![0.0f32; cells.len()];
        for (i, &body) in body.iter().enumerate().filter(|(_, body)| leads[**body]) {
            areas[body] += area(i);
        }
        let mut widest = vec![0.0f32; count];
        for (i, &body) in body.iter().enumerate() {
            let widest = &mut widest[stretch[within[i] - a]];
            *widest = widest.max(areas[body]);
        }
        let runs = |i: usize| {
            cells[i].depth > 0.0
                && !held[i]
                && leads[body[i]]
                && areas[body[i]] == widest[stretch[within[i] - a]]
        };
        for i in (0..cells.len()).filter(|&i| runs(i)) {
            rises[stretch[within[i] - a]][1] += area(i);
        }
        let mut owed = 0.0;
        for [rise, area] in &mut rises {
            owed += *rise;
            *rise = if *area > 0.0 {
                std::mem::take(&mut owed) / *area
            } else {
                0.0
            };
        }
        let gains: Vec<f32> = (0..cells.len())
            .map(|i| {
                if runs(i) {
                    rises[stretch[within[i] - a]][0]
                } else {
                    0.0
                }
            })
            .collect();
        for (bed, gain) in beds.iter_mut().zip(gains) {
            bed.gain = gain;
        }
        let mut grid = Grid::new(beds, faces);
        grid.cells = cells;
        grid.set_walls(walls);
        grid.set_reservoirs((0..held.len()).filter(|&i| held[i]));
        let initial_depth = gather(&mut grid, &mesh, &initial_depth);
        // The bed that keeps that water at the course's level: it takes what
        // the course's fall gives, segment by segment, and what is left once
        // the rocks, the banks and the cells have had theirs. That is found
        // over a few stretches together: what one end of a stretch takes too
        // much of the next has too little of, most where the cells change size.
        let mut falls = vec![[0.0f32; 2]; b - a];
        let mut left = vec![[0.0f32; 2]; count];
        for (i, pull) in grid.pull(9.81).into_iter().enumerate() {
            if grid.accepts_impulse(i) {
                let at = within[i];
                let along = tangent(at);
                let cell = grid.cells[i];
                let u = cell.velocity();
                let run = (river.points[at + 1] - river.points[at]).xz().length();
                let slope = (river.points[at].y - river.points[at + 1].y) / run;
                let fall = 9.81 * slope * cell.depth * grid.area(i);
                let square = u.length() * u.dot(along) * grid.area(i);
                falls[at - a][0] += fall;
                falls[at - a][1] += square;
                left[stretch[at - a]][0] += pull.dot(along) - fall;
                left[stretch[at - a]][1] += square;
            }
        }
        let share = |[pull, square]: [f32; 2]| if square > 0.0 { pull / square } else { 0.0 };
        let left: Vec<f32> = (0..count)
            .map(|k| {
                let near = k.saturating_sub(SHARED)..(k + SHARED + 1).min(count);
                share(near.fold([0.0; 2], |sum, j| {
                    let weight = (SHARED + 1 - k.abs_diff(j)) as f32;
                    [0, 1].map(|n| sum[n] + weight * left[j][n])
                }))
            })
            .collect();
        grid.set_drag(|i| {
            let at = within[i] - a;
            (share(falls[at]) + left[stretch[at]]).clamp(DRAG[0], DRAG[1])
        });
        // Advance two transverse characteristic crossings. This is an
        // initial condition, not a claim of steady-state convergence.
        if speed > 0.0 {
            for _ in 0..4 {
                grid.step(0.5 * width / speed, 9.81);
            }
        }
        let receiving_volume: f32 = inlet.iter().map(|&(i, depth)| depth * grid.area(i)).sum();
        for (i, weight) in &mut inlet {
            *weight *= grid.area(*i) / receiving_volume;
        }
        let channel = Self {
            segments,
            mesh: Arc::new(mesh),
            grid,
            initial_depth,
            terrain: bed.is_some(),
            inlet,
            outlet,
            flight_time: 0.0,
            airborne: Vec::new(),
            discharge: None,
            still: None,
        };
        Some((channel, fits))
    }

    pub(super) fn advance(&mut self, dt: f32, incoming: Transfer, landed: &mut Transfer) {
        if incoming.volume > 0.0 {
            for &(i, weight) in &self.inlet {
                let i = self.grid.owner(i);
                let area = self.grid.area(i);
                self.grid.give(i, incoming.volume * weight / area);
                self.grid.cells[i].momentum += incoming.momentum * weight / area;
            }
        }
        let out = match self.still {
            Some((same, out)) if same == dt && incoming.volume == 0.0 => out,
            _ => {
                let (out, moved) = self.grid.step(dt, 9.81);
                self.still = (!moved && incoming.volume == 0.0).then_some((dt, out));
                out
            }
        };
        if self.flight_time == 0.0 {
            return;
        }
        self.discharge = Some(out.volume / dt);
        // One parcel represents a tick's flux at its midpoint. Its horizontal
        // momentum is unchanged in free flight. Only the GPU resolves spray.
        if out.volume > 0.0 {
            let left = self.flight_time + 0.5 * dt - dt;
            if left > 0.0 {
                self.airborne.push((left, out));
            } else {
                landed.volume += out.volume;
                landed.momentum += out.momentum;
            }
        }
    }

    pub(super) fn land(&mut self, dt: f32) -> Transfer {
        let mut landed = Transfer::default();
        self.airborne.retain_mut(|(time, parcel)| {
            *time -= dt;
            if *time > 0.0 {
                return true;
            }
            landed.volume += parcel.volume;
            landed.momentum += parcel.momentum;
            false
        });
        landed
    }

    /// Hold the water at its end at `level` over the reach's datum, running as
    /// what comes to it does.
    pub(super) fn end_at(&mut self, level: f32) {
        for &(i, _) in &self.outlet {
            let (mut velocity, mut wet) = (Vec2::ZERO, 0.0);
            for j in self.mesh.beside(i, 4) {
                let j = self.grid.owner(j);
                if self.grid.accepts_impulse(j) {
                    velocity += self.grid.cells[j].velocity();
                    wet += 1.0;
                }
            }
            let cell = &mut self.grid.cells[i];
            let depth = (level - cell.bed).max(0.0);
            let momentum = velocity * (depth / f32::max(wet, 1.0));
            if (depth - cell.depth).abs() > STAGE
                || (momentum - cell.momentum).abs().max_element() > STAGE
            {
                cell.depth = depth;
                cell.momentum = momentum;
                self.still = None;
            }
        }
    }

    pub(super) fn resolution(&self, p: Vec2) -> Option<f32> {
        self.mesh.over(p).map(|i| self.mesh.size(i))
    }

    /// The cells that read at `p`, and how each weighs in.
    pub(super) fn among(&self, p: Vec2) -> Vec<Share> {
        let mut among = Vec::with_capacity(4);
        self.mesh
            .stencil(p, &mut |i, w, grad| among.push((i, w, grad)));
        among
    }

    /// Calls `each` with the cells that may hold water within `radius` of `p`,
    /// from the course's grid origin.
    pub(super) fn near(&self, p: Vec2, radius: f32, each: &mut dyn FnMut(usize)) {
        self.mesh
            .near(p, radius, &mut |cells| cells.for_each(&mut *each));
    }

    pub(super) fn apply_impulse(&mut self, p: Vec2, impulse: Vec2) {
        // The transpose of sampling, renormalised over wet, mobile cells.
        // Grid momentum is per unit area and density, not velocity.
        let mut weight = 0.0;
        self.mesh.stencil(p, &mut |i, w, _| {
            if self.grid.accepts_impulse(self.grid.owner(i)) {
                weight += w;
            }
        });
        if weight <= 0.0 || !impulse.is_finite() {
            return;
        }
        self.still = None;
        let grid = &mut self.grid;
        self.mesh.stencil(p, &mut |i, w, _| {
            let i = grid.owner(i);
            if w > 0.0 && grid.accepts_impulse(i) {
                let area = grid.area(i);
                grid.cells[i].momentum += impulse * (w / weight) / area;
            }
        });
    }

    /// The water in cell `i`. A cell a fall drains into holds none of its
    /// own: the water that leaves runs on through it as it came.
    fn water(&self, i: usize) -> Cell {
        let cell = self.grid.cells[i];
        if !self.grid.is_outfall(i) {
            return cell;
        }
        let mut wet = 0.0;
        let mut sum = Cell::default();
        for j in self.mesh.beside(i, 8) {
            if self.grid.accepts_impulse(j) {
                let c = self.grid.cells[j];
                wet += 1.0;
                sum.bed += c.bed;
                sum.depth += c.depth;
                sum.momentum += c.momentum;
            }
        }
        if wet == 0.0 {
            return cell;
        }
        let share = 1.0 / wet;
        Cell {
            bed: sum.bed * share,
            depth: sum.depth * share,
            momentum: sum.momentum * share,
        }
    }

    /// The free surface over cell `i`. Dry ground has none: beside water it
    /// carries on at the wet neighbours' level, under the rock that stands
    /// out of it, or meets a lower bed the front has yet to reach. Read as
    /// a surface, the rock's own height would tilt the pool against it.
    /// A bank is a wall from the course's own level up: water standing higher
    /// covers what of it is lower. With it how much of a surface it is, 0 where
    /// no water is near.
    fn stage(&self, i: usize, cell: Cell) -> (f32, f32) {
        let cells = &self.grid.cells;
        let level = cell.bed + cell.depth;
        let own = surfaced(cell.depth);
        if own == 1.0 {
            return (level, 1.0);
        }
        let (mut sum, mut wet) = (0.0, 0.0);
        for j in self.mesh.beside(i, 8) {
            let near = cells[j];
            let share = surfaced(near.depth);
            sum += share * (near.bed + near.depth);
            wet += share;
        }
        if wet == 0.0 {
            return (level, own);
        }
        let most = if self.grid.is_wall(i) {
            f32::INFINITY
        } else {
            level
        };
        let beside = (1.0 - own) * wet.min(1.0);
        let share = own + beside;
        (
            (own * level + beside * (sum / wet).min(most)) / share,
            share,
        )
    }

    /// What cell `i` reads as.
    pub(super) fn reading(&self, i: usize) -> Reading {
        let cell = self.water(i);
        // Terrain channels solve the entire stage. Adding only a
        // depth correction to the analytic centreline reintroduces
        // its straight steps between cells, even in a level pool.
        let rise = if self.terrain {
            self.stage(i, cell)
        } else {
            (cell.depth - self.initial_depth[i], 1.0)
        };
        Reading {
            bed: cell.bed,
            depth: cell.depth,
            velocity: cell.velocity(),
            rise,
            ground: if self.grid.is_wall(i) { rise.1 } else { 1.0 },
        }
    }

    /// The cells beside `i` whose water goes into what it reads as: none where
    /// it stands deep enough to have a surface all its own.
    pub(super) fn reads_beside(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let own = !self.grid.is_outfall(i) && surfaced(self.grid.cells[i].depth) == 1.0;
        self.mesh.beside(i, if own { 0 } else { 8 })
    }

    /// What every cell reads as.
    pub(super) fn readings(&self) -> Vec<Reading> {
        (0..self.grid.cells.len())
            .map(|i| self.reading(i))
            .collect()
    }

    /// The solved water at `among` ([`Channel::among`]) put into `water`,
    /// the course's there, the cells read by `read`.
    #[inline]
    pub(super) fn sample(
        &self,
        among: &[Share],
        read: impl Fn(usize) -> Reading,
        datum: f32,
        water: &mut RiverPoint,
    ) {
        let mut total = 0.0;
        let mut ground = 0.0;
        let mut weight = 0.0;
        let mut rise = 0.0;
        let mut column = 0.0;
        let mut stands = 0.0;
        let mut floor = 0.0;
        let mut grad_stands = Vec2::ZERO;
        let mut grad_floor = Vec2::ZERO;
        let mut grad_weight = Vec2::ZERO;
        let mut grad_rise = Vec2::ZERO;
        let mut velocity = Vec2::ZERO;
        for &(i, w, grad) in among {
            let cell = read(i);
            total += w;
            ground += w * cell.bed;
            stands += w * cell.ground;
            floor += w * cell.ground * cell.bed;
            grad_stands += grad * cell.ground;
            grad_floor += grad * cell.ground * cell.bed;
            column += w * cell.depth;
            velocity += w * cell.velocity;
            let (dh, share) = cell.rise;
            grad_weight += grad * share;
            grad_rise += grad * share * dh;
            weight += w * share;
            rise += w * share * dh;
        }
        if self.terrain && weight == 0.0 {
            let ground = if total > 0.0 {
                datum + ground / total
            } else {
                water.level
            };
            water.dry = Some(ground);
            water.level = water.level.min(ground);
            water.depth = 0.0;
            water.velocity = Vec2::ZERO;
        }
        if weight > 0.0 {
            if self.terrain {
                water.level = datum + rise / weight;
                water.depth = column / total;
                water.slope = Vec2::ZERO;
            } else {
                let delta = (rise / weight).max(-water.depth);
                water.level += delta;
                water.depth += delta;
            }
            // Differentiate the same interpolant, including the changing
            // weight where one or more neighbours are solid banks.
            let rise = rise / weight;
            water.slope += (grad_rise - grad_weight * rise) / weight;
            // Away from the water the surface goes down to the ground as less
            // of what is read has any, and is gone where nothing has.
            let (share, floor) = (weight / stands, floor / stands);
            if self.terrain && share < 1.0 && floor < rise {
                let grad_share = (grad_weight - grad_stands * share) / stands;
                let grad_floor = (grad_floor - grad_stands * floor) / stands;
                water.level = datum + floor + share * (rise - floor);
                water.slope =
                    water.slope * share + grad_floor * (1.0 - share) + grad_share * (rise - floor);
            }
            water.velocity = if water.depth > 0.0 {
                velocity / total
            } else {
                Vec2::ZERO
            };
        }
    }
}

#[test]
fn impulse_conserves_momentum_at_a_bank_without_changing_depth() {
    let mut river = River::new(&[-Vec3::X * 8., Vec3::ZERO, Vec3::Z * 8.], 4., 1.).unwrap();
    let before = river.clone();
    let impulse = Vec2::new(0.13, -0.07);
    river.apply_impulse(Vec2::new(-4., 1.99), impulse);
    let c = &river.channels[0];
    let mut change = Vec2::ZERO;
    let mut changed = 0;
    for (i, (a, b)) in before.columns().zip(river.columns()).enumerate() {
        assert_eq!(a[0], b[0]);
        if a != b {
            assert!(c.grid.accepts_impulse(i));
            changed += 1;
            change += Vec2::new(b[2] - a[2], b[3] - a[3]) * c.grid.area(i);
        }
    }
    assert_eq!(changed, 2);
    assert!((change - impulse).length() < 1e-6);
}

/// A flood too slow to move any cell in a step still fills a wide river.
#[test]
fn a_wide_river_keeps_all_that_rises_slowly_into_it() {
    use super::Station;
    let stations = [0., 400., 800.].map(|x| Station {
        at: Vec3::new(x, 20., 0.),
        width: 100.,
        depth: 4.,
        speed: 0.,
        white: 0.,
        flow: Some(0.0002 * x),
    });
    let mut river = River::over_bed(&stations, Some(&|p: Vec3| p.y - 4.)).unwrap();
    let [c] = river.channels.as_mut_slice() else {
        panic!("one reach")
    };
    // Nothing leaves it.
    let ends: Vec<usize> = c.inlet.iter().chain(&c.outlet).map(|e| e.0).collect();
    c.grid.set_fluid(ends);
    let volume = |river: &River| -> f64 {
        let grid = &river.channels[0].grid;
        (river.columns().enumerate())
            .map(|(i, [depth, owed, ..])| {
                (f64::from(depth) + f64::from(owed)) * f64::from(grid.area(i))
            })
            .sum()
    };
    let (before, level) = (
        volume(&river),
        river.on_reach(Vec2::X * 300., 0..2).unwrap(),
    );
    for _ in 0..1800 {
        river.advance(1. / 60.);
    }
    // 0.16 m³/s over 80,000 m² is 3e-8 m a tick.
    let came = volume(&river) - before;
    assert!((came - 0.16 * 30.).abs() < 0.01, "{came}");
    let rose = river.on_reach(Vec2::X * 300., 0..2).unwrap().level - level.level;
    assert!((rose - 6e-5).abs() < 1e-5, "{rose}");
}

#[test]
fn a_blocked_half_lip_only_exports_from_the_open_bank() {
    use super::Station;
    let stations = [(0., 5.), (10., 5.), (11., 0.), (21., 0.)].map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 4.,
        depth: 1.,
        speed: 2.,
        white: 0.,
        flow: None,
    });
    let bed = |p: Vec3| {
        if p.x >= 9. && p.z > 0. && p.y > 1. {
            p.y + 2.
        } else {
            p.y - 1.
        }
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    for dt in [0.1, 1. / 60.] {
        river.advance(dt);
        let (q, strips) = river.outflow(1).unwrap();
        let (open, blocked) = strips.split_at(strips.len() / 2);
        assert!(q > 0. && open.iter().all(|&v| v > 0.));
        assert!(blocked.iter().all(|&v| v == 0.));
        assert!((open.iter().sum::<f32>() - q * dt).abs() < 1e-5);
    }
    // The rock's top, not the course's level: the water ends inside it.
    let rock = river.on_reach(Vec2::new(9.99, 1.5), 0..1).unwrap();
    assert!(rock.dry.unwrap() > 6.9 && rock.level <= 5.);
}

/// Ground sampled every few metres rounds the edge of a cliff off: the bed
/// starts down it before the lip. The pool still leaves over the lip, and what
/// stands beside it there is its bank, not the wall.
#[test]
fn a_cliff_rounded_off_before_the_lip_does_not_drain_the_pool() {
    use super::Station;
    let stations = [(0., 9.), (40., 9.), (46., 0.), (70., 0.)].map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 12.,
        depth: 1.,
        speed: 2.,
        white: 0.,
        flow: None,
    });
    let over = |notch: f32| {
        let bed = |p: Vec3| {
            let down = if p.y > 1. {
                ((p.x - 34.) / 6.).max(0.)
            } else {
                0.
            };
            p.y - 1. - notch * down
        };
        let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
        let most = (0..600)
            .map(|_| {
                river.advance(1. / 60.);
                river.outflow(1).unwrap().0
            })
            .fold(0., f32::max);
        let beside = [36., 39.5].map(|x| river.ground_beside(Vec2::new(x, 7.), 0..1).unwrap());
        (most, beside)
    };
    let ((sharp, _), (rounded, [above, lip])) = (over(0.), over(8.));
    assert!(rounded < 1.25 * sharp, "{rounded} over {sharp}");
    // Lower ground beside it farther off than it is low is ground.
    assert!((above - 5.33).abs() < 0.1 && lip == 9., "{above} {lip}");
}

/// Each fall carries what the course brings it, a tributary's water joining
/// between the two, over ground cut metres under the course's own bed.
#[test]
fn a_fall_carries_the_water_its_course_brings() {
    use super::Station;
    let stations = [
        (0., 14., 3.),
        (60., 14., 3.),
        (63., 8., 3.),
        (90., 8., 3.),
        (91., 8., 7.),
        (120., 8., 7.),
        (123., 2., 7.),
        (180., 2., 7.),
    ]
    .map(|(x, y, flow)| Station {
        at: Vec3::new(x, y, 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: Some(flow),
    });
    let bed = |p: Vec3| p.y - if p.x > 95. && p.x < 112. { 5. } else { 1. };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    let mut most = [0f32; 2];
    for _ in 0..7200 {
        river.advance(1. / 60.);
        for (most, lip) in most.iter_mut().zip([1, 5]) {
            *most = most.max(river.outflow(lip).unwrap().0);
        }
    }
    for (most, (lip, flow)) in most.into_iter().zip([(1, 3.), (5, 7.)]) {
        let now = river.outflow(lip).unwrap().0;
        assert!((now / flow - 1.).abs() < 0.1, "{now} of {flow}");
        assert!(most < 2.5 * flow, "{most} of {flow}");
    }
}

#[test]
fn the_surface_runs_on_as_solved_to_a_falls_lip() {
    use super::Station;
    let stations = [(0., 5.), (10., 5.), (11., 0.), (21., 0.)].map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 4.,
        depth: 1.,
        speed: 1.,
        white: 0.,
        flow: None,
    });
    // Water pouring over a sill runs lower and faster below it than the
    // course says.
    let sill = |p: Vec3| p.y - if (4.0..6.).contains(&p.x) { 0.3 } else { 1. };
    let mut river = River::over_bed(&stations, Some(&sill)).unwrap();
    assert!(river.resolves(1) && !river.resolves(3));
    for _ in 0..240 {
        river.advance(1. / 60.);
    }
    let [near, lip] = [9.6, 9.99].map(|x| river.on_reach(Vec2::new(x, 0.), 0..1).unwrap());
    assert!(near.level < 4.9);
    assert!((lip.level - near.level).abs() < 0.05);
    assert!((lip.velocity.x - near.velocity.x).abs() < 0.1);
}

#[test]
fn a_fall_conserves_volume_across_different_cell_sizes_and_delays_arrival() {
    use super::Station;
    let station = |x, y, width| Station {
        at: Vec3::new(x, y, 0.),
        width,
        depth: 0.75,
        speed: 1.5,
        white: 0.,
        flow: None,
    };
    let mut river = River::stations(&[
        station(0., 4.905, 4.),
        station(10., 4.905, 4.),
        station(11., 0., 6.),
        station(25., 0., 6.),
    ])
    .unwrap();
    // Seal the two external reservoirs so only the waterfall can exchange water.
    let [a, b] = river.channels.as_mut_slice() else {
        panic!("two reaches")
    };
    a.grid.set_fluid(a.inlet.iter().map(|&(i, _)| i));
    b.grid.set_fluid(b.outlet.iter().map(|&(i, _)| i));
    let volume = |c: &Channel| {
        c.grid
            .cells
            .iter()
            .enumerate()
            .map(|(i, cell)| f64::from(cell.depth) * f64::from(c.grid.area(i)))
            .sum::<f64>()
    };
    let lower = volume(b);
    let total = volume(a) + lower;
    // A parcel released at mid-tick can also arrive in that same tick.
    // The lower reach must then wait for the upper one's discharge.
    let mut short = river.clone();
    short.channels[0].flight_time = 0.5 / 60.;
    short.advance(1. / 60.);
    assert_eq!(short.airborne().count(), 0);
    assert!(volume(&short.channels[1]) > lower + 0.001);
    assert!((short.channels.iter().map(volume).sum::<f64>() - total).abs() < 0.0001);
    for tick in 1..=150 {
        river.advance(1. / 60.);
        let in_flight = river
            .airborne()
            .map(|(_, _, v)| f64::from(v[0]))
            .sum::<f64>();
        let pool = volume(&river.channels[1]);
        assert!((volume(&river.channels[0]) + pool + in_flight - total).abs() < 0.0001);
        if tick == 60 {
            assert!(in_flight > 0.1);
            assert!((pool - lower).abs() < 0.0001);
        }
        if tick == 61 {
            assert!(pool > lower + 0.001);
        }
    }
}

#[test]
fn a_solved_pool_does_not_inherit_the_authored_chute_edge() {
    use super::Station;
    let stations = [(0., 5.), (3., 5.), (3.2, 4.8), (6., 4.8)].map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 4.,
        depth: 1.,
        speed: 1.,
        white: 0.,
        flow: None,
    });
    let mut river = River::over_bed(&stations, Some(&|p| 4. + 0.1 * p.z)).unwrap();
    // At rest the free surface is level over an asymmetric bed, even
    // across a chute shorter than the solver spacing.
    let channel = &mut river.channels[0];
    for cell in &mut channel.grid.cells {
        if cell.depth > 0. {
            cell.depth = -cell.bed;
            cell.momentum = Vec2::ZERO;
        }
    }
    for x in [2.99, 3.05, 3.15, 3.21] {
        for z in [-0.6, 0.4] {
            let water = river.at(Vec2::new(x, z)).unwrap();
            assert_eq!(water.level, 5.);
            assert_eq!(water.slope, Vec2::ZERO);
            assert!((water.depth - (1. - 0.1 * z)).abs() < 1e-5);
        }
    }
}

#[test]
fn water_beside_a_dry_rock_lies_at_its_own_level() {
    use super::Station;
    let stations = [0., 8.].map(|x| Station {
        at: Vec3::new(x, 5., 0.),
        width: 4.,
        depth: 1.,
        speed: 1.,
        white: 0.,
        flow: None,
    });
    // A rock stands out of the right half of the channel, and out of the pool
    // that stands still under the authored level, or over it and the rock.
    for (rock, stands) in [(6., -0.3), (5.1, 0.3)] {
        let bed = |p: Vec3| {
            if p.z > 0.6 && (p.x - 4.).abs() < 1. {
                rock
            } else {
                4.
            }
        };
        let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
        for cell in &mut river.channels[0].grid.cells {
            if cell.depth > 0. {
                cell.depth = stands - cell.bed;
                cell.momentum = Vec2::ZERO;
            }
        }
        for x in [2.8, 3.02, 4., 4.98] {
            for z in [0.2, 0.45, 0.55, 0.62, 0.8] {
                let water = river.at(Vec2::new(x, z)).unwrap();
                let off = water.level - 5. - stands;
                assert!(off.abs() < 1e-4, "{x} {z}: {water:?}");
                assert!(water.slope.length() < 1e-3, "{x} {z}: {water:?}");
            }
        }
    }
}

#[test]
fn a_raised_bed_diverts_flow_and_fixed_ticks_replay() {
    use super::Station;
    let stations = [-8.0, 8.0].map(|x| Station {
        at: Vec3::X * x,
        width: 6.,
        depth: 1.,
        speed: 2.,
        white: 0.,
        flow: None,
    });
    let bed = |p: Vec3| {
        if p.x.abs() < 1. && p.z.abs() < 1. {
            1.
        } else {
            -1.
        }
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    let mut replay = river.clone();
    let p = Vec2::new(-1.5, 0.8);
    let initial = river.at(p).unwrap();
    for _ in 0..30 {
        river.advance(1. / 60.);
        replay.advance(1. / 60.);
    }
    let point = river.at(p).unwrap();
    assert_eq!(point, replay.at(p).unwrap());
    assert_ne!(point.velocity, initial.velocity);
    assert!(point.velocity.y > 0.1, "{point:?}");
    assert_eq!(river.at(Vec2::ZERO).unwrap().depth, 0.);
    let dx = Vec2::X * 0.001;
    let gradient = (river.at(p + dx).unwrap().level - river.at(p - dx).unwrap().level) / 0.002;
    assert!((gradient - point.slope.x).abs() < 0.001);
}

#[test]
fn current_turns_before_the_corner_and_survives_a_rebase() {
    use og_core::glam::Vec3;
    let river = River::new(&[-Vec3::Z * 12., Vec3::ZERO, Vec3::X * 16.], 5., 2.).unwrap();
    let p = Vec2::new(0., -1.);
    let water = river.at(p).unwrap();
    assert!(
        water.velocity.x > 0.1 && water.velocity.y > 0.1,
        "{water:?}"
    );
    let outer = river.at(Vec2::new(-1., -1.)).unwrap();
    let inner = river.at(Vec2::new(1., -1.)).unwrap();
    assert!(outer.level > inner.level, "{outer:?} {inner:?}");
    let shift = Vec3::new(40., 5., -20.);
    let moved = river.translated(shift).at(p + shift.xz()).unwrap();
    assert_eq!(water.velocity, moved.velocity);
    assert_eq!(water.level + shift.y, moved.level);
}

#[test]
fn a_river_stands_at_its_level_whichever_way_it_runs() {
    use super::Station;
    // A smooth trough that falls 0.75 in 100, as fast as Manning's 0.035
    // has it run, laid at 0, 15, 30 and 45 degrees.
    let (length, width, depth, slope, speed) = (160.0f32, 8.0f32, 0.84f32, 0.0075f32, 2.203);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let ways = [
        (1., 0.),
        (0.965_926, 0.258_819),
        (0.866_025, 0.5),
        (half, half),
    ];
    for way in ways.map(Vec2::from) {
        let stations: Vec<Station> = (0..=20)
            .map(|i| {
                let along = length * i as f32 / 20.;
                let p = way * along;
                Station {
                    at: Vec3::new(p.x, -slope * along, p.y),
                    width,
                    depth,
                    speed,
                    white: 0.,
                    flow: None,
                }
            })
            .collect();
        let bed = |p: Vec3| {
            let off = way.perp_dot(p.xz()) / (0.5 * width);
            -slope * way.dot(p.xz()) - depth * (1. - off * off)
        };
        let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
        for _ in 0..60 * 90 {
            river.advance(1. / 60.);
        }
        // Over each tenth of it, how far off its level it lies, and what
        // it carries (m³/s), as near as readings between cells give that.
        let tenths: Vec<[f32; 2]> = (1..9)
            .map(|k| {
                let (mut off, mut flow, mut count) = (0., 0., 0.);
                for run in 0..8 {
                    let along = length * (k as f32 + run as f32 / 8.) / 10.;
                    for j in 0..160 {
                        let side = width * ((j as f32 + 0.5) / 160. - 0.5);
                        let p = way * along + way.perp() * side;
                        let water = river.at(p).unwrap();
                        flow += water.velocity.dot(way) * water.depth * width / 160. / 8.;
                        if water.depth > 0.05 {
                            off += water.level + slope * along;
                            count += 1.;
                        }
                    }
                }
                [off / count, flow]
            })
            .collect();
        for [off, flow] in &tenths {
            assert!(off.abs() < 0.05, "{way}: {tenths:?}");
            assert!((flow / tenths[0][1] - 1.).abs() < 0.06, "{way}: {tenths:?}");
        }
    }
}

/// Beside the river the ground dips under its level again, behind a ridge that
/// stands out of it: that hollow gets none of what the river is given.
#[test]
fn water_does_not_rise_in_a_hollow_cut_off_from_the_river() {
    use super::Station;
    let stations = [0.0, 12.0, 24.0].map(|x| Station {
        at: Vec3::new(x, -0.02 * x, 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: Some(4. + 0.1 * x),
    });
    let bed = |p: Vec3| {
        let ground = match p.z {
            z if z < 2. => -1.,
            z if z < 2.8 => 1.,
            _ => -0.6,
        };
        ground - 0.02 * p.x
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    for _ in 0..1800 {
        river.advance(1. / 60.);
    }
    for x in [2., 9., 20.] {
        let [stream, hollow] = [0., 3.4].map(|z| river.at(Vec2::new(x, z)).unwrap());
        assert!(stream.velocity.x > 0.1, "{x}: {stream:?}");
        assert!(hollow.level < 0.1 - 0.02 * x, "{x}: {hollow:?}");
    }
}

/// What a reach is given goes to the water that runs on out of it: not to a
/// hollow beside the pool a fall lands in, which only ever filled, nor to a
/// pool or a spring that rock shuts in all round.
#[test]
fn no_water_rises_for_ever_where_it_has_no_way_out() {
    use super::Station;
    let stations = [
        (0., 5.),
        (20., 5.),
        (21., 0.),
        (50., 0.),
        (51., -5.),
        (75., -5.),
    ]
    .map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: None,
    });
    let hollow = |p: Vec3| (21.0..27.).contains(&p.x) && p.z > 1.5 && (p.z < 2.3 || p.x > 26.2);
    let shut = |p: Vec3| (34.0..36.).contains(&p.x);
    let spring = |p: Vec3| (9.0..11.).contains(&p.x);
    let cases: [(&dyn Fn(Vec3) -> bool, _, _); 4] = [
        (&hollow, Some(4.), true),
        (&shut, Some(4.), false),
        (&shut, None, false),
        (&spring, Some(4.), true),
    ];
    for (rock, flow, runs_on) in cases {
        let stations = stations.map(|s| Station { flow, ..s });
        let bed = |p: Vec3| p.y + if rock(p) { 1. } else { -1. };
        let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
        let mut stood = [f32::NEG_INFINITY; 2];
        for high in &mut stood {
            for _ in 0..5400 {
                river.advance(1. / 60.);
            }
            for (x, z) in [(4., 0.), (22.5, 3.), (24.5, 3.2), (23., 0.), (30., 0.)] {
                let (reach, start) = if x < 20. { (0..1, 5.) } else { (2..3, 0.) };
                let water = river.on_reach(Vec2::new(x, z), reach).unwrap();
                *high = high.max(water.level - start);
            }
        }
        let [before, after] = stood;
        assert!(
            after < 0.5 && after - before < 0.02,
            "{before} then {after}"
        );
        assert_eq!(river.resolves(1), runs_on);
        // Nor does what lies past the rock run out over the next fall.
        let past = river.on_reach(Vec2::new(45., 0.), 2..3).unwrap();
        assert!(past.level > -0.5, "{past:?}");
        if runs_on {
            let (now, _) = river.outflow(3).unwrap();
            assert!((now / 4. - 1.).abs() < 0.1, "{now}");
        }
    }
}

/// A ledge that stands a hand over the water leaves a river one gap, far too
/// narrow for it. The rest goes over the ledge, as it would: it does not pile
/// up metres deep until the gap lets all of it through.
#[test]
fn a_river_goes_over_a_ledge_whose_gap_is_too_narrow_for_it() {
    use super::Station;
    let stations = [
        (0., 5.),
        (20., 5.),
        (21., 0.),
        (50., 0.),
        (51., -5.),
        (75., -5.),
    ];
    let stations = stations.map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: Some(4.),
    });
    let ledge = |p: Vec3| (34.0..36.).contains(&p.x) && p.z.abs() > 0.3;
    let bed = |p: Vec3| {
        let course = [5., 0., -5.][usize::from(p.x > 20.5) + usize::from(p.x > 50.5)];
        course + if ledge(p) { 0.15 } else { -1. }
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    for _ in 0..7200 {
        river.advance(1. / 60.);
    }
    let level = |x: f32| river.on_reach(Vec2::new(x, 0.), 2..3).unwrap().level;
    assert!((0.05..0.7).contains(&level(30.)), "{}", level(30.));
    assert!(level(45.) < 0.2, "{}", level(45.));
    let (now, _) = river.outflow(3).unwrap();
    assert!((now / 4. - 1.).abs() < 0.1, "{now}");
}

/// A dam, a gap in one and a sill across the bed, each a fifth of a cell
/// thick and wherever in the cells it falls, do what they would do at any
/// thickness.
#[test]
fn a_wall_thinner_than_a_cell_stands_in_the_water() {
    use super::Station;
    let stations = [0., 40.].map(|x| Station {
        at: Vec3::new(x, 0., 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: None,
    });
    // What passes 32 m down (m³/s), and the level above the wall.
    let past = |bed: &dyn Fn(Vec3) -> f32| {
        let mut river = River::over_bed(&stations, Some(bed)).unwrap();
        let mut flow = 0.;
        for tick in 0..1500 {
            river.advance(1. / 60.);
            if tick >= 1200 {
                for k in 0..80 {
                    let water = river.at(Vec2::new(32., 0.1 * k as f32 - 3.95)).unwrap();
                    flow += water.velocity.x * water.depth * 0.1 / 300.;
                }
            }
        }
        (flow, river.at(Vec2::new(14., 0.)).unwrap().level)
    };
    let wall = |at: f32, turn: f32, top: f32, gap: f32| {
        move |p: Vec3| {
            let off = (p.x - at) * og_core::math::cos(turn) + p.z * og_core::math::sin(turn);
            if off.abs() < 0.05 && p.z.abs() >= 0.5 * gap {
                top
            } else {
                -1.
            }
        }
    };
    let (open, still) = past(&|_| -1.);
    for (at, turn) in [(16.03, 0.), (16.23, 0.), (16.13, 0.3), (16.33, 0.7)] {
        let (flow, _) = past(&wall(at, turn, 2., 0.));
        assert!(flow.abs() < 0.01 * open, "{flow} of {open} at {at}, {turn}");
    }
    for at in [16.03, 16.23] {
        // Critical in the gap, under the head above it.
        let (flow, level) = past(&wall(at, 0., 2., 1.6));
        let critical = 1.705 * 1.6 * og_core::math::pow(level + 1., 1.5);
        assert!((flow / critical - 1.).abs() < 0.15, "{flow} of {critical}");
        let (flow, level) = past(&wall(at, 0., -0.2, 0.));
        assert!(level > still + 0.15 && flow < 0.7 * open, "{flow} {level}");
    }
}

/// As a river drains off the bars in its bed and comes back over them, its
/// surface sinks into the ground and rises out of it: it never jumps there.
#[test]
fn a_surface_does_not_jump_as_its_bed_dries_and_floods() {
    use super::Station;
    let stations = [(0., 0.), (40., -0.8)].map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: None,
    });
    let wave = |x: f32| 0.5 + 0.5 * og_core::math::sin(x);
    let ground = |p: Vec2| -1. - 0.02 * p.x + 0.7 * wave(1.3 * p.x) * wave(0.9 * p.y);
    let mut river = River::over_bed(&stations, Some(&|p: Vec3| ground(p.xz()))).unwrap();
    let inlet: Vec<(usize, Cell)> = (river.channels[0].inlet.iter())
        .map(|&(i, _)| (i, river.channels[0].grid.cells[i]))
        .collect();
    let points: Vec<Vec2> = (0..1000)
        .map(|k| Vec2::new(3. + (k % 50) as f32 * 0.68, (k / 50) as f32 * 0.39 - 3.8))
        .collect();
    let over = |river: &River| -> Vec<f32> {
        (points.iter())
            .map(|p| river.at(*p).unwrap().level - ground(*p))
            .collect()
    };
    let mut was = over(&river);
    let mut dried = 0;
    for (comes, ticks) in [(false, 5400), (true, 1200)] {
        for (i, held) in &inlet {
            let cell = &mut river.channels[0].grid.cells[*i];
            *cell = if comes {
                *held
            } else {
                Cell {
                    bed: held.bed,
                    ..Cell::default()
                }
            };
        }
        for tick in 0..ticks {
            river.advance(1. / 60.);
            let now = over(&river);
            for ((p, was), now) in points.iter().zip(&was).zip(&now) {
                // As far as it is seen, over the ground.
                let jump = (now.max(0.) - was.max(0.)).abs();
                assert!(jump < 0.04, "{was} to {now} at {p}, {tick}, {comes}");
            }
            was = now;
        }
        dried = dried.max(was.iter().filter(|over| **over <= 0.).count());
    }
    assert!(dried > 100 && was.iter().all(|over| *over > 0.), "{dried}");
}

/// Water dammed over its course's own level stands level against a bank that
/// is lower than it, and does not run down onto it.
#[test]
fn a_risen_pool_is_level_against_its_banks() {
    use super::Station;
    let stations = [0., 40.].map(|x| Station {
        at: Vec3::new(x, 0., 0.),
        width: 8.,
        depth: 1.,
        speed: 1.5,
        white: 0.,
        flow: None,
    });
    let bed = |p: Vec3| {
        if p.z > 2. {
            0.05
        } else if (p.x - 30.).abs() < 0.5 {
            0.1
        } else {
            -1.
        }
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    for _ in 0..1800 {
        river.advance(1. / 60.);
    }
    for x in [15., 20., 25.] {
        let pool = river.at(Vec2::new(x, 0.)).unwrap().level;
        assert!(pool > 0.3, "{pool}");
        for k in 0..40 {
            let z = 1.5 + 0.05 * k as f32;
            let water = river.at(Vec2::new(x, z)).unwrap();
            assert!(
                water.dry.is_some() || (water.level - pool).abs() < 0.02,
                "{pool} at {x}, {z}: {water:?}"
            );
        }
    }
}

/// However long a reach is, its lip and pool and the rocks in its bed are
/// solved as finely as a short one's. Only its plain stretches are coarser.
#[test]
fn a_long_reach_is_coarser_only_where_its_bed_is_plain() {
    use super::Station;
    let width = 4.;
    let stations: Vec<_> = (0..=410)
        .map(|k| {
            let x = 4. * k as f32;
            let (out, down) = if x > 1600. { (2., 6.) } else { (0., 0.) };
            Station {
                at: Vec3::new(x + out, 20. - 0.004 * x - down, 0.),
                width,
                depth: 0.4,
                speed: 0.7,
                white: 0.,
                flow: Some(0.8),
            }
        })
        .collect();
    let bed = |p: Vec3| {
        let rock = Vec2::new(p.x - 800., p.z).abs().max_element() < 0.6;
        let bank = 0.25 * p.z * p.z;
        p.y - 0.4 + 0.4 * bank * bank + if rock { 0.7 } else { 0. }
    };
    let river = River::over_bed(&stations, Some(&bed)).unwrap();
    let cell = |x: f32, z: f32, reach| river.resolution(Vec2::new(x, z), reach).unwrap();
    let above = 0..400;
    for x in [1597., 1599.9] {
        assert_eq!(cell(x, 0., above.clone()), width / 16.);
    }
    assert_eq!(cell(1608., 0., 401..410), width / 16.);
    for (x, z) in [(799.4, 0.), (800.6, 0.), (800., 0.6), (800., -0.6)] {
        assert_eq!(cell(x, z, above.clone()), width / 16., "{x} {z}");
    }
    assert_eq!(cell(400., 0., above), width / 4.);
}

/// A tributary's mouth stands as the river it joins does, also where that is
/// dammed far over its course.
#[test]
fn a_tributary_meets_the_river_it_joins_at_its_level() {
    use super::Station;
    let course = |points: &[(f32, f32, f32)], width: f32| -> Vec<Station> {
        (points.iter())
            .map(|&(x, y, z)| Station {
                at: Vec3::new(x, y, z),
                width,
                depth: 1.,
                speed: 1.,
                white: 0.,
                flow: None,
            })
            .collect()
    };
    let dammed = |p: Vec3| {
        if (p.x - 30.).abs() < 1. { 0.1 } else { -1. }
    };
    let mut main =
        River::over_bed(&course(&[(0., 0., 0.), (40., 0., 0.)], 8.), Some(&dammed)).unwrap();
    let side = course(&[(20., 0.02, 30.), (20., -0.03, 0.)], 4.);
    let mut side = River::over_bed(&side, Some(&|_| -1.)).unwrap();
    for _ in 0..1800 {
        let level = side.joins(&main).unwrap();
        main.advance(1. / 60.);
        side.end_at(level);
        side.advance(1. / 60.);
    }
    for z in [0.5, 1.5, 2.5, 3.5] {
        let p = Vec2::new(20., z);
        let [water, joined] = [&main, &side].map(|river| river.at(p).unwrap().level);
        assert!(water > 0.2, "{water}");
        assert!(
            (joined + 0.03 - water).abs() < 0.03,
            "{z}: {joined} {water}"
        );
    }
    // Once that one has dried up it runs out at its own level again, not held
    // back by water that is gone.
    let dry: Vec<_> = main.columns().map(|_| [0.; 4]).collect();
    let banks = main.wet_banks().to_vec();
    assert!(main.restore_columns(&dry, &[], &banks));
    for _ in 0..1800 {
        side.end_at(side.joins(&main).unwrap());
        side.advance(1. / 60.);
    }
    let level = side.at(Vec2::new(20., 0.5)).unwrap().level;
    assert!((level + 0.03).abs() < 0.03, "{level}");
    // One that passes well over it does not join it.
    let over = course(&[(20., 6., 30.), (20., 6., 0.)], 4.);
    assert!(River::stations(&over).unwrap().joins(&main).is_none());
}
