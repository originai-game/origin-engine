use super::super::contact;
use super::super::sweep::sweeps;
use super::super::{PidController, feature, parry};
use super::*;

fn hook_ignores(hooks: &IdMap<u64, ContactHook>, a: u64, b: u64) -> bool {
    hooks
        .get(&a)
        .is_some_and(|h| h.ignore.as_slice().iter().any(|&x| x != 0 && x == b))
}

pub(super) fn keep(
    c: &rp::Collider,
    f: &QueryFilter,
    bodies: &rp::RigidBodySet,
    hooks: &IdMap<u64, ContactHook>,
) -> bool {
    if !c.is_enabled()
        || c.parent()
            .and_then(|h| bodies.get(h))
            .is_some_and(|b| !b.is_enabled())
    {
        return false;
    }
    if f.kind_flags != 0 {
        let bit = match c.parent().and_then(|h| bodies.get(h)) {
            Some(b) if b.is_dynamic() => QUERY_DYNAMIC,
            Some(b) if b.is_kinematic() => QUERY_KINEMATIC,
            _ => QUERY_FIXED,
        };
        if bit & f.kind_flags == 0 {
            return false;
        }
    }
    // No mask is every layer; what is on none, such as an idle ragdoll, is found by nobody.
    let layers = c.collision_groups().memberships.bits();
    if layers == 0 || (f.mask != 0 && layers & f.mask == 0) {
        return false;
    }
    if let Some(ex) = f.exclude {
        let ex_bits = ex.to_bits();
        let ce = entity_of(c).to_bits();
        let cb = body_of(c).to_bits();
        if ex_bits == ce || ex_bits == cb {
            return false;
        }
        if !hooks.is_empty()
            && (hook_ignores(hooks, ex_bits, ce)
                || hook_ignores(hooks, ex_bits, cb)
                || hook_ignores(hooks, ce, ex_bits)
                || (cb != ce && hook_ignores(hooks, cb, ex_bits)))
        {
            return false;
        }
    }
    true
}

pub(crate) fn query_shape(d: &ShapeDesc, shared: &mut Shared) -> Result<rp::SharedShape> {
    shape(&d.collider(), Vec3::ONE, shared)
}

impl Sim {
    /// Populate the one collider world without advancing time. Existing
    /// simulations (especially restored ones) never pass through this path:
    /// syncing them here would consume the step's kinematic pose delta.
    pub(crate) fn initialize(
        settings: &Physics,
        dt: f32,
        scene: &Scene,
        shared: &mut Shared,
    ) -> Result<Self> {
        let mut sim = Self::default();
        let handles = sync(settings, dt, scene, shared, &mut sim)?;
        // No step/readback runs here to record these bodies. Keep their
        // ownership now, or the first step builds a second copy and orphans the first.
        for (b, &handle) in scene.bodies.iter().zip(&handles.by_body) {
            sim.bodies.insert(
                b.entity.to_bits(),
                Tracked {
                    handle,
                    body: b.body,
                    collider: b.collider,
                    scale: b.scale,
                    position: b.position,
                    quaternion: b.quaternion,
                    velocity: b.velocity,
                },
            );
        }
        let mut out = StepOut::default();
        super::super::vehicles(
            settings,
            scene,
            &shared.waters,
            0.0,
            &mut sim,
            &handles,
            &mut out,
        )?;
        super::super::ragdolls(scene, 0.0, &mut sim, &handles, shared, &mut out)?;
        sim.ext.hooked = !scene.hooks.is_empty();
        sim.ext.last_hooks = scene.hooks.clone();
        for (_, body) in sim.world.bodies.iter_mut() {
            body.recompute_mass_properties_from_colliders(&sim.world.colliders);
        }
        sim.world
            .bodies
            .propagate_modified_body_positions_to_colliders(&mut sim.world.colliders);
        // CollisionPipeline consumes the bodies' pending changes without
        // registering them with the dynamics islands. Seed only the live
        // BVH; the first step must still process every insertion and pair.
        sim.refresh_query_bounds();
        Ok(sim)
    }

