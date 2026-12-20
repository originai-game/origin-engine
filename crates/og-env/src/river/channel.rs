//! Hydraulic adjustment of the authored discharge. Each continuous reach
//! has its own bed and end stages: never put the lip and the pool in one
//! column. Physics advances the grid; drawing reads a tick snapshot.

use super::shallow::{Cell, Grid};
use super::{River, RiverPoint};
use og_core::glam::{Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Channel {
    pub segments: Range<usize>,
    first: Vec2,
    spacing: f32,
    columns: usize,
    pub(super) grid: Grid,
    initial_depth: Arc<[Option<f32>]>,
    terrain: bool,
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
        if bed.is_none()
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
            let depth = bed.map_or(water.depth, |height| {
                (water.level - height(Vec3::new(p.x, water.level, p.y))).max(0.0)
            });
            if depth == 0.0 {
                grid.set_wall(i);
                initial_depth.push(Some(0.0));
                continue;
            }
            grid.cells[i] = Cell {
                bed: level - depth,
                depth,
                momentum: water.velocity * depth,
            };
            let end_distance = (water.along - river.along[a]).min(river.along[b] - water.along);
            if end_distance < f64::from(spacing) {
                grid.set_reservoir(i);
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
        Some(Self {
            segments,
            first,
            columns,
            spacing,
            grid,
            initial_depth: initial_depth.into(),
            terrain: bed.is_some(),
        })
    }

    pub(super) fn advance(&mut self, dt: f32) {
        self.grid.step(dt, 9.81);
    }

    pub fn sample(&self, p: Vec2, water: &mut RiverPoint) {
        let g = (p - self.first) / self.spacing;
        let base = g.floor();
        let f = g - base;
        let mut weight = 0.0;
        let mut rise = 0.0;
        let mut column = 0.0;
        let mut grad_weight = Vec2::ZERO;
        let mut grad_rise = Vec2::ZERO;
        let mut velocity = Vec2::ZERO;
        for (y, wy) in [1.0 - f.y, f.y].into_iter().enumerate() {
            for (x, wx) in [1.0 - f.x, f.x].into_iter().enumerate() {
                let i = (base.y as usize + y) * self.columns + base.x as usize + x;
                if let Some(&Some(depth)) = self.initial_depth.get(i) {
                    let cell = self.grid.cells[i];
                    let dh = cell.depth - depth;
                    let grad =
                        Vec2::new(if x == 0 { -wy } else { wy }, if y == 0 { -wx } else { wx });
                    grad_weight += grad;
                    grad_rise += grad * dh;
                    weight += wx * wy;
                    column += wx * wy * depth;
                    rise += wx * wy * dh;
                    velocity += wx * wy * cell.velocity();
                }
            }
        }
        if weight > 0.0 {
            if self.terrain {
                water.depth = column / weight;
            }
            let delta = (rise / weight).max(-water.depth);
            // Differentiate the same interpolant, including the changing
            // weight where one or more neighbours are solid banks.
            water.slope += (grad_rise - grad_weight * (rise / weight)) / (weight * self.spacing);
            water.level += delta;
            water.depth += delta;
            water.velocity = if water.depth > 0.0 {
                velocity / weight
            } else {
                Vec2::ZERO
            };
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
