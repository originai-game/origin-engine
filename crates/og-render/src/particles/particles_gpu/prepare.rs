//! Frame-level particle preparation: commits completed GPU frames, resolves
//! surface/field point tables, dispatches GPU vs CPU simulation planning,
//! uploads frame buffers, and expands 2D GPU sprite instances.

use super::cpu_plan::*;
use super::draw_build::*;
use super::gpu_plan::*;
use super::*;

/// Where the points an emitter emits from come from.
#[derive(Clone, Copy)]
enum PointsFrom<'a> {
    /// Its shape.
    Shape,
    /// A skinned surface as it is posed now, and what takes the world to the system.
    Surface(&'a crate::SkinnedInstance, &'a crate::MeshData, Mat4),
    /// The renderer, for a system of its own.
    Laid(&'a [[f32; 4]]),
}

/// Ensures emitter `key`'s surface/spline points and grid field live in
/// `points` + `pool.points_shadow`, returning `(shape_len, shape_radius, pool_offset)`.
fn ensure_points(
    points: &mut HashMap<EmitterKey, PointsTable>,
    pool: &mut ParticlePool,
    scene: &RenderScene,
    key: EmitterKey,
    e: &ParticleEmitter,
    frame: u64,
    from: PointsFrom,
) -> Result<(usize, f32, Option<u32>), RenderError> {
    let fresh = match points.get(&key) {
        Some(t) => t.shape != e.shape || t.field != e.field,
        None => true,
    };
    if fresh {
        if let Some(old) = points.remove(&key)
            && let Some(offset) = old.pool_offset
        {
            pool.points_ranges
                .release(u64::from(offset), old.table.len() as u64);
        }
        let mesh = match e.shape {
            _ if matches!(from, PointsFrom::Surface(..)) => None,
            EmitterShape::Mesh { mesh } => Some(scene.mesh(mesh).ok_or_else(|| {
                RenderError::InvalidHandle(format!("{key}: mesh {}", mesh.index()))
            })?),
            _ => None,
        };
        let shape_radius = mesh.map_or(0.0, |m| {
            m.vertices
                .iter()
                .map(|v| Vec3::from(v.position).length())
                .fold(0.0_f32, f32::max)
        });
        let (samples, mut table) = match from {
            PointsFrom::Surface(_, data, _) => (
                Some(crate::particles::MeshSamples::new(data)),
                vec![[0.0; 4]; crate::particles::MESH_SAMPLE_POINTS * 2],
            ),
            PointsFrom::Laid(points) => (None, points.to_vec()),
            PointsFrom::Shape => (None, crate::particles::shape_points(&e.shape, mesh)),
        };
        let shape_len = table.len();
        if let Some(crate::particles::VectorField::Grid { vectors, .. }) = &e.field {
            table.extend(vectors.iter().map(|v| v.extend(0.0).to_array()));
        }
        let offset = pool.points_ranges.alloc(table.len() as u64) as u32;
        let end = offset as usize + table.len();
        let pool_offset = if end as u64 * 16 > pool.storage_limit {
            pool.points_ranges
                .release(u64::from(offset), table.len() as u64);
            None
        } else {
            if pool.points_shadow.len() < end {
                pool.points_shadow.resize(end, [0.0; 4]);
            }
            pool.points_shadow[offset as usize..end].copy_from_slice(&table);
            if !table.is_empty() {
                pool.points_dirty.push(offset as usize..end);
            }
            Some(offset)
        };
        points.insert(
            key,
            PointsTable {
                samples,
                shape: e.shape,
                field: e.field.clone(),
                table,
                shape_len,
                shape_radius,
                pool_offset,
                seen: frame,
            },
        );
    }
    let pt = points.get_mut(&key).expect("inserted above");
    if let (PointsFrom::Surface(inst, data, local), Some(samples)) = (from, &pt.samples) {
        let vertex = crate::mesh::skin::world_vertex(scene, inst, data);
        let positions = &mut pt.table[..pt.shape_len];
        pt.shape_radius = samples.write(positions, |k| local.transform_point3(vertex(k)));
        if let Some(start) = pt.pool_offset.map(|v| v as usize) {
            pool.points_shadow[start..start + pt.shape_len].copy_from_slice(positions);
            if !fresh {
                pool.points_dirty.push(start..start + pt.shape_len);
            }
        }
    }
    pt.seen = frame;
    Ok((pt.shape_len, pt.shape_radius, pt.pool_offset))
}

/// One system a frame steps: the system, which emitter it runs and that
/// emitter, the view layers it is drawn in and the host's history of it.
struct SystemRun<'a> {
    sys: ParticleSystem,
    key: EmitterKey,
    emitter: &'a ParticleEmitter,
    layers: u32,
    history: Option<&'a crate::particles::ParticleHistory>,
    /// The points it emits from, where the renderer lays them out.
    points: Option<&'a [[f32; 4]]>,
}

