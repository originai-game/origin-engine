//! Sweep machinery of the continuous-collision pass: fast-collider descriptions,
//! per-pair time-of-impact casts (proxy sweeps + nonlinear fallback),
//! and the per-body continuous solve.

use crate::alloc_prelude::*;
use crate::dynamics::{IslandManager, RigidBody, RigidBodyHandle, RigidBodySet, SoftBodySet};
use crate::geometry::{Collider, ColliderHandle, ColliderSet};
use crate::math::{DIM, Pose, Real, Vector};
use crate::parry::bounding_volume::Aabb;
use crate::parry::bounding_volume::BoundingVolume;
use crate::parry::partitioning::Bvh;
use crate::pipeline::{ActiveHooks, PairFilterContext, PhysicsHooks};
use parry::query::sweep_toi::CORE_FRACTION;
use parry::query::sweep_toi::{
    Sweep, SweepCompositeFastShape, SweepToiStatus, ToiProxy, sweep_time_of_impact,
    sweep_time_of_impact_composite,
};
use parry::query::{NonlinearRigidMotion, QueryDispatcher};
use parry::shape::{Cuboid, Shape, TypedShape, VoxelState, VoxelType, Voxels};

/// Is `rb` a *fixed* CCD target? A parentless collider (`rb == None`) and a
/// `Fixed` parent body are both fixed. Kinematic and dynamic parents are not.
fn is_fixed_target(rb: Option<&RigidBody>) -> bool {
    rb.map(|b| b.is_fixed()).unwrap_or(true)
}

/// Is `co` a target of the automatic (non-bullet) tier: fixed geometry, plus the deformable
/// collision meshes of soft bodies (surfaces of no thickness, never swept, taken at their
/// start-of-step geometry).
fn is_auto_target(rb: Option<&RigidBody>, co: &Collider) -> bool {
    is_fixed_target(rb) || co.is_deformable_collider()
}

/// Is `rb` a bullet (a dynamic body with the full-CCD upgrade)? Bullets never sweep against
/// other bullets.
pub(super) fn is_bullet(rb: &RigidBody) -> bool {
    rb.is_dynamic() && rb.ccd.ccd_enabled
}

/// The target-selection rule for a fast body `rb1`: a non-bullet fast body only sweeps
/// against automatic targets (fixed geometry and soft-body meshes); a bullet sweeps against
/// every body type except other bullets.
fn tier_allows(rb1: &RigidBody, rb2: Option<&RigidBody>, co2: &Collider) -> bool {
    if is_bullet(rb1) {
        !rb2.map(is_bullet).unwrap_or(false)
    } else {
        is_auto_target(rb2, co2)
    }
}

/// Returns `true` if the user's `filter_contact_pair` hook rejected this pair. Mirrors the
/// narrow-phase filter in `NarrowPhase::compute_contacts` so CCD respects the same user-level
/// filtering (issue #754).
#[inline]
#[allow(clippy::too_many_arguments)]
fn pair_filtered_out_by_hooks(
    hooks: &dyn PhysicsHooks,
    bodies: &RigidBodySet,
    colliders: &ColliderSet,
    co1: &Collider,
    co2: &Collider,
    ch1: ColliderHandle,
    ch2: ColliderHandle,
    bh1: RigidBodyHandle,
    bh2: Option<RigidBodyHandle>,
) -> bool {
    let active_hooks = co1.flags.active_hooks | co2.flags.active_hooks;
    if !active_hooks.contains(ActiveHooks::FILTER_CONTACT_PAIRS) {
        return false;
    }
    let context = PairFilterContext {
        bodies,
        colliders,
        rigid_body1: Some(bh1),
        rigid_body2: bh2,
        collider1: ch1,
        collider2: ch2,
    };
    hooks.filter_contact_pair(&context).is_none()
}

/// og (PATCHED.md): a cylinder or a cone as it is swept, its rims as 16 corners each, within it
/// by up to 2% of its radius; without points for any other shape.
#[derive(Default)]
struct Rims {
    points: Vec<Vector>,
    radius: Real,
}

impl Rims {
    fn of(shape: &dyn Shape) -> Self {
        #[cfg(feature = "dim2")]
        {
            let _ = shape;
            Self::default()
        }
        #[cfg(feature = "dim3")]
        {
            let (radius, height, cone, border) = match shape.as_typed_shape() {
                TypedShape::Cylinder(c) => (c.radius, c.half_height, false, 0.0),
                TypedShape::Cone(c) => (c.radius, c.half_height, true, 0.0),
                TypedShape::RoundCylinder(r) => {
                    let c = &r.inner_shape;
                    (c.radius, c.half_height, false, r.border_radius)
                }
                TypedShape::RoundCone(r) => {
                    let c = &r.inner_shape;
                    (c.radius, c.half_height, true, r.border_radius)
                }
                _ => return Self::default(),
            };
            // A quarter of a rim of radius 1.
            const HALF: Real = core::f64::consts::FRAC_1_SQRT_2 as Real;
            const QUARTER: [(Real, Real); 4] = [
                (1.0, 0.0),
                (0.923_879_5, 0.382_683_43),
                (HALF, HALF),
                (0.382_683_43, 0.923_879_5),
            ];
            let mut points = Vec::with_capacity(32);
            for (x, z) in QUARTER.map(|(x, z)| (x * radius, z * radius)) {
                for (x, z) in [(x, z), (-z, x), (-x, -z), (z, -x)] {
                    points.push(Vector::new(x, -height, z));
                    if !cone {
                        points.push(Vector::new(x, height, z));
                    }
                }
            }
            if cone {
                points.push(Vector::new(0.0, height, 0.0));
            }
            Self {
                points,
                radius: border,
            }
        }
    }

