//! Particle events gameplay reads (R7): `og.ParticleEvent`, sent by the
//! `og.particles` system for every particle system whose emitter names
//! them (`events birth death collision` in the emitter file).
//!
//! Such a system is simulated in the tick, on the CPU path the renderer
//! also runs ([`og_render::CpuParticles::advance`], fixed math and the
//! engine's seeded randomness), so its events replay with the world. Its
//! state is the `og.particles` state block, which snapshots, restores and
//! the world hash carry. The renderer then draws that simulation as it
//! stands (`RenderScene::hosted_particles`): nothing it draws feeds back.
//!
//! It bounces off what og.physics' rays meet: every enabled solid
//! og.Collider, terrains and meshes included.
//!
//! og.ParticleEvent is registered lazily (`crate::engine::lazy`): a world that
//! never names it has neither the system nor the state block, and its
//! particle systems are the renderer's alone, as before.

use crate::host::codec::{Layout, Rec, RecordKind, Row, Slot};
use glam::{Mat4, Quat, Vec3};
use og_core::block_form as bf;
use og_core::bytes::ByteReader;
use og_core::{Error, ErrorKind, IdMap};
use og_ecs::{Entity, QueryDesc, SchemaId, StateBlock, SystemContext, SystemDesc, World};
use og_render::particles::{MESH_SAMPLE_POINTS, MeshSamples};
use og_render::{
    CpuParticles, ParticleClock, ParticleEmitter, ParticleEvent, ParticleEventKind, ParticleState,
    ParticleSystem, SimulationSpace, Solids,
};
use serde_json::json;
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What particles bounce off: every solid collider that is on some layer.
const SOLID: og_physics::QueryFilter = og_physics::QueryFilter {
    mask: u32::MAX,
    include_sensors: false,
    exclude: None,
    kind_flags: 0,
};

pub(crate) const SYSTEM: &str = "og.particles";
pub(crate) const EVENT: &str = "og.ParticleEvent";
const SYSTEMS: &str = "og.ParticleSystem";
/// og.ParticleSystem.startTick's unwritten value (`crate::present::fx::PARTICLES_ARMED`).
const ARMED: u64 = u32::MAX as u64;

pub(crate) type SurfaceCache = std::cell::RefCell<Option<Box<BTreeMap<usize, Surface>>>>;

/// Bind geometry owned by the model asset. Only primitives actually sampled
/// by a gameplay emitter or that hair grows on build a triangle table. No pose survives a tick here.
pub(crate) struct Surface {
    nodes: Vec<usize>,
    positions: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    samples: MeshSamples,
}

impl Surface {
    /// Reopen the same boot blob as load_gltf, never a resident stream's
    /// visual replacement. Keep only this primitive's positions and samples.
    fn load(
        assets: &crate::world::assets::Assets,
        entry: &crate::world::assets::Entry,
        part: usize,
    ) -> Result<Self, String> {
        let path = &entry.path;
        let source = match assets.group_from(path, entry.bundle) {
            Some(_) => format!("{path}#proxy"),
            None => path.clone(),
        };
        let (bytes, bundle) = assets.blob_from(&source, entry.bundle)?;
        let mut model = bundle
            .model(&source, bytes.bytes())
            .map_err(|e| e.to_string())?;
        let nodes = model
            .default_scene
            .into_iter()
            .flat_map(|s| model.scene_nodes(s))
            .filter(|&n| {
                model.nodes[n]
                    .mesh
                    .is_some_and(|m| model.meshes[m].primitives.contains(&part))
            })
            .collect();
        let primitive = model
            .primitives
            .get_mut(part)
            .filter(|p| !p.lods.is_empty())
            .ok_or_else(|| format!("{source}: missing animated primitive {part}"))?;
        let geometry = primitive.take_lod0_mesh();
        Ok(Self {
            nodes,
            samples: MeshSamples::new(&geometry),
            triangles: geometry.indices.as_chunks::<3>().0.to_vec(),
            positions: geometry
                .vertices
                .iter()
                .map(|v| Vec3::from(v.position))
                .collect(),
        })
    }
}

/// What the tick needs of a loaded emitter that sends events.
pub(crate) struct Definition {
    /// The renderer's handle of it.
    pub handle: og_render::EmitterHandle,
    pub emitter: ParticleEmitter,
    /// Its sub-emitters' emitters, in `emitter.sub_emitters` order.
    pub subs: Vec<Option<ParticleEmitter>>,
    /// A mesh shape's surface table (`og_render::mesh_points`).
    pub points: Vec<[f32; 4]>,
}

/// The `og.particles` state: emitter definitions by load index (assets,
/// not saved) and each hosted system's simulation by entity bits.
#[derive(Default)]
pub(crate) struct Hosted {
    pub emitters: BTreeMap<usize, Arc<Definition>>,
    pub systems: BTreeMap<u64, HostedSystem>,
}

/// One system the tick simulates.
#[derive(Clone, Debug, Default)]
pub(crate) struct HostedSystem {
    pub cpu: CpuParticles,
    /// Its particles are in world space (`space world`): they move with an
    /// origin shift; a local-space system's move with its entity.
    pub world: bool,
}

