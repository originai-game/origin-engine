//! Shape casts that hold on wide shapes. parry's cast walks towards the
//! impact by directions it takes from points of both shapes. The wider a
//! floor, the further the rounding of such a direction lifts or drops its far
//! corners, by decimetres at a kilometre; the walk then finds no better
//! point, stops early and answers late: a capsule 1 mm above the floor is
//! told it has 10 cm to fall. Over a floor's middle it can miss altogether.
//! Only what lies near the sweep can stop it, so a wide shape is cast against
//! as its part there, which is small.

use super::{ShapeCastOptions, parry, rp};
use parry::query::{
    ClosestPoints, Contact, DefaultQueryDispatcher, NonlinearRigidMotion, QueryDispatcher,
    ShapeCastHit, ShapeDistance, ShapeIntersection, Unsupported, details,
};

/// A shape longer than this, in metres, is cut down to its part near the
/// sweep. parry's rare misses over a face's middle start below that, but a
/// smaller shape is already about as small as its part.
const WIDE: f32 = 7.0;
/// How far past the sweep that part reaches.
const MARGIN: f32 = 2.0;
/// How much farther it reaches on the far side of each axis. parry's walk can
/// miss a face, or fail an assertion, when it starts within a hair of the
/// face's middle, so the sweep never stands there.
const ASKEW: [f32; 3] = [1.5, 1.0, 0.5];
/// How much sooner than they need, in metres, two shapes are taken to touch.
const TOUCH: f32 = 1e-2;
/// How far before that a long sweep is taken up.
const RUN_UP: f32 = 1.0;

/// parry's queries, with the shape casts above.
pub(crate) struct Sweeps;

/// What `filter` keeps of the world's colliders, to cast shapes against.
pub(crate) fn sweeps<'a>(
    world: &'a rp::PhysicsWorld,
    filter: rp::QueryFilter<'a>,
) -> rp::QueryPipeline<'a> {
    world
        .broad_phase
        .as_query_pipeline(&Sweeps, &world.bodies, &world.colliders, filter)
}

/// What a sweep can meet of a wide box, triangle or segment.
enum Near {
    Nothing,
    Part {
        shape: rp::SharedShape,
        /// Where the part stands, in the whole shape's frame.
        at: rp::Vector,
        /// The shapes stay apart until after this time.
        since: f32,
    },
}

/// The times at which the mover's box can overlap a shape.
struct Window {
    since: f32,
    until: f32,
}

impl Window {
    /// Keeps the times at which `[lo, hi]`, moving at `speed`, overlaps
    /// `[from, to]`.
    fn cross(&mut self, [lo, hi]: [f32; 2], speed: f32, [from, to]: [f32; 2]) {
        if speed == 0.0 {
            if hi < from || lo > to {
                self.until = -1.0;
            }
            return;
        }
        let (a, b) = ((from - hi) / speed, (to - lo) / speed);
        self.since = self.since.max(a.min(b));
        self.until = self.until.min(a.max(b));
    }
}