    /// What `shape` is swept as, given its rims.
    fn proxy<'a>(&'a self, shape: &'a dyn Shape) -> Option<ToiProxy<'a>> {
        let own = || ToiProxy::from_points(&self.points, self.radius);
        ToiProxy::from_shape(shape).or_else(|| (!self.points.is_empty()).then(own))
    }
}

/// Is this shape one of the composite shapes handled by
/// [`sweep_time_of_impact_composite`]?
fn is_composite_shape(shape: &dyn Shape) -> bool {
    matches!(
        shape.as_typed_shape(),
        TypedShape::TriMesh(_)
            | TypedShape::Polyline(_)
            | TypedShape::HeightField(_)
            | TypedShape::Compound(_)
    )
}

/// Is this a shape the continuous phase never sweeps as the *fast* (moving) shape?
/// Mesh-like bodies rely on speculative contacts only. Also kept out of `ccd_thickness`:
/// a mesh's zero thickness would flag the body fast every step for nothing.
pub(crate) fn shape_never_ccd_swept(shape: &dyn Shape) -> bool {
    matches!(
        shape.as_typed_shape(),
        TypedShape::TriMesh(_)
            | TypedShape::Polyline(_)
            | TypedShape::HeightField(_)
            | TypedShape::Voxels(_)
    )
}

/// The pose a target collider holds during the continuous pass. Targets are stationary at
/// their end-of-step pose (static targets trivially; dynamic/kinematic targets of bullets
/// read the — possibly already clamped — solved `next_position`).
fn target_collider_pose(co: &Collider, rb: Option<&RigidBody>) -> Pose {
    match (rb, co.parent.as_ref()) {
        (Some(rb), Some(parent)) => rb.pos.next_position * parent.pos_wrt_parent,
        _ => co.pos.0,
    }
}

/// Iterates the enabled colliders whose broad-phase (swept) AABB intersects `aabb`. Queries the
/// BVH directly (not via `QueryPipeline`) so the closure stays `Sync` for the parallel per-body
/// sweeps; the CCD sites use the default, pass-everything query filter anyway.
fn intersect_swept_aabb<'a>(
    bvh: &'a Bvh,
    colliders: &'a ColliderSet,
    aabb: Aabb,
) -> impl Iterator<Item = (ColliderHandle, &'a Collider)> + 'a {
    bvh.leaves(move |node| node.aabb().intersects(&aabb))
        .filter_map(move |leaf| {
            // NOTE: do **not** recompute and check the latest collider AABB: checking only
            //       against the one in the BVH is what makes the query conservative (the
            //       leaves hold the swept AABBs).
            let (co, ch) = colliders.get_unknown_gen(leaf)?;
            Some((ch, co))
        })
}

/// The targets a fast body sweeps against. Non-bullets only hit automatic targets, so flat AABB
/// lists skip walking the shared BVH; bullets and fixed-heavy worlds use the full BVH.
#[derive(Copy, Clone)]
pub(super) enum CcdTargets<'a> {
    /// Flat lists of the automatic targets and their (slightly fattened) AABBs: the cached
    /// fixed colliders, and the soft-body collision meshes (rebuilt every step, as they deform).
    Lists {
        /// The fixed colliders.
        fixed: &'a [(ColliderHandle, Aabb)],
        /// The soft-body collision meshes.
        soft: &'a [(ColliderHandle, Aabb)],
    },
    /// The full broad-phase BVH.
    FullBvh(&'a Bvh),
}

/// Maximum number of fixed colliders stored in the flat list before falling back to the
/// full broad-phase BVH.
const FIXED_TARGETS_LIST_MAX: usize = 512;

/// Collects the enabled fixed-target colliders (parentless + attached to `Fixed` bodies),
/// AABBs fattened by the prediction (speculative) distance. Returns `None` when there are
/// more than [`FIXED_TARGETS_LIST_MAX`] of them.
pub(super) fn collect_fixed_targets(
    bodies: &RigidBodySet,
    colliders: &ColliderSet,
    prediction_distance: Real,
) -> Option<Vec<(ColliderHandle, Aabb)>> {
    let mut fixed = Vec::new();
    for (ch, co) in colliders.iter_enabled() {
        let rb = co.parent.and_then(|p| bodies.get(p.handle));
        if is_fixed_target(rb) {
            if fixed.len() == FIXED_TARGETS_LIST_MAX {
                return None;
            }
            let aabb = co.shape.compute_aabb(&co.pos).loosened(prediction_distance);
            fixed.push((ch, aabb));
        }
    }
    Some(fixed)
}

/// Collects the enabled soft-body collision meshes and their AABBs, fattened by the prediction
/// (speculative) distance. Rebuilt every step: unlike the fixed targets, a mesh deforms with its
/// particles without any scene change.
pub(super) fn collect_soft_targets(
    soft_bodies: &SoftBodySet,
    colliders: &ColliderSet,
    prediction_distance: Real,
) -> Vec<(ColliderHandle, Aabb)> {
    let mut soft = Vec::new();
    for (_, sb) in soft_bodies.iter() {
        for mesh in sb.meshes() {
            let ch = mesh.collider();
            let Some(co) = colliders.get(ch).filter(|co| co.is_enabled()) else {
                continue;
            };
            let aabb = co.shape.compute_aabb(&co.pos).loosened(prediction_distance);
            soft.push((ch, aabb));
        }
    }
    soft
}

/// A convex piece of the fast collider: its point-cloud proxy plus its own sweep (the
/// collider's sweep composed with the piece's local pose for compound children).
struct FastSubShape<'a> {
    proxy: ToiProxy<'a>,
    sweep: Sweep,
    /// The piece's centroid in its sweep's local frame, used for the initial-overlap core
    /// ball.
    local_centroid: Vector,
    /// The piece's smallest extent (inner radius).
    min_extent: Real,
}

