//! GPU simulation wave planning, Mega-Pool slab lifecycle, deterministic
//! 3-stage sub-emitter scheduling, and alive-particle compaction.

use super::draw_build::*;
use super::*;

/// Whether a system's sub-emitters can simulate entirely on the GPU in the
/// Mega-Pool (falls back to CPU only when a child uses `rate_over_time` or
/// more than 2 bursts / >16 cycles on `SubTrigger::Life`, or sprite mode).
pub(super) fn gpu_subs_ok(e: &ParticleEmitter, subs: &[Option<&ParticleEmitter>]) -> bool {
    e.sub_emitters.iter().zip(subs).all(|(sub, ce)| {
        let Some(ce) = ce else {
            return false;
        };
        if matches!(ce.render, ParticleRender::Sprite { .. }) {
            return false;
        }
        if sub.trigger == crate::particles::SubTrigger::Life
            && (ce.rate_over_time.is_some()
                || ce.bursts.len() > 2
                || ce.bursts.iter().any(|b| b.cycles > 16))
        {
            return false;
        }
        true
    })
}

/// Releases every slab owned by a retired or reallocated [`GpuSystem`].
pub(super) fn release_gpu_system(pool: &mut ParticlePool, g: GpuSystem, max: u32) {
    pool.particle_ranges
        .release(u64::from(g.particle_base), u64::from(max));
    if g.trail_max > 0 {
        pool.trail_ranges
            .release(u64::from(g.trail_base), u64::from(g.trail_max));
    }
    for c in g.children {
        pool.particle_ranges
            .release(u64::from(c.particle_base), u64::from(c.max));
        pool.counter_ranges.release(u64::from(c.counter_idx), 1);
    }
}

/// Appends 64-slot tiles for one simulation entry into `out`.
fn push_sim_tiles(out: &mut Vec<[u32; 4]>, entry_idx: u32, max: u32) {
    let mut off = 0u32;
    let mut tile_local = 0u32;
    while off < max {
        out.push([entry_idx, off, tile_local, 0]);
        off += 64;
        tile_local += 1;
    }
}

pub(super) struct CompactPlanner<'a> {
    pub tiles: &'a mut Vec<CompactTileGpu>,
    pub indirect: &'a mut Vec<[u32; 8]>,
    pub particle_slots: u32,
    pub trail_slots: u32,
}

impl CompactPlanner<'_> {
    /// Plans compaction for one GPU system (and optionally its paired trail
    /// when `e.trail.is_some_and(|t| t.head)`), returning `(head, trail)`.
    /// `drops`: the quads a particle draws; `rain`: who sees it, as distant
    /// rain or not (particles_compact.wgsl `CompactTile`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan(
        &mut self,
        src_base: u32,
        trail_src_base: Option<u32>,
        slots: &[std::ops::Range<u32>; 2],
        kind: DrawKind,
        mesh_index_count: u32,
        (drops, rain): (std::ops::Range<u32>, f32),
        pair_trail: bool,
    ) -> (CompactDraw, Option<CompactDraw>) {
        let total_scan: u32 = slots.iter().map(|r| r.end.saturating_sub(r.start)).sum();
        let dst_base = self.particle_slots;
        self.particle_slots += total_scan;
        let (t_src, t_dst) = match trail_src_base {
            Some(sb) => {
                let db = self.trail_slots;
                self.trail_slots += total_scan;
                (sb, db)
            }
            None => (u32::MAX, 0),
        };
        let head_count = match kind {
            DrawKind::Mesh => mesh_index_count,
            DrawKind::Trail => TRAIL_POINTS as u32 * 6,
            _ => 6 * (drops.end - drops.start),
        };
        let first_tile = self.tiles.len();
        let compact_idx = self.indirect.len() as u32;
        // Both draws reference the same valid tile; only its owner scans.
        self.indirect.push([
            head_count,
            0,
            6 * drops.start,
            0,
            0,
            0,
            0,
            first_tile as u32,
        ]);
        let compact_idx2 = if pair_trail {
            let idx = self.indirect.len() as u32;
            self.indirect
                .push([TRAIL_POINTS as u32 * 6, 0, 0, 0, 0, 0, 0, first_tile as u32]);
            idx
        } else {
            u32::MAX
        };
        for r in slots.iter().filter(|r| !r.is_empty()) {
            let len = r.end - r.start;
            let mut off = 0u32;
            while off < len {
                self.tiles.push(CompactTileGpu {
                    src_base: src_base + r.start,
                    dst_base,
                    trail_src_base: if t_src == u32::MAX {
                        u32::MAX
                    } else {
                        t_src + r.start
                    },
                    trail_dst_base: t_dst,
                    slot_offset: off,
                    count: len,
                    compact_idx,
                    compact_idx2,
                    first_tile: first_tile as u32,
                    end_tile: 0,
                    live_count: 0,
                    live_offset: 0,
                    rain,
                });
                off += 64;
            }
        }
        let end_tile = self.tiles.len() as u32;
        for tile in &mut self.tiles[first_tile..] {
            tile.end_tile = end_tile;
        }
        let pool_fallback = PoolSlice {
            particles_offset: u64::from(src_base) * PARTICLE_STRIDE,
            trails_offset: trail_src_base.map_or(0, |b| u64::from(b) * TRAIL_POINTS as u64 * 16),
        };
        let head = CompactDraw {
            particles_offset: u64::from(dst_base) * PARTICLE_STRIDE,
            trails_offset: u64::from(t_dst) * TRAIL_POINTS as u64 * 16,
            indirect_offset: u64::from(compact_idx) * INDIRECT_STRIDE,
            index_count: if kind == DrawKind::Mesh {
                mesh_index_count
            } else {
                0
            },
            pool_fallback,
            eyes: None,
            seen: rain < -1.0,
        };
        let trail = pair_trail.then_some(CompactDraw {
            particles_offset: head.particles_offset,
            trails_offset: head.trails_offset,
            indirect_offset: u64::from(compact_idx2) * INDIRECT_STRIDE,
            index_count: 0,
            pool_fallback,
            eyes: None,
            seen: rain < -1.0,
        });
        (head, trail)
    }
}