/// og.particles on one engine: the systems its world's block saves,
/// shared with its system and the effects that host them.
#[derive(Clone, Default)]
pub(crate) struct ModuleState(Arc<Mutex<Hosted>>);

/// An engine's hosted particle systems.
pub(crate) fn shared(eng: &crate::engine::Engine) -> Arc<Mutex<Hosted>> {
    eng.modules.particles.0.clone()
}

pub(crate) use og_core::lock;

fn invalid(m: impl Into<String>) -> Error {
    Error::new(ErrorKind::Invalid, m.into())
}

fn layout(world: &World, name: &str, kind: RecordKind) -> og_core::Result<(SchemaId, Layout)> {
    let id = world.id_by_name(name)?;
    Ok((id, Layout::from_schema(world.schema(id)?, kind)))
}

struct SystemSlots {
    visible: Slot,
    emitter: Slot,
    seed: Slot,
    start_tick: Slot,
    stop_tick: Slot,
    tint: Slot,
    emission: Slot,
    hue: Slot,
}

struct TransformSlots {
    position: Slot,
    quaternion: Slot,
    scale: Slot,
}

/// The records the system reads, with field slots pre-resolved once at enable.
struct Records {
    engine: u32,
    surface: (SchemaId, Layout, Slot, Slot),
    model: (SchemaId, Layout, Slot, Slot),
    systems: (SchemaId, Layout, SystemSlots),
    transform: (SchemaId, Layout, TransformSlots),
    parent: Option<(SchemaId, Layout, Slot)>,
    event: (SchemaId, Layout),
}

/// Registers og.ParticleEvent's module on a world that names it
/// (`crate::engine::lazy`): the `og.particles` system, after every system scheduled
/// so far, and its state block.
pub(crate) fn enable(world: &mut World, mount: crate::engine::Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) {
        return Ok(());
    }
    let (sys_id, sys_l) = layout(world, SYSTEMS, RecordKind::Component)?;
    let sys_slots = SystemSlots {
        visible: Slot::of(&sys_l, "visible"),
        emitter: Slot::of(&sys_l, "emitter"),
        seed: Slot::of(&sys_l, "seed"),
        start_tick: Slot::of(&sys_l, "startTick"),
        stop_tick: Slot::of(&sys_l, "stopTick"),
        tint: Slot::of(&sys_l, "tint"),
        emission: Slot::of(&sys_l, "emission"),
        hue: Slot::of(&sys_l, "hue"),
    };
    let (tr_id, tr_l) = layout(world, "og.Transform", RecordKind::Component)?;
    let tr_slots = TransformSlots {
        position: Slot::of(&tr_l, "position"),
        quaternion: Slot::of(&tr_l, "quaternion"),
        scale: Slot::of(&tr_l, "scale"),
    };
    let parent = layout(world, "og.Parent", RecordKind::Component)
        .ok()
        .map(|(id, l)| {
            let slot = Slot::of(&l, "entity");
            (id, l, slot)
        });
    let pair = |name: &str, a, b| -> og_core::Result<_> {
        let (id, l) = layout(world, name, RecordKind::Component)?;
        let slots = (Slot::of(&l, a), Slot::of(&l, b));
        Ok((id, l, slots.0, slots.1))
    };
    let r = Records {
        engine: mount.id,
        surface: pair("og.ParticleSurface", "source", "primitive")?,
        model: pair("og.Model", "asset", "visible")?,
        systems: (sys_id, sys_l, sys_slots),
        transform: (tr_id, tr_l, tr_slots),
        parent,
        event: layout(world, EVENT, RecordKind::Event)?,
    };
    let mut reads: Vec<_> = [
        SYSTEMS,
        "og.Transform",
        "og.ParticleSurface",
        "og.Model",
        "og.Skeleton",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut queries = vec![QueryDesc {
        read: vec![SYSTEMS.to_string()],
        ..QueryDesc::default()
    }];
    if r.parent.is_some() {
        reads.push("og.Parent".to_string());
        queries.push(QueryDesc {
            read: vec!["og.Parent".to_string()],
            ..QueryDesc::default()
        });
    }
    let state = mount.modules.particles.0.clone();
    lock(&state).systems.clear();
    let sh = state.clone();
    let air = mount.modules.air.clone();
    let fields = mount.modules.forces.clone();
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            reads,
            writes: vec![EVENT.to_string()],
            queries,
            ..Default::default()
        },
        move |ctx| system(ctx, &sh, &air, &fields, &r),
    )
}

/// Adds og.particles' state block (`registry::ATTACH`).
pub(crate) fn attach(mount: crate::engine::Mount<'_>, world: &mut World) -> Result<(), String> {
    world
        .add_state_block(SYSTEM, Box::new(Block(mount.modules.particles.0.clone())))
        .map_err(|e| e.reason().to_string())
}