/// How the continuous phase sweeps the fast collider's shape.
// Only ever a stack local, built once per fast collider per step: boxing the convex variant
// to even out the sizes would buy an allocation on that path and nothing else.
#[allow(clippy::large_enum_variant)]
enum FastShapeKind<'a> {
    /// A single convex point-cloud shape: the exact proxy sweep.
    Convex(FastSubShape<'a>),
    /// A compound: each point-cloud child sweeps independently, each running its own TOI.
    /// Children without a point-cloud proxy are skipped.
    Compound(Vec<FastSubShape<'a>>),
    /// Half-spaces, custom shapes: nonlinear shape-cast fallback.
    Nonlinear,
}

/// Description of the fast collider shared by all its pair casts.
struct FastColliderInfo<'a> {
    collider: &'a Collider,
    body: &'a RigidBody,
    kind: FastShapeKind<'a>,
}

impl<'a> FastColliderInfo<'a> {
    /// Builds the fast-collider description for a sweep from collider pose `start` to `end`, or
    /// `None` for never-swept shapes (meshes, heightfields, polylines, voxels — and compounds with
    /// no point-cloud child). `local_com` makes every sweep rotate about the true center of mass.
    fn new(
        collider: &'a Collider,
        rims: &'a [Rims],
        body: &'a RigidBody,
        start: &Pose,
        end: &Pose,
        local_com: Vector,
    ) -> Option<Self> {
        let shape = collider.shape.as_ref();
        if shape_never_ccd_swept(shape) {
            return None;
        }

        let kind = if let Some(proxy) = rims[0].proxy(shape) {
            FastShapeKind::Convex(FastSubShape {
                proxy,
                sweep: Sweep::from_poses(start, end, local_com),
                local_centroid: shape.mass_properties(1.0).local_com,
                min_extent: shape.ccd_thickness(),
            })
        } else if let TypedShape::Compound(compound) = shape.as_typed_shape() {
            let children: Vec<_> = compound
                .shapes()
                .iter()
                .zip(rims)
                .filter_map(|((child_pose, child_shape), rims)| {
                    let proxy = rims.proxy(child_shape.as_ref())?;
                    Some(FastSubShape {
                        proxy,
                        sweep: Sweep::from_poses(
                            &(*start * *child_pose),
                            &(*end * *child_pose),
                            child_pose.inverse_transform_point(local_com),
                        ),
                        local_centroid: child_shape.mass_properties(1.0).local_com,
                        min_extent: child_shape.ccd_thickness(),
                    })
                })
                .collect();
            if children.is_empty() {
                return None;
            }
            FastShapeKind::Compound(children)
        } else {
            FastShapeKind::Nonlinear
        };

        Some(Self {
            collider,
            body,
            kind,
        })
    }
}

/// A target collider's shape, classified once per pair before the per-piece casts.
// Stack-local per pair, like [`FastShapeKind`] — indirection would only add an allocation.
#[allow(clippy::large_enum_variant)]
enum TargetKind<'a> {
    /// Point-cloud target: the exact proxy-vs-proxy sweep.
    Proxy(ToiProxy<'a>),
    /// Composite target handled by [`sweep_time_of_impact_composite`].
    Composite,
}

/// A hit against a sensor (or a pair with mismatched solver groups), recorded during the
/// sweep for later intersection-event emission. Never clamps positions.
pub(super) struct PseudoHit {
    pub(super) ch1: ColliderHandle,
    pub(super) ch2: ColliderHandle,
    pub(super) fraction: Real,
}

