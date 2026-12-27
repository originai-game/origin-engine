use super::*;

/// Scene queries over the authoritative physics simulation as it is when
/// asked, or between ticks with the world's edits since its step.
pub struct PhysicsQuery {
    pub(super) shared: Arc<Mutex<Shared>>,
    /// Whether it sees those edits.
    pub(super) ahead: bool,
}

// Clone only the simulation handle under Shared. Shape lookup is likewise
// completed before this macro: no BVH traversal holds the asset/state lock.
// A world with nothing to simulate has no simulation: nothing is found.
macro_rules! query_sim {
    ($self:ident, |$q:ident $(, $shape:ident = ($desc:expr))?| $run:expr) => {{
        let (sims, grounds) = $self.sims();
        outside(|| {
            #[cfg(feature = "dim3")]
            if let Some(sim) = sims.sim3 {
                $(let $shape = dim3::query_shape($desc, &mut lock(&$self.shared))?;)?
                let mut $q = lock(&sim);
                $q.grounds = grounds;
                return $run;
            }
            #[cfg(feature = "dim2")]
            if let Some(sim) = sims.sim2 {
                $(let $shape = dim2::query_shape($desc, &mut lock(&$self.shared))?;)?
                let mut $q = lock(&sim);
                $q.grounds = grounds;
                return $run;
            }
            Ok(Default::default())
        })
    }};
}

fn max_distance(d: f32) -> Result<f32> {
    if !d.is_finite() || d < 0.0 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("maxDistance must be finite and at least 0, got {d}"),
        ));
    }
    Ok(if d == 0.0 { f32::MAX } else { d })
}

/// The simulation as rays see it while it is held ([`PhysicsQuery::with_rays`]).
pub struct Rays<'a> {
    #[cfg(feature = "dim3")]
    sim3: Option<&'a dim3::Sim>,
    #[cfg(feature = "dim2")]
    sim2: Option<&'a dim2::Sim>,
}

impl Rays<'_> {
    /// The nearest collider along a ray.
    pub fn cast(&self, desc: &RaycastDesc) -> Result<Option<RaycastHit>> {
        let max = max_distance(desc.max_distance)?;
        #[cfg(feature = "dim3")]
        if let Some(q) = self.sim3 {
            return q.raycast(desc.origin, desc.direction, max, desc.solid, &desc.filter);
        }
        #[cfg(feature = "dim2")]
        if let Some(q) = self.sim2 {
            return q.raycast(desc.origin, desc.direction, max, desc.solid, &desc.filter);
        }
        Ok(None)
    }

    /// How deep the soft ground `hit` found is pressed there (m): what stands
    /// in a mark stands that far below the surface rays meet.
    pub fn pressed(&self, hit: &RaycastHit) -> f32 {
        #[cfg(feature = "dim3")]
        if let Some(q) = self.sim3 {
            return q.pressed_at(hit.body.to_bits(), hit.point);
        }
        0.0
    }

    /// Where the way from `from` to `to` first enters a collider `filter`
    /// keeps: how far along it (0 to 1) and the normal out of the surface.
    /// One that `from` is inside of is left freely.
    pub fn enters(&self, from: Vec3, to: Vec3, filter: &QueryFilter) -> Option<(f32, Vec3)> {
        #[cfg(feature = "dim3")]
        if let Some(q) = self.sim3 {
            return q.enters(from, to, filter);
        }
        #[cfg(feature = "dim2")]
        if let Some(q) = self.sim2 {
            return q.enters(from, to, filter);
        }
        None
    }

    /// Where a surface that passed over `at` in the last step took it, and
    /// the normal out of that surface: a floor that rose past what lay on it.
    /// `None` where none did, or `at` was already in the collider or behind
    /// its faces. For a system of the tick, after the step.
    pub fn passed(&self, at: Vec3, filter: &QueryFilter) -> Option<(Vec3, Vec3)> {
        #[cfg(feature = "dim3")]
        if let Some(q) = self.sim3 {
            return q.passed(at, filter);
        }
        #[cfg(feature = "dim2")]
        if let Some(q) = self.sim2 {
            return q.passed(at, filter);
        }
        None
    }
}

impl PhysicsQuery {
    fn sims(&self) -> (Sims, Grounds) {
        let shared = lock(&self.shared);
        let ahead = shared.ahead.as_ref().filter(|_| self.ahead);
        let sims = ahead.cloned().unwrap_or_else(|| Sims {
            #[cfg(feature = "dim3")]
            sim3: shared.sim3.clone(),
            #[cfg(feature = "dim2")]
            sim2: shared.sim2.clone(),
        });
        (sims, shared.ground())
    }

    /// The nearest collider along a ray.
    pub fn raycast(&self, desc: &RaycastDesc) -> Result<Option<RaycastHit>> {
        outside(|| self.with_rays(|rays| rays.cast(desc)))
    }

