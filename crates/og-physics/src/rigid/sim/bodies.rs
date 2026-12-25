use super::*;

/// Each body's rapier handle, in scene order, and by entity for the
/// passes that look bodies up (joints, vehicles, water), built on the
/// first lookup.
pub(crate) struct Handles<'s> {
    scene: &'s Scene,
    pub(crate) by_body: Vec<rp::RigidBodyHandle>,
    /// Colliders inserted or whose position/shape/enabled state changed during `sync`.
    pub(crate) dirty_colliders: Vec<rp::ColliderHandle>,
    /// The static colliders `sync` moved or reshaped, as they were.
    pub(super) moved_statics: Vec<Mover>,
    /// Newly inserted colliders during `sync` (for incremental `sync_hooks`).
    pub(crate) added_colliders: Vec<rp::ColliderHandle>,
    by_entity: std::sync::OnceLock<IdMap<u64, rp::RigidBodyHandle>>,
}

impl Handles<'_> {
    /// The handle of the body of entity `key`.
    pub(crate) fn get(&self, key: &u64) -> Option<&rp::RigidBodyHandle> {
        self.by_entity
            .get_or_init(|| {
                self.scene
                    .bodies
                    .iter()
                    .map(|b| b.entity.to_bits())
                    .zip(self.by_body.iter().copied())
                    .collect()
            })
            .get(key)
    }
}

/// `f` on the ranges of the scene's bodies, by [`crate::Grains::bodies`] a
/// task on the lanes from two of them, the ranges' results joined in body
/// order.
pub(super) fn by_bodies<R: Send>(
    n: usize,
    f: impl Fn(std::ops::Range<usize>) -> Vec<R> + Sync + Send,
) -> Vec<R> {
    let mut parts = crate::lanes::map_ranges(n, crate::lanes::now().bodies, f);
    if parts.len() == 1 {
        parts.pop().unwrap_or_default()
    } else {
        parts.into_iter().flatten().collect()
    }
}

pub(super) fn simulated(b: &Body) -> bool {
    b.body.kind == BODY_DYNAMIC && b.control.is_none()
}

/// A kinematic body with a nonzero unlocked og.Velocity in this profile:
/// the step moves it by it and writes its Transform back.
pub(super) fn moves_itself(b: &Body) -> bool {
    if b.body.kind != BODY_KINEMATIC || b.control.is_some() {
        return false;
    }
    let Some(v) = b.velocity else {
        return false;
    };
    let u = unlocked(v, b.body.lock);
    let lin = flat(u.linear);
    let ang = angvel(u.angular);
    lin != Vec3::ZERO || ang != angvel(Vec3::ZERO)
}

/// What [`sync`] does to a body, decided from the body and what physics
/// last left it at (read only, by ranges of bodies on the lanes), then
/// done to the rapier world in body order.
enum Plan {
    /// Still the body topology it was: patch non-structural body/collider
    /// parameters in place (preserving warm starts and attached joints),
    /// move where game code or a controller put it, and update velocity.
    Keep {
        handle: rp::RigidBodyHandle,
        patch_body: bool,
        patch_own_collider: bool,
        patch_children: bool,
        position: Option<rp::Pose>,
        velocity: Option<(rp::Vector, rp::AngVector)>,
    },
    /// New, or its kind, mass/COM, collider shape/topology or scale changed,
    /// or it gained or lost its controller: built afresh.
    Build,
}

/// Whether two colliders have the same structural topology (shape, size,
/// round_radius, contact_skin, offset, density, sensor flag); friction/
/// restitution/combine/layers/mask/solver_layers/solver_mask/enabled are
/// patched in place without rebuilding the collider or body.
fn same_collider_topology(a: &Collider, b: &Collider) -> bool {
    let topo = |x: &Collider| Collider {
        friction: 0.0,
        restitution: 0.0,
        layers: 0,
        mask: 0,
        friction_combine: 0,
        restitution_combine: 0,
        solver_layers: 0,
        solver_mask: 0,
        enabled: true,
        ..*x
    };
    topo(a) == topo(b)
}

