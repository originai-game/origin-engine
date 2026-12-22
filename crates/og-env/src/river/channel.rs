//! Hydraulic adjustment of the authored discharge. Each continuous reach
//! has its own bed and end stages: never put the lip and the pool in one
//! column. Physics advances the grid; drawing reads a tick snapshot.

use super::shallow::{Cell, Grid, Transfer};
use super::{River, RiverPoint};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;
use std::sync::Arc;

/// The least column with a surface of its own (m). A thinner one only wets
/// the ground it drains from.
const FILM: f32 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Channel {
    pub segments: Range<usize>,
    first: Vec2,
    spacing: f32,
    columns: usize,
    pub(super) grid: Grid,
    initial_depth: Arc<[Option<f32>]>,
    terrain: bool,
    inlet: Vec<(usize, f32)>,
    outlet: Vec<(usize, f32)>,
    pub(super) flight_time: f32,
    pub(super) airborne: Vec<(f32, Transfer)>,
    pub(super) discharge: Option<f32>,
}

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
        let strips = (river.widths[lip] / upper.spacing).round() as usize;
        upper.grid.escaped.resize(strips, 0.0);
        for &(j, across) in &upper.outlet {
            let strip = (0.5 * (across + 1.0) * strips as f32) as usize;
            upper.grid.set_outfall(j, strip.min(strips - 1));
        }
        for &(j, _) in &lower.inlet {
            lower.grid.set_fluid(j);
        }
        upper.flight_time = (2.0 * (river.points[lip].y - river.points[lip + 1].y) / 9.81).sqrt();
    }
    channels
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
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = -lo;
        let mut width = f32::INFINITY;
        for i in a..=b {
            let p = river.points[i].xz() - river.grid_origin;
            let half = Vec2::splat(0.5 * river.widths[i]);
            lo = lo.min(p - half);
            hi = hi.max(p + half);
            width = width.min(river.widths[i]);
        }
        // Keep the solve bounded even for terrain-scale rivers. Do not
        // model a channel as disconnected puddles below four cells across.
        let size = hi - lo;
        let spacing = (width / 16.0)
            .max(size.max_element() / 256.0)
            .max((size.x * size.y / 16384.0).sqrt());
        if spacing > width * 0.25 || spacing <= 0.0 {
            return None;
        }
        let columns = (size.x / spacing).ceil() as usize + 2;
        let rows = (size.y / spacing).ceil() as usize + 2;
        let first = lo - Vec2::splat(0.5 * spacing);
        let mut grid = Grid::new(columns, rows, spacing);
        let mut inlet = Vec::new();
        let mut outlet = Vec::new();
        let resolved = river.along[b] - river.along[a] > 3.0 * f64::from(spacing);
        let mut initial_depth = Vec::with_capacity(grid.cells.len());
        let mut speed = 0.0_f32;
        for i in 0..grid.cells.len() {
            let offset = Vec2::new((i % columns) as f32, (i / columns) as f32);
            let p = river.grid_origin + (first + offset * spacing);
            let Some((_, water)) = river.project(p, segments.clone()) else {
                grid.set_wall(i);
                initial_depth.push(None);
                continue;
            };
            let level = water.level - points[0].y;
            let ground = bed.map(|height| height(Vec3::new(p.x, water.level, p.y)));
            let depth = ground.map_or(water.depth, |ground| (water.level - ground).max(0.0));
            if depth == 0.0 {
                grid.set_wall(i);
                grid.cells[i].bed = ground.map_or(level, |ground| ground - points[0].y);
                initial_depth.push(Some(0.0));
                continue;
            }
            grid.cells[i] = Cell {
                bed: level - depth,
                depth,
                momentum: water.velocity * depth,
            };
            if water.along - river.along[a] < f64::from(spacing) {
                grid.set_reservoir(i);
                if resolved {
                    inlet.push((i, depth));
                }
            } else if river.along[b] - water.along < f64::from(spacing) {
                grid.set_reservoir(i);
                if resolved {
                    outlet.push((i, water.across));
                }
            }
            initial_depth.push(Some(depth));
            speed = speed.max(water.velocity.length() + (9.81 * depth).sqrt());
        }
        // Advance one transverse characteristic crossing. This is an
        // initial condition, not a claim of steady-state convergence.
        if speed > 0.0 {
            for _ in 0..2 {
                grid.step(0.5 * width / speed, 9.81);
            }
        }
        let receiving_volume =
            inlet.iter().map(|(_, depth)| depth).sum::<f32>() * spacing * spacing;
        for (_, weight) in &mut inlet {
            *weight /= receiving_volume;
        }
        Some(Self {
            segments,
            first,
            columns,
            spacing,
            grid,
            initial_depth: initial_depth.into(),
            terrain: bed.is_some(),
            inlet,
            outlet,
            flight_time: 0.0,
            airborne: Vec::new(),
            discharge: None,
        })
    }

    pub(super) fn advance(&mut self, dt: f32, incoming: Transfer) -> Transfer {
        if incoming.volume > 0.0 {
            for &(i, weight) in &self.inlet {
                let cell = &mut self.grid.cells[i];
                cell.depth += incoming.volume * weight;
                cell.momentum += incoming.momentum * weight;
            }
        }
        let out = self.grid.step(dt, 9.81);
        if self.flight_time == 0.0 {
            return Transfer::default();
        }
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
        landed
    }

    /// The first of the four cells about `p` and how far `p` is past its
    /// middle, in cells.
    pub(super) fn among(&self, p: Vec2) -> (usize, Vec2) {
        let g = (p - self.first) / self.spacing;
        let base = g.floor();
        (base.y as usize * self.columns + base.x as usize, g - base)
    }

    fn stencil(&self, (first, f): (usize, Vec2)) -> [(usize, f32, Vec2); 4] {
        std::array::from_fn(|k| {
            let (x, y) = (k % 2, k / 2);
            let wx = [1.0 - f.x, f.x][x];
            let wy = [1.0 - f.y, f.y][y];
            let i = first + y * self.columns + x;
            let grad = Vec2::new(if x == 0 { -wy } else { wy }, if y == 0 { -wx } else { wx });
            (i, wx * wy, grad)
        })
    }

    pub(super) fn apply_impulse(&mut self, p: Vec2, impulse: Vec2) {
        // The transpose of sampling, renormalised over wet, mobile cells.
        // Grid momentum is per unit area and density, not velocity.
        let mut stencil = self.stencil(self.among(p));
        let mut weight = 0.0;
        for (i, w, _) in &mut stencil {
            if !self.grid.accepts_impulse(*i) {
                *w = 0.0;
            }
            weight += *w;
        }
        let density = impulse / (self.spacing * self.spacing);
        if weight > 0.0 && density.is_finite() {
            for (i, w, _) in stencil {
                if w > 0.0 {
                    self.grid.cells[i].momentum += density * (w / weight);
                }
            }
        }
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
        let up = i.wrapping_sub(self.columns);
        for j in [i.wrapping_sub(1), i + 1, up, i + self.columns] {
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
        let (x, y) = (i % self.columns, i / self.columns);
        let (mut sum, mut wet) = (0.0, 0.0);
        for row in y.saturating_sub(1)..=(y + 1).min(cells.len() / self.columns - 1) {
            for column in x.saturating_sub(1)..=(x + 1).min(self.columns - 1) {
                let near = cells[row * self.columns + column];
                if near.depth > FILM {
                    sum += near.bed + near.depth;
                    wet += 1.0;
                }
            }
        }
        (wet > 0.0).then(|| (sum / wet).min(cell.bed + cell.depth))
    }

    /// What cell `i` reads as, None outside the channel.
    pub(super) fn reading(&self, i: usize) -> Option<Reading> {
        let &Some(depth) = self.initial_depth.get(i)? else {
            return None;
        };
        let cell = self.water(i);
        Some(Reading {
            bed: cell.bed,
            depth: cell.depth,
            velocity: cell.velocity(),
            // Terrain channels solve the entire stage. Adding only a
            // depth correction to the analytic centreline reintroduces
            // its straight steps between cells, even in a level pool.
            rise: if self.terrain {
                self.stage(i)
            } else {
                Some(cell.depth - depth)
            },
        })
    }

    /// What every cell reads as.
    pub(super) fn readings(&self) -> Vec<Option<Reading>> {
        (0..self.grid.cells.len())
            .map(|i| self.reading(i))
            .collect()
    }

    /// The solved water at `among` ([`Channel::among`]) put into `water`,
    /// the course's there, the cells read by `read`.
    pub(super) fn sample(
        &self,
        among: (usize, Vec2),
        read: impl Fn(usize) -> Option<Reading>,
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
        for (i, w, grad) in self.stencil(among) {
            let Some(cell) = read(i) else { continue };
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
            water.slope += (grad_rise - grad_weight * (rise / weight)) / (weight * self.spacing);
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
            change += Vec2::new(b[1] - a[1], b[2] - a[2]) * c.spacing * c.spacing;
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
    for &(i, _) in &a.inlet {
        a.grid.set_fluid(i);
    }
    for &(i, _) in &b.outlet {
        b.grid.set_fluid(i);
    }
    let volume = |c: &Channel| {
        let spacing = f64::from(c.spacing);
        c.grid
            .cells
            .iter()
            .map(|cell| f64::from(cell.depth) * spacing * spacing)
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