#[inline]
fn row_vec3(v: &Row<'_>, s: &Slot, d: Vec3) -> Vec3 {
    Vec3::new(
        v.lane(s, "x").map_or(d.x, |x| x as f32),
        v.lane(s, "y").map_or(d.y, |x| x as f32),
        v.lane(s, "z").map_or(d.z, |x| x as f32),
    )
}

#[inline]
fn row_rgb(v: &Row<'_>, s: &Slot, d: Vec3) -> Vec3 {
    Vec3::new(
        v.lane(s, "r").map_or(d.x, |x| x as f32),
        v.lane(s, "g").map_or(d.y, |x| x as f32),
        v.lane(s, "b").map_or(d.z, |x| x as f32),
    )
}

#[inline]
fn row_quat(v: &Row<'_>, s: &Slot) -> Quat {
    Quat::from_xyzw(
        v.lane(s, "x").map_or(0.0, |x| x as f32),
        v.lane(s, "y").map_or(0.0, |x| x as f32),
        v.lane(s, "z").map_or(0.0, |x| x as f32),
        v.lane(s, "w").map_or(1.0, |x| x as f32),
    )
    .normalize()
}

/// Where entities are this tick: og.Transform composed down og.Parent.
struct Places<'a> {
    r: &'a Records,
    parents: IdMap<u64, Entity>,
}

impl Places<'_> {
    fn pose(&self, ctx: &SystemContext<'_>, e: Entity) -> Option<og_core::math::Pose> {
        let bytes = ctx.get_bytes(e, self.r.transform.0).ok()?;
        let row = Row::new(&self.r.transform.1, &bytes);
        let s = &self.r.transform.2;
        Some((
            row_vec3(&row, &s.position, Vec3::ZERO),
            row_quat(&row, &s.quaternion),
            row_vec3(&row, &s.scale, Vec3::ONE),
        ))
    }

    fn world(&self, ctx: &SystemContext<'_>, e: Entity) -> Mat4 {
        let Some(local) = self.pose(ctx, e) else {
            return Mat4::IDENTITY;
        };
        let (p, q, s) = og_core::math::world_pose(
            e,
            local,
            |c| self.parents.get(&c.to_bits()).copied(),
            |p| self.pose(ctx, p),
        );
        Mat4::from_scale_rotation_translation(s, q, p)
    }

    /// Sample the current fixed pose in emitter space. CpuParticles takes
    /// these positions and face normals to world space at birth if needed.
    fn surface(
        &self,
        ctx: &SystemContext<'_>,
        e: Entity,
        emitter: Mat4,
        points: &mut Vec<[f32; 4]>,
    ) -> Option<og_core::Result<()>> {
        let (id, layout, source, primitive) = &self.r.surface;
        let bytes = ctx.get_bytes(e, *id).ok()?;
        let row = Row::new(layout, &bytes);
        let source = row
            .uint(source)
            .filter(|&s| s != 0)
            .map_or(e, Entity::from_bits);
        let part = row.uint(primitive)? as usize;
        let (id, layout, asset, visible) = &self.r.model;
        let bytes = ctx.get_bytes(source, *id).ok()?;
        let model = Row::new(layout, &bytes);
        if !model.flag(visible)? || emitter.determinant() == 0.0 {
            return None;
        }
        let index = crate::world::assets::index_of(model.uint(asset)? as f64)?;
        let eng = crate::engine::engine(self.r.engine).ok()?;
        let skeleton = ctx.try_get::<og_anim::Skeleton>(source).ok()??;
        let place = emitter.inverse() * self.world(ctx, source);
        let posed = posed(
            &eng,
            source,
            (index, skeleton.asset),
            (part, false),
            place,
            |surface, at| {
                points.resize(MESH_SAMPLE_POINTS * 2, [0.0; 4]);
                surface.samples.write(points, at);
            },
        );
        posed.map(|r| r.map_err(invalid))
    }
}

