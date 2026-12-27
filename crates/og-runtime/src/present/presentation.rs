//! Presentation state stepped by the tick: what the
//! frames draw that depends on the ticks before the drawn one, kept here as
//! each tick starts, whether or not a frame is drawn, so a frame and a
//! capture are functions of the world and this state, never of how many
//! frames were drawn before them.
//!
//! Each particle system's ticks ([`og_render::ParticleHistory`]): the
//! renderer steps a system through the ticks it has not drawn from them
//! (where its emitter was and whether it emitted on each), not from the
//! frame's system alone.
//!
//! A probe snapshot keeps this state beside the world as a presentation
//! checkpoint ([`save`], [`restore`]), with the renderer's own (the adapted
//! auto exposure), outside `world_hash`; [`hash`] is the presentation hash
//! a snapshot reports, per host and backend.
//!
//! Presentation only: nothing here writes the world or its hash.

use crate::present::extract::RenderState;
use og_core::IdMap;
use og_ecs::World;
use std::collections::VecDeque;
use std::sync::Arc;

/// Checkpoints kept for the probe's snapshots (it keeps 16; sweeps and
/// `reload` take their own).
const KEPT: usize = 64;

/// The presentation state a world snapshot was taken with.
struct Checkpoint {
    particles: IdMap<u64, Arc<og_render::ParticleHistory>>,
    sweeps: crate::present::vfx::Sweeps,
    thrown: crate::present::vfx::Thrown,
    /// og.motion's drawn agents and the model's queued work.
    motion: crate::bind::motion::present::MotionCheckpoint,
    /// The renderer's ([`crate::RenderBackend::save_state`]): its frame
    /// history.
    renderer: u64,
    ui: Option<UiCheckpoint>,
    /// Render interpolation's: og.Camera's pose, the snaps and og-anim's
    /// poses as the snapshot's tick started, and the transforms then (the
    /// raycast record's).
    interp: crate::present::interpolate::InterpCheckpoint,
    record: crate::present::geometry::RecordCheckpoint,
    /// Per-object motion: what the frame before drew, which the next
    /// frame's motion vectors move from.
    objects: crate::present::fx::MotionCheckpoint,
    /// The streamed terrains' tiles: requested, decoded and held.
    terrain: crate::bind::terrain::TerrainCheckpoint,
    /// The models fading in and what their last step saw.
    reveal: crate::present::reveal::Reveal,
    /// Presentation-only camera feel (shakes, punch, kick).
    camera: crate::present::camera_presentation::CameraPresentationCheckpoint,
}

/// Portable UI presentation state, carried beside the simulation snapshot:
/// TS source values as opaque OGWire, deterministic tree state (focus, scroll,
/// text inputs, sound RNG, virtual cursor), and feedback cue PRNG.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct UiCheckpoint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    store: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tree: Option<og_ui::tree::TreeCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    feedback_rng: Option<u64>,
}

impl UiCheckpoint {
    pub(crate) fn save(next: Option<&crate::present::ui::Ui>) -> Self {
        Self {
            store: next
                .filter(|n| !n.store.is_empty())
                .map(|n| n.store.clone()),
            tree: next.and_then(|n| n.tree_checkpoint()),
            feedback_rng: next.map(|n| n.feedback_rng()),
        }
    }

    /// Validate the IDL checkpoint without retaining a second value store.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if let Some(bytes) = &self.store {
            og_api::wire::decode::<og_api::wire::UiStoreCheckpoint>(Some(bytes), "UI checkpoint")?;
        }
        Ok(())
    }

    pub(crate) fn restore(
        &self,
        next: &mut Option<Box<crate::present::ui::Ui>>,
    ) -> Result<(), String> {
        self.validate()?;
        let next = next.get_or_insert_with(|| Box::new(crate::present::ui::Ui::new()));
        next.store = self.store.clone().unwrap_or_else(|| {
            og_api::wire::encode_value(&og_api::wire::UiStoreCheckpoint::default())
        });
        next.store_restored = true;
        next.restore_checkpoint(self.tree.as_ref(), self.feedback_rng);
        Ok(())
    }
}

/// The checkpoints kept, newest last, by id (0 is none).
#[derive(Default)]
pub(crate) struct Checkpoints {
    next: u64,
    kept: VecDeque<(u64, Checkpoint)>,
}

/// The presentation state now, as a checkpoint for a snapshot: its id.
pub(crate) fn save(rs: &mut RenderState) -> u64 {
    let renderer = rs.backend.as_mut().map_or(0, |b| b.save_state());
    let terrain = crate::bind::terrain::checkpoint(rs);
    let ui = Some(UiCheckpoint::save(rs.ui.as_deref()));
    let c = &mut rs.checkpoints;
    c.next += 1;
    c.kept.push_back((
        c.next,
        Checkpoint {
            particles: rs.particle_history.clone(),
            sweeps: rs.sweeps.clone(),
            thrown: rs.thrown.clone(),
            motion: rs.motion.checkpoint(),
            renderer,
            ui,
            interp: rs.interp.checkpoint(),
            record: rs.geo.record_checkpoint(),
            objects: rs.fx.motion_checkpoint(),
            terrain,
            reveal: rs.reveal.clone(),
            camera: rs
                .camera_presentation
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .checkpoint(),
        },
    ));
    while c.kept.len() > KEPT {
        c.kept.pop_front();
    }
    c.next
}

