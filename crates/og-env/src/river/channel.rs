//! Hydraulic adjustment of the authored discharge. Each continuous reach
//! has its own bed and end stages: never put the lip and the pool in one
//! column. Physics advances the grid; drawing reads a tick snapshot.

use super::mesh::{ACROSS, Mesh};
use super::shallow::{Bed, Cell, Grid, Transfer};
use super::{River, RiverPoint};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;
use std::sync::Arc;

/// The least column with a surface of its own (m). A thinner one only wets
/// the ground it drains from.
const FILM: f32 = 1e-3;

/// A bed's drag at the least, a smooth channel's under a metre of water, and
/// at the most, a boulder cascade's (Manning's 0.018 and 0.32 s/m^⅓).
const DRAG: [f32; 2] = [0.003, 1.0];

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
    /// The tick whose water in the air was just as it was the tick before,
    /// and will be after: as long as what leaves the lip is (s).
    pub(super) steady: Option<f32>,
}

/// A cell that reads at a point, how it weighs in and how that changes there.
pub(super) type Share = (usize, f32, Vec2);

/// One cell as the water over it is read.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reading {
    bed: f32,
    depth: f32,
    velocity: Vec2,
    /// The surface over the reach's datum on terrain, elsewhere over the
    /// course's own. None on ground with no water near.
    rise: Option<f32>,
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
        lower.grid.set_fluid(lower.inlet.iter().map(|&(j, _)| j));
        lower.initial_depth = gather(&mut lower.grid, &lower.mesh, &lower.initial_depth);
        for (j, _) in &mut lower.inlet {
            *j = lower.grid.owner(*j);
        }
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

impl Channel {
    pub(super) fn same_bed(&self, other: &Self) -> bool {
        self.segments == other.segments
            && self.terrain == other.terrain
            && (Arc::ptr_eq(&self.initial_depth, &other.initial_depth)
                || self.initial_depth == other.initial_depth)
    }