/// Only GPU-eligible systems compete for storage. Once spilled, keep their
/// CPU simulation even if space frees up, but report them every frame.
fn try_gpu(
    state: &mut SystemState,
    e: &ParticleEmitter,
    subs: &[Option<&ParticleEmitter>],
    out: &mut ParticleFrame,
    reserve: impl FnOnce(&mut SystemState) -> bool,
) -> bool {
    if !state.spilled && reserve(state) {
        return true;
    }
    state.spilled = true;
    out.gpu_spills += 1;
    if std::iter::once(e)
        .chain(subs.iter().flatten().copied())
        .any(|emitter| emitter.collision.is_some() && !emitter.collides_with_colliders())
    {
        out.depth_collision_fallbacks += 1;
    }
    false
}

impl ParticleRenderer {
    /// Applies deferred GPU system state commits if the previous frame's
    /// simulation waves actually executed, or discards them on an aborted frame.
    fn apply_committed_gpu_state(&mut self) {
        let (committed, commits) = {
            let mut cache = self.pool.cache.lock().expect("particle sim cache");
            (
                std::mem::replace(&mut cache.committed, false),
                std::mem::take(&mut cache.pending_commits),
            )
        };
        if !committed {
            return;
        }
        for c in commits {
            if let Some(state) = self.systems.get_mut(&c.id) {
                state.shift -= c.shift_consumed;
                if let Some(g) = &mut state.gpu {
                    g.last_tick = c.last_tick;
                    g.prev_transform = c.prev_transform;
                    g.clock = c.clock;
                    g.time = c.time;
                    g.was_empty = c.was_empty;
                    g.child_idle_time = c.child_idle_time;
                    g.needs_clear = false;
                    for gc in &mut g.children {
                        gc.needs_clear = false;
                    }
                }
            }
        }
    }