/// Result of the continuous solve of one fast body.
pub(super) struct BodyContinuousResult {
    pub(super) handle: RigidBodyHandle,
    /// The earliest solid impact fraction in `[0, 1]`; `1.0` if the body sweeps freely.
    pub(super) fraction: Real,
    // og (PATCHED.md): where the body started as seen from what it hits.
    pub(super) start: Pose,
    pub(super) pseudo_hits: Vec<PseudoHit>,
}

/// Casts the fast collider against one target and returns the accepted impact fraction.
/// Solid pairs stop only at strictly >0 fractions (on initial overlap, a core ball is tried);
/// pseudo pairs (sensors, mismatched groups) report any genuine impact.
#[allow(clippy::too_many_arguments)]
fn cast_collider_pair(
    dispatcher: &dyn QueryDispatcher,
    fast: &FastColliderInfo,
    co2: &Collider,
    rb2: Option<&RigidBody>,
    max_fraction: Real,
    dt: Real,
    linear_slop: Real,
    is_pseudo: bool,
) -> Option<Real> {
    let target_pose = target_collider_pose(co2, rb2);

    let sub_shapes: &[FastSubShape] = match &fast.kind {
        FastShapeKind::Convex(sub) => core::slice::from_ref(sub),
        FastShapeKind::Compound(children) => children,
        FastShapeKind::Nonlinear => {
            return fallback_nonlinear_fraction(
                dispatcher,
                fast,
                co2,
                &target_pose,
                max_fraction,
                dt,
                is_pseudo,
            );
        }
    };

    let shape2 = co2.shape.as_ref();
    // og (PATCHED.md): voxels as the cubes on the way.
    if let Some(voxels) = shape2.as_voxels() {
        return cast_against_voxels(
            sub_shapes,
            voxels,
            &target_pose,
            max_fraction,
            linear_slop,
            is_pseudo,
        );
    }
    let rims2 = Rims::of(shape2);
    let target = match rims2.proxy(shape2) {
        Some(proxy) => TargetKind::Proxy(proxy),
        None if is_composite_shape(shape2) => TargetKind::Composite,
        // Targets with neither a point-cloud proxy nor a supported composite sweep
        // (custom shapes): one whole-collider nonlinear cast.
        None => {
            return fallback_nonlinear_fraction(
                dispatcher,
                fast,
                co2,
                &target_pose,
                max_fraction,
                dt,
                is_pseudo,
            );
        }
    };

    // Each accepted piece fraction tightens `max_fraction`, so the returned value is the
    // earliest impact across all the pieces (both the solid and pseudo accept conditions
    // only pass at or below the current bound).
    let mut best = None;
    let mut max_fraction = max_fraction;
    for sub in sub_shapes {
        if let Some(fraction) = cast_sub_shape(
            sub,
            &target,
            shape2,
            &target_pose,
            max_fraction,
            linear_slop,
            is_pseudo,
        ) {
            best = Some(fraction);
            max_fraction = fraction;
        }
    }
    best
}

/// og (PATCHED.md): [`cast_collider_pair`] against voxels: the first cube on the way that shows a
/// face the shape gets nearer to. The next cube of flat ground does not, and would else stop what
/// slides over it. What touches such a cube from the start is swept as a small ball about its
/// center, as against other shapes.
fn cast_against_voxels(
    sub_shapes: &[FastSubShape],
    voxels: &Voxels,
    pose: &Pose,
    mut max_fraction: Real,
    linear_slop: Real,
    is_pseudo: bool,
) -> Option<Real> {
    let inverse = pose.inverse();
    let cube = Cuboid::new(voxels.voxel_size() / 2.0);
    let mut best = None;
    for sub in sub_shapes {
        // The first impact before `max`, 0 for a cube touched already.
        let first = |swept: &ToiProxy, max: Real| {
            let place = |t| swept.compute_aabb(&(inverse * sub.sweep.transform_at(t)));
            let (from, to) = (place(0.0), place(max));
            let (down, up) = (from.mins - to.mins, to.maxs - from.maxs);
            let nears = |state: VoxelState| {
                let free = state.free_faces().bits();
                (0..DIM).any(|i| {
                    free & (1 << (2 * i)) != 0 && down[i] > linear_slop
                        || free & (2 << (2 * i)) != 0 && up[i] > linear_slop
                })
            };
            let mut found = max;
            let bounds = from.merged(&to).loosened(linear_slop);
            for voxel in voxels.voxels_intersecting_local_aabb(&bounds) {
                if voxel.state.is_empty() || !nears(voxel.state) {
                    continue;
                }
                let Some(cube) = ToiProxy::from_shape(&cube) else {
                    continue;
                };
                let at = *pose * Pose::from_translation(voxel.center);
                let still = Sweep::constant(&at, Vector::ZERO);
                let hit =
                    sweep_time_of_impact(&cube, &still, swept, &sub.sweep, found, linear_slop);
                if !matches!(hit.status, SweepToiStatus::Separated) {
                    found = found.min(hit.fraction);
                }
            }
            found
        };
        let mut fraction = first(&sub.proxy, max_fraction);
        if fraction == 0.0 && !is_pseudo {
            let core = ToiProxy::point(sub.local_centroid, CORE_FRACTION * sub.min_extent);
            fraction = first(&core, max_fraction);
        }
        if fraction < max_fraction && (is_pseudo || fraction > 0.0) {
            best = Some(fraction);
            max_fraction = fraction;
        }
    }
    best
}