/// The most pixels a metre spans at depth 1 in what draws the scene besides
/// the main camera. A view's lens may be any; a probe's faces are square.
pub(super) fn finest_eye(scene: &RenderScene) -> Option<f32> {
    if !scene.frame.views.is_empty() {
        return Some(1.0e9);
    }
    let probes = scene.lighting.reflection_probes.iter();
    let probes = probes.filter(|p| p.baked.is_none());
    probes.map(|p| 0.5 * p.face_size() as f32).reduce(f32::max)
}

/// Accumulated compute work across all GPU systems during `prepare`.
#[derive(Default)]
pub(super) struct GpuWork {
    /// Force fields followed by the motor lists of distinct tick snapshots.
    pub fields: Vec<[f32; 4]>,
    pub air_bases: HashMap<*const og_env::air::Air, u32>,
    pub shift_list: Vec<(u32, u32)>,
    pub clear_list: Vec<(u32, u32)>,
    pub wave_children: Vec<Vec<(u32, u32)>>,
    pub wave_parents: Vec<Vec<(u32, u32)>>,
    pub sub_descs_cpu: Vec<[u32; 4]>,
    pub sub_patch: Vec<u32>,
    /// Compute entries meeting scene colliders: `(sim_entry_indices, swept_bound)`.
    pub colliding: Vec<(Vec<u32>, (Vec3, Vec3))>,
    pub compact_particle_slots: u32,
    pub compact_trail_slots: u32,
    pub commits: Vec<GpuCommit>,
}

impl GpuWork {
    fn set_air(
        &mut self,
        entry: &mut EmitterSimGpu,
        e: &ParticleEmitter,
        air: &std::sync::Arc<og_env::air::Air>,
    ) {
        use og_env::air::MotorKind;
        let share = e.wind_share();
        if share == 0.0 || air.is_still() {
            return;
        }
        entry.air[..3].copy_from_slice(&air.wind.to_array());
        entry.wind = e.wind_axis(air).extend(share).to_array();
        if air.motors.is_empty() && air.gusts.amount == 0.0 {
            return;
        }
        // The scene's systems and histories own these snapshots through prepare.
        entry.air_base = *self
            .air_bases
            .entry(std::sync::Arc::as_ptr(air))
            .or_insert_with(|| {
                let base = self.fields.len();
                // How many motors, then the gusts (particles_sim.wgsl).
                let g = air.gusts;
                self.fields.extend([
                    [0.0, g.amount, g.size, 0.0],
                    g.travel,
                    g.offset.extend(0.0).to_array(),
                ]);
                for m in air.motors.iter().filter(|m| m.strength.is_finite()) {
                    let kind = match m.kind {
                        MotorKind::Omni => 0.0,
                        MotorKind::Directional => 1.0,
                        MotorKind::Vortex => 2.0,
                    };
                    self.fields.extend([
                        m.position.extend(kind).to_array(),
                        m.direction.extend(m.radius).to_array(),
                        [m.strength, m.band_width, 0.0, 0.0],
                    ]);
                }
                self.fields[base][0] = ((self.fields.len() - base - 3) / 3) as f32;
                base as u32
            });
    }
}

/// Per-system inputs needed to plan a GPU-simulated system for this frame.
pub(super) struct GpuSystemCtx<'a> {
    pub scene: &'a RenderScene,
    /// What every view, mirror and probe face of the frame sees.
    pub eyes: &'a [crate::frame::Frustum],
    pub sys: &'a ParticleSystem,
    pub key: EmitterKey,
    pub e: &'a ParticleEmitter,
    pub subs: &'a [Option<&'a ParticleEmitter>],
    pub history: Option<&'a crate::particles::ParticleHistory>,
    pub layers: u32,
    /// The emitter's drawn transform and the drawn instant
    /// ([`ParticleSystem::drawn_transform`], [`ParticleSystem::present_seconds`]).
    pub drawn: Mat4,
    pub present: f32,
    pub depth: f32,
    pub tick_rate: f32,
    pub seed: u32,
    pub quality_thinning: f32,
    pub moved: Vec3,
    pub pending: Vec3,
    pub noise_origin: [[f32; 4]; 2],
    pub field_origin: [[f32; 4]; 2],
    pub shape_len: usize,
    pub shape_radius: f32,
    pub points_base: u32,
    pub grid_base: u32,
    pub interval: Option<f32>,
    pub pull: f32,
    pub force_fields_peak: f32,
    pub sprite: Option<(i32, Option<(crate::TextureArrayHandle, u32)>)>,
    pub kind: DrawKind,
    pub fx: FxLook,
    pub look: Look,
    pub soft: f32,
    pub effect: Option<crate::EffectMaterialHandle>,
    pub mesh: Option<crate::MeshHandle>,
    pub mesh_index_count: u32,
    pub child_mesh_counts: &'a [u32],
    pub child_grid_bases: &'a [(u32, u32)],
    pub invisible_parent: bool,
    pub to_colliders: bool,
    pub collide_depth: bool,
    pub indirect: bool,
    pub main_oit_capable: bool,
}