/// Whether `b`'s child colliders have the same topology as built, returning
/// `(same_topology, any_param_changed)`.
fn compare_children(b: &Body, built: Option<&Vec<TrackedChild>>) -> (bool, bool) {
    match built {
        None => (b.children.is_empty(), false),
        Some(built) => {
            if built.len() != b.children.len() {
                return (false, false);
            }
            let mut param_changed = false;
            for (t, c) in built.iter().zip(&b.children) {
                if t.entity != c.entity.to_bits()
                    || t.position != c.position
                    || t.quaternion != c.quaternion
                    || t.scale != c.scale
                    || !same_collider_topology(&t.collider, &c.collider)
                {
                    return (false, false);
                }
                if t.collider != c.collider {
                    param_changed = true;
                }
            }
            (true, param_changed)
        }
    }
}

/// Whether two og.RigidBody values have the same structural topology
/// (kind, mass, center_of_mass); damping, gravity_scale, lock, ccd,
/// dominance, enabled, gyroscopic and additional_solver_iterations are
/// patched in place without losing warm starts or rebuilding joints.
fn same_body_topology(a: &RigidBody, b: &RigidBody) -> bool {
    a.kind == b.kind && a.mass == b.mass && a.center_of_mass == b.center_of_mass
}

fn body_params_differ(a: &RigidBody, b: &RigidBody) -> bool {
    a.linear_damping != b.linear_damping
        || a.angular_damping != b.angular_damping
        || a.gravity_scale != b.gravity_scale
        || a.lock != b.lock
        || a.ccd != b.ccd
        || a.dominance != b.dominance
        || a.enabled != b.enabled
        || a.gyroscopic != b.gyroscopic
        || a.additional_solver_iterations != b.additional_solver_iterations
}

/// Whether the rapier body was built for a controller to place (`body_kind`
/// in stepping.rs), not to move as its own kind does.
fn walked(built: &rp::RigidBodySet, handle: rp::RigidBodyHandle) -> bool {
    built
        .get(handle)
        .is_some_and(|rb| rb.body_type() == rp::RigidBodyType::KinematicPositionBased)
}

fn plan(
    b: &Body,
    built: &rp::RigidBodySet,
    tracked: &IdMap<u64, Tracked>,
    compounds: &IdMap<u64, Vec<TrackedChild>>,
    stale: &BTreeSet<u64>,
) -> Plan {
    let key = b.entity.to_bits();
    match tracked.get(&key) {
        Some(t)
            if same_body_topology(&t.body, &b.body)
                && t.scale == b.scale
                && walked(built, t.handle) == b.control.is_some() =>
        {
            let own_ok = match (&t.collider, &b.collider) {
                (None, None) => true,
                (Some(tc), Some(bc))
                    if b.control.is_some()
                        && tc.shape == SHAPE_CAPSULE
                        && bc.shape == SHAPE_CAPSULE =>
                {
                    same_collider_topology(
                        &Collider {
                            height: bc.height,
                            radius: bc.radius,
                            offset: bc.offset,
                            ..*tc
                        },
                        bc,
                    )
                }
                (Some(tc), Some(bc)) => same_collider_topology(tc, bc) && !remade(bc, stale),
                _ => false,
            };
            if !own_ok || b.children.iter().any(|c| remade(&c.collider, stale)) {
                return Plan::Build;
            }
            let (children_ok, patch_children) = compare_children(b, compounds.get(&key));
            if !children_ok {
                return Plan::Build;
            }
            let patch_body = body_params_differ(&t.body, &b.body);
            let patch_own_collider = t.collider != b.collider;
            let kind = b.body.kind;
            let mut position = None;
            if b.placed_elsewhere(t.position, t.quaternion) {
                // Game code moved it (a kinematic body moving by its
                // velocity is where physics wrote it). Teleports, including
                // controllers, never become swept kinematic targets.
                position = Some(pose(b.position, b.quaternion));
            }
            // Only push velocity updates when velocity changed or when a
            // moving kinematic body is integrating its velocity (avoids
            // waking motionless kinematic bodies every tick).
            let vel_needed = b.control.is_none()
                && match kind {
                    BODY_DYNAMIC => t.velocity != b.velocity,
                    BODY_KINEMATIC => t.velocity != b.velocity || moves_itself(b),
                    _ => false,
                };
            let velocity = vel_needed.then(|| {
                let vel = unlocked(b.velocity.unwrap_or_default(), b.body.lock);
                (v(flat(vel.linear)), angvel(vel.angular))
            });
            Plan::Keep {
                handle: t.handle,
                patch_body,
                patch_own_collider,
                patch_children,
                position,
                velocity,
            }
        }
        _ => Plan::Build,
    }
}