    /// Whether `scene` has an edit [`Self::sync_queries`] would take in.
    pub(crate) fn behind(&self, scene: &Scene) -> bool {
        let fixed_moved = |b: &Body, t: &Tracked| {
            b.body.kind == BODY_STATIC && b.placed_elsewhere(t.position, t.quaternion)
        };
        self.statics.len() != scene.statics.len()
            || self.bodies.len() != scene.bodies.len()
            || scene.statics.iter().any(|s| !holds(&self.statics, s))
            || scene.bodies.iter().any(|b| {
                self.bodies
                    .get(&b.entity.to_bits())
                    .is_none_or(|t| fixed_moved(b, t))
            })
    }

    /// A copy with what queries read of this simulation, and no more.
    pub(crate) fn for_queries(&self) -> Sim {
        let mut world = rp::PhysicsWorld::default();
        world.integration_parameters = self.world.integration_parameters;
        world.islands = self.world.islands.clone();
        world.broad_phase = self.world.broad_phase.clone();
        world.bodies = self.world.bodies.clone();
        world.colliders = self.world.colliders.clone();
        Sim {
            world,
            bodies: self.bodies.clone(),
            statics: self.statics.clone(),
            ext: SimExt {
                compounds: self.ext.compounds.clone(),
                fields: self.ext.fields.clone(),
                last_hooks: self.ext.last_hooks.clone(),
                ..SimExt::default()
            },
            ..Sim::default()
        }
    }

    /// Brings a copy of the simulation ([`Self::for_queries`]) in line with
    /// `scene`: static colliders (as [`StaticSync`] places them), new bodies,
    /// moved fixed ones, and what is gone.
    pub(crate) fn sync_queries(&mut self, scene: &Scene, shared: &mut Shared) -> Result<()> {
        let mut changed = false;
        let w = &mut self.world;
        // 1. Remove what disappeared from the scene.
        let live_bodies: BTreeSet<u64> = scene.bodies.iter().map(|b| b.entity.to_bits()).collect();
        self.bodies.retain(|key, t| {
            let live = live_bodies.contains(key);
            if !live {
                w.remove_body(t.handle);
                changed = true;
            }
            live
        });
        let live_statics: BTreeSet<u64> =
            scene.statics.iter().map(|s| s.entity.to_bits()).collect();
        let gone_statics: Vec<u64> = self
            .statics
            .keys()
            .filter(|k| !live_statics.contains(k))
            .copied()
            .collect();
        for k in gone_statics {
            if let Some(t) = self.statics.remove(&k) {
                w.remove_collider(t.handle);
                changed = true;
            }
            if let Some(chunks) = self.ext.fields.remove(&k) {
                for &h in &chunks[1..] {
                    w.remove_collider(h);
                }
                changed = true;
            }
        }
        // 2. Place the static colliders as the next step would. A mesh or
        // field registered anew is the step's to take in: it rebuilds what
        // is made of it.
        let mut statics = StaticSync {
            w,
            tracked: &mut self.statics,
            fields: &mut self.ext.fields,
            stale: &BTreeSet::new(),
            edits: &IdMap::default(),
            dirty: Vec::new(),
            added: Vec::new(),
            moved: Vec::new(),
        };
        for s in &scene.statics {
            if !s.position.is_finite() || !s.quaternion.is_finite() || !s.scale.is_finite() {
                continue;
            }
            if !holds(statics.tracked, s) {
                statics.place(s, shared)?;
            }
        }
        changed |= !statics.dirty.is_empty();
        // 3. Insert newly spawned bodies and update moved Fixed bodies (never touch Kinematic Tracked.position!).
        for b in &scene.bodies {
            let key = b.entity.to_bits();
            if let Some(t) = self.bodies.get_mut(&key) {
                if b.body.kind == BODY_STATIC
                    && b.placed_elsewhere(t.position, t.quaternion)
                    && let Some(rb) = w.bodies.get_mut(t.handle)
                {
                    rb.set_position(pose(b.position, b.quaternion), false);
                    t.position = b.position;
                    t.quaternion = b.quaternion;
                    changed = true;
                }
            } else {
                let handle = insert_body(w, b, shared)?;
                if !b.children.is_empty() {
                    let children = b.children.iter().map(TrackedChild::of).collect();
                    self.ext.compounds.insert(key, children);
                }
                self.bodies.insert(
                    key,
                    Tracked {
                        handle,
                        body: b.body,
                        collider: b.collider,
                        scale: b.scale,
                        position: b.position,
                        quaternion: b.quaternion,
                        velocity: b.velocity,
                    },
                );
                changed = true;
            }
        }
        if changed {
            self.world
                .bodies
                .propagate_modified_body_positions_to_colliders(&mut self.world.colliders);
            self.refresh_query_bounds();
        }
        Ok(())
    }