/// Allocate before choosing the simulation path: the actual high water marks
/// include holes and slabs still held by systems that retire this frame.
pub(super) fn reserve_system(
    e: &ParticleEmitter,
    subs: &[Option<&ParticleEmitter>],
    trail_need: u32,
    state: &mut SystemState,
    pool: &mut ParticlePool,
) -> bool {
    let g = state.gpu.get_or_insert_with(|| {
        let particle_base = pool.particle_ranges.alloc(u64::from(e.max_particles)) as u32;
        let trail_base = pool.trail_ranges.alloc(u64::from(trail_need)) as u32;
        GpuSystem {
            particle_base,
            trail_base,
            trail_max: trail_need,
            needs_clear: true,
            time: 0.0,
            last_tick: None,
            prev_transform: None,
            clock: Default::default(),
            children: Vec::new(),
            was_empty: false,
            child_idle_time: 0.0,
        }
    });

    // Sync GPU child slab allocations with the emitter's sub_emitters.
    let children_match = g.children.len() == subs.len()
        && g.children
            .iter()
            .zip(&e.sub_emitters)
            .zip(subs)
            .all(|((gc, sub), ce)| {
                ce.is_some_and(|ce| gc.emitter == sub.emitter.index() && gc.max == ce.max_particles)
            });
    if !children_match {
        for old in g.children.drain(..) {
            pool.particle_ranges
                .release(u64::from(old.particle_base), u64::from(old.max));
            pool.counter_ranges.release(u64::from(old.counter_idx), 1);
        }
        for (sub, ce) in e.sub_emitters.iter().zip(subs) {
            let ce = ce.expect("validated above");
            let particle_base = pool.particle_ranges.alloc(u64::from(ce.max_particles)) as u32;
            let counter_idx = pool.counter_ranges.alloc(1) as u32;
            g.children.push(GpuChild {
                emitter: sub.emitter.index(),
                max: ce.max_particles,
                particle_base,
                counter_idx,
                needs_clear: true,
            });
        }
    }

    slabs_fit(
        pool.particle_ranges.end as u32,
        pool.trail_ranges.end as u32,
        pool.storage_limit,
    )
}

fn slabs_fit(particles: u32, trails: u32, limit: u64) -> bool {
    u64::from(particles) * PARTICLE_STRIDE <= limit
        && u64::from(trails) * TRAIL_POINTS as u64 * 16 <= limit
}