/// Entity keys in ascending order (a scene's usually are already: then no
/// sort).
fn sorted_keys(keys: impl Iterator<Item = u64>) -> Vec<u64> {
    let mut keys: Vec<u64> = keys.collect();
    if !keys.is_sorted() {
        keys.sort_unstable();
    }
    keys
}

/// Keeps the entries of `map` whose key is in `live` (ascending), in one
/// walk of both; `gone` sees each other entry, in key order, as it leaves.
fn retain_live<T>(map: &mut IdMap<u64, T>, live: &[u64], mut gone: impl FnMut(&T)) {
    let mut at = 0;
    map.retain(|key, value| {
        while at < live.len() && live[at] < *key {
            at += 1;
        }
        let keep = live.get(at) == Some(key);
        if !keep {
            gone(value);
        }
        keep
    });
}

/// Whether `runs` hold the entities `synced` held, run for run.
fn same_statics(synced: &[StaticRun], runs: &[StaticRun]) -> bool {
    synced.len() == runs.len() && synced.iter().zip(runs).all(|(a, b)| a.same_entities(b))
}

/// The static colliders of `scene` a sync has to read, each with the index
/// of its run: all of them, less (when `settled`) each archetype's run
/// that is the run `synced` has at its place, which the sync that recorded
/// it left nothing to do for.
fn unsynced<'s>(
    scene: &'s Scene,
    synced: &'s [StaticRun],
    settled: bool,
) -> impl Iterator<Item = (usize, &'s Static)> {
    let mut rest = scene.statics.as_slice();
    let runs = scene.static_runs.iter().enumerate();
    runs.flat_map(move |(i, run)| {
        let stored = if run.present { run.len } else { 0 };
        let (statics, after) = rest.split_at(stored);
        rest = after;
        let same = settled
            && run.written.is_some()
            && synced.get(i).is_some_and(|prev| prev.same_content(run));
        let read = if same { &[] } else { statics };
        read.iter().map(move |s| (i, s))
    })
}

/// Whether `s` equals itself. One with a NaN in it never equals what was
/// tracked of it, so every sync moves it or builds it again: its run is
/// never one to pass over.
#[allow(clippy::eq_op)]
fn exact(s: &Static) -> bool {
    s.position == s.position
        && s.quaternion == s.quaternion
        && s.scale == s.scale
        && s.collider == s.collider
}

pub(super) fn patch_collider_in_place(
    c: &mut rp::Collider,
    next: &Collider,
    entity: Entity,
) -> Result<()> {
    for (what, x) in [
        ("friction", next.friction),
        ("restitution", next.restitution),
    ] {
        if !(x >= 0.0 && x.is_finite()) {
            return Err(invalid(what, x).context(format!("entity {entity}")));
        }
    }
    c.set_friction(next.friction);
    c.set_friction_combine_rule(combine_rule(next.friction_combine));
    c.set_restitution(next.restitution);
    c.set_restitution_combine_rule(combine_rule(next.restitution_combine));
    c.set_collision_groups(groups(next));
    c.set_solver_groups(solver_groups(next));
    c.set_enabled(next.enabled);
    Ok(())
}

/// Whether `c` is built from a mesh, field or instance set in `stale`.
fn remade(c: &Collider, stale: &BTreeSet<u64>) -> bool {
    matches!(
        c.shape,
        SHAPE_CONVEX | SHAPE_TRIMESH | SHAPE_HEIGHTFIELD | SHAPE_POLYLINE | SHAPE_CAPSULES
    ) && stale.contains(&c.mesh)
        || c.instances != 0 && stale.contains(&c.instances)
}