    /// Advances every system of the scene and the renderer's own
    /// (`internal`), plans batched GPU simulation waves, alive compaction +
    /// indirect draw args for upload after the scene's instance records.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        gpu: bool,
        indirect: bool,
        main_oit_capable: bool,
        oit_order_free: bool,
        texture_count: usize,
        texture_bounds: impl Fn(usize) -> [f32; 4],
        eye: Vec3,
        forward: Vec3,
        rain_view: &RainView,
        eyes: &[crate::frame::Frustum],
        internal: &[InternalSystem],
        posed: &crate::particles::effect_mesh::Posed,
    ) -> Result<ParticleFrame, RenderError> {
        // Complete any deferred pool grow copies and apply committed GPU state.
        self.pool.flush_pending_copies(device, queue);
        self.apply_committed_gpu_state();
        self.frame += 1;
        if self.scene_id != scene.id() {
            self.scene_id = scene.id();
            self.systems.clear();
            self.points.clear();
            self.pool.reset_allocations();
        }
        let tick_rate = scene.frame.tick_rate.max(1e-3);
        let force_fields_peak = fields_peak(&scene.world.force_fields);
        let mut out = ParticleFrame {
            grid: scene.sprite.grid,
            ..Default::default()
        };
        let mut draw_entries = std::mem::take(&mut self.draw_entries);
        draw_entries.clear();
        self.cpu_bytes.clear();
        self.pool.sim_entries_cpu.clear();
        self.pool.sim_tiles_cpu.clear();
        self.pool.sim_dispatch_bytes.clear();
        self.pool.compact_tiles_cpu.clear();
        self.pool.indirect_init_cpu.clear();

        let mut work = GpuWork {
            fields: pack_fields(&scene.world.force_fields),
            ..Default::default()
        };
        // The host's simulations by system (`RenderScene::hosted_particles`).
        let hosted_by_id: og_core::IdMap<u64, &std::sync::Arc<CpuParticles>> = scene
            .effects
            .hosted_particles
            .iter()
            .map(|(id, p)| (*id, p))
            .collect();

        // The scene's systems, then the renderer's own.
        let mut runs: Vec<SystemRun<'_>> =
            Vec::with_capacity(scene.effects.particles.len() + internal.len());
        for (i, sys) in scene.effects.particles.iter().enumerate() {
            let emitter = scene.emitters().get(sys.emitter.index()).ok_or_else(|| {
                RenderError::InvalidHandle(format!(
                    "particle system {i}: emitter {}",
                    sys.emitter.index()
                ))
            })?;
            runs.push(SystemRun {
                sys: sys.clone(),
                key: EmitterKey::Scene(sys.emitter.index()),
                emitter,
                layers: crate::views::layer_of(&scene.effects.particle_layers, i),
                history: scene.effects.particle_history.get(&sys.id).map(|h| &**h),
                points: None,
            });
        }
        let mut internal_air = None;
        for s in internal {
            // No scene emitter: the run reads its emitter by its key.
            let mut sys = ParticleSystem::new(
                s.id,
                crate::particles::EmitterHandle(u32::MAX),
                s.transform,
                s.seed,
                scene.frame.tick,
            );
            sys.start_tick = s.start;
            sys.air = internal_air
                .get_or_insert_with(|| {
                    std::sync::Arc::new(scene.atmosphere.air(scene.frame.origin))
                })
                .clone();
            runs.push(SystemRun {
                sys,
                key: EmitterKey::Internal(s.id),
                emitter: &s.emitter,
                // The default layer (views::layer_of's).
                layers: 1,
                history: None,
                points: s.points.as_deref(),
            });
        }
        let budget = crate::particles::budget::FxBudget::of(scene.frame.quality.effects);
        let mut sprite_bytes = 0u64;
        let mut tallies: Vec<Tally> = Vec::with_capacity(runs.len());
        for run in &runs {
            let (sys, key, e, layers, history) =
                (&run.sys, run.key, run.emitter, run.layers, run.history);
            // Duplicate system ids in one frame keep their first entry so the
            // same GPU slab is never simulated twice in one wave.
            if self
                .systems
                .get(&sys.id)
                .is_some_and(|s| s.seen == self.frame)
            {
                continue;
            }
            e.validate()
                .map_err(|m| RenderError::InvalidData(format!("{key}: {m}")))?;
            let quality_thinning = e.thinned(scene.frame.quality.particle_emission);
            let mut count = ParticleCount {
                id: sys.id,
                path: ParticlePath::Off,
                capacity: e.max_particles,
                spawned: Some(0),
                alive: Some(0),
                alive_lag: 0,
                draws: Some(0),
                half_res: false,
                spilled: false,
                thinning: quality_thinning,
            };
            // A quality without distortion neither simulates nor draws it.
            if !budget.distortion && matches!(e.look(), FxLook::Distortion { .. }) {
                tallies.push(Tally {
                    count,
                    counted: Some(Vec::new()),
                });
                continue;
            }
            if let Some(t) = e.texture
                && t.index() >= texture_count
            {
                return Err(RenderError::InvalidHandle(format!(
                    "{key}: texture {}",
                    t.index()
                )));
            }
            // Only the sample table is instance-specific. Switching the source
            // must not restart particles already alive in the system.
            let surface = if matches!(key, EmitterKey::Scene(_))
                && matches!(e.shape, EmitterShape::Mesh { .. })
                && !hosted_by_id.contains_key(&sys.id)
            {
                scene
                    .effects
                    .particle_surfaces
                    .get(&sys.id)
                    .and_then(|&i| scene.objects.skinned_instances.get(i))
                    .and_then(|inst| {
                        let data = scene.mesh(inst.mesh)?;
                        let transform = match e.space {
                            SimulationSpace::Local => sys.transform * sys.drawn,
                            SimulationSpace::World => sys.transform,
                        };
                        (transform.determinant() != 0.0).then(|| (inst, data, transform.inverse()))
                    })
            } else {
                None
            };
            let point_key = surface.map_or(key, |(inst, _, _)| {
                let i = inst.mesh.index();
                EmitterKey::Surface(sys.id, i, scene.mesh_revisions()[i])
            });
            let (shape_len, shape_radius, points_base) = ensure_points(
                &mut self.points,
                &mut self.pool,
                scene,
                point_key,
                e,
                self.frame,
                match (surface, run.points) {
                    (Some((inst, data, local)), _) => PointsFrom::Surface(inst, data, local),
                    (None, Some(points)) => PointsFrom::Laid(points),
                    (None, None) => PointsFrom::Shape,
                },
            )?;
            let mut points_fit = points_base.is_some();
            let points_base = points_base.unwrap_or_default();
            let grid_base = points_base + shape_len as u32;

            // Validate sub-emitters and meshes ahead of state mutation.
            let subs: Vec<Option<&ParticleEmitter>> = e
                .sub_emitters
                .iter()
                .map(|s| scene.emitters().get(s.emitter.index()))
                .collect();
            let mesh_index_count = match e.render {
                ParticleRender::Mesh { mesh } => {
                    let data = scene.mesh(mesh).ok_or_else(|| {
                        RenderError::InvalidHandle(format!("{key}: mesh {}", mesh.index()))
                    })?;
                    out.meshes.push(mesh.index());
                    if data.vertices.is_empty() {
                        0
                    } else {
                        data.indices.len() as u32
                    }
                }
                _ => 0,
            };
            let mut child_mesh_counts: Vec<u32> = Vec::with_capacity(subs.len());
            let mut child_grid_bases: Vec<(u32, u32)> = Vec::with_capacity(subs.len());
            for (k, sub) in subs.iter().enumerate() {
                let Some(ce) = sub else {
                    return Err(RenderError::InvalidHandle(format!(
                        "{key}: sub-emitter {k}: emitter {}",
                        e.sub_emitters[k].emitter.index()
                    )));
                };
                ce.validate().map_err(|m| {
                    RenderError::InvalidData(format!("{key}: sub-emitter {k}: {m}"))
                })?;
                if ce.texture.is_some_and(|t| t.index() >= texture_count) {
                    return Err(RenderError::InvalidHandle(format!(
                        "{key}: sub-emitter {k}: texture"
                    )));
                }
                let cmc = match ce.render {
                    ParticleRender::Mesh { mesh } => {
                        let data = scene.mesh(mesh).ok_or_else(|| {
                            RenderError::InvalidHandle(format!(
                                "{key}: sub-emitter {k}: mesh {}",
                                mesh.index()
                            ))
                        })?;
                        out.meshes.push(mesh.index());
                        if data.vertices.is_empty() {
                            0
                        } else {
                            data.indices.len() as u32
                        }
                    }
                    _ => 0,
                };
                child_mesh_counts.push(cmc);
                let c_idx = e.sub_emitters[k].emitter.index();
                if ce.field.is_some() {
                    let (c_slen, _, c_pbase) = ensure_points(
                        &mut self.points,
                        &mut self.pool,
                        scene,
                        EmitterKey::Scene(c_idx),
                        ce,
                        self.frame,
                        PointsFrom::Shape,
                    )?;
                    points_fit &= c_pbase.is_some();
                    let c_pbase = c_pbase.unwrap_or_default();
                    child_grid_bases.push((c_pbase, c_pbase + c_slen as u32));
                } else {
                    child_grid_bases.push((0, 0));
                }
            }

            let state = self
                .systems
                .entry(sys.id)
                .or_insert_with(|| SystemState::new(key, e.max_particles));
            let trail_need = if e.trail.is_some() {
                e.max_particles
            } else {
                0
            };
            let stale_gpu = state.emitter != key
                || state.max != e.max_particles
                || state
                    .gpu
                    .as_ref()
                    .is_some_and(|g| g.trail_max != trail_need);
            if stale_gpu {
                if let Some(old_gpu) = state.gpu.take() {
                    release_gpu_system(&mut self.pool, old_gpu, state.max);
                }
                *state = SystemState::new(key, e.max_particles);
            }
            state.seen = self.frame;
            out.capacity += e.max_particles;

            let seed = hash_seed(sys.seed);
            let interval = e.trail.map(|t| t.interval(tick_rate));
            let pull = if e.force_fields != 0.0 && e.space == SimulationSpace::World {
                e.force_fields.abs() * force_fields_peak
            } else {
                0.0
            };
            let hosted = hosted_by_id.get(&sys.id).copied();
            let colliders: Colliders<'_> = if e.collision.is_some()
                || subs.iter().flatten().any(|ce| ce.collision.is_some())
            {
                (&scene.world.colliders, &scene.world.collider_motion)
            } else {
                (&[], &[])
            };
            let sprite = match e.render {
                ParticleRender::Sprite { layer } => Some((
                    sys.layer.unwrap_or(layer),
                    match e.array {
                        Some(a) => {
                            let n_layers = scene.texture_array(a).map(|d| d.layers.len() as u32);
                            let n_layers = n_layers.ok_or_else(|| {
                                RenderError::InvalidHandle(format!(
                                    "{key}: texture array {}",
                                    a.index()
                                ))
                            })?;
                            Some((a, array_frames(&e.sheet, n_layers)))
                        }
                        None => None,
                    },
                )),
                _ => None,
            };
            let eligible = gpu
                && hosted.is_none()
                && (sprite.is_none() || e.sub_emitters.is_empty())
                && gpu_subs_ok(e, &subs);
            let use_gpu = eligible
                && try_gpu(state, e, &subs, &mut out, |state| {
                    // Views share one range; probes need a second, unlit copy
                    // for lit layers. The target binds its whole power-of-two allocation.
                    let next = sprite_bytes
                        + if let Some((layer, _)) = sprite {
                            let unlit_copy = !scene.lighting.reflection_probes.is_empty()
                                && scene
                                    .sprite
                                    .lighting_2d
                                    .is_some_and(|l| (l.min_layer..=l.max_layer).contains(&layer));
                            u64::from(e.max_particles)
                                * crate::sprites::SPRITE_STRIDE
                                * (1 + u64::from(unlit_copy))
                        } else {
                            0
                        };
                    let fits = points_fit
                        && next.next_power_of_two() <= self.pool.storage_limit
                        && reserve_system(e, &subs, trail_need, state, &mut self.pool);
                    if fits {
                        sprite_bytes = next;
                    }
                    fits
                });
            if !use_gpu && let Some(old_gpu) = state.gpu.take() {
                release_gpu_system(&mut self.pool, old_gpu, state.max);
            }
            count.capacity += subs.iter().flatten().map(|c| c.max_particles).sum::<u32>();
            count.spilled = eligible && !use_gpu;
            count.path = match (use_gpu, hosted.is_some()) {
                (true, _) => ParticlePath::Gpu,
                (false, true) => ParticlePath::Host,
                (false, false) => ParticlePath::Cpu,
            };
            let (alive_before, systems_before, sprite_systems_before) =
                (out.cpu_alive, out.systems.len(), out.sprite_systems.len());
            let meets_colliders = !use_gpu || e.collides_with_colliders();
            if e.collision.is_some() && meets_colliders && scene.world.colliders.is_empty() {
                out.collision_skipped += 1;
            }

            // CPU path consumes `state.shift` immediately; GPU path defers until commit.
            let pending = if use_gpu {
                state.shift
            } else {
                std::mem::take(&mut state.shift)
            };
            let (moved, origin) = match e.space {
                SimulationSpace::World => (pending, scene.frame.origin),
                SimulationSpace::Local => (Vec3::ZERO, Vec3::ZERO),
            };
            if !use_gpu {
                state.cpu.origin = scene.frame.origin;
                if moved != Vec3::ZERO {
                    for p in &mut state.cpu.slots {
                        for (c, d) in p.pos_age.iter_mut().zip(moved.to_array()) {
                            *c += d;
                        }
                    }
                    for p in &mut state.cpu.trail {
                        for (c, d) in p.iter_mut().zip(moved.to_array()) {
                            *c += d;
                        }
                    }
                }
                if pending != Vec3::ZERO {
                    for c in &mut state.cpu.children {
                        for p in &mut c.slots {
                            for (x, d) in p.pos_age.iter_mut().zip(pending.to_array()) {
                                *x += d;
                            }
                        }
                    }
                }
            }

            if let Some((layer, array)) = sprite
                && !use_gpu
            {
                let pt = &self.points[&point_key];
                plan_cpu_sprites(
                    scene,
                    sys,
                    e,
                    &subs,
                    hosted,
                    history,
                    &pt.table[..pt.shape_len],
                    colliders,
                    tick_rate,
                    quality_thinning,
                    (layer, layers),
                    array,
                    state,
                    &mut out,
                )?;
                count.spawned = hosted.is_none().then(|| spawned_by(state));
                count.alive = Some(out.cpu_alive - alive_before);
                count.draws = None;
                tallies.push(Tally {
                    count,
                    counted: None,
                });
                continue;
            }

            // Where the frame draws it (`ParticleSystem::drawn`).
            let drawn = sys.drawn_transform();
            let present = sys.present_seconds(tick_rate);
            let depth = (drawn.w_axis.truncate() - eye).dot(forward);
            let to_colliders = use_gpu && e.collides_with_colliders();
            let collide_depth = use_gpu && e.collision.is_some() && !to_colliders;
            let kind = match sprite {
                Some(_) => DrawKind::Sprite,
                None => draw_kind(e),
            };
            let (effect, material) = effect_of(scene, e, kind, key)?;
            let soft = if sprite.is_none() {
                soft_of(scene, e, material)
            } else {
                0.0
            };
            let invisible_parent =
                e.size[0] <= 0.0 && e.size[1] <= 0.0 && e.trail.is_none() && sprite.is_none();
            if !invisible_parent {
                out.needs_depth |=
                    soft != 0.0 || material.is_some_and(|m| crate::effect::reads_gap(scene, m));
                out.soft |= soft != 0.0;
                out.distortion |= kind == DrawKind::Distort && budget.distortion;
            }
            out.needs_depth |= collide_depth;
            let fx = fx_of(e, material);
            let look = look_of(kind, material, fx);
            let mesh = match e.render {
                ParticleRender::Mesh { mesh } => Some(mesh),
                _ => None,
            };

            let counted = if use_gpu {
                let field_origin = e.field.as_ref().map_or([[0.0; 4]; 2], |f| {
                    let (whole, rest) = crate::particles::field_origin(f, origin);
                    [
                        [whole[0] as f32, whole[1] as f32, whole[2] as f32, 0.0],
                        rest.extend(0.0).to_array(),
                    ]
                });
                let noise_origin = {
                    let (whole, rest) = crate::particles::noise_origin(origin, e.noise.frequency);
                    [
                        [whole[0] as f32, whole[1] as f32, whole[2] as f32, 0.0],
                        rest.extend(0.0).to_array(),
                    ]
                };
                let (spawned, counted) = plan_gpu_system(
                    GpuSystemCtx {
                        scene,
                        eyes,
                        sys,
                        key,
                        e,
                        subs: &subs,
                        history,
                        layers,
                        drawn,
                        present,
                        depth,
                        tick_rate,
                        seed,
                        quality_thinning,
                        moved,
                        pending,
                        noise_origin,
                        field_origin,
                        shape_len,
                        shape_radius,
                        points_base,
                        grid_base,
                        interval,
                        pull,
                        force_fields_peak,
                        sprite,
                        kind,
                        fx,
                        look,
                        soft,
                        effect,
                        mesh,
                        mesh_index_count,
                        child_mesh_counts: &child_mesh_counts,
                        child_grid_bases: &child_grid_bases,
                        invisible_parent,
                        to_colliders,
                        collide_depth,
                        indirect,
                        main_oit_capable,
                    },
                    state,
                    &mut self.pool,
                    &mut work,
                    &texture_bounds,
                    &mut draw_entries,
                    &mut out,
                )?;
                if let Some(n) = spawned {
                    state.spawned = n;
                }
                count.spawned = Some(state.spawned);
                count.alive = None;
                counted
            } else {
                let pt = &self.points[&point_key];
                plan_cpu_system(
                    CpuSystemCtx {
                        scene,
                        sys,
                        key,
                        e,
                        subs: &subs,
                        hosted,
                        history,
                        shape_pts: &pt.table[..pt.shape_len],
                        shape_radius,
                        colliders,
                        tick_rate,
                        quality_thinning,
                        seed,
                        drawn,
                        present,
                        depth,
                        layers,
                        interval,
                        pull,
                        force_fields_peak,
                        kind,
                        fx,
                        look,
                        soft,
                        effect,
                        mesh,
                        invisible_parent,
                        main_oit_capable,
                        rain_view,
                    },
                    state,
                    &mut self.cpu_bytes,
                    &texture_bounds,
                    &mut draw_entries,
                    &mut out,
                )?;
                count.spawned = hosted.is_none().then(|| spawned_by(state));
                count.alive = Some(out.cpu_alive - alive_before);
                None
            };
            let drawn_now = &out.systems[systems_before..];
            count.draws =
                Some((drawn_now.len() + out.sprite_systems.len() - sprite_systems_before) as u32);
            count.half_res = drawn_now.iter().any(|s| s.half_res);
            tallies.push(Tally { count, counted });
        }
        out.tallies = tallies;
        {
            let mut alive = self.alive.lock().unwrap_or_else(|e| e.into_inner());
            *self.counts.lock().unwrap_or_else(|e| e.into_inner()) =
                counts(&out.tallies, alive.poll(), self.frame);
        }

        out.effect_meshes = self.effect_meshes.prepare(
            device,
            queue,
            scene,
            oit_order_free,
            eye,
            forward,
            &mut out.meshes,
            &mut out.needs_depth,
            &mut out.soft,
            (budget.distortion, &mut out.distortion),
            posed,
        )?;
        let strips = crate::ribbons::reads(scene);
        out.distortion |= strips.image && budget.distortion;
        out.needs_depth |= strips.depth || (strips.image && budget.distortion);

        // Retire absent systems and return their GPU slabs to the Mega-Pool.
        let frame = self.frame;
        let pool = &mut self.pool;
        self.systems.retain(|_, s| {
            let keep = s.seen == frame;
            if !keep && let Some(g) = s.gpu.take() {
                release_gpu_system(pool, g, s.max);
            }
            keep
        });
        // Retire unused internal emitter point tables so transient internal
        // systems do not leak Mega-Pool points ranges.
        self.points.retain(|key, pt| {
            let keep = matches!(key, EmitterKey::Scene(_)) || pt.seen == frame;
            if !keep && let Some(offset) = pt.pool_offset {
                pool.points_ranges
                    .release(u64::from(offset), pt.table.len() as u64);
            }
            keep
        });

        // A display frame waits for no kernel. What it would step is left as
        // it stands, uncommitted, and catches up in the frame that has them.
        let sprites = !out.sprite_systems.is_empty();
        if out.any_gpu && !crate::deferred::waits() && !self.kernels_ahead(sprites) {
            crate::deferred::skip();
            for s in &mut out.systems {
                s.held = !matches!(s.source, VertexSource::Cpu(_));
            }
            out.sprite_systems.clear();
            work = GpuWork::default();
            self.pool.sim_entries_cpu.clear();
            self.pool.compact_tiles_cpu.clear();
            self.pool.indirect_init_cpu.clear();
        }
        let pool = &mut self.pool;
        let (waves, min_sub_counters) = assemble_waves(pool, &work);
        out.gpu_plan = FrameGpuPlan {
            waves,
            min_sub_counters,
            compact_particle_slots: work.compact_particle_slots,
            compact_trail_slots: work.compact_trail_slots,
            compact_tiles: pool.compact_tiles_cpu.len() as u32,
            compact_indirect: pool.indirect_init_cpu.len() as u32,
        };
        out.any_gpu = !out.gpu_plan.waves.is_empty()
            || out.gpu_plan.compact_tiles > 0
            || !out.sprite_systems.is_empty();

        // The unsupported diagnostic is opaque, not emitted light.
        if scene.frame.debug != crate::DebugView::None {
            for s in &mut out.systems {
                if s.kind != DrawKind::Sprite {
                    s.fx = FxLook::Emissive {
                        opacity: 1.0,
                        exposure_weight: 1.0,
                    };
                }
            }
        }
        // Far systems first; at the same depth as `fx_order` lays them.
        og_core::sort::sort_by(&mut out.systems, |a, b| {
            b.depth
                .total_cmp(&a.depth)
                .then(fx_order(a.fx).cmp(&fx_order(b.fx)))
                .then(a.id.cmp(&b.id))
                .then(a.child.cmp(&b.child))
        });

        // Upload force fields and scene colliders for compute simulation.
        if !out.gpu_plan.waves.is_empty() {
            let bytes: &[u8] = bytemuck::cast_slice(&work.fields);
            if bytes.len() as u64 > self.fields.size() {
                self.fields = field_buffer(
                    device,
                    buffer_growth(bytes.len() as u64, self.pool.storage_limit)?,
                );
                self.fields_gen += 1;
            }
            crate::traffic::write_buffer(queue, &self.fields, 0, bytes);
            if !work.colliding.is_empty() {
                let entries = &self.pool.sim_entries_cpu;
                let motion = &scene.world.collider_motion;
                let bounds: Vec<(Vec3, Vec3)> = (work.colliding.iter())
                    .map(|(near, b)| {
                        let came = near.iter().map(|&k| entries[k as usize].collision[3]);
                        crate::scene_colliders::swept(*b, motion, came.fold(0.0, f32::max))
                    })
                    .collect();
                let (lists, _) = self.colliders.write(
                    device,
                    queue,
                    &scene.world.colliders,
                    &scene.world.collider_motion,
                    &bounds,
                );
                for ((entries, _), list) in work.colliding.iter().zip(lists) {
                    for &ei in entries {
                        let g = &mut self.pool.sim_entries_cpu[ei as usize];
                        g.collision[0] = 2.0;
                        g.info[2] = list;
                    }
                }
            }
        }

        // Record deferred commits so `simulate` confirms them if the frame runs.
        {
            let mut cache = self.pool.cache.lock().expect("particle sim cache");
            cache.committed = false;
            cache.pending_commits = work.commits;
        }
        self.draw_entries = draw_entries;
        Ok(out)
    }

    /// Allocate after the geometry, so the initial burst of transient effects
    /// does not determine the layout of the long-lived instance buffers.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &ParticleFrame,
    ) -> Result<(), RenderError> {
        let plan = &frame.gpu_plan;
        self.pool.ensure_persistent(device, plan.min_sub_counters)?;
        self.pool.upload_points(device, queue)?;
        self.pool.upload_sim_work(device, queue)?;
        self.pool.upload_compact_work(
            device,
            queue,
            plan.compact_particle_slots,
            plan.compact_trail_slots,
        )?;

        // Upload lean draw-only emitter uniforms.
        let draw_entries = &self.draw_entries;
        if !draw_entries.is_empty() {
            let size = EMITTER_DRAW_STRIDE * draw_entries.len() as u64;
            if size > self.emitter_draw_buffer.size() {
                self.emitter_draw_buffer = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some("emitters (draw)"),
                        size: buffer_growth(size, device.limits().max_buffer_size)?,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                );
                self.emitter_draw_gen += 1;
            }
            let bytes = &mut self.emitter_draw_bytes;
            bytes.resize(size as usize, 0);
            for (i, e) in draw_entries.iter().enumerate() {
                let at = i * EMITTER_DRAW_STRIDE as usize;
                bytes[at..at + std::mem::size_of::<EmitterDrawGpu>()]
                    .copy_from_slice(bytemuck::bytes_of(e));
            }
            crate::traffic::write_buffer(queue, &self.emitter_draw_buffer, 0, bytes);
        }
        // The CPU path's vertices, written when they differ from the last
        // ones written: a frame between ticks draws the tick's again.
        if !self.cpu_bytes.is_empty() {
            let size = self.cpu_bytes.len() as u64;
            let grown = size > self.cpu_vertices.size();
            if grown {
                self.cpu_vertices = cpu_vertex_buffer(
                    device,
                    buffer_growth(size, device.limits().max_buffer_size)?,
                );
            }
            if grown || self.cpu_bytes != self.cpu_written {
                crate::traffic::write_buffer(queue, &self.cpu_vertices, 0, &self.cpu_bytes);
                std::mem::swap(&mut self.cpu_bytes, &mut self.cpu_written);
            }
        }
        Ok(())
    }

    /// Writes the parameters of [`ParticleRenderer::expand_sprites`]'
    /// ranges (before the frame's encoder runs).
    pub fn prepare_sprites(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &ParticleFrame,
        ranges: &crate::sprites::GpuSprites,
    ) {
        if ranges.ranges.is_empty() {
            return;
        }
        let size = SPRITE_PARAMS_STRIDE * ranges.ranges.len() as u64;
        if size > self.sprites_params.size() {
            self.sprites_params = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("particle sprites"),
                    size: size.next_power_of_two(),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.sprites_params_gen += 1;
        }
        let bytes = &mut self.pool.sprite_bytes;
        bytes.clear();
        bytes.resize(size as usize, 0);
        for (k, r) in ranges.ranges.iter().enumerate() {
            let s = &frame.sprite_systems[r.system];
            let groups = r.count.div_ceil(64);
            let p = SpriteParamsGpu {
                first: r.first,
                max: r.count,
                frames: s.frames,
                columns: s.columns,
                rows: s.rows,
                array: u32::from(s.array.is_some()),
                soft: u32::from(s.soft),
                particle_base: s.particle_base,
                r0_start: s.slots[0].start,
                r0_len: s.slots[0].end - s.slots[0].start,
                r1_start: s.slots[1].start,
                dispatch_x: dispatch_2d(groups).0,
                z: s.z,
                glow: s.glow,
                lit: r.lit,
                grid: frame.grid,
            };
            let at = k * SPRITE_PARAMS_STRIDE as usize;
            bytes[at..at + std::mem::size_of::<SpriteParamsGpu>()]
                .copy_from_slice(bytemuck::bytes_of(&p));
        }
        crate::traffic::write_buffer(queue, &self.sprites_params, 0, bytes);
    }

    /// Writes the instances of the sprite-mode systems simulated in compute
    /// into `target` using one cached bind group over `particles_pool`.
    pub fn expand_sprites(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame: &ParticleFrame,
        ranges: &crate::sprites::GpuSprites,
        target: &wgpu::Buffer,
    ) {
        if ranges.ranges.is_empty() {
            return;
        }
        let group = {
            let key = (
                self.emitter_draw_gen,
                self.pool.particles_gen,
                self.sprites_params_gen,
                target.clone(),
            );
            let mut cache = self.pool.cache.lock().expect("particle sim cache");
            if let Some((k, g)) = &cache.sprites
                && *k == key
            {
                g.clone()
            } else {
                let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("particle sprites"),
                    layout: &self.sprites_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.emitter_draw_buffer,
                                offset: 0,
                                size: wgpu::BufferSize::new(
                                    std::mem::size_of::<EmitterDrawGpu>() as u64
                                ),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.pool.particles.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &self.sprites_params,
                                offset: 0,
                                size: wgpu::BufferSize::new(
                                    std::mem::size_of::<SpriteParamsGpu>() as u64
                                ),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: target.as_entire_binding(),
                        },
                    ],
                });
                cache.sprites = Some((key, g.clone()));
                g
            }
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("particle sprites"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.sprites_pipeline.wait());
        for (k, r) in ranges.ranges.iter().enumerate() {
            if r.count == 0 {
                continue;
            }
            let s = &frame.sprite_systems[r.system];
            let (dx, dy) = dispatch_2d(r.count.div_ceil(64));
            pass.set_bind_group(
                0,
                &group,
                &[
                    (u64::from(s.draw_entry) * EMITTER_DRAW_STRIDE) as u32,
                    (k as u64 * SPRITE_PARAMS_STRIDE) as u32,
                ],
            );
            pass.dispatch_workgroups(dx, dy, 1);
        }
    }
}