/// Hands `take` primitive `part` of the model asset at `index` and where each
/// of its vertices is as `source`'s skeleton is posed this tick, or `at_rest`,
/// through `place` from the model's space. `None` where it is hidden, not
/// loaded or not posed yet.
pub(crate) fn posed<R>(
    eng: &crate::engine::Engine,
    source: Entity,
    (index, skeleton): (usize, u64),
    (part, at_rest): (usize, bool),
    mut place: Mat4,
    take: impl FnOnce(&Surface, &dyn Fn(usize) -> Vec3) -> R,
) -> Option<Result<R, String>> {
    let assets = eng.assets.borrow();
    let entry = assets.entries.get(index)?;
    let crate::world::assets::Payload::Gltf { surfaces, .. } = &entry.payload else {
        return None;
    };
    entry.bundle?;
    let state = eng.state.borrow();
    let data = state.anim_assets.deformation.get(&entry.path)?;
    let anim = state.anim.as_ref()?;
    let mut pose = anim.output(source)?;
    let skin = data.streams.iter().find(|s| s.primitive == part);
    let morph = data.morphs.iter().find(|m| m.primitive == part);
    let mesh = skin.map(|s| s.mesh).or_else(|| morph.map(|m| m.mesh))?;
    let mut surfaces = surfaces.borrow_mut();
    let surface = match surfaces.get_or_insert_default().entry(part) {
        std::collections::btree_map::Entry::Occupied(slot) => slot.into_mut(),
        std::collections::btree_map::Entry::Vacant(slot) => {
            match Surface::load(&assets, entry, part) {
                Ok(surface) => slot.insert(surface),
                // A missing target falls back, but a failed read of a loaded
                // asset must not silently change the simulation.
                Err(error) => return Some(Err(error)),
            }
        }
    };
    // A primitive is named, not a node. As on the GPU, sample its first
    // visible skinned instance, not a rigid copy.
    let node = surface.nodes.iter().copied().find(|&n| {
        pose.drawn.get(n) == Some(&true)
            && (skin.is_none() || data.node_skins.get(n).is_some_and(|&s| s != og_anim::NONE))
    })?;
    if at_rest {
        let asset = anim.skeleton(skeleton)?;
        pose.nodes = asset.model_matrices(&asset.rest_pose());
        asset.palette_from_model(*data.node_skins.get(node)?, &pose.nodes, &mut pose.palette);
    } else if skin.is_some() && data.node_skins[node] != pose.skin {
        let asset = anim.skeleton(skeleton)?;
        super::anim::select_skin(&mut pose, &asset, data.node_skins[node]);
    }
    let count = surface.positions.len();
    if skin.is_some_and(|s| {
        s.joints.len() != count || s.weights.len() != count || pose.palette.is_empty()
    }) {
        return None;
    }
    let targets = morph.map_or(&[][..], |m| m.positions.as_slice());
    let weights = pose.weights_for(mesh as u32);
    if skin.is_none() {
        place *= *pose.nodes.get(node)?;
    }
    if !place.is_finite() {
        return None;
    }
    let at = |k: usize| {
        place.transform_point3(og_render::posed_position(
            surface.positions[k],
            k,
            if at_rest { &[] } else { targets },
            &weights,
            &pose.palette,
            skin.map(|s| (&s.joints[k], &s.weights[k])),
        ))
    };
    Some(Ok(take(surface, &at)))
}

fn kind_name(k: ParticleEventKind) -> &'static str {
    match k {
        ParticleEventKind::Birth => "birth",
        ParticleEventKind::Death => "death",
        ParticleEventKind::Collision => "collision",
    }
}