    pub(super) fn refresh_query_bounds(&mut self) {
        let w = &mut self.world;
        for (handle, collider) in w.colliders.iter().filter(|(_, c)| c.is_enabled()) {
            w.broad_phase.set_aabb(
                &w.integration_parameters,
                handle,
                collider.compute_broad_phase_aabb(&w.integration_parameters, &w.bodies),
            );
        }
    }

    fn with<T>(&self, f: &QueryFilter, run: impl FnOnce(&rp::QueryPipeline<'_>) -> T) -> T {
        self.pipeline(f, None, &[], run)
    }

    /// The height fields' colliders the filter keeps, but for `skip`, whose
    /// bounds `ray` enters within `max`, by where it enters them, nearest first.
    fn fields_on(
        &self,
        f: &QueryFilter,
        ray: &rp::Ray,
        max: f32,
        skip: &[rp::ColliderHandle],
    ) -> Vec<(f32, rp::ColliderHandle)> {
        let (a, b) = (ray.origin, ray.point_at(max));
        let bounds = rp::Aabb::new(a.min(b), a.max(b));
        let mut order: Vec<(f32, rp::ColliderHandle)> = self.pipeline(f, Some(true), skip, |p| {
            p.intersect_aabb_conservative(bounds)
                .filter_map(|(h, c)| {
                    let (enter, _) = c.compute_aabb().clip_ray_parameters(ray)?;
                    (enter <= max).then_some((enter, h))
                })
                .collect()
        });
        order.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.1.into_raw_parts().cmp(&b.1.into_raw_parts()))
        });
        order
    }

    /// [`Self::with`] over the height fields' colliders alone (`Some(true)`:
    /// fields, their chunks and their stamps) or without them (`Some(false)`),
    /// and in either case without those of `skip`.
    fn pipeline<T>(
        &self,
        f: &QueryFilter,
        fields: Option<bool>,
        skip: &[rp::ColliderHandle],
        run: impl FnOnce(&rp::QueryPipeline<'_>) -> T,
    ) -> T {
        let predicate = |h: rp::ColliderHandle, c: &rp::Collider| {
            !skip.contains(&h)
                && fields.is_none_or(|fields| fields == is_field(c))
                && keep(c, f, &self.world.bodies, &self.ext.last_hooks)
        };
        let mut filter = rp::QueryFilter::new().predicate(&predicate);
        if !f.include_sensors {
            filter = filter.exclude_sensors();
        }
        let pipeline = sweeps(&self.world, filter);
        run(&pipeline)
    }

    pub(crate) fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max: f32,
        solid: bool,
        f: &QueryFilter,
    ) -> Result<Option<RaycastHit>> {
        if !origin.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("RaycastDesc.origin must be finite, got {origin}"),
            ));
        }
        let dir = crate::direction(flat(direction), "RaycastDesc", PROFILE_NAME)?;
        let ray = rp::Ray::new(v(origin), v(dir));
        Ok(self.first_hit(&ray, max, solid, f, &[]).map(|(h, hit)| {
            let c = &self.world.colliders[h];
            let point = unv(ray.point_at(hit.time_of_impact));
            RaycastHit {
                feature: feature(hit.feature),
                entity: entity_of(c),
                body: body_of(c),
                distance: hit.time_of_impact,
                point,
                normal: unv(hit.normal),
                surface_tag: self.surface_tag_at(c, point, unv(hit.normal)),
            }
        }))
    }

    /// How far along the way from `from` to `to` (0 to 1) it first enters a
    /// collider from outside, and that surface's normal: one `from` is
    /// inside of is left freely.
    pub(crate) fn enters(&self, from: Vec3, to: Vec3, f: &QueryFilter) -> Option<(f32, Vec3)> {
        let way = flat(to - from);
        let length = way.length();
        if !(from.is_finite() && length.is_finite() && length > 0.0) {
            return None;
        }
        let ray = rp::Ray::new(v(from), v(way / length));
        let mut inside = Vec::new();
        loop {
            let (h, hit) = self.first_hit(&ray, length, true, f, &inside)?;
            let c = &self.world.colliders[h];
            if !c.shape().contains_point(c.position(), v(from)) {
                return Some((hit.time_of_impact / length, unv(hit.normal)));
            }
            inside.push(h);
        }
    }

    /// The nearest collider along `ray` within `max`, but for those of `skip`.
    fn first_hit(
        &self,
        ray: &rp::Ray,
        max: f32,
        solid: bool,
        f: &QueryFilter,
        skip: &[rp::ColliderHandle],
    ) -> Option<(rp::ColliderHandle, rp::RayIntersection)> {
        let mut best = self.pipeline(f, Some(false), skip, |p| {
            p.cast_ray_and_get_normal(ray, max, solid)
        });
        // The fields' colliders in the order the ray enters them, each cast
        // only as far as the nearest hit so far.
        for (enter, h) in self.fields_on(f, ray, max, skip) {
            let limit = best.map_or(max, |(_, hit)| hit.time_of_impact);
            if enter > limit || (best.is_some() && enter >= limit) {
                break;
            }
            let c = &self.world.colliders[h];
            if let Some(hit) = field_cast(c, ray, limit, solid).filter(|hit| {
                if best.is_some() {
                    hit.time_of_impact < limit
                } else {
                    hit.time_of_impact <= limit
                }
            }) {
                best = Some((h, hit));
            }
        }
        best
    }

    pub(crate) fn raycast_all(
        &self,
        origin: Vec3,
        direction: Vec3,
        max: f32,
        solid: bool,
        f: &QueryFilter,
        cap: usize,
    ) -> Result<Vec<RaycastHit>> {
        if !origin.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("RaycastDesc.origin must be finite, got {origin}"),
            ));
        }
        let dir = crate::direction(flat(direction), "RaycastDesc", PROFILE_NAME)?;
        let ray = rp::Ray::new(v(origin), v(dir));
        let hit_of = |c: &rp::Collider, hit: rp::RayIntersection| {
            let point = unv(ray.point_at(hit.time_of_impact));
            RaycastHit {
                feature: feature(hit.feature),
                entity: entity_of(c),
                body: body_of(c),
                distance: hit.time_of_impact,
                point,
                normal: unv(hit.normal),
                surface_tag: self.surface_tag_at(c, point, unv(hit.normal)),
            }
        };
        let mut hits = self.pipeline(f, Some(false), &[], |p| {
            p.intersect_ray(ray, max, solid)
                .map(|(_, c, hit)| hit_of(c, hit))
                .collect::<Vec<_>>()
        });
        for (_, h) in self.fields_on(f, &ray, max, &[]) {
            let c = &self.world.colliders[h];
            if let Some(hit) = field_cast(c, &ray, max, solid) {
                hits.push(hit_of(c, hit));
            }
        }
        // Nearest first, ties by entity bits, so every host and run lists the same.
        hits.sort_unstable_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then(a.entity.to_bits().cmp(&b.entity.to_bits()))
                .then(a.body.to_bits().cmp(&b.body.to_bits()))
        });
        // A chunked height field splits one entity into multiple colliders:
        // keep only its nearest crossing so a caller never sees duplicate hits.
        if !self.ext.fields.is_empty() && hits.len() > 1 {
            let mut seen = BTreeSet::new();
            hits.retain(|h| seen.insert((h.entity.to_bits(), h.body.to_bits())));
        }
        hits.truncate(cap);
        Ok(hits)
    }

    pub(crate) fn project_point(
        &self,
        d: &crate::ProjectPointDesc,
        max: f32,
    ) -> Result<Option<crate::PointProjection>> {
        if !d.point.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("ProjectPointDesc.point must be finite, got {}", d.point),
            ));
        }
        let at = flat(d.point);
        Ok(self.with(&d.filter, |p| {
            let (h, mut proj) = p.project_point(v(at), max, d.solid)?;
            let c = &self.world.colliders[h];
            if proj.is_inside
                && !d.solid
                && let Some(voxels) = c.shape().as_voxels()
            {
                let local = c.position().inverse_transform_point(v(at));
                if let Some((on, ..)) = voxels::nearest_face(voxels, local, 0.0) {
                    proj.point = c.position().transform_point(on);
                }
            }
            let point = unv(proj.point);
            let to = at - point;
            let distance = to.length();
            let normal = if distance > 0.0 {
                let n = to / distance;
                if proj.is_inside { -n } else { n }
            } else {
                Vec3::ZERO
            };
            Some(crate::PointProjection {
                entity: entity_of(c),
                body: body_of(c),
                point,
                normal,
                distance,
                inside: proj.is_inside,
                surface_tag: self.surface_tag_at(c, point, normal),
            })
        }))
    }

    pub(crate) fn motion_cast(
        &self,
        d: &crate::MotionCastDesc,
        shape: &rp::SharedShape,
    ) -> Option<crate::MotionCastHit> {
        let motion = parry::query::NonlinearRigidMotion::new(
            pose(d.position, d.rotation),
            v(d.pivot),
            v(d.linear),
            angvel(d.angular),
        );
        let (h, hit) = self.with(&d.filter, |p| {
            p.cast_shape_nonlinear(&motion, shape.as_ref(), 0.0, 1.0, true)
        })?;
        let c = &self.world.colliders[h];
        let point = unv(hit.witness1);
        let normal = unv(hit.normal1);
        Some(crate::MotionCastHit {
            entity: entity_of(c),
            body: body_of(c),
            fraction: hit.time_of_impact,
            point,
            normal,
            surface_tag: self.surface_tag_at(c, point, normal),
        })
    }

    pub(crate) fn pid_correction(
        &self,
        entity: u64,
        d: &crate::PidDesc,
    ) -> Option<crate::PidCorrection> {
        let rb = self.world.bodies.get(self.bodies.get(&entity)?.handle)?;
        let mut pid = PidController::new(d.kp, d.ki, d.kd, rp::AxesMask::all());
        pid.lin_integral = v(d.linear_integral);
        pid.ang_integral = angvel(d.angular_integral);
        let correction = pid.rigid_body_correction(
            d.dt,
            rb,
            pose(d.position, d.rotation),
            rp::RigidBodyVelocity {
                linvel: v(d.linear),
                angvel: angvel(d.angular),
            },
        );
        Some(crate::PidCorrection {
            linear: unv(correction.linvel),
            angular: unangvel(correction.angvel),
            linear_integral: unv(pid.lin_integral),
            angular_integral: unangvel(pid.ang_integral),
        })
    }

    pub(crate) fn shape_cast_with(
        &self,
        d: &ShapeCastDesc,
        max: f32,
        shape: &rp::SharedShape,
    ) -> Result<Option<ShapeCastHit>> {
        if !d.position.is_finite() || !d.rotation.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "ShapeCastDesc.position and rotation must be finite, got {} / {}",
                    d.position, d.rotation
                ),
            ));
        }
        let dir = crate::direction(flat(d.direction), "ShapeCastDesc", PROFILE_NAME)?;
        let at = pose(d.position, d.rotation);
        let options = ShapeCastOptions::with_max_time_of_impact(max);
        Ok(self.with(&d.filter, |p| {
            p.cast_shape(&at, v(dir), shape.as_ref(), options)
                .map(|(h, hit)| {
                    let c = &self.world.colliders[h];
                    ShapeCastHit {
                        entity: entity_of(c),
                        body: body_of(c),
                        distance: hit.time_of_impact,
                        point: unv(hit.witness1),
                        normal: unv(hit.normal1),
                        surface_tag: self.surface_tag_at(c, unv(hit.witness1), unv(hit.normal1)),
                    }
                })
        }))
    }

    pub(crate) fn shape_cast_all_with(
        &self,
        d: &ShapeCastDesc,
        max: f32,
        shape: &rp::SharedShape,
        cap: usize,
    ) -> Result<Vec<ShapeCastHit>> {
        if !d.position.is_finite() || !d.rotation.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "ShapeCastDesc.position and rotation must be finite, got {} / {}",
                    d.position, d.rotation
                ),
            ));
        }
        let dir = crate::direction(flat(d.direction), "ShapeCastDesc", PROFILE_NAME)?;
        let at = pose(d.position, d.rotation);
        let options = ShapeCastOptions::with_max_time_of_impact(max);
        let mut hits = Vec::new();
        let mut seen_entities: BTreeSet<(u64, u64)> = BTreeSet::new();
        let mut excluded: Vec<rp::ColliderHandle> = Vec::new();
        for _ in 0..cap {
            let predicate = |h: rp::ColliderHandle, c: &rp::Collider| {
                !excluded.contains(&h)
                    && !seen_entities.contains(&(entity_of(c).to_bits(), body_of(c).to_bits()))
                    && keep(c, &d.filter, &self.world.bodies, &self.ext.last_hooks)
            };
            let mut filter = rp::QueryFilter::new().predicate(&predicate);
            if !d.filter.include_sensors {
                filter = filter.exclude_sensors();
            }
            let pipeline = sweeps(&self.world, filter);
            let Some((h, hit)) = pipeline.cast_shape(&at, v(dir), shape.as_ref(), options) else {
                break;
            };
            let c = &self.world.colliders[h];
            let entity = entity_of(c);
            let body = body_of(c);
            excluded.push(h);
            seen_entities.insert((entity.to_bits(), body.to_bits()));
            hits.push(ShapeCastHit {
                entity,
                body,
                distance: hit.time_of_impact,
                point: unv(hit.witness1),
                normal: unv(hit.normal1),
                surface_tag: self.surface_tag_at(c, unv(hit.witness1), unv(hit.normal1)),
            });
        }
        hits.sort_unstable_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then(a.entity.to_bits().cmp(&b.entity.to_bits()))
                .then(a.body.to_bits().cmp(&b.body.to_bits()))
        });
        Ok(hits)
    }

    pub(crate) fn overlap_with(
        &self,
        d: &OverlapDesc,
        shape: &rp::SharedShape,
    ) -> Result<Vec<Entity>> {
        if !d.position.is_finite() || !d.rotation.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "OverlapDesc.position and rotation must be finite, got {} / {}",
                    d.position, d.rotation
                ),
            ));
        }
        let at = pose(d.position, d.rotation);
        let mut hits = self.with(&d.filter, |p| {
            p.intersect_shape(at, shape.as_ref())
                .map(|(_, c)| entity_of(c))
                .collect::<Vec<_>>()
        });
        og_core::sort::sort_by_key(&mut hits, |e| e.to_bits());
        hits.dedup();
        Ok(hits)
    }

    pub(crate) fn overlap_point(&self, d: &PointOverlapDesc) -> Result<Vec<Entity>> {
        if !d.point.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("PointOverlapDesc.point must be finite, got {}", d.point),
            ));
        }
        let at = v(flat(d.point));
        let mut hits = self.with(&d.filter, |p| {
            p.intersect_point(at)
                .map(|(_, c)| entity_of(c))
                .collect::<Vec<_>>()
        });
        og_core::sort::sort_by_key(&mut hits, |e| e.to_bits());
        hits.dedup();
        Ok(hits)
    }

    /// Moves each point to the centre of the world bounds of its entity's
    /// enabled colliders (sensors included); a point whose entity has none
    /// stays. The profile's dropped axis keeps the point's own value.
    pub(crate) fn collider_centres(&self, points: &mut [(u64, Vec3)]) {
        let mut slot: IdMap<u64, usize> = IdMap::default();
        for (i, (entity, _)) in points.iter().enumerate() {
            slot.insert(*entity, i);
        }
        let mut bounds: Vec<Option<(Vec3, Vec3)>> = vec![None; points.len()];
        for (_, c) in self.world.colliders.iter() {
            if !c.is_enabled() {
                continue;
            }
            let Some(&i) = slot.get(&entity_of(c).to_bits()) else {
                continue;
            };
            let aabb = c.compute_aabb();
            let (lo, hi) = (unv(aabb.mins), unv(aabb.maxs));
            bounds[i] = Some(match bounds[i] {
                Some((a, b)) => (a.min(lo), b.max(hi)),
                None => (lo, hi),
            });
        }
        for ((_, at), b) in points.iter_mut().zip(bounds) {
            if let Some((lo, hi)) = b {
                *at += flat((lo + hi) * 0.5 - *at);
            }
        }
    }

    /// Read-only Seam X-12 dump of every active Rapier collider in
    /// deterministic order (`entity`, then collider index).
    pub(crate) fn dump_colliders(&self) -> Vec<crate::ColliderFact> {
        let mut items: Vec<(u64, u32, crate::ColliderFact)> =
            Vec::with_capacity(self.world.colliders.len());
        for (handle, c) in self.world.colliders.iter() {
            if !c.is_enabled() {
                continue;
            }
            let entity = entity_of(c).to_bits();
            let aabb = c.compute_aabb();
            let mins = unv(aabb.mins).to_array();
            let maxs = unv(aabb.maxs).to_array();
            let local_offset = c
                .position_wrt_parent()
                .map_or([0.0; 3], |p| unv(p.translation).to_array());
            let groups = c.collision_groups();
            let (body_kind, sleeping) = match c.parent().and_then(|h| self.world.bodies.get(h)) {
                Some(rb) => {
                    let kind = match rb.body_type() {
                        rp::RigidBodyType::Dynamic => "dynamic",
                        rp::RigidBodyType::Fixed => "fixed",
                        rp::RigidBodyType::KinematicPositionBased => "kinematicPosition",
                        rp::RigidBodyType::KinematicVelocityBased => "kinematicVelocity",
                        rp::RigidBodyType::SoftFrame => "softFrame",
                    };
                    (kind.to_string(), rb.is_sleeping())
                }
                None => ("fixed".to_string(), false),
            };
            let raw_idx = handle.into_raw_parts().0;
            items.push((
                entity,
                raw_idx,
                crate::ColliderFact {
                    index: 0,
                    entity,
                    shape: shape_fact(c.shape()),
                    local_offset,
                    world_aabb: [mins, maxs],
                    sensor: c.is_sensor(),
                    membership_bits: groups.memberships.bits(),
                    filter_bits: groups.filter.bits(),
                    body_kind,
                    sleeping,
                },
            ));
        }
        items.sort_unstable_by_key(|(entity, raw_idx, _)| (*entity, *raw_idx));
        let mut out = Vec::with_capacity(items.len());
        for (i, (_, _, mut fact)) in items.into_iter().enumerate() {
            fact.index = i as u32;
            out.push(fact);
        }
        out
    }

    /// Where the solid static or kinematic colliders of `entity` reach into
    /// another entity's, the deepest contact of each pair of colliders. The
    /// step makes no contact between two bodies that forces do not move, so
    /// [`crate::PhysicsSystem::dump`] has none of these. Colliders whose
    /// groups do not touch are left out.
    pub(crate) fn still_overlaps(&self, entity: Entity) -> Vec<crate::PhysicsContactDump> {
        let still = |c: &rp::Collider| {
            c.parent()
                .and_then(|h| self.world.bodies.get(h))
                .is_none_or(|b| b.is_fixed() || b.is_kinematic())
        };
        let filter = QueryFilter {
            mask: 0,
            include_sensors: false,
            exclude: Some(entity),
            kind_flags: QUERY_FIXED | QUERY_KINEMATIC,
        };
        let mut out = Vec::new();
        for (_, c) in self.world.colliders.iter() {
            if entity_of(c) != entity || !c.is_enabled() || c.is_sensor() || !still(c) {
                continue;
            }
            self.with(&filter, |p| {
                for (_, o) in p.intersect_aabb_conservative(c.compute_aabb()) {
                    if !still(o)
                        || body_of(o) == body_of(c)
                        || !c.collision_groups().test(o.collision_groups())
                    {
                        continue;
                    }
                    if let Ok(Some(hit)) =
                        contact(c.position(), c.shape(), o.position(), o.shape(), 0.0)
                        && hit.dist < 0.0
                    {
                        out.push(crate::PhysicsContactDump {
                            a: entity.to_bits(),
                            b: entity_of(o).to_bits(),
                            sensor: false,
                            manifolds: 1,
                            points: 1,
                            deepest_dist: hit.dist,
                            point: unv(hit.point1),
                            normal: unv(hit.normal1),
                        });
                    }
                }
            });
        }
        out.sort_by(|x, y| {
            x.b.cmp(&y.b)
                .then(x.deepest_dist.total_cmp(&y.deepest_dist))
        });
        out
    }
}

// ---- forces and impulses --------------------------------------------------------

/// Whether `c` is a height field's: the field, a chunk of it or its stamps.
fn is_field(c: &rp::Collider) -> bool {
    (c.user_data & USER_DATA_HEIGHTFIELD_BIT) != 0 || c.shape().as_heightfield().is_some()
}

/// Where `ray` first meets a height field's collider within `limit`: a
/// field (or chunk) hit through a sample point or a shared edge as well
/// as inside a triangle; its stamps as any mesh.
fn field_cast(
    c: &rp::Collider,
    ray: &rp::Ray,
    limit: f32,
    solid: bool,
) -> Option<rp::RayIntersection> {
    match c.shape().as_heightfield() {
        Some(field) => {
            super::super::field_ray(field, &ray.inverse_transform_by(c.position()), limit)
                .map(|hit| hit.transform_by(c.position()))
        }
        None => c
            .shape()
            .cast_ray_and_get_normal(c.position(), ray, limit, solid),
    }
}