#[test]
fn spill_stays_on_cpu_and_counts_depth_once_per_system_each_frame() {
    use crate::particles::{CollisionTarget, ParticleCollision};

    let depth = ParticleEmitter {
        collision: Some(ParticleCollision {
            against: CollisionTarget::Depth,
            ..Default::default()
        }),
        ..Default::default()
    };
    let sprite = ParticleEmitter {
        render: ParticleRender::Sprite { layer: 0 },
        ..depth.clone()
    };
    let parent = ParticleEmitter {
        collision: Some(ParticleCollision::default()),
        ..Default::default()
    };
    let key = EmitterKey::Scene(0);
    let mut state = SystemState::new(key, parent.max_particles);
    let mut first = ParticleFrame::default();
    let subs = [Some(&depth), Some(&depth)];
    assert!(!try_gpu(&mut state, &parent, &subs, &mut first, |_| false));
    assert_eq!((first.gpu_spills, first.depth_collision_fallbacks), (1, 1));

    let mut next = ParticleFrame::default();
    assert!(!try_gpu(&mut state, &parent, &subs, &mut next, |_| true));
    assert_eq!((next.gpu_spills, next.depth_collision_fallbacks), (1, 1));

    for e in [&sprite, &parent, &depth] {
        let mut fresh = SystemState::new(key, e.max_particles);
        assert!(try_gpu(&mut fresh, e, &[], &mut next, |_| true));
        assert!(!try_gpu(&mut fresh, e, &[], &mut next, |_| false));
    }
    assert_eq!((next.gpu_spills, next.depth_collision_fallbacks), (4, 2));
}

/// The particles a CPU system's schedule has spawned since it started, as
/// of the last tick it stepped.
fn spawned_by(state: &mut SystemState) -> u64 {
    if let Some(s) = state.cpu.steps.last() {
        state.spawned = s.first + u64::from(s.count);
    }
    state.spawned
}