/// Brings static colliders in line with the scene, for the step ([`sync`])
/// and for the queries before it ([`Sim::sync_queries`]).
pub(super) struct StaticSync<'a> {
    pub(super) w: &'a mut rp::PhysicsWorld,
    pub(super) tracked: &'a mut IdMap<u64, TrackedStatic>,
    pub(super) fields: &'a mut IdMap<u64, Vec<rp::ColliderHandle>>,
    /// The meshes, fields and instance sets registered anew.
    pub(super) stale: &'a BTreeSet<u64>,
    /// The chunks edited in each field of `stale` that kept its shape.
    pub(super) edits: &'a IdMap<u64, BTreeSet<u32>>,
    /// Colliders inserted, moved or patched.
    pub(super) dirty: Vec<rp::ColliderHandle>,
    /// Those inserted.
    pub(super) added: Vec<rp::ColliderHandle>,
    /// What was moved or reshaped, as it was.
    pub(super) moved: Vec<Mover>,
}

/// Whether `s` is as it was last placed.
pub(super) fn holds(tracked: &IdMap<u64, TrackedStatic>, s: &Static) -> bool {
    tracked.get(&s.entity.to_bits()).is_some_and(|t| {
        t.position == s.position
            && t.quaternion == s.quaternion
            && t.scale == s.scale
            && t.collider == s.collider
    })
}