fn system(
    ctx: &mut SystemContext<'_>,
    state: &Mutex<Hosted>,
    air: &crate::bind::wind::ModuleState,
    fields: &crate::bind::forces::ModuleState,
    r: &Records,
) -> og_core::Result<()> {
    let mut rows = Vec::new();
    for a in ctx.query(0)? {
        rows.extend_from_slice(a.entities());
    }
    if rows.is_empty() {
        lock(state).systems.clear();
        return Ok(());
    }
    let time = ctx.time();
    let tick_rate = time.rate as f32;
    // The tick this one completes: what a frame drawn after it shows.
    let tick = time.tick + 1;
    let groups = ctx.time_groups();
    let mut parents = IdMap::new();
    if let Some((id, l, slot)) = &r.parent {
        for a in ctx.query(1)? {
            for &e in a.entities() {
                let bytes = ctx.get_bytes(e, *id)?;
                let p = Row::new(l, &bytes).uint(slot).unwrap_or(0);
                if p != 0 {
                    parents.insert(e.to_bits(), Entity::from_bits(p));
                }
            }
        }
    }
    let places = Places { r, parents };
    let mut hosted = lock(state);
    let Hosted { emitters, systems } = &mut *hosted;
    let mut live = Vec::new();
    // The simulation as this tick's step left it.
    let physics = crate::engine::engine(r.engine)
        .ok()
        .and_then(|eng| eng.state.borrow().physics.clone())
        .and_then(|p| p.tick_query().ok());
    let mut surface = Vec::new();
    let mut events = Vec::new();
    // The tick's force fields (`forces::before_tick`), read once.
    let mut forces = None;
    let air = air.particle_air();
    let (sys_id, sys_l, sys_s) = &r.systems;
    for e in rows {
        let bytes = ctx.get_bytes(e, *sys_id)?;
        let row = Row::new(sys_l, &bytes);
        if !row.flag(&sys_s.visible).unwrap_or(true) {
            continue;
        }
        let emitter_bits = row.uint(&sys_s.emitter).unwrap_or(0);
        let Some(def) =
            crate::world::assets::index_of(emitter_bits as f64).and_then(|i| emitters.get(&i))
        else {
            continue;
        };
        let em = &def.emitter;
        let start = match row.uint(&sys_s.start_tick).unwrap_or(ARMED) {
            ARMED if !em.looping => continue,
            ARMED => 0,
            t => t,
        };
        let stop = row.uint(&sys_s.stop_tick).unwrap_or(0);
        let seed = row.uint(&sys_s.seed).unwrap_or(0);
        let tint = row_rgb(&row, &sys_s.tint, Vec3::ONE);
        let emission = row
            .num(&sys_s.emission)
            .map_or(1.0, |x| x as f32)
            .clamp(0.0, 1.0);
        let hue = row.num(&sys_s.hue).map_or(0.0, |x| x as f32);
        let hue = if hue.is_finite() { hue } else { 0.0 };
        let transform = places.world(ctx, e);
        let sys = ParticleSystem {
            id: e.to_bits(),
            emitter: def.handle,
            transform,
            // The tick simulates; what a frame draws is presentation's.
            drawn: Mat4::IDENTITY,
            behind: 0.0,
            seed,
            start_tick: start,
            stop_tick: (stop > 0).then_some(stop),
            tick,
            // The global scale times its group's: hit stop does not hold it.
            time_scale: ctx.effect_pace(groups.as_ref(), e, false),
            air: air.clone(),
            target: Vec3::ZERO,
            tint,
            opacity: 1.0,
            emission,
            hue,
            layer: None,
        };
        let collides = std::iter::once(em)
            .chain(def.subs.iter().flatten())
            .any(|e| e.collision.is_some());
        let subs: Vec<Option<&ParticleEmitter>> = def.subs.iter().map(Option::as_ref).collect();
        let hosted = systems.entry(e.to_bits()).or_default();
        hosted.world = em.space == SimulationSpace::World;
        let cpu = &mut hosted.cpu;
        let mut fired = Vec::new();
        let sub_pulled = def.subs.iter().flatten().any(|ce| ce.force_fields > 0.0);
        let pull = if (em.force_fields > 0.0 && em.space == SimulationSpace::World) || sub_pulled {
            &*forces.get_or_insert_with(|| fields.get())
        } else {
            &og_env::force::Forces::default()
        };
        let points = if matches!(em.shape, og_render::EmitterShape::Mesh { .. })
            && places
                .surface(ctx, e, transform, &mut surface)
                .transpose()?
                .is_some()
        {
            &surface
        } else {
            &def.points
        };
        let mut step = |solids: Solids<'_>| {
            cpu.advance(
                em,
                &sys,
                tick_rate,
                points,
                solids,
                &subs,
                Some(&mut fired),
                None,
                pull,
            )
        };
        match physics.as_ref().filter(|_| collides) {
            Some(physics) => physics.with_rays(|rays| {
                step(Solids::Rays {
                    enters: &|from, to| rays.enters(from, to, &SOLID),
                    passed: &|at| rays.passed(at, &SOLID),
                })
            }),
            None => step(Solids::Shapes(&[], &[])),
        };
        events.extend(
            fired
                .into_iter()
                .filter(|ev| em.events.contains(&ev.kind))
                .map(|ev| (e, ev)),
        );
        live.push(e.to_bits());
    }
    // Systems whose entity lost og.ParticleSystem, was hidden or died.
    systems.retain(|k, _| live.contains(k));
    drop(hosted);
    let (id, l) = &r.event;
    for (e, ev) in events {
        let ParticleEvent {
            kind,
            index,
            position,
            velocity,
            ..
        } = ev;
        let value = json!({
            "entity": e.to_bits(),
            "kind": kind_name(kind),
            "index": index,
            "position": { "x": position.x, "y": position.y, "z": position.z },
            "velocity": { "x": velocity.x, "y": velocity.y, "z": velocity.z },
        });
        let bytes = l.encode(None, Some(&value)).map_err(invalid)?;
        ctx.send_bytes(*id, &bytes)?;
    }
    Ok(())
}

// ── the state block ──────────────────────────────────────────────────────────

struct Block(Arc<Mutex<Hosted>>);