pub(crate) fn validate_restore(rs: &RenderState, id: u64) -> Result<(), String> {
    if let Some((_, checkpoint)) = rs.checkpoints.kept.iter().find(|(k, _)| *k == id)
        && let Some(saved) = &checkpoint.ui
    {
        saved.validate()?;
    }
    Ok(())
}

/// Brings back checkpoint `id` with the snapshot it was taken with, so the
/// frames after it are the uninterrupted run's; 0, or one no longer kept,
/// starts the presentation state afresh (the restored tick's display
/// frames then draw the tick: their blend reads the tick before's
/// transforms, which only a checkpoint holds).
pub(crate) fn restore(rs: &mut RenderState, id: u64) {
    let kept = rs.checkpoints.kept.iter().position(|(k, _)| *k == id);
    match kept {
        Some(at) => {
            let (k, c) = rs.checkpoints.kept.remove(at).expect("found");
            rs.particle_history = c.particles.clone();
            rs.sweeps = c.sweeps.clone();
            rs.thrown = c.thrown.clone();
            rs.motion.restore(&c.motion);
            if let Some(b) = rs.backend.as_mut() {
                b.restore_state(c.renderer);
            }
            if let Some(saved) = &c.ui {
                saved
                    .restore(&mut rs.ui)
                    .expect("presentation checkpoint preflight passed");
            }
            rs.interp.restore(&c.interp);
            rs.geo.restore_record(&c.record);
            rs.fx.restore_motion(&c.objects);
            crate::bind::terrain::restore(rs, &c.terrain);
            rs.reveal = c.reveal.clone();
            rs.camera_presentation
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .restore(&c.camera);
            rs.checkpoints.kept.insert(at, (k, c));
        }
        None => {
            rs.particle_history = Default::default();
            rs.sweeps = Default::default();
            rs.thrown = Default::default();
            rs.motion.forget();
            if let Some(b) = rs.backend.as_mut() {
                b.restore_state(0);
            }
            rs.interp.forget();
            rs.fx.restore_motion(&Default::default());
            rs.reveal.forget();
            rs.camera_presentation
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .restore(&Default::default());
        }
    }
    rs.kept_models.forget();
    rs.touched_list = 0;
    rs.touched.clear();
}

/// The presentation hash: FNV-1a over the state a checkpoint keeps that the
/// CPU holds (og.motion's, then each particle system's ticks, in id order, the
/// UI's stores, tree checkpoint and feedback RNG, and the models fading in).
/// Equal hashes on one host and backend mean the same frames from the same world.
pub(crate) fn hash(rs: &RenderState) -> u64 {
    let mut h = rs.motion.hash();
    let mut put = |bytes: &[u8]| {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    rs.sweeps.fingerprint(&mut put);
    for (id, history) in rs.particle_history.iter() {
        put(&id.to_le_bytes());
        for t in history.ticks() {
            put(&t.tick.to_le_bytes());
            for v in t.transform.to_cols_array() {
                put(&v.to_bits().to_le_bytes());
            }
            for v in t
                .air
                .wind
                .to_array()
                .into_iter()
                .chain(t.air.axis.to_array())
                .chain([t.air.gusts.amount, t.air.gusts.size])
                .chain(t.air.gusts.direction.to_array())
                .chain(t.air.gusts.travel)
                .chain(t.air.gusts.offset.to_array())
            {
                put(&v.to_bits().to_le_bytes());
            }
            put(&(t.air.motors.len() as u64).to_le_bytes());
            for m in &t.air.motors {
                put(&[m.kind as u8]);
                for v in m
                    .position
                    .to_array()
                    .into_iter()
                    .chain(m.direction.to_array())
                    .chain([m.radius, m.strength, m.band_width])
                {
                    put(&v.to_bits().to_le_bytes());
                }
            }
            put(&t.emission.to_bits().to_le_bytes());
            put(&t.start_tick.to_le_bytes());
            put(&t.stop_tick.unwrap_or(u64::MAX).to_le_bytes());
            put(&t.time_scale.to_bits().to_le_bytes());
            put(&t.clock.start_tick.to_le_bytes());
            put(&t.clock.tick.to_le_bytes());
            put(&t.clock.time.to_bits().to_le_bytes());
            put(&t.clock.scale.to_bits().to_le_bytes());
            match t.clock.stop {
                Some((st, stop_t)) => {
                    put(&[1]);
                    put(&st.to_le_bytes());
                    put(&stop_t.to_bits().to_le_bytes());
                }
                None => put(&[0]),
            }
            put(&t.clock.distance.to_bits().to_le_bytes());
        }
    }
    if let Some(next) = rs.ui.as_deref() {
        put(&next.store);
        put(&next.feedback_rng().to_le_bytes());
        if let Some(tree) = next.tree_checkpoint()
            && let Ok(bytes) = serde_json::to_vec(&tree)
        {
            put(&bytes);
        }
    }
    rs.reveal.hash(&mut put);
    let mut cam_hash = og_core::hash::StableHasher::new();
    rs.camera_presentation
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .checkpoint()
        .hash(&mut cam_hash);
    put(&cam_hash.finish().to_le_bytes());
    h
}

/// A settled tick can read the submitted inputs while the worker draws.
/// New fades need the previous frame's compile result. Streamed emitter
/// arrays and composed effects may rebind assets in the scene.
pub(crate) fn tick_state<'a>(
    eng: &'a crate::engine::Engine,
    world: &World,
) -> Option<std::cell::RefMut<'a, RenderState>> {
    let rs = eng.render.try_borrow_inputs().ok()?;
    if let Some(frame) = rs.submitted_frame()
        && (!rs.reveal.settled(world)
            || !rs.decoded.hidden_models.is_empty()
            || !crate::present::fx::arrays_bound(&rs, frame.scene)
            // A UI pack can load effects even in a world without Vfx
            // components. With no rows, collection just clears old sweeps.
            || (rs.effects.vfx.is_some() && crate::present::extract::any_rows(world, crate::bind::vfx::COMPONENT)))
    {
        drop(rs);
        return eng.render.try_borrow_mut().ok();
    }
    Some(rs)
}