impl StaticSync<'_> {
    /// Moves, patches or builds the colliders of `s`.
    pub(super) fn place(&mut self, s: &Static, shared: &mut Shared) -> Result<()> {
        let key = s.entity.to_bits();
        let at = pose(s.position, s.quaternion) * local_pose(&s.collider, s.scale);
        let stale = remade(&s.collider, self.stale);
        let field = multi_field(&s.collider, shared);
        if let Some(t) = self.tracked.get(&key) {
            let one = std::slice::from_ref(&t.handle);
            let handles = self.fields.get(&key).map_or(one, Vec::as_slice);
            let mut chunks = Vec::new();
            for &h in handles {
                let c = &self.w.colliders[h];
                match c.shape().as_heightfield() {
                    Some(_) => chunks.push((c.shared_shape().clone(), *c.position())),
                    None => self.moved.push(Mover::Rigid(h, *c.position())),
                }
            }
            if !chunks.is_empty() {
                self.moved.push(Mover::Field(key, chunks));
            }
        }
        let same_topo = |t: &TrackedStatic| {
            same_collider_topology(&t.collider, &s.collider) && t.scale == s.scale
        };
        // A static field whose every change was a region edit rebuilds
        // only the chunks the edits reached, in chunk order.
        let partial = field.as_ref().and_then(|(_, chunk_count, has_stamps)| {
            let handles = self.fields.get(&key)?;
            let expected = chunk_count + usize::from(*has_stamps);
            let edited = self.edits.get(&s.collider.mesh);
            (handles.len() == expected && (!stale || (*chunk_count > 1 && edited.is_some())))
                .then(|| edited.cloned().unwrap_or_default())
        });
        match self.tracked.get_mut(&key) {
            Some(t) if same_topo(t) && (partial.is_some() || (field.is_none() && !stale)) => {
                let moved = t.position != s.position || t.quaternion != s.quaternion;
                let params_changed = t.collider != s.collider;
                match (&field, self.fields.get_mut(&key)) {
                    (Some((f, chunk_count, has_stamps)), Some(handles)) => {
                        for k in partial.unwrap_or_default() {
                            let h = &mut handles[k as usize];
                            self.w.remove_collider(*h);
                            let c =
                                chunk_collider(&s.collider, f, k, s.scale, at, s.entity, shared)?;
                            let inserted = self.w.colliders.insert(c);
                            self.w.colliders[inserted].user_data |= USER_DATA_HEIGHTFIELD_BIT;
                            *h = inserted;
                            self.dirty.push(inserted);
                            self.added.push(inserted);
                        }
                        t.handle = handles[0];
                        if moved {
                            for (k, &h) in handles[..*chunk_count].iter().enumerate() {
                                let local = if *chunk_count > 1 {
                                    at * pose(
                                        crate::chunk_offset(f, s.scale, k as u32),
                                        Quat::IDENTITY,
                                    )
                                } else {
                                    at
                                };
                                self.w.colliders[h].set_position(local);
                            }
                            if *has_stamps {
                                self.w.colliders[handles[*chunk_count]].set_position(at);
                            }
                            self.dirty.extend_from_slice(handles);
                        }
                        if params_changed {
                            for &h in handles.iter() {
                                patch_collider_in_place(
                                    &mut self.w.colliders[h],
                                    &s.collider,
                                    s.entity,
                                )?;
                            }
                            self.dirty.extend_from_slice(handles);
                        }
                    }
                    _ => {
                        if moved {
                            self.w.colliders[t.handle].set_position(at);
                            self.dirty.push(t.handle);
                        }
                        if params_changed {
                            patch_collider_in_place(
                                &mut self.w.colliders[t.handle],
                                &s.collider,
                                s.entity,
                            )?;
                            self.dirty.push(t.handle);
                        }
                    }
                }
                t.collider = s.collider;
                t.position = s.position;
                t.quaternion = s.quaternion;
            }
            _ => {
                if let Some(t) = self.tracked.remove(&key) {
                    self.w.remove_collider(t.handle);
                }
                if let Some(chunks) = self.fields.remove(&key) {
                    for &h in &chunks[1..] {
                        self.w.remove_collider(h);
                    }
                }
                let handle = match &field {
                    Some((f, chunk_count, has_stamps)) => {
                        let mut handles =
                            Vec::with_capacity(chunk_count + usize::from(*has_stamps));
                        if *chunk_count > 1 {
                            for k in 0..*chunk_count as u32 {
                                let c = chunk_collider(
                                    &s.collider,
                                    f,
                                    k,
                                    s.scale,
                                    at,
                                    s.entity,
                                    shared,
                                )?;
                                handles.push(self.w.colliders.insert(c));
                            }
                        } else {
                            let c = collider(&s.collider, s.scale, at, s.entity, 0.0, shared)?;
                            handles.push(self.w.colliders.insert(c));
                        }
                        if *has_stamps
                            && let Some(c) =
                                stamps_collider(&s.collider, s.scale, at, s.entity, shared)?
                        {
                            handles.push(self.w.colliders.insert(c));
                        }
                        let first = handles[0];
                        self.dirty.extend_from_slice(&handles);
                        self.added.extend_from_slice(&handles);
                        if handles.len() > 1 {
                            for &h in &handles {
                                self.w.colliders[h].user_data |= USER_DATA_HEIGHTFIELD_BIT;
                            }
                            self.fields.insert(key, handles);
                        }
                        first
                    }
                    None => {
                        let c = collider(&s.collider, s.scale, at, s.entity, 0.0, shared)?;
                        let inserted = self.w.colliders.insert(c);
                        self.dirty.push(inserted);
                        self.added.push(inserted);
                        inserted
                    }
                };
                self.tracked.insert(
                    key,
                    TrackedStatic {
                        handle,
                        collider: s.collider,
                        scale: s.scale,
                        position: s.position,
                        quaternion: s.quaternion,
                    },
                );
            }
        }
        Ok(())
    }
}