/// `None` for a shape cast against as it is.
fn near(
    shape: &dyn rp::Shape,
    pos12: &rp::Pose,
    vel12: rp::Vector,
    mover: &dyn rp::Shape,
    options: &ShapeCastOptions,
) -> Option<Near> {
    let round = shape.as_round_cuboid();
    let cuboid = shape.as_cuboid().or(round.map(|r| &r.inner_shape));
    let triangle = shape.as_triangle();
    let segment = shape.as_segment();
    if cuboid.is_none() && triangle.is_none() && segment.is_none() {
        return None;
    }
    let bounds = cuboid.map_or_else(
        || shape.compute_local_aabb(),
        |c| rp::Aabb::new(-c.half_extents, c.half_extents),
    );
    if bounds.extents().max_element() <= WIDE {
        return None;
    }
    let start = mover.compute_aabb(pos12);
    let border = round.map_or(0.0, |r| r.border_radius);
    // A mover that starts inside a solid is pushed out by its nearest face.
    // The part's cut faces are farther than the margin; past that depth they
    // could be nearer than a true one, so the solid stays whole.
    if cuboid.is_some() {
        let out = (start.maxs - bounds.mins).min(bounds.maxs - start.mins);
        if out.min_element() + border >= MARGIN {
            return None;
        }
    }
    let reach = TOUCH + border + options.target_distance;
    let mut window = Window {
        since: 0.0,
        until: options.max_time_of_impact,
    };
    for i in 0..super::DIM {
        window.cross(
            [start.mins[i], start.maxs[i]],
            vel12[i],
            [bounds.mins[i] - reach, bounds.maxs[i] + reach],
        );
    }
    // A slope's box is as tall as the slope; its plane is met at one height.
    let edges = match (triangle, segment) {
        (Some(t), _) => Some((t.a, t.b - t.a, t.c - t.a)),
        (_, Some(s)) => Some((s.a, s.b - s.a, rp::Vector::ZERO)),
        _ => None,
    };
    if let Some((a, e1, e2)) = edges {
        let x = e1.normalize_or_zero();
        let y = (e2 - x * e2.dot(x)).normalize_or_zero();
        let across = vel12 - x * vel12.dot(x);
        let across = across - y * across.dot(y);
        if across.length_squared() > 1e-4 * vel12.length_squared() {
            let up = across.normalize();
            let middle = (start.center() - a).dot(up);
            let half = start.half_extents().dot(up.abs());
            window.cross(
                [middle - half, middle + half],
                vel12.dot(up),
                [-reach, reach],
            );
        }
    }
    if window.since > window.until {
        return Some(Near::Nothing);
    }
    let (from, to) = (vel12 * window.since, vel12 * window.until);
    let past = rp::Vector::splat(MARGIN + reach);
    let lo = (start.mins + from.min(to) - past).max(bounds.mins);
    let mut hi = start.maxs + from.max(to) + past;
    for i in 0..super::DIM {
        hi[i] += ASKEW[i];
    }
    let hi = hi.min(bounds.maxs);
    let (at, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    let part = if cuboid.is_some() {
        let part = rp::Cuboid::new(half);
        Some(match round {
            Some(r) => rp::SharedShape::new(rp::RoundCuboid {
                inner_shape: part,
                border_radius: r.border_radius,
            }),
            None => rp::SharedShape::new(part),
        })
    } else if let Some(t) = triangle {
        corners([t.a, t.b, t.c], heights(t), at, half)
            .map(|[a, b, c]| rp::SharedShape::triangle(a, b, c))
    } else {
        let s = segment?;
        let along = s.b - s.a;
        let up = along / along.length_squared();
        corners([s.a, s.b], [-up, up], at, half).map(|[a, b]| rp::SharedShape::segment(a, b))
    };
    Some(part.map_or(Near::Nothing, |shape| Near::Part {
        shape,
        at,
        since: window.since,
    }))
}

/// For each corner, the direction its weight (barycentric coordinate) grows
/// in, per metre.
fn heights(t: &rp::Triangle) -> [rp::Vector; 3] {
    let up = |p: rp::Vector, a: rp::Vector, b: rp::Vector| {
        let side = b - a;
        let h = p - a;
        let h = h - side * (h.dot(side) / side.length_squared());
        h / h.length_squared()
    };
    [up(t.a, t.b, t.c), up(t.b, t.c, t.a), up(t.c, t.a, t.b)]
}

/// The corners, from `centre`, of the smallest shape like the one given that
/// holds all of it within `half` of `centre`: every weight is at least its
/// least value there. `None` when there is nothing.
fn corners<const N: usize>(
    corners: [rp::Vector; N],
    up: [rp::Vector; N],
    centre: rp::Vector,
    half: rp::Vector,
) -> Option<[rp::Vector; N]> {
    let from = corners.map(|p| p - centre);
    let mut least = [0.0f32; N];
    for i in 0..N {
        let weight = 1.0 - from[i].dot(up[i]) - up[i].abs().dot(half);
        // A degenerate shape has no weights; it stays whole.
        least[i] = weight.max(0.0);
    }
    let spare = 1.0 - least.iter().sum::<f32>();
    if spare <= 0.0 {
        return None;
    }
    let base = (0..N).fold(rp::Vector::ZERO, |sum, i| sum + from[i] * least[i]);
    Some(from.map(|p| base + p * spare))
}

impl QueryDispatcher for Sweeps {
    fn cast_shapes(
        &self,
        pos12: &rp::Pose,
        vel12: rp::Vector,
        g1: &dyn rp::Shape,
        g2: &dyn rp::Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        if let Some(field) = g1.as_heightfield() {
            return details::cast_shapes_heightfield_shape(self, pos12, vel12, field, g2, options);
        }
        if let Some(parts) = g1.as_composite_shape() {
            return Ok(details::cast_shapes_composite_shape_shape(
                self, pos12, vel12, parts, g2, options,
            ));
        }
        match near(g1, pos12, vel12, g2, &options) {
            None => DefaultQueryDispatcher.cast_shapes(pos12, vel12, g1, g2, options),
            Some(Near::Nothing) => Ok(None),
            Some(Near::Part { shape, at, since }) => {
                // A long way to go is as wide as the floor was: start close.
                let since = (since - RUN_UP / vel12.length()).max(0.0);
                let from =
                    rp::Pose::from_parts(pos12.translation - at + vel12 * since, pos12.rotation);
                let options = ShapeCastOptions {
                    max_time_of_impact: options.max_time_of_impact - since,
                    ..options
                };
                let hit = DefaultQueryDispatcher.cast_shapes(
                    &from,
                    vel12,
                    shape.as_ref(),
                    g2,
                    options,
                )?;
                Ok(hit.map(|hit| ShapeCastHit {
                    time_of_impact: hit.time_of_impact + since,
                    ..hit.transform1_by(&rp::Pose::from_translation(at))
                }))
            }
        }
    }

    fn intersection_test(
        &self,
        pos12: &rp::Pose,
        g1: &dyn rp::Shape,
        g2: &dyn rp::Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(pos12, g1, g2)
    }

    fn distance(
        &self,
        pos12: &rp::Pose,
        g1: &dyn rp::Shape,
        g2: &dyn rp::Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(pos12, g1, g2)
    }

    fn contact(
        &self,
        pos12: &rp::Pose,
        g1: &dyn rp::Shape,
        g2: &dyn rp::Shape,
        prediction: f32,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(pos12, g1, g2, prediction)
    }

    fn closest_points(
        &self,
        pos12: &rp::Pose,
        g1: &dyn rp::Shape,
        g2: &dyn rp::Shape,
        max_dist: f32,
    ) -> Result<ClosestPoints, Unsupported> {
        DefaultQueryDispatcher.closest_points(pos12, g1, g2, max_dist)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion1: &NonlinearRigidMotion,
        g1: &dyn rp::Shape,
        motion2: &NonlinearRigidMotion,
        g2: &dyn rp::Shape,
        start_time: f32,
        end_time: f32,
        stop_at_penetration: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            motion1,
            g1,
            motion2,
            g2,
            start_time,
            end_time,
            stop_at_penetration,
        )
    }
}