/// Plans compute waves, deferred commit, compaction and draws for one GPU
/// system. Answers the particles its schedule has spawned since it started
/// (`None`: it stepped no tick) and the indirect slots whose instance counts are its live particles
/// (empty: none can be alive; `None`: some are not counted).
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_gpu_system(
    cx: GpuSystemCtx<'_>,
    state: &mut SystemState,
    pool: &mut ParticlePool,
    work: &mut GpuWork,
    texture_bounds: &impl Fn(usize) -> [f32; 4],
    draw_entries: &mut Vec<EmitterDrawGpu>,
    out: &mut ParticleFrame,
) -> Result<(Option<u64>, Option<Vec<u32>>), RenderError> {
    let e = cx.e;
    let sys = cx.sys;
    let g = state.gpu.as_mut().expect("GPU slabs reserved");
    // Plan ticks against a copy of committed state so aborted frames never advance `g`.
    let mut next_clock = g.clock;
    let mut steps = Vec::new();
    let reset = plan_ticks(
        e,
        cx.subs,
        sys,
        g.last_tick,
        g.prev_transform,
        cx.tick_rate,
        &mut next_clock,
        cx.history,
        &mut steps,
    );
    let live = crate::particles::live_spawns(e, sys, cx.tick_rate, &next_clock);
    let slots = drawn(e.max_particles, Some(live));
    let slots_empty = slots.iter().all(|r| r.is_empty());
    let steps_dt: f32 = steps.iter().map(|s| s.dt).sum();
    let any_spawn = steps.iter().any(|s| s.count > 0);
    let spawned = steps.last().map(|s| s.first + u64::from(s.count));
    let any_child_clear = g.children.iter().any(|c| c.needs_clear);
    let next_child_idle =
        if !reset && !g.needs_clear && !any_child_clear && g.was_empty && slots_empty && !any_spawn
        {
            g.child_idle_time + steps_dt
        } else {
            0.0
        };
    let max_child_life: f32 = cx
        .subs
        .iter()
        .flatten()
        .map(|ce| ce.max_lifetime())
        .fold(0.0, f32::max);
    let children_finished =
        g.children.is_empty() || g.child_idle_time > max_child_life + 2.0 / cx.tick_rate;
    let dormant_empty = !reset
        && !g.needs_clear
        && !any_child_clear
        && g.was_empty
        && slots_empty
        && !any_spawn
        && children_finished;

    let swept = swept_bound(
        e,
        cx.subs,
        sys,
        cx.tick_rate,
        &next_clock,
        &mut state.path,
        cx.pull,
        cx.shape_radius,
    );
    let bound = swept.bound;

    if dormant_empty {
        g.last_tick = Some(sys.tick);
        g.prev_transform = Some(sys.transform);
        g.clock = next_clock;
        g.was_empty = true;
        g.child_idle_time = next_child_idle;
        state.shift = Vec3::ZERO;
        return Ok((spawned, Some(Vec::new())));
    }

    // Light alone casts no shadow into a view it is out of. While none sees
    // where it can be, it is left uncommitted as it stands, and catches up
    // in the frame that does.
    let seen = {
        let (lo, hi) = drawn_bound(e, sys, cx.drawn, bound);
        cx.eyes.iter().any(|f| f.intersects_box(lo, hi))
    };
    if !seen
        && matches!(cx.fx, FxLook::Emissive { .. })
        && cx.sprite.is_none()
        && cx.subs.is_empty()
        && !cx.collide_depth
    {
        return Ok((None, Some(Vec::new())));
    }

    let n_points = (cx.shape_len / 2) as u32;
    let clear_parent = reset || g.needs_clear;
    let mut had_waves = false;

    // Queue origin shifts (skipped when the system is being cleared).
    if !clear_parent && cx.moved != Vec3::ZERO {
        let mut entry: EmitterSimGpu = bytemuck::Zeroable::zeroed();
        entry.transform = Mat4::from_translation(cx.moved).to_cols_array_2d();
        entry.info = [e.max_particles, 0, u32::MAX, 0];
        entry.pool = [g.particle_base, g.trail_base, 0, 0];
        entry.trail[0] = e.trail.map_or(0.0, |t| t.lifetime);
        let idx = pool.sim_entries_cpu.len() as u32;
        pool.sim_entries_cpu.push(entry);
        work.shift_list.push((idx, e.max_particles));
        had_waves = true;
    }
    if !reset && cx.pending != Vec3::ZERO {
        for gc in &g.children {
            if gc.needs_clear {
                continue;
            }
            let mut entry: EmitterSimGpu = bytemuck::Zeroable::zeroed();
            entry.transform = Mat4::from_translation(cx.pending).to_cols_array_2d();
            entry.info = [gc.max, 0, u32::MAX, 0];
            entry.pool = [gc.particle_base, 0, 0, 0];
            let idx = pool.sim_entries_cpu.len() as u32;
            pool.sim_entries_cpu.push(entry);
            work.shift_list.push((idx, gc.max));
            had_waves = true;
        }
    }

    // Queue clear on reset or newly allocated slabs (persists until commit!).
    if clear_parent {
        let mut entry: EmitterSimGpu = bytemuck::Zeroable::zeroed();
        entry.info = [e.max_particles, 0, u32::MAX, 0];
        entry.pool = [g.particle_base, g.trail_base, 0, u32::MAX];
        let idx = pool.sim_entries_cpu.len() as u32;
        pool.sim_entries_cpu.push(entry);
        work.clear_list.push((idx, e.max_particles));
        had_waves = true;
    }
    for gc in &g.children {
        if reset || gc.needs_clear {
            let mut entry: EmitterSimGpu = bytemuck::Zeroable::zeroed();
            entry.info = [gc.max, 0, u32::MAX, 0];
            entry.pool = [gc.particle_base, 0, 0, gc.counter_idx];
            let idx = pool.sim_entries_cpu.len() as u32;
            pool.sim_entries_cpu.push(entry);
            work.clear_list.push((idx, gc.max));
            had_waves = true;
        }
    }

    // Queue tick waves (children integrate first, then parent simulates & counts,
    // followed by deterministic sub_scan -> sub_emit per wave).
    if work.wave_parents.len() < steps.len() {
        work.wave_parents.resize_with(steps.len(), Vec::new);
        work.wave_children.resize_with(steps.len(), Vec::new);
    }
    let mut parent_col_entries: Vec<u32> = Vec::new();
    let mut child_col_entries: Vec<Vec<u32>> = vec![Vec::new(); g.children.len()];
    let mut next_time = if reset { 0.0 } else { g.time };
    // The colliders stand where they are now in every wave: all their way
    // since the last tick simulated is the first one's (as on the CPU).
    let since = g.last_tick.filter(|_| !reset);
    let since = since.map_or(0.0, |last| {
        sys.tick.saturating_sub(last) as f32 / cx.tick_rate
    });
    for (wave_idx, s) in steps.iter().enumerate() {
        had_waves = true;
        let step_emission = s.emission.clamp(0.0, 1.0) * cx.quality_thinning;
        let came = if wave_idx == 0 { since } else { 0.0 };
        let pscale = crate::particles::transform_scale(s.transform);
        let mut sub_local_base = 0u32;
        let sub_count = g.children.len() as u32;
        if sub_count > 0 {
            sub_local_base = work.sub_descs_cpu.len() as u32;
            for (k, (gc, ce)) in g.children.iter().zip(cx.subs).enumerate() {
                let ce = ce.expect("validated above");
                let cseed = crate::particles::child_seed(cx.seed, k);
                let c_to_col = ce.collides_with_colliders();
                let c_collide_depth = ce.collision.is_some() && !c_to_col;
                out.needs_depth |= c_collide_depth;
                let (c_pbase, c_gbase) = cx.child_grid_bases[k];
                let mut cs = emitter_sim_gpu(
                    ce,
                    Mat4::IDENTITY,
                    None,
                    None,
                    s.dt,
                    s.time,
                    cseed,
                    step_emission,
                    0,
                    c_pbase,
                    c_gbase,
                    gc.particle_base,
                    0,
                    c_collide_depth,
                    true,
                    pscale,
                    crate::particles::sought(ce, s.transform, s.target, false),
                );
                cs.collision[3] = came;
                work.set_air(&mut cs, ce, &s.air);
                let c_norig = {
                    let (whole, rest) =
                        crate::particles::noise_origin(cx.scene.frame.origin, ce.noise.frequency);
                    [
                        [whole[0] as f32, whole[1] as f32, whole[2] as f32, 0.0],
                        rest.extend(0.0).to_array(),
                    ]
                };
                let c_forig = ce.field.as_ref().map_or([[0.0; 4]; 2], |f| {
                    let (whole, rest) = crate::particles::field_origin(f, cx.scene.frame.origin);
                    [
                        [whole[0] as f32, whole[1] as f32, whole[2] as f32, 0.0],
                        rest.extend(0.0).to_array(),
                    ]
                });
                cs.noise_origin = c_norig;
                cs.field_origin = c_forig;
                let child_ei = pool.sim_entries_cpu.len() as u32;
                pool.sim_entries_cpu.push(cs);
                work.wave_children[wave_idx].push((child_ei, gc.max));
                if c_to_col {
                    child_col_entries[k].push(child_ei);
                }
                let packed = pack_sub_desc(&e.sub_emitters[k], ce, child_ei, gc.counter_idx);
                work.sub_descs_cpu.extend_from_slice(&packed);
            }
        }

        let mut step_gpu = emitter_sim_gpu(
            e,
            s.transform,
            s.prev_transform,
            Some(s),
            s.dt,
            s.time,
            cx.seed,
            step_emission,
            n_points,
            cx.points_base,
            cx.grid_base,
            g.particle_base,
            g.trail_base,
            cx.collide_depth,
            false,
            1.0,
            crate::particles::sought(e, s.transform, s.target, e.space == SimulationSpace::Local),
        );
        step_gpu.collision[3] = came;
        work.set_air(&mut step_gpu, e, &s.air);
        step_gpu.noise_origin = cx.noise_origin;
        step_gpu.field_origin = cx.field_origin;
        if let Some(iv) = cx.interval {
            let (first_idx, count) = crate::particles::trail_samples(s.time, s.dt, iv);
            step_gpu.trail[2] = iv;
            step_gpu.trail[3] = if count > 0 { first_idx as f32 } else { -1.0 };
            step_gpu.pool[3] = count as u32;
            next_time = s.time;
        }
        if sub_count > 0 {
            step_gpu.sub_info = [sub_local_base, sub_count, 0, 0];
        }
        let parent_ei = pool.sim_entries_cpu.len() as u32;
        pool.sim_entries_cpu.push(step_gpu);
        if sub_count > 0 {
            work.sub_patch.push(parent_ei);
        }
        work.wave_parents[wave_idx].push((parent_ei, e.max_particles));
        if cx.to_colliders {
            parent_col_entries.push(parent_ei);
        }
    }

    // Deduplicate collider list lookups: one swept bound per colliding system/child!
    if !parent_col_entries.is_empty() {
        work.colliding.push((parent_col_entries, bound));
    }
    let parent_scale = crate::particles::transform_scale(sys.transform);
    for (k, entries) in child_col_entries.into_iter().enumerate() {
        if !entries.is_empty()
            && let Some(ce) = cx.subs[k]
            && let Some(cb) = child_bound(
                ce,
                sys,
                Some(swept),
                e.sub_emitters[k].inherit_velocity,
                parent_scale,
                cx.tick_rate,
                cx.force_fields_peak,
            )
        {
            work.colliding.push((entries, cb));
        }
    }

    // Defer state mutation if GPU waves were scheduled; otherwise commit immediately.
    if had_waves {
        work.commits.push(GpuCommit {
            id: sys.id,
            shift_consumed: cx.pending,
            last_tick: Some(sys.tick),
            prev_transform: Some(sys.transform),
            clock: next_clock,
            time: next_time,
            was_empty: slots_empty && !reset,
            child_idle_time: next_child_idle,
        });
    } else {
        g.last_tick = Some(sys.tick);
        g.prev_transform = Some(sys.transform);
        g.clock = next_clock;
        g.time = next_time;
        g.was_empty = slots_empty && !reset;
        g.child_idle_time = next_child_idle;
    }

    out.ticks += steps.len() as u32;
    out.any_gpu = true;

    // Parent draw & compaction (skip if invisible zero-size parent or empty live window).
    let mut counted = Some(Vec::new());
    if let Some((layer, array)) = cx.sprite {
        if !slots_empty {
            counted = None;
            let live_count: u32 = slots.iter().map(|r| r.end - r.start).sum();
            let draw_entry = draw_entries.len() as u32;
            let mut draw = emitter_draw_gpu(
                e,
                cx.drawn,
                cx.present,
                (sys.tint, sys.opacity),
                sys.hue,
                cx.seed,
                e.texture.is_some(),
                cx.soft,
                FULL_UV,
                false,
                cx.fx,
                crate::particles::budget::FxBudget::of(cx.scene.frame.quality.effects).cheap_medium,
                cx.quality_thinning,
            );
            newest_sample(&mut draw, cx.interval, next_time);
            draw_entries.push(draw);
            out.sprite_systems.push(SpriteSystem {
                draw_entry,
                particle_base: g.particle_base,
                slots,
                layer,
                layers: cx.layers,
                blend: super::cpu_plan::sprite_blend(e),
                glow: super::cpu_plan::sprite_glow(e),
                soft: e.round || (e.texture.is_none() && array.is_none()),
                texture: if array.is_some() { None } else { e.texture },
                array: array.map(|(a, _)| a),
                frames: array.map_or_else(|| sheet_frames(&e.sheet), |(_, n)| n),
                columns: e.sheet.columns.max(1),
                rows: e.sheet.rows.max(1),
                max: live_count,
                z: cx.drawn.w_axis.z,
            });
        }
    } else if !cx.invisible_parent && !slots_empty {
        let draw_entry = draw_entries.len() as u32;
        let mut draw = emitter_draw_gpu(
            e,
            cx.drawn,
            cx.present,
            (sys.tint, sys.opacity),
            sys.hue,
            cx.seed,
            e.texture.is_some(),
            cx.soft,
            billboard_crop(e, texture_bounds),
            false,
            cx.fx,
            crate::particles::budget::FxBudget::of(cx.scene.frame.quality.effects).cheap_medium,
            cx.quality_thinning,
        );
        newest_sample(&mut draw, cx.interval, next_time);
        draw_entries.push(draw);
        let has_trail = e.trail.is_some();
        let head_drawn = e.trail.is_none_or(|t| t.head);
        let actual_kind = if has_trail && !head_drawn {
            DrawKind::Trail
        } else {
            cx.kind
        };
        let pair_trail = has_trail && head_drawn;
        let can_compact = cx.indirect && (actual_kind != DrawKind::Mesh || cx.mesh_index_count > 0);
        let far = og_render_data::PrecipitationLayer::DistantRain;
        let rain = e.precipitation == far;
        // Thousands of leaves fall all round the eye, each a mesh.
        let leaves = e.blade > 0.0 && e.space == SimulationSpace::World;
        let seen = match (rain, leaves) {
            (true, _) => -1.0,
            (_, true) => -2.0,
            _ => 0.0,
        };
        let (head_source, trail_source) = if can_compact {
            let mut planner = CompactPlanner {
                tiles: &mut pool.compact_tiles_cpu,
                indirect: &mut pool.indirect_init_cpu,
                particle_slots: work.compact_particle_slots,
                trail_slots: work.compact_trail_slots,
            };
            let drops = e.precipitation.drops();
            let (mut hc, tc) = planner.plan(
                g.particle_base,
                has_trail.then_some(g.trail_base),
                &slots,
                actual_kind,
                cx.mesh_index_count,
                (0..drops, seen),
                pair_trail,
            );
            if rain && let Some(lens) = finest_eye(cx.scene) {
                // The quad past its drops stands for them all.
                let quad = (drops..drops + 1, lens);
                let base = g.particle_base;
                let (c, _) = planner.plan(base, None, &slots, actual_kind, 0, quad, false);
                hc.eyes = Some((c.particles_offset, c.indirect_offset));
            }
            work.compact_particle_slots = planner.particle_slots;
            work.compact_trail_slots = planner.trail_slots;
            if seen < 0.0 {
                // Its indirect draw counts what is in view.
                counted = None;
            }
            if let Some(c) = &mut counted {
                c.push((hc.indirect_offset / INDIRECT_STRIDE) as u32);
            }
            (VertexSource::Compact(hc), tc.map(VertexSource::Compact))
        } else {
            counted = None;
            let ps = VertexSource::Pool(PoolSlice {
                particles_offset: u64::from(g.particle_base) * PARTICLE_STRIDE,
                trails_offset: u64::from(g.trail_base) * TRAIL_POINTS as u64 * 16,
            });
            (ps, pair_trail.then_some(ps))
        };
        let (head_effect, head_look, head_mesh) = if actual_kind == DrawKind::Trail {
            let (ef, mat) = effect_of(cx.scene, e, DrawKind::Trail, cx.key)?;
            (ef, look_of(DrawKind::Trail, mat, cx.fx), None)
        } else {
            (cx.effect, cx.look, cx.mesh)
        };
        let live_count: u32 = slots.iter().map(|r| r.end - r.start).sum();
        let head_half = qualifies_half_res(
            cx.scene,
            actual_kind,
            cx.fx,
            head_look,
            e,
            cover(cx.scene, e, sys.transform, cx.depth, live_count),
            cx.main_oit_capable,
        );
        let drawn_box = drawn_bound(e, sys, cx.drawn, bound);
        out.systems.push(FrameSystem {
            id: sys.id,
            draw_entry,
            fx: cx.fx,
            texture: e.texture,
            depth: cx.depth,
            layers: cx.layers,
            child: None,
            slots: slots.clone(),
            source: head_source,
            held: false,
            bound: Some(drawn_box),
            kind: actual_kind,
            mesh: head_mesh,
            effect: head_effect,
            look: head_look,
            half_res: head_half,
        });
        if let Some(tsrc) = trail_source {
            let (ef, mat) = effect_of(cx.scene, e, DrawKind::Trail, cx.key)?;
            let lk = look_of(DrawKind::Trail, mat, cx.fx);
            out.systems.push(FrameSystem {
                id: sys.id,
                draw_entry,
                fx: cx.fx,
                texture: e.texture,
                depth: cx.depth,
                layers: cx.layers,
                child: None,
                slots,
                source: tsrc,
                held: false,
                bound: Some(drawn_box),
                kind: DrawKind::Trail,
                mesh: None,
                effect: ef,
                look: lk,
                half_res: false,
            });
        }
    }

    if cx.invisible_parent && !slots_empty {
        counted = None;
    }

    // GPU sub-emitter children draws + compaction.
    for (k, (gc, ce)) in g.children.iter().zip(cx.subs).enumerate() {
        let Some(ce) = ce else { continue };
        out.capacity += ce.max_particles;
        let ckind = draw_kind(ce);
        let cslots = [0..gc.max, 0..0];
        let cmc = cx.child_mesh_counts[k];
        let can_compact = cx.indirect && (ckind != DrawKind::Mesh || cmc > 0);
        let csource = if can_compact {
            let mut planner = CompactPlanner {
                tiles: &mut pool.compact_tiles_cpu,
                indirect: &mut pool.indirect_init_cpu,
                particle_slots: work.compact_particle_slots,
                trail_slots: work.compact_trail_slots,
            };
            let (hc, _) = planner.plan(
                gc.particle_base,
                None,
                &cslots,
                ckind,
                cmc,
                (0..1, 0.0),
                false,
            );
            work.compact_particle_slots = planner.particle_slots;
            work.compact_trail_slots = planner.trail_slots;
            if let Some(c) = &mut counted {
                c.push((hc.indirect_offset / INDIRECT_STRIDE) as u32);
            }
            VertexSource::Compact(hc)
        } else {
            counted = None;
            VertexSource::Pool(PoolSlice {
                particles_offset: u64::from(gc.particle_base) * PARTICLE_STRIDE,
                trails_offset: 0,
            })
        };
        let cbound = child_bound(
            ce,
            sys,
            Some(swept),
            e.sub_emitters[k].inherit_velocity,
            parent_scale,
            cx.tick_rate,
            cx.force_fields_peak,
        );
        push_child_draw(
            cx.scene,
            ChildDrawArgs {
                sys,
                parent_emitter: e,
                child_idx: k,
                ce,
                seed: cx.seed,
                present: cx.present,
                depth: cx.depth,
                layers: cx.layers,
                slots: cslots,
                count: gc.max,
                source: csource,
                bound: cbound,
                main_oit_capable: cx.main_oit_capable,
                thinning: cx.quality_thinning,
            },
            texture_bounds,
            draw_entries,
            out,
        )?;
    }
    Ok((spawned, counted))
}