/// Brings the persistent rapier world in line with `scene` (bodies and
/// static colliders); returns each body's handle.
///
/// The static colliders are read by archetype: one whose og.Transform and
/// og.Collider columns were not written since the last sync holds the
/// statics that sync left tracked and built, and is passed over. What is
/// done to rapier, and in what order, is what reading them all would do:
/// nothing is done for a static that is as it was tracked.
pub(super) fn sync<'s>(
    settings: &Physics,
    dt: f32,
    scene: &'s Scene,
    shared: &mut Shared,
    sim: &mut Sim,
) -> Result<Handles<'s>> {
    if !settings.gravity.is_finite() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "og.Physics.gravity must be finite, got {}",
                settings.gravity
            ),
        ));
    }
    if !settings.contact_stiffness.is_finite() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "og.Physics.contactStiffness must be finite, got {}",
                settings.contact_stiffness
            ),
        ));
    }
    let substeps = settings.substeps.clamp(1, 16);
    let Sim {
        world: w,
        bodies: tracked,
        statics: tracked_statics,
        static_runs,
        ext,
        ..
    } = sim;
    // Taken: a sync that fails leaves none.
    let synced = std::mem::take(static_runs);
    let compounds = &mut ext.compounds;
    let new_gravity = v(settings.gravity);
    let gravity_changed = w.gravity != new_gravity;
    w.gravity = new_gravity;
    if gravity_changed {
        // Wake all sleeping dynamic bodies when world gravity changes
        // (e.g. anti-gravity, zero-g or rotated gravity).
        let wake: Vec<_> = w
            .bodies
            .iter()
            .filter(|(_, rb)| rb.is_dynamic() && rb.is_sleeping())
            .map(|(h, _)| h)
            .collect();
        for h in wake {
            w.wake_up(h, true);
        }
    }
    w.integration_parameters.dt = dt / substeps as f32;
    w.integration_parameters.num_solver_iterations =
        settings.solver_iterations.clamp(1, 32) as usize;
    // Twice as stiff against what does not give way, as rapier's defaults are.
    let stiffness = settings.contact_stiffness.clamp(10.0, 240.0);
    w.integration_parameters.contact_softness.natural_frequency = stiffness;
    (w.integration_parameters.static_contact_softness).natural_frequency = 2.0 * stiffness;

    // What is gone leaves first, in entity order.
    let live = sorted_keys(scene.bodies.iter().map(|b| b.entity.to_bits()));
    retain_live(tracked, &live, |t| {
        w.remove_body(t.handle);
    });
    if !compounds.is_empty() {
        retain_live(compounds, &live, |_| {});
    }
    // (No static is gone when every archetype holds the entities it did.)
    if !same_statics(&synced, &scene.static_runs) {
        let live = sorted_keys(scene.statics.iter().map(|s| s.entity.to_bits()));
        if !ext.fields.is_empty() {
            retain_live(&mut ext.fields, &live, |chunks| {
                for &h in &chunks[1..] {
                    w.remove_collider(h);
                }
            });
        }
        retain_live(tracked_statics, &live, |t| {
            w.remove_collider(t.handle);
        });
    }

    let stale = std::mem::take(&mut shared.stale_meshes);
    let edits = std::mem::take(&mut shared.field_edits);

    // What to do to each body, decided by ranges of bodies on the lanes;
    // then done in body order, so rapier sees its bodies touched, moved,
    // removed and inserted in the order one thread would.
    let plans = {
        let (built, tracked) = (&w.bodies, &*tracked);
        let compounds = &*compounds;
        let stale = &stale;
        by_bodies(scene.bodies.len(), |r| {
            scene.bodies[r]
                .iter()
                .map(|b| plan(b, built, tracked, compounds, stale))
                .collect()
        })
    };
    let mut by_body = Vec::with_capacity(scene.bodies.len());
    let mut dirty_colliders: Vec<rp::ColliderHandle> = Vec::new();
    let mut added_colliders: Vec<rp::ColliderHandle> = Vec::new();
    for (b, plan) in scene.bodies.iter().zip(plans) {
        let h = match plan {
            Plan::Keep {
                handle,
                patch_body,
                patch_own_collider,
                patch_children,
                position,
                velocity,
            } => {
                if !b.body.air_drag.is_finite() || b.body.air_drag < 0.0 {
                    return Err(Error::new(
                        ErrorKind::Invalid,
                        format!(
                            "entity {}: og.RigidBody.airDrag must be finite and at least 0, got {}",
                            b.entity, b.body.air_drag
                        ),
                    ));
                }
                if !b.position.is_finite() || !b.quaternion.is_finite() {
                    return Err(Error::new(
                        ErrorKind::Invalid,
                        format!("entity {}: og.Transform must be finite", b.entity),
                    ));
                }
                if let Some(vel) = b.velocity
                    && (!vel.linear.is_finite() || !vel.angular.is_finite())
                {
                    return Err(Error::new(
                        ErrorKind::Invalid,
                        format!("entity {}: og.Velocity must be finite", b.entity),
                    ));
                }
                if patch_body {
                    for (what, x) in [
                        ("linearDamping", b.body.linear_damping),
                        ("angularDamping", b.body.angular_damping),
                    ] {
                        if !(x >= 0.0 && x.is_finite()) {
                            return Err(Error::new(
                                ErrorKind::Invalid,
                                format!(
                                    "entity {}: og.RigidBody.{what} must be finite and at least 0, got {x}",
                                    b.entity
                                ),
                            ));
                        }
                    }
                    if !b.body.gravity_scale.is_finite() {
                        return Err(Error::new(
                            ErrorKind::Invalid,
                            format!(
                                "entity {}: og.RigidBody.gravityScale must be finite, got {}",
                                b.entity, b.body.gravity_scale
                            ),
                        ));
                    }
                    let rb = &mut w.bodies[handle];
                    rb.set_linear_damping(b.body.linear_damping);
                    rb.set_angular_damping(b.body.angular_damping);
                    rb.set_gravity_scale(b.body.gravity_scale, true);
                    rb.set_locked_axes(
                        rp::LockedAxes::from_bits_truncate((b.body.lock & 63) as u8),
                        true,
                    );
                    rb.enable_ccd(b.body.ccd);
                    rb.set_soft_ccd_prediction(foresight(&b.body));
                    rb.set_dominance_group(b.body.dominance.clamp(-127, 127) as i8);
                    rb.set_enabled(b.body.enabled);
                    set_gyroscopic(rb, b.body.gyroscopic);
                    rb.set_additional_solver_iterations(
                        b.body.additional_solver_iterations.min(32) as usize,
                    );
                    dirty_colliders.extend_from_slice(rb.colliders());
                }
                if patch_own_collider
                    && let Some(bc) = &b.collider
                    && let Some(&ch) = w.bodies[handle].colliders().first()
                {
                    patch_collider_in_place(&mut w.colliders[ch], bc, b.entity)?;
                    if b.control.is_some()
                        && bc.shape == SHAPE_CAPSULE
                        && let Some(shape) = primitive(bc, b.scale.abs())?
                    {
                        w.colliders[ch].set_shape(shape);
                        w.colliders[ch].set_position_wrt_parent(local_pose(bc, b.scale));
                    }
                    dirty_colliders.push(ch);
                }
                if patch_children {
                    let skip = usize::from(b.collider.is_some());
                    let handles_copy: Vec<_> = w.bodies[handle]
                        .colliders()
                        .iter()
                        .skip(skip)
                        .copied()
                        .collect();
                    for (child, ch) in b.children.iter().zip(&handles_copy) {
                        patch_collider_in_place(
                            &mut w.colliders[*ch],
                            &child.collider,
                            child.entity,
                        )?;
                    }
                    dirty_colliders.extend_from_slice(&handles_copy);
                    compounds.insert(
                        b.entity.to_bits(),
                        b.children.iter().map(TrackedChild::of).collect(),
                    );
                }
                // Borrowed only to write: rapier takes a body borrowed
                // mutably as changed.
                if let Some(at) = position {
                    let rb = &mut w.bodies[handle];
                    rb.set_position(at, true);
                    dirty_colliders.extend_from_slice(rb.colliders());
                }
                if let Some((linear, angular)) = velocity {
                    let wake = b.body.kind == BODY_DYNAMIC
                        || linear != rp::Vector::ZERO
                        || angular != angvel(Vec3::ZERO);
                    let rb = &mut w.bodies[handle];
                    rb.set_linvel(linear, wake);
                    rb.set_angvel(angular, wake);
                }
                handle
            }
            Plan::Build => {
                let key = b.entity.to_bits();
                if let Some(t) = tracked.remove(&key) {
                    w.remove_body(t.handle);
                }
                if b.children.is_empty() {
                    compounds.remove(&key);
                } else {
                    compounds.insert(key, b.children.iter().map(TrackedChild::of).collect());
                }
                let built = insert_body(w, b, shared)?;
                let cs = w.bodies[built].colliders();
                dirty_colliders.extend_from_slice(cs);
                added_colliders.extend_from_slice(cs);
                built
            }
        };
        by_body.push(h);
    }
    // A mesh or height field registered anew rebuilds colliders no write
    // touched: every static is read then.
    let settled = stale.is_empty() && edits.is_empty();
    let mut runs = scene.static_runs.clone();
    let mut statics = StaticSync {
        w,
        tracked: tracked_statics,
        fields: &mut ext.fields,
        stale: &stale,
        edits: &edits,
        dirty: Vec::new(),
        added: Vec::new(),
        moved: Vec::new(),
    };
    for (run, s) in unsynced(scene, &synced, settled) {
        if !exact(s) {
            runs[run].written = None;
        }
        if !s.position.is_finite() || !s.quaternion.is_finite() || !s.scale.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("entity {}: og.Transform must be finite", s.entity),
            ));
        }
        if settled && holds(statics.tracked, s) {
            continue;
        }
        statics.place(s, shared)?;
    }
    let StaticSync {
        dirty,
        added,
        moved: moved_statics,
        ..
    } = statics;
    dirty_colliders.extend(dirty);
    added_colliders.extend(added);

    *static_runs = runs;

    // Bodies that are no longer bodies (now static colliders or gone) were
    // removed above; a body re-made this tick keeps its joints out until
    // they are rebuilt.
    Ok(Handles {
        scene,
        by_body,
        dirty_colliders,
        moved_statics,
        added_colliders,
        by_entity: std::sync::OnceLock::new(),
    })
}