    /// Holds the simulation while `run` casts rays into it: many rays for one
    /// lock, and from several lanes at once. No other query, nor a step, may
    /// be made inside `run`.
    pub fn with_rays<R>(&self, run: impl FnOnce(&Rays<'_>) -> R) -> R {
        let (sims, grounds) = self.sims();
        #[cfg(feature = "dim3")]
        let sim3 = sims.sim3.as_ref().map(|s| {
            let mut sim = lock(s);
            sim.grounds = grounds.clone();
            sim
        });
        #[cfg(feature = "dim2")]
        let sim2 = sims.sim2.as_ref().map(|s| {
            let mut sim = lock(s);
            sim.grounds = grounds;
            sim
        });
        run(&Rays {
            #[cfg(feature = "dim3")]
            sim3: sim3.as_ref().map(|s| &***s),
            #[cfg(feature = "dim2")]
            sim2: sim2.as_ref().map(|s| &***s),
        })
    }

    /// Every collider a ray meets within its reach, nearest first (ties by
    /// collider entity, then body), at most `max_hits`: one hit per
    /// collider, at its first crossing.
    pub fn raycast_all(&self, desc: &RaycastAllDesc) -> Result<Vec<RaycastHit>> {
        let r = &desc.ray;
        let max = max_distance(r.max_distance)?;
        let cap = match desc.max_hits {
            0 => MAX_RAYCAST_HITS,
            n => n.min(MAX_RAYCAST_HITS),
        } as usize;
        query_sim!(self, |q| q.raycast_all(
            r.origin,
            r.direction,
            max,
            r.solid,
            &r.filter,
            cap
        ))
    }

    /// The nearest point on any collider to a point, within its reach.
    pub fn project_point(&self, desc: &ProjectPointDesc) -> Result<Option<PointProjection>> {
        let max = max_distance(desc.max_distance)?;
        query_sim!(self, |q| q.project_point(desc, max))
    }

    /// The first collider a shape meets when swept along a direction.
    pub fn shape_cast(&self, desc: &ShapeCastDesc) -> Result<Option<ShapeCastHit>> {
        let max = max_distance(desc.max_distance)?;
        query_sim!(self, |q, shape = (&desc.shape)| q.shape_cast_with(desc, max, &shape))
    }

    pub fn motion_cast(&self, desc: &MotionCastDesc) -> Result<Option<MotionCastHit>> {
        if !desc.position.is_finite()
            || !desc.rotation.is_finite()
            || !desc.pivot.is_finite()
            || !desc.linear.is_finite()
            || !desc.angular.is_finite()
        {
            return Err(Error::new(ErrorKind::Invalid, "Motion must be finite"));
        }
        query_sim!(self, |q, shape = (&desc.shape)| Ok(q.motion_cast(desc, &shape)))
    }

    pub fn pid_correction(&self, entity: Entity, d: &PidDesc) -> Result<Option<PidCorrection>> {
        if !d.rotation.is_finite()
            || ![
                d.position,
                d.linear,
                d.angular,
                d.linear_integral,
                d.angular_integral,
            ]
            .into_iter()
            .all(Vec3::is_finite)
            || ![d.dt, d.kp, d.ki, d.kd].into_iter().all(f32::is_finite)
            || d.dt <= 0.0
        {
            return Err(Error::new(
                ErrorKind::Invalid,
                "PID needs finite values and positive dt",
            ));
        }
        query_sim!(self, |q| Ok(q.pid_correction(entity.to_bits(), d)))
    }

    /// Every collider a shape meets when swept along a direction, nearest first,
    /// at most `max_hits` (0: [`MAX_RAYCAST_HITS`]).
    pub fn shape_cast_all(&self, desc: &ShapeCastAllDesc) -> Result<Vec<ShapeCastHit>> {
        let c = &desc.cast;
        let max = max_distance(c.max_distance)?;
        let cap = match desc.max_hits {
            0 => MAX_RAYCAST_HITS,
            n => n.min(MAX_RAYCAST_HITS),
        } as usize;
        query_sim!(self, |q, shape = (&c.shape)| q.shape_cast_all_with(c, max, &shape, cap))
    }

    /// Every collider overlapping a shape, sorted by entity id.
    pub fn overlap(&self, desc: &OverlapDesc) -> Result<Vec<Entity>> {
        query_sim!(self, |q, shape = (&desc.shape)| q.overlap_with(desc, &shape))
    }

    /// Every collider containing a point, sorted by entity id.
    pub fn overlap_point(&self, desc: &PointOverlapDesc) -> Result<Vec<Entity>> {
        query_sim!(self, |q| q.overlap_point(desc))
    }

    /// Moves each `(entity bits, point)` to the centre of the world bounds of
    /// that entity's colliders; one with no collider keeps its point.
    pub fn collider_centres(&self, points: &mut [(u64, Vec3)]) -> Result<()> {
        query_sim!(self, |q| {
            q.collider_centres(points);
            Ok(())
        })
    }

    /// Surface material tag (`og.Collider.surfaceTag`) of `entity`'s collider, or 0.
    pub fn surface_tag(&self, entity: Entity) -> u32 {
        query_sim!(self, |q| Ok::<u32, Error>(q.surface_tag_of_entity(entity))).unwrap_or(0)
    }
}

/// [`PhysicsQuery::raycast`] on a view built for this one call.
pub fn raycast(
    world: &World,
    physics: &PhysicsSystem,
    desc: &RaycastDesc,
) -> Result<Option<RaycastHit>> {
    physics.query(world)?.raycast(desc)
}

/// [`PhysicsQuery::shape_cast`] on a view built for this one call.
pub fn shape_cast(
    world: &World,
    physics: &PhysicsSystem,
    desc: &ShapeCastDesc,
) -> Result<Option<ShapeCastHit>> {
    physics.query(world)?.shape_cast(desc)
}

/// [`PhysicsQuery::overlap`] on a view built for this one call.
pub fn overlap(world: &World, physics: &PhysicsSystem, desc: &OverlapDesc) -> Result<Vec<Entity>> {
    physics.query(world)?.overlap(desc)
}