fn put_slots(out: &mut Vec<u8>, slots: &[ParticleState]) {
    out.extend_from_slice(&(slots.len() as u32).to_le_bytes());
    for s in slots {
        for v in s.pos_age.iter().chain(&s.vel_life).chain(&s.misc) {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

fn save(h: &Hosted, out: &mut Vec<u8>) {
    let u64_ = |out: &mut Vec<u8>, v: u64| out.extend_from_slice(&v.to_le_bytes());
    let f32_ = |out: &mut Vec<u8>, v: f32| out.extend_from_slice(&v.to_le_bytes());
    let f64_ = |out: &mut Vec<u8>, v: f64| out.extend_from_slice(&v.to_le_bytes());
    out.extend_from_slice(&(h.systems.len() as u32).to_le_bytes());
    for (e, HostedSystem { cpu: c, world }) in &h.systems {
        u64_(out, *e);
        out.push(*world as u8);
        put_slots(out, &c.slots);
        u64_(out, c.last_tick.unwrap_or(u64::MAX));
        out.push(c.prev_transform.is_some() as u8);
        if let Some(m) = c.prev_transform {
            for v in m.to_cols_array() {
                f32_(out, v);
            }
        }
        u64_(out, c.clock.start_tick);
        u64_(out, c.clock.tick);
        f64_(out, c.clock.time);
        f32_(out, c.clock.scale);
        match c.clock.stop {
            Some((st, t)) => {
                out.push(1);
                u64_(out, st);
                f64_(out, t);
            }
            None => out.push(0),
        }
        f64_(out, c.clock.distance);
        for v in c.origin.to_array() {
            f32_(out, v);
        }
        out.extend_from_slice(&(c.children.len() as u32).to_le_bytes());
        for ch in &c.children {
            put_slots(out, &ch.slots);
            u64_(out, ch.born);
        }
    }
}

fn f4(r: &mut ByteReader<'_>) -> og_core::Result<[f32; 4]> {
    Ok([r.f32()?, r.f32()?, r.f32()?, r.f32()?])
}

fn read_slots(r: &mut ByteReader<'_>) -> og_core::Result<Vec<ParticleState>> {
    (0..r.count(48)?)
        .map(|_| {
            Ok(ParticleState {
                pos_age: f4(r)?,
                vel_life: f4(r)?,
                misc: f4(r)?,
            })
        })
        .collect()
}

fn load(bytes: &[u8]) -> og_core::Result<BTreeMap<u64, HostedSystem>> {
    let mut r = ByteReader::new(bytes, "the og.particles state");
    let mut systems = BTreeMap::new();
    for _ in 0..r.u32()? {
        let e = r.u64()?;
        let world = r.u8()? != 0;
        let slots = read_slots(&mut r)?;
        let last_tick = Some(r.u64()?).filter(|&t| t != u64::MAX);
        let prev_transform = match r.u8()? {
            0 => None,
            _ => {
                let mut m = [0.0; 16];
                for v in &mut m {
                    *v = r.f32()?;
                }
                Some(Mat4::from_cols_array(&m))
            }
        };
        let start_tick = r.u64()?;
        let tick = r.u64()?;
        let time = r.f64()?;
        let scale = r.f32()?;
        let stop = match r.u8()? {
            0 => None,
            _ => Some((r.u64()?, r.f64()?)),
        };
        let distance = r.f64()?;
        let clock = ParticleClock {
            start_tick,
            tick,
            time,
            scale,
            stop,
            distance,
        };
        let origin = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let mut children = Vec::new();
        for _ in 0..r.u32()? {
            children.push(og_render::ChildParticles {
                slots: read_slots(&mut r)?,
                born: r.u64()?,
            });
        }
        systems.insert(
            e,
            HostedSystem {
                cpu: CpuParticles {
                    slots,
                    last_tick,
                    prev_transform,
                    clock,
                    origin,
                    children,
                    // Drawing only: remade from where the particles are.
                    ..Default::default()
                },
                world,
            },
        );
    }
    if !r.is_done() {
        return Err(invalid("the og.particles state has bytes left over"));
    }
    Ok(systems)
}

impl StateBlock for Block {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            save(&lock(&self.0), out);
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }
    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        Ok(Box::new(load(bytes)?))
    }
    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        lock(&self.0).systems = decoded
            .and_then(|d| d.downcast::<BTreeMap<u64, HostedSystem>>().ok())
            .map(|b| *b)
            .unwrap_or_default();
    }

    /// One `emitter` record per hosted og.ParticleSystem entity: its
    /// simulation as saved (space, counts, clock, last tick and transform,
    /// origin, its particles and, per sub-emitter in its emitter's order,
    /// theirs, as value lists). The block saves no generator state and no
    /// other entity (a sub-emitter's particles are its parent's, this
    /// record's), so neither is a field.
    fn form(&self, bytes: &[u8]) -> og_core::Result<bf::BlockForm> {
        let slots = |s: &[ParticleState]| -> Vec<serde_json::Value> {
            s.iter()
                .map(|p| json!({ "posAge": p.pos_age, "velLife": p.vel_life, "misc": p.misc }))
                .collect()
        };
        let mut out = bf::Records::default();
        for (&e, h) in &load(bytes)? {
            let c = &h.cpu;
            let children: Vec<_> = c
                .children
                .iter()
                .map(|ch| json!({ "born": ch.born, "count": ch.slots.len(), "particles": slots(&ch.slots) }))
                .collect();
            out.entities.push(
                bf::Record::new(e, "emitter")
                    .field("world", bf::Field::of(&h.world))
                    .field("count", bf::Field::of(&c.slots.len()))
                    .field("particles", bf::Field::of(&slots(&c.slots)))
                    .field("lastTick", bf::Field::of(&c.last_tick))
                    .field(
                        "prevTransform",
                        bf::Field::of(&c.prev_transform.map(|m| m.to_cols_array())),
                    )
                    .field("startTick", bf::Field::of(&c.clock.start_tick))
                    .field("tick", bf::Field::of(&c.clock.tick))
                    .field("time", bf::Field::of(&c.clock.time))
                    .field("scale", bf::Field::of(&c.clock.scale))
                    .field("stop", bf::Field::of(&c.clock.stop))
                    .field("distance", bf::Field::of(&c.clock.distance))
                    .field("origin", bf::Field::of(&c.origin.to_array()))
                    .field("children", bf::Field::of(&children)),
            );
        }
        Ok(bf::BlockForm::Entities(out))
    }

    /// Particles are places in the world, whatever their emitter's
    /// parenting: a world-space system's own, every sub-emitter's (born
    /// where a parent's event was) and the transform the system last
    /// spawned from move by the whole shift. A local-space system's own
    /// particles are in its entity's frame and stay.
    fn shift(&mut self, s: &og_ecs::Shift) {
        let d = s.d;
        let moved = |slots: &mut [ParticleState]| {
            for p in slots {
                for (c, o) in p.pos_age.iter_mut().zip(d.to_array()) {
                    *c = (f64::from(*c) + o) as f32;
                }
            }
        };
        for h in lock(&self.0).systems.values_mut() {
            if h.world {
                moved(&mut h.cpu.slots);
            }
            for c in &mut h.cpu.children {
                moved(&mut c.slots);
            }
            if let Some(m) = &mut h.cpu.prev_transform {
                m.w_axis += (d.as_vec3()).extend(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::wire::{ToJson, WireValue, encode_value};
    use crate::*;
    use og_render::{ParticleCollision, ParticleEmitter, ParticleEventKind, RenderScene};
    use serde_json::{Value, json};
    use std::rc::Rc;
    use std::sync::Arc;

    struct NoHooks;
    impl Hooks for NoHooks {
        fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            Fetch::Failed(path.into())
        }
    }

    fn wire(v: Value) -> Vec<u8> {
        encode_value(&WireValue::from(v))
    }

    /// Where sparks falling from 4 m up first strike, over a terrain at 0,
    /// `over` 2 m up between them.
    fn strikes(over: Option<Value>) -> Vec<f64> {
        set_hooks(Rc::new(NoHooks));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let world = og_engine_create(game, &wire(json!({}))).unwrap();
        let spawn = |y: f64, name: &str, value: Value| {
            let desc = json!({ "position": { "x": 0.3, "y": y, "z": 0.2 } });
            let e = og_world_spawn(world, Some(&wire(desc))).unwrap() as f64;
            og_world_insert(world, e, name.into(), Some(&wire(value))).unwrap();
        };
        let field = json!({
            "size": { "x": 8, "y": 8 }, "columns": 5, "rows": 5, "heights": vec![0.0; 25],
        });
        let ground = og_terrain_create(world, Some(&wire(field))).unwrap();
        let shape = json!({ "shape": "heightfield", "mesh": ground.geometry });
        spawn(0.0, "og.Collider", shape);
        if let Some(over) = over {
            spawn(2.0, "og.Collider", over);
        }
        const EMITTER: usize = 5;
        let emitter = ParticleEmitter {
            max_particles: 32,
            rate: 30.0,
            lifetime: [3.0, 3.0],
            speed: [0.0, 0.0],
            gravity: glam::Vec3::new(0.0, -9.0, 0.0),
            collision: Some(ParticleCollision::default()),
            events: vec![ParticleEventKind::Collision],
            ..Default::default()
        };
        let eng = crate::engine::engine(world).unwrap();
        let definition = super::Definition {
            handle: RenderScene::new().add_emitter(emitter.clone()),
            emitter,
            subs: Vec::new(),
            points: Vec::new(),
        };
        super::lock(&super::shared(&eng))
            .emitters
            .insert(EMITTER, Arc::new(definition));
        let handle = crate::world::assets::handle(EMITTER);
        spawn(4.0, "og.ParticleSystem", json!({ "emitter": handle }));
        let struck = || og_world_events(world, "og.ParticleEvent".into());
        struck();
        for _ in 0..120 {
            let answer = og_engine_advance(world, 1);
            assert!(answer.ok, "{answer:?}");
            let heights: Vec<f64> = struck()
                .iter()
                .map(|e| e.to_json()["position"]["y"].as_f64().unwrap())
                .collect();
            if !heights.is_empty() {
                return heights;
            }
        }
        Vec::new()
    }

    #[test]
    fn a_gameplay_particle_strikes_what_a_ray_would() {
        let slab = |more: Value| {
            let mut c = json!({ "shape": "box", "size": { "x": 2, "y": 0.5, "z": 2 } });
            c.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            Some(c)
        };
        for (what, over, height) in [
            ("a terrain", None, 0.0),
            ("a solid box", slab(json!({})), 2.25),
            ("a disabled box", slab(json!({ "enabled": false })), 0.0),
            ("a sensor", slab(json!({ "sensor": true })), 0.0),
            ("a box on no layer", slab(json!({ "layers": 0 })), 0.0),
        ] {
            let struck = strikes(over);
            assert!(
                !struck.is_empty() && struck.iter().all(|y| (y - height).abs() < 0.2),
                "{what}: struck at {struck:?}, not {height}"
            );
        }
    }

    /// How many of the particles let go at `from` are under the `ground` (a
    /// collider 40 m wide with its face at 0) after 100 ticks more in which it
    /// moves up by `rise` a tick, for 30, and how many there are. A mesh is a
    /// single face, turned `down` or up; a seam is two boxes that meet under
    /// the emitter.
    fn under(ground: &str, down: bool, rise: f32, from: f32) -> (usize, usize) {
        set_hooks(Rc::new(NoHooks));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let world = og_engine_create(game, &wire(json!({}))).unwrap();
        let at = |x: f32, y: f32| wire(json!({ "position": { "x": x, "y": y, "z": 0 } }));
        let spawn = |x: f32, y: f32, name: &str, value: Value| {
            let e = og_world_spawn(world, Some(&at(x, y))).unwrap() as f64;
            og_world_insert(world, e, name.into(), Some(&wire(value))).unwrap();
            e
        };
        let eng = crate::engine::engine(world).unwrap();
        let (collider, base) = match ground {
            "box" => (
                json!({ "shape": "box", "size": { "x": 40, "y": 1, "z": 40 } }),
                -0.5,
            ),
            "seam" => (
                json!({ "shape": "box", "size": { "x": 20, "y": 1, "z": 40 } }),
                -0.5,
            ),
            "terrain" => {
                let field = json!({
                    "size": { "x": 40, "y": 40 }, "columns": 9, "rows": 9,
                    "heights": vec![0.0; 81],
                });
                let made = og_terrain_create(world, Some(&wire(field))).unwrap();
                (
                    json!({ "shape": "heightfield", "mesh": made.geometry }),
                    0.0,
                )
            }
            _ => {
                let corner = |x: f32, z: f32| glam::Vec3::new(x, 0.0, z);
                let mesh = og_physics::MeshDesc {
                    positions: vec![
                        corner(-20.0, -20.0),
                        corner(20.0, -20.0),
                        corner(-20.0, 20.0),
                        corner(20.0, 20.0),
                    ],
                    indices: match down {
                        true => vec![[0, 1, 2], [1, 3, 2]],
                        false => vec![[0, 2, 1], [1, 2, 3]],
                    },
                };
                let physics = eng.state.borrow().physics.clone().unwrap();
                physics.set_mesh(777, mesh).unwrap();
                (json!({ "shape": "trimesh", "mesh": 777 }), 0.0)
            }
        };
        let xs: &[f32] = if ground == "seam" {
            &[-10.0, 10.0]
        } else {
            &[0.0]
        };
        let floors: Vec<(f64, f32)> = (xs.iter())
            .map(|&x| (spawn(x, base, "og.Collider", collider.clone()), x))
            .collect();
        const EMITTER: usize = 5;
        let emitter = ParticleEmitter {
            max_particles: 100,
            rate: 100.0,
            lifetime: [20.0, 20.0],
            speed: [0.0, 0.0],
            gravity: glam::Vec3::new(0.0, -9.0, 0.0),
            collision: Some(ParticleCollision::default()),
            events: vec![ParticleEventKind::Collision],
            ..Default::default()
        };
        let definition = super::Definition {
            handle: RenderScene::new().add_emitter(emitter.clone()),
            emitter,
            subs: Vec::new(),
            points: Vec::new(),
        };
        let shared = super::shared(&eng);
        super::lock(&shared)
            .emitters
            .insert(EMITTER, Arc::new(definition));
        let handle = crate::world::assets::handle(EMITTER);
        // One second of them, then no more.
        let system = json!({ "emitter": handle, "stopTick": 60 });
        spawn(0.0, from, "og.ParticleSystem", system);
        og_world_events(world, "og.ParticleEvent".into());
        for tick in 0..300u32 {
            let up = rise * tick.saturating_sub(200).min(30) as f32;
            for &(floor, x) in &floors {
                let to = at(x, base + up);
                og_world_insert(world, floor, "og.Transform".into(), Some(&to)).unwrap();
            }
            let answer = og_engine_advance(world, 1);
            assert!(answer.ok, "{answer:?}");
        }
        let hosted = super::lock(&shared);
        let all = hosted.systems.values().flat_map(|s| &s.cpu.slots);
        let heights: Vec<f32> = all.filter(|p| p.alive()).map(|p| p.pos_age[1]).collect();
        let top = rise * 30.0;
        (heights.iter().filter(|&&y| y < top).count(), heights.len())
    }

    #[test]
    fn ground_that_rises_carries_the_particles_on_it() {
        for ground in ["box", "seam", "terrain", "mesh"] {
            for rise in [0.0005, 0.01, 0.2] {
                let (under, all) = under(ground, false, rise, 1.0);
                assert!(
                    under == 0 && all > 50,
                    "{ground} that rises {rise} m a tick: {under} of {all} under it"
                );
            }
        }
    }

    #[test]
    fn a_drip_just_under_a_ceiling_falls() {
        // One face, seen from below or above, at rest, rising and sinking.
        for down in [true, false] {
            for rise in [0.0, 0.01, -0.01] {
                let (under, all) = under("ceiling", down, rise, -0.02);
                assert!(
                    under == all && all > 50,
                    "turned down {down}, {rise} m a tick: {under} of {all} under it"
                );
            }
        }
        // Nor does what a box lets out of its underside go up through it.
        let (under, all) = under("box", false, 0.0, -0.98);
        assert!(under == all && all > 50, "{under} of {all} under the box");
    }
}