/// Applies instantaneous impulses (og.physics.applyImpulse / applyTorqueImpulse)
/// once before the substep loop, in the order given.
pub(crate) fn apply_impulses(
    sim: &mut Sim,
    handles: &Handles<'_>,
    pushes: &[crate::Push],
    pushed_bodies: &mut Vec<rp::RigidBodyHandle>,
) {
    use crate::PushKind;
    for p in pushes {
        if !matches!(p.kind, PushKind::Impulse | PushKind::TorqueImpulse) {
            continue;
        }
        let Some(&h) = handles.get(&p.entity) else {
            continue;
        };
        let rb = &mut sim.world.bodies[h];
        if !rb.is_dynamic() {
            continue;
        }
        match p.kind {
            PushKind::Impulse => match p.point {
                Some(at) => rb.apply_impulse_at_point(v(flat(p.vector)), v(at), true),
                None => rb.apply_impulse(v(flat(p.vector)), true),
            },
            PushKind::TorqueImpulse => rb.apply_torque_impulse(angvel(p.vector), true),
            _ => unreachable!(),
        }
        pushed_bodies.push(h);
    }
}

/// Applies continuous forces and torques (og.physics.applyForce / applyTorque)
/// inside each substep via Rapier's `add_force` / `add_torque` so they respect
/// `LockedAxes` and integrate consistently regardless of substep count.
pub(crate) fn apply_forces(
    sim: &mut Sim,
    handles: &Handles<'_>,
    pushes: &[crate::Push],
    forced_bodies: &mut Vec<rp::RigidBodyHandle>,
) {
    use crate::PushKind;
    for p in pushes {
        if !matches!(p.kind, PushKind::Force | PushKind::Torque) {
            continue;
        }
        let Some(&h) = handles.get(&p.entity) else {
            continue;
        };
        let rb = &mut sim.world.bodies[h];
        if !rb.is_dynamic() {
            continue;
        }
        match p.kind {
            PushKind::Force => match p.point {
                Some(at) => rb.add_force_at_point(v(flat(p.vector)), v(at), true),
                None => rb.add_force(v(flat(p.vector)), true),
            },
            PushKind::Torque => rb.add_torque(angvel(p.vector), true),
            _ => unreachable!(),
        }
        forced_bodies.push(h);
    }
}

// ---- the saved simulation ------------------------------------------------------