/// As a tick starts, once its cells have loaded: the models they placed
/// start fading in now, not with the next frame or tick, so the tick that
/// loads a cell never reads its group ready or the loading idle before
/// the fade. Only while a renderer draws, as [`before_tick`].
pub(crate) fn cells_placed(rs: &mut RenderState, world: &World) {
    if rs.backend.is_some() {
        crate::present::reveal::step(rs, world);
    }
}

/// As a tick starts, the world the last one left: each particle system as
/// that tick left it joins its history. Only while a renderer draws: the
/// particles' tick is the one the systems were extracted for, as a frame
/// between ticks extracts them.
pub(crate) fn before_tick(eng: &crate::engine::Engine, world: &World) {
    let Some(mut state) = tick_state(eng, world) else {
        return;
    };
    let rs = &mut *state;
    if rs.backend.is_none() {
        return;
    }
    let tick = world.time().tick;
    let rate = world.time().rate as f32;
    // The models that appeared in the world the last tick left start
    // fading in, unless a frame of it saw them first.
    crate::present::reveal::step(rs, world);
    // Only a drawn frame needs the full hierarchy. Between frames follow
    // the chains of the emitters, their sockets, targets and wind motors.
    let mut frames = world.parent_frames_arc().unwrap_or_default();
    let overrides = rs
        .motion
        .attachment_frames(world, rs.fx.anim.as_ref(), |_| None);
    if !overrides.is_empty() {
        Arc::make_mut(&mut frames).extend(overrides);
    }
    // Extract ONLY particle emitters (og.ParticleSystem and composed VFX
    // emitters) into a scratch list so before_tick never touches unrelated
    // scene lists (lights, trails, trail_layers, beams, decals, effect_meshes)
    // or reads stale tick_rate before frame 1.
    let mut systems = Vec::with_capacity(rs.particle_history.len());
    crate::present::fx::extract_particles(world, rs, &frames, tick, &mut systems);
    if rs.effects.vfx.is_some() {
        crate::present::vfx::extract_particles(world, rs, &frames, tick, rate, &mut systems);
    }
    let RenderState {
        scene,
        backend,
        pending_frame,
        particle_history,
        origin_memo,
        ..
    } = rs;
    // Clear the previous frame's refs when possible. A worker reading
    // that frame keeps its own histories, just like a checkpoint.
    let scene = if pending_frame.is_some() {
        backend
            .as_ref()
            .and_then(|b| b.submitted_frame())
            .expect("tick inputs")
            .scene
    } else {
        scene.effects.particle_history.clear();
        &*scene
    };
    origin_memo.clear_particle_histories();
    let mut live = Vec::with_capacity(systems.len());
    // A system may come more than once (a composed effect's emitter, for
    // each tick its clock took): its ticks join in order.
    for sys in &systems {
        let Some(e) = scene.emitter(sys.emitter) else {
            continue;
        };
        let subs: Vec<_> = e
            .sub_emitters
            .iter()
            .map(|s| scene.emitter(s.emitter))
            .collect();
        let history = particle_history.entry(sys.id).or_default();
        Arc::make_mut(history).record(e, &subs, sys, rate);
        live.push(sys.id);
    }
    // The map now contains every live id. Only prune it when at least
    // one system disappeared; most ticks keep the same set.
    live.sort_unstable();
    live.dedup();
    if live.len() != particle_history.len() {
        particle_history.retain(|id, _| live.binary_search(id).is_ok());
    }
}