/// A wave's list and its tiles, which later ticks of the same systems run
/// too: a prewarm steps hundreds of ticks in one frame.
#[derive(Clone, Copy)]
struct Tiled<'a> {
    list: &'a [(u32, u32)],
    offset: u32,
    count: u32,
}

impl Tiled<'_> {
    /// How far on in the entries `list` lies, where these tiles fit it.
    fn entries_on(&self, list: &[(u32, u32)]) -> Option<u32> {
        let on = list.first()?.0.checked_sub(self.list.first()?.0)?;
        let fits = self.list.len() == list.len()
            && (self.list.iter().zip(list)).all(|(was, is)| (was.0 + on, was.1) == *is);
        fits.then_some(on)
    }
}

/// Plans one dispatch over the slots of `list`, with the tiles of `before`
/// where they fit, and answers the tiles it runs.
fn push_wave<'a>(
    waves: &mut Vec<SimWave>,
    kind: SimWaveKind,
    list: &'a [(u32, u32)],
    before: Option<Tiled<'a>>,
    tiles: &mut Vec<[u32; 4]>,
    dispatch_bytes: &mut Vec<u8>,
) -> Option<Tiled<'a>> {
    let shared = before.and_then(|b| Some((b, b.entries_on(list)?)));
    let (tiled, entries_on) = shared.unwrap_or_else(|| {
        let offset = tiles.len() as u32;
        for &(ei, max) in list {
            push_sim_tiles(tiles, ei, max);
        }
        let count = tiles.len() as u32 - offset;
        (
            Tiled {
                list,
                offset,
                count,
            },
            0,
        )
    });
    let (tile_offset, tile_count) = (tiled.offset, tiled.count);
    if tile_count == 0 {
        return before;
    }
    let dispatch_slot = waves.len() as u32;
    let at = dispatch_bytes.len();
    dispatch_bytes.resize(at + SIM_DISPATCH_STRIDE as usize, 0);
    let d = SimDispatchGpu {
        tile_offset,
        tile_count,
        dispatch_x: dispatch_2d(tile_count).0,
        entries_on,
    };
    dispatch_bytes[at..at + std::mem::size_of::<SimDispatchGpu>()]
        .copy_from_slice(bytemuck::bytes_of(&d));
    waves.push(SimWave {
        kind,
        dispatch_slot,
        tile_count,
    });
    Some(tiled)
}