    fn new(
        river: &River,
        segments: Range<usize>,
        bed: Option<&dyn Fn(Vec3) -> f32>,
    ) -> Option<Self> {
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
            let ground = bed.map(|height| height(Vec3::new(p.x, water.level, p.y)));
            let depth = ground.map_or(water.depth, |ground| (water.level - ground).max(0.0));
            Some((i, water, ground, depth))
        };
        let mesh = Mesh::new(river, segments.clone(), &|p| {
            let (i, water, ground, depth) = column(p)?;
            Some(ground.unwrap_or(water.level - depth) / river.depths[i].max(FILM))
        });
        // Where the course's water lies, and the bed under it from the datum.
        let open = |p: Vec2| {
            let (_, water, _, depth) = column(p + river.grid_origin)?;
            (depth > 0.0).then_some(water.level - depth - points[0].y)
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
        let mut within = Vec::new();
        let mut speed = 0.0_f32;
        for (i, held) in held.iter_mut().enumerate() {
            let size = mesh.size(i);
            let part = mesh.part(i, &open);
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
            if depth == 0.0 {
                walls.push(i);
                cells.push(Cell {
                    bed: ground.map_or(level, |ground| ground - points[0].y),
                    ..Cell::default()
                });
                continue;
            }
            cells.push(Cell {
                bed: level - depth,
                depth,
                momentum: water.velocity * depth,
            });
            if water.along - river.along[a] < f64::from(size) {
                *held = true;
                if resolved {
                    inlet.push((i, depth));
                }
            } else if river.along[b] - water.along < f64::from(size) {
                *held = true;
                if resolved {
                    outlet.push((i, water.across));
                }
            }
            speed = speed.max(water.velocity.length() + (9.81 * depth).sqrt());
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
        if river.flows[a..=b].iter().all(Option::is_some) {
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
        }
        let runs = |i: usize| cells[i].depth > 0.0 && !held[i];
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
        let mut grid = Grid::new(beds, mesh.faces(&open));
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
        Some(Self {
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
            steady: None,
        })
    }

    pub(super) fn advance(&mut self, dt: f32, incoming: Transfer) -> Transfer {
        let pours = if incoming.volume > 0.0 {
            &self.inlet[..]
        } else {
            &[]
        };
        self.grid.pour(pours.iter().map(|&(i, weight)| {
            let share = weight / dt;
            (i, incoming.volume * share, incoming.momentum * share)
        }));
        let out = self.grid.step(dt, 9.81);
        if self.flight_time == 0.0 {
            self.steady = Some(dt);
            return Transfer::default();
        }
        let before = self.airborne.clone();
        self.discharge = Some(out.volume / dt);
        // One parcel represents a tick's flux at its midpoint. Its horizontal
        // momentum is unchanged in free flight. Only the GPU resolves spray.
        if out.volume > 0.0 {
            self.airborne.push((self.flight_time + 0.5 * dt, out));
        }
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
        self.steady = (self.airborne == before).then_some(dt);
        landed
    }

    /// Whether ticks of `dt` leave it all as it is.
    pub(super) fn rests(&self, dt: f32) -> bool {
        self.steady == Some(dt) && self.grid.rests()
    }

    /// The blocks of water that what reads at `among` reads.
    pub(super) fn blocks(&self, among: &[Share]) -> impl Iterator<Item = u32> {
        among.iter().flat_map(|&(i, ..)| {
            std::iter::once(i)
                .chain(self.mesh.beside(i, 8))
                .map(|j| self.grid.block_of(j))
        })
    }

    /// The cells that read at `p`, and how each weighs in.
    pub(super) fn among(&self, p: Vec2) -> Vec<Share> {
        let mut among = Vec::with_capacity(4);
        self.mesh
            .stencil(p, &mut |i, w, grad| among.push((i, w, grad)));
        among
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
        let grid = &mut self.grid;
        self.mesh.stencil(p, &mut |i, w, _| {
            let i = grid.owner(i);
            if w > 0.0 && grid.accepts_impulse(i) {
                let area = grid.area(i);
                grid.cells[i].momentum += impulse * (w / weight) / area;
                grid.wake(i);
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
        for j in self.mesh.beside(i, 4) {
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
    /// None where no water is near.
    fn stage(&self, i: usize) -> Option<f32> {
        let cells = &self.grid.cells;
        let cell = self.water(i);
        if cell.depth > FILM {
            return Some(cell.bed + cell.depth);
        }
        let (mut sum, mut wet) = (0.0, 0.0);
        for j in self.mesh.beside(i, 8) {
            let near = cells[j];
            if near.depth > FILM {
                sum += near.bed + near.depth;
                wet += 1.0;
            }
        }
        (wet > 0.0).then(|| (sum / wet).min(cell.bed + cell.depth))
    }

    /// What cell `i` reads as.
    pub(super) fn reading(&self, i: usize) -> Reading {
        let cell = self.water(i);
        Reading {
            bed: cell.bed,
            depth: cell.depth,
            velocity: cell.velocity(),
            // Terrain channels solve the entire stage. Adding only a
            // depth correction to the analytic centreline reintroduces
            // its straight steps between cells, even in a level pool.
            rise: if self.terrain {
                self.stage(i)
            } else {
                Some(cell.depth - self.initial_depth[i])
            },
        }
    }

    /// The solved water at `among` ([`Channel::among`]) put into `water`,
    /// the course's there, the cells read by `read`.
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
        let mut grad_weight = Vec2::ZERO;
        let mut grad_rise = Vec2::ZERO;
        let mut velocity = Vec2::ZERO;
        for &(i, w, grad) in among {
            let cell = read(i);
            total += w;
            ground += w * cell.bed;
            column += w * cell.depth;
            velocity += w * cell.velocity;
            let Some(dh) = cell.rise else { continue };
            grad_weight += grad;
            grad_rise += grad * dh;
            weight += w;
            rise += w * dh;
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
            water.slope += (grad_rise - grad_weight * (rise / weight)) / weight;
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
            change += Vec2::new(b[1] - a[1], b[2] - a[2]) * c.grid.area(i);
        }
    }
    assert_eq!(changed, 2);
    assert!((change - impulse).length() < 1e-6);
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
    let [near, lip] = [9.2, 9.99].map(|x| river.on_reach(Vec2::new(x, 0.), 0..1).unwrap());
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
fn water_worked_out_only_where_it_moves_is_the_water_worked_out_everywhere() {
    use super::Station;
    let stations = [(0., 5.), (6., 4.96), (7., 1.), (31., 0.9)].map(|(x, y)| Station {
        at: Vec3::new(x, y, 0.3 * x),
        width: 2.,
        depth: 0.4,
        speed: 0.6,
        white: 0.,
        flow: None,
    });
    let rock = Vec2::new(20., 6.5);
    let bed = |p: Vec3| p.y - 0.4 + (0.6 - p.xz().distance(rock)).max(0.);
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    // It comes to rest with the water still running, over the fall too.
    let mut tick = 1. / 60.;
    let mut ticks = 0;
    while !river.rests(tick) {
        river.advance(tick);
        ticks += 1;
        assert!(ticks < 60 * 600);
    }
    assert!(river.outflow(1).unwrap().0 > 0.2);
    let rested: Vec<_> = river.columns().collect();
    let all = |river: &mut River, tick| {
        for c in &mut river.channels {
            c.grid.wake_all();
        }
        river.advance(tick);
    };
    let mut whole = river.clone();
    all(&mut whole, tick);
    assert!(whole.columns().eq(rested.iter().copied()));
    // One substep a tick, so the other is worked out whole in every one.
    tick = 1. / 400.;
    for r in [&mut river, &mut whole] {
        for _ in 0..800 {
            r.advance(tick);
        }
        r.apply_impulse(Vec2::new(18., 5.4), Vec2::new(0.2, -0.1));
    }
    let mut least = usize::MAX;
    for _ in 0..4000 {
        river.advance(tick);
        all(&mut whole, tick);
        assert!(river.columns().eq(whole.columns()));
        assert_eq!(river.outflow(1), whole.outflow(1));
        let stirred = river.channels.iter().map(|c| c.grid.stirred()).sum();
        least = least.min(stirred);
    }
    assert!(river.columns().ne(rested));
    // And most of it was left alone when the push came.
    let blocks: usize = river
        .channels
        .iter()
        .map(|c| c.grid.cells.len().div_ceil(super::shallow::BLOCK))
        .sum();
    assert!(4 * least < blocks, "{least} of {blocks}");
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
    // A rock stands out of the right half of the channel.
    let bed = |p: Vec3| {
        if p.z > 0.6 && (p.x - 4.).abs() < 1. {
            6.
        } else {
            4.
        }
    };
    let mut river = River::over_bed(&stations, Some(&bed)).unwrap();
    // The pool stands still, 0.3 m under the authored level.
    for cell in &mut river.channels[0].grid.cells {
        if cell.depth > 0. {
            cell.depth = -0.3 - cell.bed;
            cell.momentum = Vec2::ZERO;
        }
    }
    for x in [2.8, 3.02, 4., 4.98] {
        for z in [0.2, 0.45, 0.55, 0.62] {
            let water = river.at(Vec2::new(x, z)).unwrap();
            assert!((water.level - 4.7).abs() < 1e-4, "{x} {z}: {water:?}");
            assert!(water.slope.length() < 1e-3, "{x} {z}: {water:?}");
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

#[cfg(test)]
mod scratch {
    use super::super::Station;
    use super::*;
    fn long(length: f32, w: [f32; 2], fall: f32, bend: f32) -> Vec<Station> {
        let n = (length / 6.0) as usize;
        (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let x = t * length;
                let width = w[0] + (w[1] - w[0]) * t;
                let depth = 0.08 * width.min(12.0) + 0.2;
                let s = fall / length;
                let speed = depth.powf(2. / 3.) * s.sqrt() / 0.035;
                Station {
                    at: Vec3::new(x, -fall * t, bend * (x / 60.0).sin()),
                    width,
                    speed,
                    white: 0.,
                    depth,
                    flow: Some(
                        0.6 * w[0] * (0.08 * w[0] + 0.2f32).powf(5. / 3.) * s.sqrt() / 0.035
                            * (width / w[0]).powi(2),
                    ),
                }
            })
            .collect()
    }

    /// Force along the course per stretch of a tenth: what the levels push, what
    /// running water takes, what the bed takes (m4/s2), and the drag's clamps.
    fn budget(r: &River, st: &[Station], label: &str) {
        let c = &r.channels[0];
        let mut still = c.grid.clone();
        for cell in &mut still.cells {
            cell.momentum = Vec2::ZERO;
        }
        let stat = still.pull(9.81);
        let all = c.grid.pull(9.81);
        let mut t = vec![[0.0f64; 6]; 10];
        for i in 0..c.mesh.len() {
            if !c.grid.accepts_impulse(i) {
                continue;
            }
            let p = r.grid_origin + c.mesh.centre(i);
            let Some((at, _)) = r.project(p, c.segments.clone()) else {
                continue;
            };
            let along = (r.points[at + 1] - r.points[at]).xz().normalize();
            let k = (at * 10 / (st.len() - 1)).min(9);
            let u = c.grid.cells[i].velocity();
            let a = c.grid.area(i);
            let drag = c.grid.drag(i);
            t[k][0] += f64::from(stat[i].dot(along));
            t[k][1] += f64::from((all[i] - stat[i]).dot(along));
            t[k][2] -= f64::from(drag * u.length() * u.dot(along) * a);
            t[k][3] += f64::from(a);
            t[k][4] += f64::from(a * f32::from(u8::from(drag <= DRAG[0])));
            t[k][5] += f64::from(a * f32::from(u8::from(drag >= DRAG[1])));
        }
        eprintln!("  BUDGET {label}");
        for v in &t {
            eprintln!(
                "    push {:8.2} runs {:8.2} bed {:8.2} | per area {:.4} {:.4} {:.4} | least {:.2} most {:.2}",
                v[0],
                v[1],
                v[2],
                v[0] / v[3],
                v[1] / v[3],
                v[2] / v[3],
                v[4] / v[3],
                v[5] / v[3]
            );
        }
    }
    /// Every fourth station of the last fifth: what the section carries and holds.
    fn profile(r: &River, st: &[Station]) {
        let n = st.len() - 1;
        for i in (n * 4 / 5..n).step_by(2) {
            let (a, b) = (st[i].at.xz(), st[i + 1].at.xz());
            let t = (b - a).normalize();
            let (mut q, mut area, mut top, mut lv) = (0.0f32, 0.0f32, 0.0f32, vec![]);
            for s in 0..200 {
                let o = ((s as f32 + 0.5) / 200. - 0.5) * st[i].width;
                if let Some(w) = r.at(a + t.perp() * o)
                    && w.dry.is_none()
                {
                    let d = st[i].width / 200.;
                    q += w.velocity.dot(t) * w.depth * d;
                    area += w.depth * d;
                    top += d;
                    if s % 40 == 20 {
                        lv.push(format!("{:+.2}", w.level - st[i].at.y));
                    }
                }
            }
            let u = q / area.max(1e-6);
            eprintln!(
                "    PROFILE {i}/{n} width {:.1} want {:.2} q {q:.2} area {area:.2} top {top:.1} u {u:.2} froude {:.2} across {}",
                st[i].width,
                st[i].flow.unwrap(),
                u / (9.81 * area / top.max(1e-6)).sqrt(),
                lv.join(" ")
            );
        }
    }
    fn go(name: &str, st: &[Station]) {
        let boulders = !name.starts_with("smooth");
        let bed = |p: Vec3| {
            // Parabolic trough with boulders.
            let i = st
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    a.1.at
                        .xz()
                        .distance(p.xz())
                        .total_cmp(&b.1.at.xz().distance(p.xz()))
                })
                .unwrap()
                .0;
            let d = st[i].at.xz().distance(p.xz()).min((p.z - 0.0).abs() + 1e3);
            let _ = d;
            let j = if i + 1 < st.len() { i } else { i - 1 };
            let (a, b) = (st[j].at.xz(), st[j + 1].at.xz());
            let t = (p.xz() - a).dot((b - a).normalize()) / (b - a).length();
            let off = (p.xz() - (a + (b - a) * t)).length() / (0.5 * st[i].width);
            let mid = st[j].at.y + (st[j + 1].at.y - st[j].at.y) * t - st[i].depth;
            let rock = (p.x * 0.9).sin() * (p.z * 1.1 + 0.4 * p.x).sin();
            mid + st[i].depth * off * off
                + if boulders && (p.x % 200.0) < 40.0 {
                    st[i].depth * 1.2 * (rock - 0.4).max(0.0)
                } else {
                    0.0
                }
        };
        let t = std::time::Instant::now();
        let mut r = River::over_bed(st, Some(&bed)).unwrap();
        let made = t.elapsed();
        let c = &r.channels[0];
        let mut hist = std::collections::BTreeMap::new();
        for i in 0..c.mesh.len() {
            *hist.entry((c.mesh.size(i) * 1000.) as i32).or_insert(0) += 1;
        }
        eprintln!(
            "{name}: cells {} made {made:?} sizes {hist:?}",
            c.mesh.len()
        );
        let flux = |r: &River| {
            let mut out = String::new();
            for k in 1..10 {
                let i = k * (st.len() - 1) / 10;
                let (a, b) = (st[i].at.xz(), st[i + 1].at.xz());
                let n = (b - a).normalize();
                let m = 200;
                let mut q = 0.;
                let mut lv = 0.;
                for s in 0..m {
                    let o = ((s as f32 + 0.5) / m as f32 - 0.5) * st[i].width;
                    if let Some(w) = r.at(a + n.perp() * o) {
                        q += w.velocity.dot(n) * w.depth * st[i].width / m as f32;
                        if s == m / 2 {
                            lv = w.level - st[i].at.y;
                        }
                    }
                }
                out += &format!(" {q:.2}/{lv:+.2}");
            }
            out
        };
        eprintln!(
            "  want {}",
            (1..10)
                .map(|k| format!("{:.2}", st[k * (st.len() - 1) / 10].flow.unwrap()))
                .collect::<Vec<_>>()
                .join(" ")
        );
        eprintln!("  0s {}", flux(&r));
        budget(&r, st, "0s");
        profile(&r, st);
        let t = std::time::Instant::now();
        for s in 1..=6 {
            for _ in 0..1800 {
                r.advance(1. / 60.);
            }
            let was: Vec<_> = r.columns().collect();
            r.advance(1. / 60.);
            let mut d: Vec<f32> = r
                .columns()
                .zip(was)
                .map(|(a, b)| {
                    (a[0] - b[0])
                        .abs()
                        .max((a[1] - b[1]).abs())
                        .max((a[2] - b[2]).abs())
                })
                .collect();
            d.sort_by(f32::total_cmp);
            eprintln!(
                "  {}s {} moved max {:.1e} p99 {:.1e} p50 {:.1e}",
                s * 30,
                flux(&r),
                d[d.len() - 1],
                d[d.len() * 99 / 100],
                d[d.len() / 2]
            );
        }
        budget(&r, st, "300s");
        let c = &r.channels[0];
        let faces: Vec<String> = (1..10)
            .map(|k| {
                let mark = r.along[k * (st.len() - 1) / 10];
                let q = c.grid.through(9.81, |i| {
                    r.project(r.grid_origin + c.grid.middle(i), c.segments.clone())
                        .map(|(_, w)| w.along > mark)
                });
                format!("{q:.2}")
            })
            .collect();
        eprintln!("  FACES 300s {}", faces.join(" "));
        profile(&r, st);
        // Biggest step of the surface over a millimetre.
        let mut worst = (0.0f32, Vec2::ZERO);
        let mut wet_edges = 0;
        for k in 0..400000 {
            let i = (k * 7919) % (st.len() - 1);
            let a = st[i].at.xz().lerp(st[i + 1].at.xz(), (k % 97) as f32 / 97.);
            let n = (st[i + 1].at.xz() - st[i].at.xz()).normalize().perp();
            let p = a + n * (((k % 89) as f32 / 89. - 0.5) * 0.9 * st[i].width);
            if let (Some(u), Some(v)) = (r.at(p), r.at(p + Vec2::new(1e-3, 0.7e-3)))
                && u.dry.is_none()
                && v.dry.is_none()
            {
                wet_edges += 1;
                let d = (u.level - v.level).abs();
                if d > worst.0 {
                    worst = (d, p);
                }
            }
        }
        eprintln!("  largest step {:?} of {wet_edges}", worst);
    }
    #[test]
    fn scratch_corner() {
        let mut river = River::new(&[-Vec3::Z * 12., Vec3::ZERO, Vec3::X * 16.], 5., 2.).unwrap();
        for k in 0..12 {
            let s = |x, y| {
                let w = river.at(Vec2::new(x, y)).unwrap();
                format!("{:.2},{:.2} {:+.3}", w.velocity.x, w.velocity.y, w.level)
            };
            eprintln!(
                "{k}: mid {} outer {} inner {} up3 {}",
                s(0., -1.),
                s(-1., -1.),
                s(1., -1.),
                s(0., -3.)
            );
            for _ in 0..30 {
                river.advance(1. / 60.);
            }
        }
    }
    #[test]
    fn scratch_world() {
        // 300 rivers, 60 km: lengths from 60 m to about 2 km, 2.5 m wide at the source.
        let raw: Vec<f32> = (0..300)
            .map(|i| 60. * (2000f32 / 60.).powf((i as f32 / 299.).powi(3)))
            .collect();
        let scale = 60000. / raw.iter().sum::<f32>();
        let t = std::time::Instant::now();
        let mut rivers: Vec<River> = raw
            .iter()
            .map(|l| {
                let l = (l * scale).max(40.);
                let st = long(
                    l,
                    [2.5, (2.5 * (1. + l / 150.).sqrt()).min(40.)],
                    l * 0.006,
                    15.,
                );
                River::over_bed(&st, Some(&|p| p.y - 0.8 + 0.1 * (p.z * 3.).sin())).unwrap()
            })
            .collect();
        let made = t.elapsed();
        let cells: usize = rivers
            .iter()
            .flat_map(|r| &r.channels)
            .map(|c| c.mesh.len())
            .sum();
        let faces: usize = rivers
            .iter()
            .flat_map(|r| &r.channels)
            .map(|c| c.grid.count_faces())
            .sum();
        let km = rivers.iter().map(|r| r.length()).sum::<f64>() / 1e3;
        let kb = (cells
            * (8 + 1 + std::mem::size_of::<Bed>() + 4 + std::mem::size_of::<Cell>() + 4)
            + faces * 16)
            / 1024;
        let mut ms: Vec<f32> = (0..60)
            .map(|_| {
                let t = std::time::Instant::now();
                for r in &mut rivers {
                    r.advance(1. / 60.);
                }
                t.elapsed().as_secs_f32() * 1e3
            })
            .collect();
        ms.sort_by(f32::total_cmp);
        eprintln!(
            "WORLD budget {} km {km:.1} unsolved {} cells {cells} faces {faces} made {made:?} tick p50 {:.2} p95 {:.2} ms fixed+live {kb} KB saved {} KB",
            super::super::mesh::BUDGET,
            rivers.iter().filter(|r| r.channels.is_empty()).count(),
            ms[30],
            ms[57],
            cells * 12 / 1024
        );
        // How long the shorter ones take to come to rest.
        for k in [0usize, 100, 200] {
            let r = &mut rivers[k];
            let mut n = 0;
            while n < 36000 && r.channels[0].grid.rests() == false {
                r.advance(1. / 60.);
                n += 1;
            }
            eprintln!(
                "REST river {k} {:.0} m cells {} ticks {n} still {}",
                r.length(),
                r.channels[0].mesh.len(),
                r.channels[0].grid.rests()
            );
        }
    }
    #[test]
    fn scratch_cost() {
        for (name, length, w, fall) in [
            ("160 m", 160., [5., 6.], 1.),
            ("500 m", 500., [4., 9.], 3.),
            ("2 km", 2000., [2.5, 20.], 12.),
        ] {
            let st = long(length, w, fall, 15.);
            let bed = |p: Vec3| p.y - 0.8 + 0.1 * (p.z * 3.).sin();
            let t = std::time::Instant::now();
            let mut r = River::over_bed(&st, Some(&bed)).unwrap();
            let made = t.elapsed();
            let mut ticks: Vec<f32> = (0..1200)
                .map(|_| {
                    let t = std::time::Instant::now();
                    r.advance(1. / 60.);
                    t.elapsed().as_secs_f32() * 1e3
                })
                .collect();
            let still = r.channels[0].grid.rests();
            eprintln!(
                "AWAKE {name} {} of {}",
                r.channels[0].grid.stirred(),
                r.channels[0]
                    .mesh
                    .len()
                    .div_ceil(super::super::shallow::BLOCK)
            );
            ticks.sort_by(f32::total_cmp);
            let t = std::time::Instant::now();
            for _ in 0..100 {
                std::hint::black_box(r.clone());
            }
            let copy = t.elapsed() / 100;
            let c = &r.channels[0];
            let (n, f) = (c.mesh.len(), c.grid.count_faces());
            let fixed = n * (8 + 1 + std::mem::size_of::<Bed>() + 4) + f * 16;
            let live = n * (std::mem::size_of::<Cell>() + 4);
            let mut sizes = std::collections::BTreeMap::new();
            for i in 0..n {
                *sizes.entry((c.mesh.size(i) * 100.) as i32).or_insert(0) += 1;
            }
            eprintln!(
                "COST {name}: cells {n} faces {f} made {made:?} tick p50 {:.2} p95 {:.2} ms still {still} copy {copy:?} fixed {} KB live {} KB saved {} KB sizes cm {sizes:?}",
                ticks[600],
                ticks[1140],
                fixed / 1024,
                live / 1024,
                n * 12 / 1024
            );
        }
    }
    #[test]
    fn scratch_time() {
        let st = long(800., [2.5, 12.], 6., 25.);
        let mut r = River::over_bed(&st, Some(&|p| p.y - 0.8 + 0.02 * (p.z * 3.).sin())).unwrap();
        let t = std::time::Instant::now();
        for _ in 0..600 {
            r.advance(1. / 60.);
        }
        eprintln!(
            "TIME {} cells {:?}",
            r.channels[0].mesh.len(),
            t.elapsed() / 600
        );
    }
    /// The acceptance case: one smooth 800 m river, 8 m wide, laid at four angles.
    #[test]
    fn scratch_still() {
        for rocks in [false, true] {
            for degrees in [0.0f32, 15., 30., 45.] {
                let turn = Vec2::from_angle(degrees.to_radians());
                let st: Vec<Station> = (0..=40)
                    .map(|i| {
                        let p = turn.rotate(Vec2::new(6. * i as f32, 0.));
                        Station {
                            at: Vec3::new(p.x, 5., p.y),
                            width: 8.,
                            speed: 0.,
                            white: 0.,
                            depth: 0.84,
                            flow: None,
                        }
                    })
                    .collect();
                let bed = |p: Vec3| {
                    let q = (-turn.perp()).perp_dot(p.xz());
                    let along = turn.dot(p.xz());
                    let off = turn.perp_dot(p.xz()) / 4.;
                    let _ = q;
                    let rock = if rocks {
                        1.2 * ((along * 0.9).sin() * (off * 4.4 + 0.4 * along).sin() - 0.4).max(0.)
                    } else {
                        0.
                    };
                    5. - 0.84 * (1. - off * off) + rock + 0.1 * (along * 0.2).sin()
                };
                let mut r = River::over_bed(&st, Some(&bed)).unwrap();
                let state = |r: &River| {
                    let c = &r.channels[0];
                    let (mut v, mut u, mut lo, mut hi) = (0.0f64, 0.0f32, f32::MAX, f32::MIN);
                    for i in 0..c.mesh.len() {
                        if c.grid.accepts_impulse(i) {
                            let cell = c.grid.cells[i];
                            v += f64::from(cell.depth) * f64::from(c.grid.area(i));
                            u = u.max(cell.velocity().length());
                            lo = lo.min(cell.bed + cell.depth);
                            hi = hi.max(cell.bed + cell.depth);
                        }
                    }
                    (v, u, lo, hi)
                };
                for _ in 0..3600 {
                    r.advance(1. / 60.);
                }
                let calm = state(&r);
                // Closed at both ends, then stirred.
                let c = &mut r.channels[0];
                c.grid.set_fluid(
                    c.inlet
                        .iter()
                        .map(|x| x.0)
                        .chain(c.outlet.iter().map(|x| x.0))
                        .collect::<Vec<_>>(),
                );
                let before = state(&r);
                for k in 1..8 {
                    r.apply_impulse(
                        turn.rotate(Vec2::new(30. * k as f32, 0.5)),
                        Vec2::new(6., 4.),
                    );
                }
                let mut fastest = 0.0f32;
                for _ in 0..3600 {
                    r.advance(1. / 60.);
                    fastest = fastest.max(state(&r).1);
                }
                let after = state(&r);
                eprintln!(
                    "STILL rocks {rocks} {degrees}: 60 s calm speed {:.2e} levels {:.2e}..{:.2e} | stirred to {fastest:.2} m/s, volume {:.4} -> {:.4} ({:+.2e})",
                    calm.1,
                    calm.2,
                    calm.3,
                    before.0,
                    after.0,
                    after.0 / before.0 - 1.
                );
            }
        }
    }
    #[test]
    fn scratch_rocks() {
        let st = long(800., [2.5, 12.], 6., 25.);
        go("800 m 2.5-12", &st);
    }
    #[test]
    fn scratch_angles() {
        let seconds: usize = std::env::var("SECONDS_RUN").map_or(600, |v| v.parse().unwrap());
        for degrees in [0.0f32, 15., 30., 45.] {
            let turn = Vec2::from_angle(degrees.to_radians());
            let st: Vec<Station> = long(800., [8., 8.], 6., 0.)
                .into_iter()
                .map(|s| {
                    let p = turn.rotate(s.at.xz());
                    Station {
                        at: Vec3::new(p.x, s.at.y, p.y),
                        ..s
                    }
                })
                .collect();
            let (start, way) = (st[0].at.xz(), (st[1].at - st[0].at).xz().normalize());
            let bed = |p: Vec3| {
                let along = (p.xz() - start).dot(way);
                let off = (p.xz() - start).perp_dot(way) / (0.5 * st[0].width);
                st[0].at.y - 6. * along / 800. - st[0].depth * (1. - off * off)
            };
            let mut r = River::over_bed(&st, Some(&bed)).unwrap();
            let clock = std::time::Instant::now();
            for _ in 0..seconds * 60 {
                r.advance(1. / 60.);
            }
            let tick = clock.elapsed().as_secs_f32() * 1e3 / (seconds * 60) as f32;
            let c = &r.channels[0];
            let mut bins = vec![[0.0f64; 2]; 100];
            for i in 0..c.mesh.len() {
                if !c.grid.accepts_impulse(i) {
                    continue;
                }
                let Some((_, w)) = r.project(r.grid_origin + c.grid.middle(i), c.segments.clone())
                else {
                    continue;
                };
                let cell = c.grid.cells[i];
                let area = f64::from(c.grid.area(i));
                let b = &mut bins[(w.along / 8.0) as usize % 100];
                b[0] += area * f64::from(cell.bed + cell.depth + r.points[0].y - w.level);
                b[1] += area;
            }
            let worst = bins
                .iter()
                .enumerate()
                .filter(|(_, b)| b[1] > 0.)
                .map(|(k, b)| (b[0] / b[1], k * 8))
                .max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
                .unwrap();
            eprintln!(
                "LEVELS {degrees} cm {}",
                bins.iter()
                    .map(|b| if b[1] > 0. {
                        format!("{:.0}", 100. * b[0] / b[1])
                    } else {
                        "-".into()
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let q: Vec<f32> = (1..10)
                .map(|k| {
                    let mark = f64::from(k as f32 * 80.);
                    c.grid.through(9.81, |i| {
                        r.project(r.grid_origin + c.grid.middle(i), c.segments.clone())
                            .map(|(_, w)| w.along > mark)
                    })
                })
                .collect();
            eprintln!(
                "ANGLE {degrees} cells {} tick {tick:.3} ms still {} worst level {:+.3} m at {} m, want {:.2} flow {q:.2?} down/up {:.4}",
                c.mesh.len(),
                c.grid.rests(),
                worst.0,
                worst.1,
                st[0].flow.unwrap(),
                q[8] / q[0]
            );
        }
    }
    #[test]
    fn scratch_long() {
        let turn = |st: Vec<Station>| {
            st.into_iter()
                .map(|s| Station {
                    at: Vec3::new(
                        0.7071 * (s.at.x - s.at.z),
                        s.at.y,
                        0.7071 * (s.at.x + s.at.z),
                    ),
                    ..s
                })
                .collect::<Vec<_>>()
        };
        go(
            "smooth 800 diagonal even",
            &turn(long(800., [8., 8.], 6., 0.)),
        );
        go("smooth 800 bends even", &long(800., [8., 8.], 6., 25.));
        go("800 m 2.5-12", &long(800., [2.5, 12.], 6., 25.));
        go("smooth 800 m 2.5-12", &long(800., [2.5, 12.], 6., 25.));
        return;
        go("diagonal 60x6", &turn(long(60., [6., 6.], 0.3, 0.)));
        go("straight 60x6", &long(60., [6., 6.], 0.3, 0.));
        go("800 m 2.5-12", &long(800., [2.5, 12.], 6., 25.));
        go("smooth 800 m 2.5-12", &long(800., [2.5, 12.], 6., 25.));
        return;
        go("smooth 5 km 2.5-40", &long(5000., [2.5, 40.], 30., 25.));
        go("5 km 2.5-40", &long(5000., [2.5, 40.], 30., 25.));
    }
}