/// Casts one convex piece of the fast collider against the target collider's shape and
/// returns the accepted impact fraction (see [`cast_collider_pair`]), or `None`.
fn cast_sub_shape(
    sub: &FastSubShape,
    target: &TargetKind,
    shape2: &dyn Shape,
    target_pose: &Pose,
    max_fraction: Real,
    linear_slop: Real,
    is_pseudo: bool,
) -> Option<Real> {
    let output = match target {
        TargetKind::Proxy(target_proxy) => {
            let target_sweep = Sweep::constant(target_pose, Vector::ZERO);
            sweep_time_of_impact(
                target_proxy,
                &target_sweep,
                &sub.proxy,
                &sub.sweep,
                max_fraction,
                linear_slop,
            )
        }
        TargetKind::Composite => {
            // Heightfields are treated as one-sided in 3D; oriented polylines and
            // oriented meshes enable the one-sided early-outs from their own flags inside
            // the composite dispatch.
            #[cfg(feature = "dim2")]
            let one_sided = false;
            #[cfg(feature = "dim3")]
            // og (PATCHED.md): and only for what comes from above.
            let one_sided = shape2.as_heightfield().is_some_and(|field| {
                let center = sub.sweep.transform_at(0.0) * sub.local_centroid;
                crate::geometry::above_field(field, target_pose.inverse_transform_point(center))
            });

            let fast_desc = SweepCompositeFastShape {
                proxy: &sub.proxy,
                sweep: &sub.sweep,
                local_centroid: sub.local_centroid,
                min_extent: sub.min_extent,
            };
            sweep_time_of_impact_composite(
                shape2,
                target_pose,
                fast_desc,
                one_sided,
                is_pseudo,
                max_fraction,
                linear_slop,
            )?
        }
    };

    if is_pseudo {
        // Any genuine impact counts (initial overlaps are filtered later by the endpoint
        // intersection re-check); `Separated` does not.
        return match output.status {
            SweepToiStatus::Hit | SweepToiStatus::Failed | SweepToiStatus::Overlapped
                if output.fraction <= max_fraction =>
            {
                Some(output.fraction)
            }
            _ => None,
        };
    }

    if 0.0 < output.fraction && output.fraction < max_fraction {
        return Some(output.fraction);
    }

    // og (PATCHED.md): in 3D too, as against a mesh.
    if output.fraction == 0.0 {
        // Fallback to the TOI of a small core circle around the fast shape centroid,
        // so a body already touching a surface isn't pinned at fraction 0.
        if let TargetKind::Proxy(target_proxy) = target {
            let core = ToiProxy::point(sub.local_centroid, CORE_FRACTION * sub.min_extent);
            let target_sweep = Sweep::constant(target_pose, Vector::ZERO);
            let output = sweep_time_of_impact(
                target_proxy,
                &target_sweep,
                &core,
                &sub.sweep,
                max_fraction,
                linear_slop,
            );
            if 0.0 < output.fraction && output.fraction < max_fraction {
                return Some(output.fraction);
            }
        }
    }

    None
}

/// Nonlinear shape-cast fallback for pairs the proxy sweep can't handle (custom fast shapes;
/// custom targets). Motion is derived from
/// the solved effective velocities, like rapier's historical CCD.
fn fallback_nonlinear_fraction(
    dispatcher: &dyn QueryDispatcher,
    fast: &FastColliderInfo,
    co2: &Collider,
    target_pose: &Pose,
    max_fraction: Real,
    dt: Real,
    is_pseudo: bool,
) -> Option<Real> {
    if dt == 0.0 {
        return None;
    }

    let rb1 = fast.body;
    let parent1 = fast.collider.parent.as_ref()?;
    let motion1 = NonlinearRigidMotion::new(
        rb1.pos.position,
        rb1.mprops.local_mprops.local_com,
        rb1.ccd_vels.linvel,
        rb1.ccd_vels.angvel,
    )
    .prepend(parent1.pos_wrt_parent);
    let motion2 = NonlinearRigidMotion::constant_position(*target_pose);

    let hit = dispatcher
        .cast_shapes_nonlinear(
            &motion1,
            fast.collider.shape.as_ref(),
            &motion2,
            co2.shape.as_ref(),
            0.0,
            dt,
            is_pseudo, // Sensors stop at the first penetration.
        )
        .ok()??;

    let fraction = hit.time_of_impact / dt;
    if is_pseudo {
        (fraction <= max_fraction).then_some(fraction)
    } else {
        (0.0 < fraction && fraction < max_fraction).then_some(fraction)
    }
}

