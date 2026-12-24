//! The solids and container sides near a fluid's particles, as the density
//! projection meets them.
//!
//! A particle by a solid has no neighbours in it, so by its own count it
//! holds less than at rest: fluid crowds onto the surface and passes little
//! of its pressure on. A wall therefore counts as fluid at rest behind its
//! surface ([`Backing`]), and what pressure pushes a particle off it with
//! pushes the body back, by its own mass ([`Mover`]).

use super::solve::Point;
use crate::xpbd::{SolidBody, Solids};
use og_core::glam::Vec3;

/// The surface by one particle, taken as the plane through its nearest point.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wall {
    pub particle: usize,
    pub normal: Vec3,
    pub point: Vec3,
    pub velocity: Vec3,
    /// Its dynamic body, in the step's movers.
    pub mover: Option<usize>,
    /// The inverse mass of that body at `point` along `normal`.
    pub give: f32,
    /// How far this substep's projection has moved the particle off it.
    pub push: f32,
    /// Of that, in the last pass.
    pub step: f32,
    /// A collider's, not a side of the container.
    pub solid: bool,
}

impl Wall {
    /// How far `p` stands off it once it has moved for `dt`.
    pub fn gap(&self, p: Vec3, movers: &[Mover], dt: f32) -> f32 {
        let own = self.mover.map_or(Vec3::ZERO, |m| movers[m].at(self.point));
        (p - self.point - (self.velocity + own) * dt).dot(self.normal)
    }
}

/// A dynamic body the fluid pushes, with the velocity it has given it so far
/// this tick.
#[derive(Clone)]
pub(super) struct Mover {
    pub entity: u64,
    solid: SolidBody,
    linear: Vec3,
    angular: Vec3,
    /// How many particles share it this substep, each moving it by that much
    /// of its mass: together they never move it further than one would.
    pub sharing: f32,
}

impl Mover {
    fn at(&self, q: Vec3) -> Vec3 {
        self.linear + self.angular.cross(q - self.solid.com)
    }
    pub fn push(&mut self, q: Vec3, impulse: Vec3) {
        self.linear += impulse * self.solid.inverse_mass;
        self.angular += self.solid.inverse_inertia * (q - self.solid.com).cross(impulse);
    }
}

/// Finds every wall within `reach` of each particle, in particle order.
#[allow(clippy::too_many_arguments)]
pub(super) fn find<V: Point>(
    positions: &[V],
    depth: f32,
    reach: f32,
    dt: f32,
    sides: impl Fn(usize) -> (V, V) + Sync + Send,
    solids: &dyn Solids,
    movers: &mut Vec<Mover>,
    walls: &mut Vec<Wall>,
) {
    walls.clear();
    let found = crate::lanes::map_ranges(positions.len(), V::grain(), |range| {
        let mut out = Vec::new();
        solids.surfaces(
            &mut range.clone().map(|i| positions[i].world(depth)),
            reach,
            &mut |k, s| out.push((range.start + k, s)),
        );
        out
    });
    for (particle, s) in found.into_iter().flatten() {
        let mover = s.body.and_then(|entity| {
            movers.iter().position(|m| m.entity == entity).or_else(|| {
                movers.push(Mover {
                    entity,
                    solid: solids.body(entity)?,
                    linear: Vec3::ZERO,
                    angular: Vec3::ZERO,
                    sharing: 0.0,
                });
                Some(movers.len() - 1)
            })
        });
        let give = mover.map_or(0.0, |m| {
            let b = &movers[m].solid;
            let turn = (s.point - b.com).cross(s.normal);
            (b.inverse_mass * s.normal).dot(s.normal) + turn.dot(b.inverse_inertia * turn)
        });
        walls.push(Wall {
            particle,
            normal: s.normal,
            point: s.point,
            velocity: s.velocity,
            mover,
            give,
            push: 0.0,
            step: 0.0,
            solid: true,
        });
    }
    let solid = walls.len();
    for (particle, p) in positions.iter().enumerate() {
        let (centre, half) = sides(particle);
        for axis in 0..V::AXES {
            if half[axis] <= 0.0 {
                continue;
            }
            for side in [-1.0f32, 1.0] {
                let mut point = *p;
                point[axis] = centre[axis] + side * half[axis];
                if (point[axis] - p[axis]) * side < reach {
                    let mut normal = V::ZERO;
                    normal[axis] = -side;
                    walls.push(Wall {
                        particle,
                        normal: normal.world(0.0),
                        point: point.world(depth),
                        velocity: Vec3::ZERO,
                        mover: None,
                        give: 0.0,
                        push: 0.0,
                        step: 0.0,
                        solid: false,
                    });
                }
            }
        }
    }
    if solid > 0 && solid < walls.len() {
        walls.sort_by_key(|w| w.particle);
    }
    for m in movers.iter_mut() {
        m.sharing = 0.0;
    }
    for w in walls.iter() {
        if let Some(m) = w.mover
            && w.gap(positions[w.particle].world(depth), movers, dt) < reach * SHARING
        {
            movers[m].sharing += 1.0;
        }
    }
}