/// Assembles merged compute waves (`Shift -> Clear -> [Children -> Parents ->
/// SubScan -> SubEmit]*`), assigns per-wave `sub_counters` scratch offsets,
/// patches sub-emitter descriptor offsets, and returns `(waves, min_sub_counters)`.
pub(super) fn assemble_waves(pool: &mut ParticlePool, work: &GpuWork) -> (Vec<SimWave>, u32) {
    let mut waves: Vec<SimWave> = Vec::new();

    push_wave(
        &mut waves,
        SimWaveKind::Shift,
        &work.shift_list,
        None,
        &mut pool.sim_tiles_cpu,
        &mut pool.sim_dispatch_bytes,
    );
    push_wave(
        &mut waves,
        SimWaveKind::Clear,
        &work.clear_list,
        None,
        &mut pool.sim_tiles_cpu,
        &mut pool.sim_dispatch_bytes,
    );

    let scratch_base = pool.counter_ranges.end as u32;
    let mut max_sub_counters = scratch_base;
    let mut sub_scan_jobs: Vec<[u32; 4]> = Vec::new();
    let mut sub_emit_list: Vec<(u32, u32)> = Vec::new();

    let mut tiled = None;
    for (wc, wp) in work.wave_children.iter().zip(&work.wave_parents) {
        push_wave(
            &mut waves,
            SimWaveKind::Simulate,
            wc,
            None,
            &mut pool.sim_tiles_cpu,
            &mut pool.sim_dispatch_bytes,
        );

        // Assign non-overlapping sub_counters scratch for parents in this wave.
        let mut scratch_cursor = scratch_base;
        sub_scan_jobs.clear();
        sub_emit_list.clear();
        for &(parent_ei, max) in wp {
            let sub_count = pool.sim_entries_cpu[parent_ei as usize].sub_info[1];
            if sub_count == 0 {
                continue;
            }
            let num_tiles = max.div_ceil(64);
            let tile_base = scratch_cursor;
            scratch_cursor += sub_count * num_tiles;
            let slot_base = scratch_cursor;
            scratch_cursor += sub_count * max;
            let entry = &mut pool.sim_entries_cpu[parent_ei as usize];
            entry.sub_info[2] = tile_base;
            entry.sub_info[3] = slot_base;
            for sk in 0..sub_count {
                sub_scan_jobs.push([parent_ei, sk, num_tiles, 0]);
            }
            sub_emit_list.push((parent_ei, max));
        }
        max_sub_counters = max_sub_counters.max(scratch_cursor);

        tiled = push_wave(
            &mut waves,
            SimWaveKind::Simulate,
            wp,
            tiled,
            &mut pool.sim_tiles_cpu,
            &mut pool.sim_dispatch_bytes,
        );

        if !sub_scan_jobs.is_empty() {
            let tile_offset = pool.sim_tiles_cpu.len() as u32;
            pool.sim_tiles_cpu.extend_from_slice(&sub_scan_jobs);
            let tile_count = sub_scan_jobs.len() as u32;
            let dispatch_slot = waves.len() as u32;
            let at = pool.sim_dispatch_bytes.len();
            pool.sim_dispatch_bytes
                .resize(at + SIM_DISPATCH_STRIDE as usize, 0);
            let d = SimDispatchGpu {
                tile_offset,
                tile_count,
                dispatch_x: dispatch_2d(tile_count).0,
                entries_on: 0,
            };
            pool.sim_dispatch_bytes[at..at + std::mem::size_of::<SimDispatchGpu>()]
                .copy_from_slice(bytemuck::bytes_of(&d));
            waves.push(SimWave {
                kind: SimWaveKind::SubScan,
                dispatch_slot,
                tile_count,
            });
            push_wave(
                &mut waves,
                SimWaveKind::SubEmit,
                &sub_emit_list,
                None,
                &mut pool.sim_tiles_cpu,
                &mut pool.sim_dispatch_bytes,
            );
        }
    }

    // Append sub-emitter descriptors after all wave tiles and patch parent `sub_info.x`.
    if !work.sub_descs_cpu.is_empty() {
        let sub_base_offset = pool.sim_tiles_cpu.len() as u32;
        pool.sim_tiles_cpu.extend_from_slice(&work.sub_descs_cpu);
        for &ei in &work.sub_patch {
            pool.sim_entries_cpu[ei as usize].sub_info[0] += sub_base_offset;
        }
    }

    (waves, max_sub_counters)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motor_snapshots_share_storage_but_not_their_emitters_axis_or_share() {
        use og_env::air::{Air, Motor, MotorKind};
        let mut work = GpuWork {
            fields: pack_fields(&Default::default()),
            ..Default::default()
        };
        let air = std::sync::Arc::new(Air {
            wind: Vec3::X,
            motors: vec![Motor {
                kind: MotorKind::Vortex,
                position: Vec3::X * 5.0,
                radius: 3.0,
                strength: -7.0,
                band_width: 2.0,
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut e = ParticleEmitter {
            drag: 1.0,
            ..Default::default()
        };
        let mut entry: EmitterSimGpu = bytemuck::Zeroable::zeroed();
        work.set_air(&mut entry, &e, &air);
        assert_eq!(entry.air_base, 0);
        assert_eq!(entry.air, [0.0; 4]);
        assert_eq!(work.fields.len(), 1);

        e.wind = 1.0;
        work.set_air(&mut entry, &e, &air);
        assert_eq!(entry.wind, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(entry.air_base, 1);
        e.render = ParticleRender::Sprite { layer: 0 };
        e.wind = 0.5;
        work.set_air(&mut entry, &e, &air);
        assert_eq!(entry.wind, [0.0, 0.0, 1.0, 0.5]);
        assert_eq!(entry.air_base, 1);
        assert_eq!(work.fields.len(), 7);
        assert_eq!(work.fields[1][0], 1.0);
        assert_eq!(work.fields[4], [5.0, 0.0, 0.0, 2.0]);
        assert_eq!(work.fields[5][3], 3.0);
        assert_eq!(work.fields[6], [-7.0, 2.0, 0.0, 0.0]);
    }

    #[test]
    fn paired_trails_reference_their_heads_scan_range() {
        let mut tiles = Vec::new();
        let mut args = Vec::new();
        let mut planner = CompactPlanner {
            tiles: &mut tiles,
            indirect: &mut args,
            particle_slots: 0,
            trail_slots: 0,
        };
        for base in [0, 128] {
            planner.plan(
                base,
                Some(base),
                &[0..65, 96..128],
                DrawKind::Billboard,
                0,
                (0..1, 0.0),
                true,
            );
        }
        for (i, pair) in args.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(pair[0][7], pair[1][7]);
            let first = &tiles[pair[1][7] as usize];
            assert_eq!(first.compact_idx, 2 * i as u32);
            assert_eq!(first.compact_idx2, first.compact_idx + 1);
            assert_eq!(first.end_tile - first.first_tile, 3);
        }
    }

    #[test]
    fn storage_limit_applies_to_combined_slab_extents() {
        let limit = 128 << 20;
        assert!(slabs_fit(600_000, 600_000, limit));
        assert!(slabs_fit(1 << 20, 1 << 20, limit));
        assert!(!slabs_fit(1_200_000, 1_200_000, limit));
        assert!(slabs_fit(1_200_000, 0, limit));
        assert!(!slabs_fit(3_000_000, 0, limit));
    }
}