/// How the per-body sweep treats *pseudo* pairs (a sensor collider, or mismatched solver
/// groups): the continuous pass records them for intersection-event emission; the substep
/// splitter ignores them since they never clamp motion.
#[derive(Copy, Clone, PartialEq, Eq)]
pub(super) enum PseudoHitMode {
    Record,
    Ignore,
}

/// When two colliders first touch if both go on as they do for a step: [`meeting`].
pub(crate) enum Meeting {
    /// They stay apart, or touch already.
    None,
    /// After this share of the step, in `]0, 1[`.
    At(Real),
    /// No sweep handles the two shapes: two of many parts, half-spaces, custom ones.
    Unknown,
}

/// The farthest one of two colliders turns (rad) in one piece of its way: within one, a sweep
/// takes the way of the one as seen from the other for straight.
const TURN_PER_PIECE: Real = 0.1;

/// og (PATCHED.md): when `co1` and `co2` first touch in the next `dt` at the velocities their
/// bodies have, turning included. What they touch already is passed over, unlike what lies beyond
/// it in the same composite shape. Meshes are met from either side.
pub(crate) fn meeting(
    (co1, rb1): (&Collider, Option<&RigidBody>),
    (co2, rb2): (&Collider, Option<&RigidBody>),
    dt: Real,
    linear_slop: Real,
) -> Meeting {
    // The one that is swept, as the other sees it, has to be made of convex pieces.
    let convex = |s: &dyn Shape| Rims::of(s).proxy(s).is_some();
    let sweepable = |co: &Collider| match co.shape.as_typed_shape() {
        TypedShape::Compound(c) => c.shapes().iter().all(|(_, s)| convex(s.as_ref())),
        _ => convex(co.shape.as_ref()),
    };
    let met = |co: &Collider| {
        let shape = co.shape.as_ref();
        sweepable(co)
            || shape.as_voxels().is_some()
            || is_composite_shape(shape)
                && !matches!(shape.as_typed_shape(), TypedShape::Compound(_))
    };
    let ((fast, rb1), (target, rb2)) = if sweepable(co1) && met(co2) {
        ((co1, rb1), (co2, rb2))
    } else if sweepable(co2) && met(co1) {
        ((co2, rb2), (co1, rb1))
    } else {
        return Meeting::Unknown;
    };

    let turn = |rb: Option<&RigidBody>| {
        #[cfg(feature = "dim2")]
        return rb.map_or(0.0, |rb| rb.angvel().abs() * dt);
        #[cfg(feature = "dim3")]
        return rb.map_or(0.0, |rb| rb.angvel().length() * dt);
    };
    let pieces = (turn(rb1).max(turn(rb2)) / TURN_PER_PIECE)
        .ceil()
        .clamp(1.0, 32.0);
    // The swept collider in the target's frame, after `t` seconds.
    let seen = |t: Real| target.pose_after(rb2, t).inv_mul(&fast.pose_after(rb1, t));
    let start = seen(0.0);

    for piece in 0..pieces as u32 {
        let from = piece as Real / pieces;
        let (a, b) = (seen(from * dt), seen((piece + 1) as Real / pieces * dt));
        let mut first: Real = 1.0;
        let mut found = false;
        let mut sweep = |shape: &dyn Shape, pose: &Pose, com: Vector| {
            let rims = Rims::of(shape);
            let Some(swept) = rims.proxy(shape) else {
                return;
            };
            let place = |of: &Pose| *of * *pose;
            let com = pose.inverse_transform_point(com);
            let way = Sweep::from_poses(&place(&a), &place(&b), com);
            let bounds = swept
                .compute_aabb(&way.transform_at(0.0))
                .merged(&swept.compute_aabb(&way.transform_at(1.0)))
                .loosened(linear_slop);
            each_convex_part(target.shape.as_ref(), &bounds, &mut |part, at| {
                let rims = Rims::of(part);
                let Some(part) = rims.proxy(part) else {
                    return;
                };
                let still = Sweep::constant(at, Vector::ZERO);
                let touch = |way: &Sweep, max| {
                    sweep_time_of_impact(&part, &still, &swept, way, max, linear_slop).fraction
                };
                let share = touch(&way, first);
                let met = 0.0 < share && share < first
                    // Between two pieces: unless they touch from the start.
                    || share == 0.0
                        && piece > 0
                        && touch(&Sweep::constant(&place(&start), com), 1.0) > 0.0;
                if met {
                    (first, found) = (share, true);
                }
            });
        };
        let com = match (rb1, fast.parent.as_ref()) {
            (Some(rb), Some(parent)) => parent
                .pos_wrt_parent
                .inverse_transform_point(rb.mprops.local_mprops.local_com),
            _ => Vector::ZERO,
        };
        match fast.shape.as_typed_shape() {
            TypedShape::Compound(c) => {
                for (pose, shape) in c.shapes() {
                    sweep(shape.as_ref(), pose, com);
                }
            }
            _ => sweep(fast.shape.as_ref(), &Pose::IDENTITY, com),
        }
        if found {
            return Meeting::At(from + first / pieces);
        }
    }
    Meeting::None
}