/// How near a body, of the reach of its walls, a particle shares it: the
/// layer that touches it.
const SHARING: f32 = 0.6;

/// What the fluid at rest behind a wall adds to a particle's count, by how
/// far the particle stands off the wall: layers one spacing apart, the first
/// half a spacing in, each averaged over its plane.
#[derive(Debug, Default)]
pub(super) struct Backing {
    key: Option<(usize, u32)>,
    table: Vec<Behind>,
}

/// In units of the interaction radius.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Behind {
    /// The poly6 count.
    pub count: f32,
    /// How steeply that falls on the way out.
    pub fall: f32,
    /// The spiky gradient's pull along the normal.
    pub pull: f32,
}

/// Room for what the swept ball and rounding add to where a particle goes.
pub(super) const SLACK: f32 = 2e-3;

const STEPS: usize = 128;

impl Backing {
    /// For a fluid resting `spacing` radii apart.
    pub fn build(&mut self, axes: usize, spacing: f32) {
        let key = Some((axes, spacing.to_bits()));
        if self.key == key {
            return;
        }
        self.key = key;
        self.table.clear();
        self.table.extend((0..=STEPS).map(|k| {
            let mut sum = Behind::default();
            let mut x = k as f32 / STEPS as f32 + 0.5 * spacing;
            while x < 1.0 {
                let layer = Behind::layer(axes, x);
                let area = if axes == 3 {
                    spacing * spacing
                } else {
                    spacing
                };
                sum.count += layer.count / area;
                sum.fall += layer.fall / area;
                sum.pull += layer.pull / area;
                x += spacing;
            }
            sum
        }));
    }

    /// At `gap` radii off the wall; inside it, as at its surface.
    pub fn at(&self, gap: f32) -> Behind {
        let x = gap.max(0.0) * STEPS as f32;
        if x >= STEPS as f32 {
            return Behind::default();
        }
        let (k, t) = (x as usize, x.fract());
        let (a, b) = (self.table[k], self.table[k + 1]);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Behind {
            count: mix(a.count, b.count),
            fall: mix(a.fall, b.fall),
            pull: mix(a.pull, b.pull),
        }
    }
}

impl Behind {
    /// One particle per unit area (length in 2D) over the plane `x` away:
    /// the kernels of [`super::solve`] integrated across it.
    fn layer(axes: usize, x: f32) -> Behind {
        use std::f32::consts::PI;
        let q = 1.0 - x * x;
        if axes == 3 {
            let near = 1.0 - x;
            return Behind {
                count: PI * 0.25 * q * q * q * q,
                fall: 2.0 * PI * x * q * q * q,
                pull: 2.0 * PI * x * near * near * near,
            };
        }
        // The pull has no short closed form: the midpoint rule along the line.
        const PARTS: usize = 32;
        let half = q.sqrt();
        let pull: f32 = (0..PARTS)
            .map(|k| {
                let y = half * (k as f32 + 0.5) / PARTS as f32;
                let r = (x * x + y * y).sqrt();
                3.0 * (1.0 - r) * (1.0 - r) * x / r
            })
            .sum();
        Behind {
            count: 32.0 / 35.0 * q * q * q * half,
            fall: 6.4 * x * q * q * half,
            pull: 2.0 * pull * half / PARTS as f32,
        }
    }
}