/// Every convex part of `shape` in reach of `bounds` (in its frame), with its place in it.
fn each_convex_part(shape: &dyn Shape, bounds: &Aabb, part: &mut dyn FnMut(&dyn Shape, &Pose)) {
    if let TypedShape::HeightField(field) = shape.as_typed_shape() {
        field.map_elements_in_local_aabb(bounds, &mut |_, element| part(element, &Pose::IDENTITY));
    } else if let TypedShape::Voxels(voxels) = shape.as_typed_shape() {
        let cube = Cuboid::new(voxels.voxel_size() / 2.0);
        for voxel in voxels.voxels_intersecting_local_aabb(bounds) {
            if !matches!(voxel.state.voxel_type(), VoxelType::Empty | VoxelType::Interior) {
                part(&cube, &Pose::from_translation(voxel.center));
            }
        }
    } else if let Some(composite) = shape.as_composite_shape() {
        for id in composite.bvh().intersect_aabb(bounds) {
            composite.map_part_at(id, &mut |pose, shape, _| {
                part(shape, pose.unwrap_or(&Pose::IDENTITY));
            });
        }
    } else {
        part(shape, &Pose::IDENTITY);
    }
}

/// og (PATCHED.md): the farthest any point of the active bodies `of` goes in `dt`. Their boxes
/// in the broad phase hold where they stand at its start.
pub(crate) fn farthest_way(
    islands: &IslandManager,
    bodies: &RigidBodySet,
    dt: Real,
    of: impl Fn(&RigidBody) -> bool,
) -> Real {
    (islands.active_bodies().map(|h| &bodies[h]))
        .filter(|rb| of(rb))
        .map(|rb| rb.linvel().length() * dt + rb.turn_reach(dt))
        .fold(0.0, Real::max)
}

/// Runs the continuous sweep of a single fast body from its current pose to `end_body_pose`:
/// sweeps each of its colliders through `targets`, keeps the earliest solid impact fraction,
/// and records sensor crossings in [`PseudoHitMode::Record`] mode. Shared by the continuous
/// pass (end pose = solved `next_position`) and the substep splitter (end pose = the
/// forces/velocities integration, pseudo pairs ignored).
#[allow(clippy::too_many_arguments)]
pub(super) fn sweep_fast_body(
    handle: RigidBodyHandle,
    bodies: &RigidBodySet,
    colliders: &ColliderSet,
    end_body_pose: Pose,
    targets: CcdTargets,
    dispatcher: &dyn QueryDispatcher,
    hooks: &dyn PhysicsHooks,
    dt: Real,
    linear_slop: Real,
    pseudo_mode: PseudoHitMode,
    others_way: Real,
) -> BodyContinuousResult {
    let rb1 = &bodies[handle];
    let mut fraction: Real = 1.0;
    let mut from = rb1.pos.position;
    let mut pseudo_hits = Vec::new();

    for ch1 in &rb1.colliders.0 {
        let co1 = &colliders[*ch1];
        let Some(parent1) = co1.parent.as_ref() else {
            continue;
        };
        if pseudo_mode == PseudoHitMode::Ignore && co1.is_sensor() {
            continue; // Sensors never clamp motion, so they can't affect the earliest impact.
        }

        let start = rb1.pos.position * parent1.pos_wrt_parent;
        let end = end_body_pose * parent1.pos_wrt_parent;
        let local_com = parent1
            .pos_wrt_parent
            .inverse_transform_point(rb1.mprops.local_mprops.local_com);
        // og (PATCHED.md): one for the shape, or for each of a compound's.
        let rims: Vec<_> = match co1.shape.as_typed_shape() {
            TypedShape::Compound(c) => (c.shapes().iter())
                .map(|(_, s)| Rims::of(s.as_ref()))
                .collect(),
            _ => vec![Rims::of(co1.shape.as_ref())],
        };
        let Some(fast) = FastColliderInfo::new(co1, &rims, rb1, &start, &end, local_com) else {
            // Never-swept shape (mesh, heightfield, polyline, voxels): no CCD.
            continue;
        };

        // Swept box: union of the collider's AABBs at the start and end poses.
        let start_aabb = co1.shape.compute_aabb(&start);
        let end_aabb = co1.shape.compute_aabb(&end);
        let swept_aabb = start_aabb.merged(&end_aabb);

        let mut handle_candidate = |ch2: ColliderHandle, co2: &Collider| {
            if ch2 == *ch1 {
                return;
            }
            let bh2 = co2.parent.map(|p| p.handle);
            if bh2 == Some(handle) {
                return; // Skip same body.
            }
            let rb2 = bh2.and_then(|h| bodies.get(h));
            if !tier_allows(rb1, rb2, co2) {
                return;
            }
            if !co1.flags.collision_groups.test(co2.flags.collision_groups) {
                return;
            }

            let is_pseudo = co1.is_sensor()
                || co2.is_sensor()
                || !co1.flags.solver_groups.test(co2.flags.solver_groups);
            if is_pseudo && pseudo_mode == PseudoHitMode::Ignore {
                return;
            }
            if pair_filtered_out_by_hooks(
                hooks, bodies, colliders, co1, co2, *ch1, ch2, handle, bh2,
            ) {
                return;
            }
            // og (PATCHED.md): the target stands at its end-of-step pose, so the sweep begins
            // where the collider was as seen from the target, and tells what the two did to
            // each other. From where it was in the world, a target that overtook it would be
            // hit from behind. The body is stopped on that same way.
            let seen = match rb2 {
                Some(rb2) if !rb2.is_fixed() => {
                    rb2.pos.next_position * rb2.pos.position.inverse() * rb1.pos.position
                }
                _ => rb1.pos.position,
            };
            let carried = if seen == rb1.pos.position {
                None
            } else {
                let start = seen * parent1.pos_wrt_parent;
                FastColliderInfo::new(co1, &rims, rb1, &start, &end, local_com)
            };
            if let Some(hit_fraction) = cast_collider_pair(
                dispatcher,
                carried.as_ref().unwrap_or(&fast),
                co2,
                rb2,
                fraction,
                dt,
                linear_slop,
                is_pseudo,
            ) {
                if is_pseudo {
                    pseudo_hits.push(PseudoHit {
                        ch1: *ch1,
                        ch2,
                        fraction: hit_fraction,
                    });
                } else {
                    fraction = hit_fraction;
                    from = seen;
                }
            }
        };

        match targets {
            CcdTargets::Lists { fixed, soft } => {
                for (ch2, aabb2) in fixed.iter().chain(soft.iter()) {
                    if aabb2.intersects(&swept_aabb) {
                        handle_candidate(*ch2, &colliders[*ch2]);
                    }
                }
            }
            CcdTargets::FullBvh(bvh) => {
                for (ch2, co2) in
                    intersect_swept_aabb(bvh, colliders, swept_aabb.loosened(others_way))
                {
                    handle_candidate(ch2, co2);
                }
            }
        }
    }

    BodyContinuousResult {
        handle,
        fraction,
        start: from,
        pseudo_hits,
    }
}

/// Fake hook that simply detects if hooks are enabled during CCD.
///
/// This lets us know if another pass is needed when the hooks are non-sync.
#[cfg(all(feature = "parallel", feature = "unsync-callbacks"))]
#[derive(Default)]
struct HookProbe(core::sync::atomic::AtomicBool);

#[cfg(all(feature = "parallel", feature = "unsync-callbacks"))]
impl PhysicsHooks for HookProbe {
    fn filter_contact_pair(
        &self,
        _: &crate::pipeline::PairFilterContext,
    ) -> Option<crate::geometry::SolverFlags> {
        self.0.store(true, core::sync::atomic::Ordering::Relaxed);
        // Irrelevant: reaching this discards the whole pass in favour of the serial redo.
        Some(crate::geometry::SolverFlags::COMPUTE_RIGID_IMPULSES)
    }
}

/// Maps `f` (typically an expensive time-of-impact computation) over the given body handles,
/// in parallel when the `parallel` feature is enabled.
///
/// `f` takes the hooks rather than capturing them, so that a non-`Sync` build can hand the
/// workers a stand-in and keep the user's callback on this thread.
#[cfg(feature = "parallel")]
pub(super) fn map_bodies_parallel<T: Send>(
    handles: &[RigidBodyHandle],
    hooks: &dyn PhysicsHooks,
    f: impl Fn(RigidBodyHandle, &dyn PhysicsHooks) -> T + Sync + Send,
) -> Vec<T> {
    // Below a few dozen bodies the rayon fan-out (pool wake + join) costs more
    // than the sweeps themselves.
    let map_with = |hooks: &(dyn PhysicsHooks + Sync)| {
        if handles.len() >= 64 {
            use rayon::prelude::*;
            return handles.par_iter().map(|h| f(*h, hooks)).collect();
        }
        handles.iter().map(|h| f(*h, hooks)).collect()
    };

    #[cfg(not(feature = "unsync-callbacks"))]
    return map_with(hooks);

    #[cfg(feature = "unsync-callbacks")]
    {
        let probe = HookProbe::default();
        let swept = map_with(&probe);
        if !probe.0.load(core::sync::atomic::Ordering::Relaxed) {
            // No sweep met a hook-flagged pair, so the stand-in answered nothing.
            return swept;
        }
        // One did: redo on this thread with the real hooks. Sweeps only read the body and
        // collider sets and return their result — the caller applies it — so throwing the
        // first pass away is free of side effects.
        drop(swept);
        handles.iter().map(|h| f(*h, hooks)).collect()
    }
}

/// Serial fallback for non-`parallel` builds. Keeps the same shape as the parallel one so
/// both call sites read alike; nothing here needs the hooks to be `Sync`.
#[cfg(not(feature = "parallel"))]
pub(super) fn map_bodies_parallel<T>(
    handles: &[RigidBodyHandle],
    hooks: &dyn PhysicsHooks,
    f: impl Fn(RigidBodyHandle, &dyn PhysicsHooks) -> T,
) -> Vec<T> {
    handles.iter().map(|h| f(*h, hooks)).collect()
}
