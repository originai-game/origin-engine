//! og-play over the runtime's engines (mechanisms that span domains):
//! - Swept `og.HitVolume` vs `og.HurtVolume` (hit zones + multipliers) & physics colliders (`surfaceTag`) -> `og.HitEvent`
//! - `og.play.candidates` (O(N log N) cone/LOS query with optional `limit`)
//! - `og.play.entitiesWith` (unbounded deterministic entity listing respecting system read/write declarations)
//! - Gameplay Tags (`TagStore`), Attributes & Modifiers (`AttributeStore`), Smart Objects (`SmartObjectStore`),
//!   Tactical EQS + Attack Tickets (`TicketPool`), Surface Response Matrix (`SurfaceMatrix`),
//!   and Unified `WorldFacts` + Valve-style specificity `ResponseRules`.
//!
//! All state lives in the `og.play` `StateBlock` (attached lazily on first `HitVolume` registration
//! or mutating `og.play.*` call, preserving byte-identical snapshots when unused or when only swings are used).

use crate::engine::{Engine, Mount, engine, running};
use crate::host::codec::{Layout, RecordKind};
use crate::host::wire::{self, WireValue, record};
use glam::{Mat4, Quat, Vec3};
use og_core::Reflect;
use og_core::bytes::{ByteReader, ByteWriter};
use og_ecs::trailer;
use og_ecs::{Entity, QueryDesc, SchemaId, StateBlock, SystemContext, SystemDesc, World};
use og_physics::{
    OverlapDesc, PhysicsQuery, ProjectPointDesc, QueryFilter, RaycastDesc, ShapeDesc,
    SurfaceContact,
};
use og_play::attributes::{AttrModifierOp, AttributeStore};
use og_play::candidates::{Around, candidates_limited};
use og_play::contact::Contact;
use og_play::facts::{Criterion, CriterionOp, FactValue, ResponseRule, WorldFacts};
use og_play::hits::{Colliders, Hit, Hurt, Swings, Volume};
use og_play::shape::{Pose, Shape};
use og_play::smart_object::{SmartObject, SmartObjectStore, SmartSlot};
use og_play::surface::{SurfaceMatrix, SurfaceResponse};
use og_play::tactics::{EqsGenerator, EqsQuery, TicketPool, run_eqs};
use og_play::tags::TagStore;
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) const HIT: &str = "og.HitVolume";
pub(crate) const HURT: &str = "og.HurtVolume";
pub(crate) const EVENT: &str = "og.HitEvent";
/// Registered together (the registry's TOGETHER).
pub(crate) const RECORDS: [&str; 3] = [HIT, HURT, EVENT];
/// The system's and the state block's name.
pub(crate) const SYSTEM: &str = "og.play";

const TAG_TAGS: u16 = 1;
const TAG_ATTRS: u16 = 2;
const TAG_SMART: u16 = 3;
const TAG_TICKETS: u16 = 4;
const TAG_SURFACES: u16 = 5;
const TAG_FACTS: u16 = 6;

const ENTITY_SEC_TAGS: u16 = 1;
const ENTITY_SEC_ATTRS: u16 = 2;
const ENTITY_SEC_SMART: u16 = 3;
const ENTITY_SEC_FACTS: u16 = 4;

/// Combined world state owned by `og.play`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayState {
    pub swings: Swings,
    pub tags: TagStore,
    pub attrs: AttributeStore,
    pub smart: SmartObjectStore,
    pub tickets: TicketPool,
    pub surfaces: SurfaceMatrix,
    pub facts: WorldFacts,
}

impl PlayState {
    pub(crate) fn is_empty(&self) -> bool {
        self.swings.is_empty()
            && self.tags.is_empty()
            && self.attrs.is_empty()
            && self.smart.is_empty()
            && self.tickets.is_empty()
            && self.surfaces.is_empty()
            && self.facts.is_empty()
    }

    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.swings.to_bytes();
        let mut sections: Vec<(u16, Vec<u8>)> = Vec::new();
        if !self.tags.is_empty() {
            let mut b = Vec::new();
            self.tags.encode(&mut ByteWriter::new(&mut b));
            sections.push((TAG_TAGS, b));
        }
        if !self.attrs.is_empty() {
            let mut b = Vec::new();
            self.attrs.encode(&mut ByteWriter::new(&mut b));
            sections.push((TAG_ATTRS, b));
        }
        if !self.smart.is_empty() {
            let mut b = Vec::new();
            self.smart.encode(&mut ByteWriter::new(&mut b));
            sections.push((TAG_SMART, b));
        }
        if !self.tickets.is_empty() {
            let mut b = Vec::new();
            self.tickets.encode(&mut ByteWriter::new(&mut b));
            sections.push((TAG_TICKETS, b));
        }
        if !self.surfaces.is_empty() {
            let mut b = Vec::new();
            self.surfaces.encode(&mut ByteWriter::new(&mut b));
            sections.push((TAG_SURFACES, b));
        }
        if !self.facts.is_empty() {
            let mut b = Vec::new();
            self.facts.encode(&mut ByteWriter::new(&mut b));
            sections.push((TAG_FACTS, b));
        }
        trailer::write(&mut out, &sections);
        out
    }

    pub(crate) fn from_bytes(bytes: &[u8]) -> og_core::Result<Self> {
        let (swings, rest) = Swings::from_bytes_prefix(bytes)
            .ok_or_else(|| invalid(format!("{SYSTEM}: bytes it did not save")))?;
        let mut out = Self {
            swings,
            ..Self::default()
        };
        for (tag, payload) in trailer::read(SYSTEM, rest)? {
            let mut r = ByteReader::new(payload, SYSTEM);
            match tag {
                TAG_TAGS => out.tags = TagStore::decode(&mut r)?,
                TAG_ATTRS => out.attrs = AttributeStore::decode(&mut r)?,
                TAG_SMART => out.smart = SmartObjectStore::decode(&mut r)?,
                TAG_TICKETS => out.tickets = TicketPool::decode(&mut r)?,
                TAG_SURFACES => out.surfaces = SurfaceMatrix::decode(&mut r)?,
                TAG_FACTS => out.facts = WorldFacts::decode(&mut r)?,
                other => {
                    return Err(invalid(format!(
                        "{SYSTEM}: unknown extension section tag {other}"
                    )));
                }
            }
            r.finish()?;
        }
        Ok(out)
    }
}

type Shared = Arc<Mutex<PlayState>>;

fn lock(s: &Shared) -> MutexGuard<'_, PlayState> {
    s.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Per-engine `og.play` module state.
#[derive(Default)]
pub(crate) struct ModuleState {
    state: Shared,
    attached: Arc<AtomicBool>,
}

/// Read-only access to the engine's `PlayState` (used by cross-domain bindings like `og.story`/`og.mind`).
#[allow(dead_code)]
pub(crate) fn with_state<R>(eng: &Engine, f: impl FnOnce(&PlayState) -> R) -> R {
    let guard = lock(&eng.modules.play.state);
    f(&guard)
}

/// Mutable access to the engine's `PlayState`.
#[allow(dead_code)]
pub(crate) fn with_state_mut<R>(
    eng: &Engine,
    world_id: u32,
    f: impl FnOnce(&mut PlayState) -> R,
) -> R {
    let out = {
        let mut guard = lock(&eng.modules.play.state);
        f(&mut guard)
    };
    ensure_block(eng, world_id);
    out
}

fn ensure_block_on_world(world: &mut World, module: &ModuleState) -> og_core::Result<()> {
    if !module.attached.load(Ordering::Acquire) {
        let block = Block(module.state.clone(), module.attached.clone());
        match world.add_state_block(SYSTEM, Box::new(block)) {
            Ok(()) => module.attached.store(true, Ordering::Release),
            Err(e) if e.reason().contains("already added") => {
                module.attached.store(true, Ordering::Release);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// og.play's state block on `world`, for a restore of a save that holds it.
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    let _ = ensure_block_on_world(world, &eng.modules.play);
}

fn ensure_block(eng: &Engine, world_id: u32) {
    if eng.modules.play.attached.load(Ordering::Acquire) {
        return;
    }
    if let Some(f) = running(world_id) {
        let state = eng.modules.play.state.clone();
        let attached = eng.modules.play.attached.clone();
        // SAFETY: The frame is published while its system runs.
        unsafe { f.ctx() }.defer(move |w| {
            if !attached.load(Ordering::Acquire) {
                match w.add_state_block(SYSTEM, Box::new(Block(state, attached.clone()))) {
                    Ok(()) => attached.store(true, Ordering::Release),
                    Err(e) if e.reason().contains("already added") => {
                        attached.store(true, Ordering::Release);
                    }
                    Err(e) => return Err(e),
                }
            }
            Ok(())
        });
    } else if let Ok(mut w) = eng.world() {
        let _ = ensure_block_on_world(&mut w, &eng.modules.play);
    }
}

/// Advances timed modifiers, smart-object claims, and attack tickets on moving ticks,
/// and ensures the `og.play` state block is attached if any play store is non-empty.
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    if !eng.modules.play.attached.load(Ordering::Acquire)
        && !lock(&eng.modules.play.state).is_empty()
    {
        let _ = ensure_block_on_world(world, &eng.modules.play);
    }
    let moving = world
        .resource::<og_core::TimeScale>()
        .map_or(true, |ts| ts.hit_stop == 0 && ts.scale > 0.0);
    if moving {
        let mut st = lock(&eng.modules.play.state);
        if !st.attrs.is_empty() {
            st.attrs.tick();
        }
        if !st.smart.is_empty() {
            st.smart.tick();
        }
        if !st.tickets.is_empty() {
            st.tickets.tick();
        }
    }
}

fn invalid(e: impl Into<String>) -> og_core::Error {
    og_core::Error::new(og_core::ErrorKind::Invalid, e.into())
}

#[inline]
fn handle(v: f64) -> u64 {
    if !v.is_finite() || v < 0.0 {
        0
    } else {
        v as u64
    }
}

struct HitOffsets {
    last_position: Option<usize>,
    last_quaternion: Option<usize>,
    was_active: Option<usize>,
}

struct EventOffsets {
    size: usize,
    volume: Option<usize>,
    owner: Option<usize>,
    swing: Option<usize>,
    target: Option<usize>,
    hurt: Option<usize>,
    zone: Option<usize>,
    multiplier: Option<usize>,
    surface_tag: Option<usize>,
    point: Option<usize>,
    normal: Option<usize>,
}

struct Layouts {
    hit: (SchemaId, Layout),
    hurt: (SchemaId, Layout),
    event: (SchemaId, Layout),
    hit_off: HitOffsets,
    event_off: EventOffsets,
}

#[inline]
fn write_u64(buf: &mut [u8], off: Option<usize>, v: u64) {
    if let Some(o) = off
        && o + 8 <= buf.len()
    {
        buf[o..o + 8].copy_from_slice(&v.to_le_bytes());
    }
}

#[inline]
fn write_u32(buf: &mut [u8], off: Option<usize>, v: u32) {
    if let Some(o) = off
        && o + 4 <= buf.len()
    {
        buf[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
}

#[inline]
fn write_f32(buf: &mut [u8], off: Option<usize>, v: f32) {
    if let Some(o) = off
        && o + 4 <= buf.len()
    {
        buf[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
}

#[inline]
fn write_bool(buf: &mut [u8], off: Option<usize>, v: bool) {
    if let Some(o) = off
        && o < buf.len()
    {
        buf[o] = u8::from(v);
    }
}

#[inline]
fn write_vec3(buf: &mut [u8], off: Option<usize>, v: Vec3) {
    if let Some(o) = off
        && o + 12 <= buf.len()
    {
        buf[o..o + 4].copy_from_slice(&v.x.to_le_bytes());
        buf[o + 4..o + 8].copy_from_slice(&v.y.to_le_bytes());
        buf[o + 8..o + 12].copy_from_slice(&v.z.to_le_bytes());
    }
}

#[inline]
fn write_quat(buf: &mut [u8], off: Option<usize>, q: Quat) {
    if let Some(o) = off
        && o + 16 <= buf.len()
    {
        buf[o..o + 4].copy_from_slice(&q.x.to_le_bytes());
        buf[o + 4..o + 8].copy_from_slice(&q.y.to_le_bytes());
        buf[o + 8..o + 12].copy_from_slice(&q.z.to_le_bytes());
        buf[o + 12..o + 16].copy_from_slice(&q.w.to_le_bytes());
    }
}

/// Adds og.play's system, before og.physics (after og-anim has posed the
/// tick's bones), and its state block, once all three records are
/// registered with `world`.
pub(crate) fn enable(world: &mut World, mount: Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) || RECORDS.iter().any(|n| world.id_by_name(n).is_err()) {
        return Ok(());
    }
    let layout = |n: &str, kind: RecordKind| -> og_core::Result<(SchemaId, Layout)> {
        let id = world.id_by_name(n)?;
        let layout = og_api::host::RECORDS
            .iter()
            .find(|d| d.schema == n)
            .and_then(|d| Layout::from_decl(d).ok());
        let layout = match layout {
            Some(l) => l,
            None => Layout::from_schema(world.schema(id)?, kind),
        };
        Ok((id, layout))
    };
    let hit = layout(HIT, RecordKind::Component)?;
    let hurt = layout(HURT, RecordKind::Component)?;
    let event = layout(EVENT, RecordKind::Event)?;
    let hit_off = HitOffsets {
        last_position: hit.1.slot("lastPosition").map(|(_, o)| o),
        last_quaternion: hit.1.slot("lastQuaternion").map(|(_, o)| o),
        was_active: hit.1.slot("wasActive").map(|(_, o)| o),
    };
    let event_off = EventOffsets {
        size: event.1.size(),
        volume: event.1.slot("volume").map(|(_, o)| o),
        owner: event.1.slot("owner").map(|(_, o)| o),
        swing: event.1.slot("swing").map(|(_, o)| o),
        target: event.1.slot("target").map(|(_, o)| o),
        hurt: event.1.slot("hurt").map(|(_, o)| o),
        zone: event.1.slot("zone").map(|(_, o)| o),
        multiplier: event.1.slot("multiplier").map(|(_, o)| o),
        surface_tag: event.1.slot("surfaceTag").map(|(_, o)| o),
        point: event.1.slot("point").map(|(_, o)| o),
        normal: event.1.slot("normal").map(|(_, o)| o),
    };
    let ls = Layouts {
        hit,
        hurt,
        event,
        hit_off,
        event_off,
    };
    let state = mount.modules.play.state.clone();
    let engine_id = mount.id;
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            reads: vec![HURT.into()],
            writes: vec![HIT.into(), EVENT.into()],
            ..Default::default()
        },
        move |ctx| run(ctx, engine_id, &ls, &state),
    )?;
    if world.systems().contains(&"og.physics") {
        world.move_system_before(SYSTEM, "og.physics")?;
    }
    grant_contacts(world)?;
    ensure_block_on_world(world, &mount.modules.play)
}

/// Lets og.play tell its strikes as og.SurfaceContact, once a world has both.
pub(crate) fn grant_contacts(world: &mut World) -> og_core::Result<()> {
    let contact = og_physics::SurfaceContact::NAME;
    if !world.systems().contains(&SYSTEM) || world.id_by_name(contact).is_err() {
        return Ok(());
    }
    og_physics::enable_surface_contacts(world, SYSTEM)
}

/// What struck as og.SurfaceContact has it: the volume's point there moved
/// as its shape did over the tick.
fn strikes(
    ctx: &SystemContext<'_>,
    volumes: &[Volume],
    found: &[Hit],
    physics: Option<&PhysicsQuery>,
) -> Vec<SurfaceContact> {
    let dt = ctx.scaled_dt();
    let tag = |e: u64| physics.map_or(0, |q| q.surface_tag(Entity::from_bits(e)));
    let contact = |h: &Hit| {
        let velocity = (volumes.iter())
            .find(|v| v.entity == h.volume)
            .and_then(|v| Some((v.from?, v.to)))
            .filter(|_| dt > 0.0)
            .map_or(Vec3::ZERO, |(from, to)| {
                let held = to.rotation.conjugate() * (h.point - to.position);
                (h.point - (from.position + from.rotation * held)) / dt
            });
        let normal = [h.normal, -velocity]
            .into_iter()
            .find_map(Vec3::try_normalize)
            .unwrap_or(Vec3::Y);
        let along = velocity.dot(normal);
        SurfaceContact {
            kind: og_physics::SURFACE_STRIKE,
            entity: h.owner,
            other: h.target,
            point: h.point,
            normal,
            approach: -along,
            slip: velocity - normal * along,
            surface_tag: tag(h.volume),
            other_surface_tag: match h.hurt {
                0 => h.surface_tag,
                _ => tag(h.target),
            },
            ..SurfaceContact::default()
        }
    };
    found.iter().map(contact).collect()
}

/// Where a volume's shape is: its entity's simulation matrix (posed parent
/// frames included) times its offset and rotation, and its shape scaled
/// by the matrix's scale.
fn place(
    matrix: Mat4,
    shape: wire::VolumeShape,
    (size, radius, height): (Vec3, f32, f32),
    (offset, quaternion): (Vec3, Quat),
) -> (Shape, Pose) {
    let (scale, rotation, _) = matrix.to_scale_rotation_translation();
    let scale = scale.abs();
    let q = if quaternion == Quat::from_xyzw(0.0, 0.0, 0.0, 0.0) {
        Quat::IDENTITY
    } else {
        quaternion.normalize()
    };
    let shape = match shape {
        wire::VolumeShape::Sphere => Shape::Sphere {
            radius: radius * scale.max_element(),
        },
        wire::VolumeShape::Capsule => Shape::Capsule {
            radius: radius * scale.x.max(scale.z),
            height: height * scale.y,
        },
        wire::VolumeShape::Box => Shape::Box {
            half: size * scale * 0.5,
        },
    };
    let pose = Pose::new(matrix.transform_point3(offset), (rotation * q).normalize());
    (shape, pose)
}

/// The rows of a component, in entity order, with their bytes.
fn rows(
    ctx: &SystemContext<'_>,
    (id, name): (SchemaId, &str),
) -> og_core::Result<Vec<(Entity, Vec<u8>)>> {
    let q = QueryDesc {
        read: vec![name.to_string()],
        ..QueryDesc::default()
    };
    let mut entities: Vec<Entity> = ctx
        .query_with(&q)?
        .flat_map(|a| a.entities().to_vec())
        .collect();
    og_core::sort::sort_by_key(&mut entities, |e| e.index());
    entities
        .into_iter()
        .map(|e| Ok((e, ctx.get_bytes(e, id)?)))
        .collect()
}

/// The colliders as og-physics saw them at the start of the tick.
struct Physics(Option<PhysicsQuery>);

impl Colliders for Physics {
    fn overlap(
        &self,
        shape: &Shape,
        pose: &Pose,
        layers: u32,
        exclude: u64,
    ) -> Vec<(u64, u32, Contact)> {
        let Some(q) = &self.0 else {
            return Vec::new();
        };
        let filter = QueryFilter {
            mask: layers,
            include_sensors: false,
            exclude: (exclude != 0).then(|| Entity::from_bits(exclude)),
            kind_flags: 0,
        };
        let desc = match *shape {
            Shape::Sphere { radius } => ShapeDesc {
                shape: og_physics::SHAPE_SPHERE,
                radius,
                ..ShapeDesc::default()
            },
            Shape::Capsule { radius, height } => ShapeDesc {
                shape: og_physics::SHAPE_CAPSULE,
                radius,
                height,
                ..ShapeDesc::default()
            },
            Shape::Box { half } => ShapeDesc {
                shape: og_physics::SHAPE_BOX,
                size: half * 2.0,
                ..ShapeDesc::default()
            },
        };
        let Ok(found) = q.overlap(&OverlapDesc {
            shape: desc,
            position: pose.position,
            rotation: pose.rotation,
            filter,
        }) else {
            return Vec::new();
        };
        let near = q
            .project_point(&ProjectPointDesc {
                point: pose.position,
                max_distance: 0.0,
                solid: false,
                filter,
            })
            .ok()
            .flatten();
        found
            .into_iter()
            .map(|e| {
                let (tag, point, normal) = match near {
                    Some(p) if p.entity == e && p.normal != Vec3::ZERO => {
                        (p.surface_tag, p.point, p.normal)
                    }
                    _ => (q.surface_tag(e), pose.position, Vec3::ZERO),
                };
                (e.to_bits(), tag, Contact { point, normal })
            })
            .collect()
    }
}

fn run(
    ctx: &mut SystemContext<'_>,
    engine_id: u32,
    ls: &Layouts,
    shared: &Shared,
) -> og_core::Result<()> {
    let hit_rows = rows(ctx, (ls.hit.0, HIT))?;
    if hit_rows.is_empty() && lock(shared).swings == Swings::default() {
        return Ok(());
    }
    let mut volumes = Vec::with_capacity(hit_rows.len());
    let mut wanted_colliders = false;
    for (e, bytes) in &hit_rows {
        let v: record::HitVolume = ls.hit.1.read(bytes).map_err(invalid)?;
        let (shape, to) = place(
            ctx.matrix_world(*e)?,
            v.shape,
            (v.size, v.radius, v.height),
            (v.offset, v.quaternion),
        );
        wanted_colliders |= v.active && v.colliders != 0;
        volumes.push((
            Volume {
                entity: e.to_bits(),
                owner: if v.owner == 0 { e.to_bits() } else { v.owner },
                team: v.team,
                swing: v.swing,
                active: v.active,
                auto_swing: true,
                shape,
                from: (v.active && v.was_active)
                    .then(|| Pose::new(v.last_position, v.last_quaternion)),
                to,
                colliders: v.colliders,
            },
            v,
        ));
    }
    let mut hurts = Vec::new();
    for (e, bytes) in rows(ctx, (ls.hurt.0, HURT))? {
        let h: record::HurtVolume = ls.hurt.1.read(&bytes).map_err(invalid)?;
        let (shape, pose) = place(
            ctx.matrix_world(e)?,
            h.shape,
            (h.size, h.radius, h.height),
            (h.offset, h.quaternion),
        );
        hurts.push(Hurt {
            entity: e.to_bits(),
            owner: if h.owner == 0 { e.to_bits() } else { h.owner },
            team: h.team,
            zone: h.zone,
            multiplier: if h.multiplier.is_finite() && h.multiplier > 0.0 {
                h.multiplier
            } else {
                1.0
            },
            solid: shape.place(&pose),
        });
    }
    let query = || {
        engine(engine_id)
            .ok()
            .and_then(|eng| eng.state.borrow().physics.clone())
            .and_then(|p| p.tick_query().ok())
    };
    let physics = Physics(wanted_colliders.then(query).flatten());
    let plain: Vec<Volume> = volumes.iter().map(|(v, _)| *v).collect();
    let found = lock(shared).swings.step(&plain, &hurts, &physics);
    for ((e, bytes), (v, r)) in hit_rows.iter().zip(&volumes) {
        if r.last_position == v.to.position
            && r.last_quaternion == v.to.rotation
            && r.was_active == v.active
        {
            continue;
        }
        let mut out = bytes.clone();
        write_vec3(&mut out, ls.hit_off.last_position, v.to.position);
        write_quat(&mut out, ls.hit_off.last_quaternion, v.to.rotation);
        write_bool(&mut out, ls.hit_off.was_active, v.active);
        ctx.set_bytes(*e, ls.hit.0, &out)?;
    }
    if !found.is_empty() && og_physics::surface_contacts_wanted(ctx) {
        let physics = physics.0.or_else(query);
        let told = strikes(ctx, &plain, &found, physics.as_ref());
        og_physics::send_surface_contacts(ctx, told)?;
    }
    if !found.is_empty() {
        let mut ev_buf = vec![0u8; ls.event_off.size];
        for h in found {
            ev_buf.fill(0);
            write_u64(&mut ev_buf, ls.event_off.volume, h.volume);
            write_u64(&mut ev_buf, ls.event_off.owner, h.owner);
            write_u32(&mut ev_buf, ls.event_off.swing, h.swing);
            write_u64(&mut ev_buf, ls.event_off.target, h.target);
            write_u64(&mut ev_buf, ls.event_off.hurt, h.hurt);
            write_u32(&mut ev_buf, ls.event_off.zone, h.zone);
            write_f32(&mut ev_buf, ls.event_off.multiplier, h.multiplier);
            write_u32(&mut ev_buf, ls.event_off.surface_tag, h.surface_tag);
            write_vec3(&mut ev_buf, ls.event_off.point, h.point);
            write_vec3(&mut ev_buf, ls.event_off.normal, h.normal);
            ctx.send_bytes(ls.event.0, &ev_buf)?;
        }
    }
    Ok(())
}

/// The `og.play` state block: swings, tags, attributes, smart objects, tickets, surfaces, facts.
/// With the module's `attached`, which it clears when the world drops it (a
/// restore to before its first use), so the next use adds it again.
struct Block(Shared, Arc<AtomicBool>);

impl Drop for Block {
    fn drop(&mut self) {
        self.1.store(false, Ordering::Release);
    }
}

impl StateBlock for Block {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn lazy(&self) -> bool {
        true
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let buf = lock(&self.0).to_bytes();
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        PlayState::from_bytes(bytes).map(|s| Box::new(s) as Box<dyn Any + Send>)
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *lock(&self.0) = decoded
            .and_then(|d| d.downcast::<PlayState>().ok())
            .map(|s| *s)
            .unwrap_or_default();
    }

    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Record, Records};
        let state = self
            .decode(bytes)?
            .downcast::<PlayState>()
            .expect("decoded by Block::decode");
        let mut out = Records::default();
        for (owner, swing, targets) in state.swings.iter_struck() {
            out.entities.push(
                Record::new(owner, "swing")
                    .key(Field::of(&swing))
                    .field("struck", Field::Entities(targets.to_vec())),
            );
        }
        for (entity, tags) in state.tags.iter() {
            let names: Vec<String> = tags.keys().cloned().collect();
            out.entities
                .push(Record::new(entity, "tags").field("list", Field::of(&names)));
        }
        Ok(BlockForm::Entities(out))
    }

    fn shift(&mut self, shift: &og_ecs::Shift) {
        lock(&self.0)
            .facts
            .shift(|p| (p.as_dvec3() + shift.d).as_vec3());
    }

    fn extract_entities(&self, entities: &[Entity]) -> og_core::Result<Vec<(Entity, Vec<u8>)>> {
        let st = lock(&self.0);
        let mut out = Vec::new();
        for &e in entities {
            let bits = e.to_bits();
            let mut secs: Vec<(u16, Vec<u8>)> = Vec::new();
            if let Some(b) = st.tags.extract_entity(bits) {
                secs.push((ENTITY_SEC_TAGS, b));
            }
            if let Some(b) = st.attrs.extract_entity(bits) {
                secs.push((ENTITY_SEC_ATTRS, b));
            }
            if let Some(b) = st.smart.extract_entity(bits) {
                secs.push((ENTITY_SEC_SMART, b));
            }
            if let Some(b) = st.facts.extract_entity(bits) {
                secs.push((ENTITY_SEC_FACTS, b));
            }
            if !secs.is_empty() {
                let mut buf = Vec::new();
                trailer::write(&mut buf, &secs);
                out.push((e, buf));
            }
        }
        Ok(out)
    }

    fn restore_entities(&mut self, rows: &[(Entity, Vec<u8>)]) -> og_core::Result<()> {
        let mut st = lock(&self.0);
        for (e, bytes) in rows {
            let bits = e.to_bits();
            for (tag, payload) in trailer::read(SYSTEM, bytes)? {
                match tag {
                    ENTITY_SEC_TAGS => st.tags.restore_entity(bits, payload)?,
                    ENTITY_SEC_ATTRS => st.attrs.restore_entity(bits, payload)?,
                    ENTITY_SEC_SMART => st.smart.restore_entity(bits, payload)?,
                    ENTITY_SEC_FACTS => st.facts.restore_entity(bits, payload)?,
                    other => {
                        return Err(invalid(format!(
                            "{SYSTEM}: unknown entity section tag {other}"
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

/// What og.play queries read: the world (between ticks) or the
/// running system's context.
enum At<'a> {
    World(crate::engine::WorldRef<'a>),
    System(&'a SystemContext<'a>),
}

impl At<'_> {
    fn entities(&self, with: &str) -> Result<Vec<Entity>, String> {
        let q = QueryDesc {
            read: vec![with.to_string()],
            ..QueryDesc::default()
        };
        let all: Vec<Entity> = match self {
            At::World(w) => w
                .query(&q)
                .map_err(|e| e.to_string())?
                .flat_map(|a| a.entities().to_vec())
                .collect(),
            At::System(c) => c
                .query_with(&q)
                .map_err(|e| e.to_string())?
                .flat_map(|a| a.entities().to_vec())
                .collect(),
        };
        Ok(all)
    }

    fn position(&self, e: Entity) -> Result<Vec3, String> {
        let m = match self {
            At::World(w) => w.matrix_world(e),
            At::System(c) => c.matrix_world(e),
        };
        Ok(m.map_err(|e| e.to_string())?.w_axis.truncate())
    }
}

fn finite(v: Vec3, what: &str) -> Result<Vec3, String> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(format!("{what} is not finite"))
    }
}

/// `og.play.candidates`.
pub fn og_play_candidates(world: u32, desc: Option<&[u8]>) -> Result<Vec<wire::Candidate>, String> {
    let d: wire::CandidatesDesc = wire::decode(desc, "desc")?;
    let from = finite(d.from, "desc.from")?;
    let forward = finite(d.forward, "desc.forward")?;
    if forward == Vec3::ZERO {
        return Err("desc.forward is zero".into());
    }
    if !d.range.is_finite() || !d.cone.is_finite() {
        return Err("desc.range and desc.cone must be finite".into());
    }
    let eng = engine(world)?;
    let at = match running(world) {
        // SAFETY: The frame is published while its system runs.
        Some(f) => At::System(unsafe { f.ctx() }),
        None => At::World(eng.world_ref()?),
    };
    let mut points = at
        .entities(&d.with)?
        .into_iter()
        .map(|e| Ok((e.to_bits(), at.position(e)?)))
        .collect::<Result<Vec<_>, String>>()?;
    let around = Around {
        from,
        forward: forward.normalize(),
        range: d.range,
        cone: d.cone,
    };
    let physics = eng.state.borrow().physics.clone();
    if d.sight && physics.is_none() {
        return Err("this engine has no physics".into());
    }
    let query = match &physics {
        Some(physics) => Some(
            match &at {
                At::System(_) => physics.tick_query(),
                At::World(w) => physics.query(w),
            }
            .map_err(|e| e.reason().to_string())?,
        ),
        None => None,
    };
    // One point judges each entity for range, cone and sight alike: the
    // centre of its colliders' bounds, else its origin.
    if let Some(q) = &query {
        q.collider_centres(&mut points)
            .map_err(|e| e.reason().to_string())?;
    }
    let filter = QueryFilter {
        mask: d.filter.mask,
        include_sensors: d.filter.include_sensors,
        exclude: match d.filter.exclude {
            Some(0) => return Err("desc.filter.exclude: 0 is not an entity".into()),
            e => e.map(Entity::from_bits),
        },
        kind_flags: d.filter.kind_flags,
    };
    let sight = |entity: u64, to: Vec3| -> bool {
        let Some(q) = query.as_ref().filter(|_| d.sight) else {
            return true;
        };
        let dir = to - from;
        let distance = dir.length();
        if distance <= 0.0 {
            return true;
        }
        match q.raycast(&RaycastDesc {
            origin: from,
            direction: dir / distance,
            max_distance: distance,
            solid: true,
            filter,
        }) {
            Ok(Some(hit)) => {
                hit.entity.to_bits() == entity
                    || hit.body.to_bits() == entity
                    || hit.distance >= distance - 1e-4
            }
            _ => true,
        }
    };
    let sight: Option<&dyn Fn(u64, Vec3) -> bool> = if d.sight { Some(&sight) } else { None };
    Ok(candidates_limited(&around, &points, sight, d.limit)
        .into_iter()
        .map(|c| wire::Candidate {
            entity: c.entity,
            distance: c.distance,
            angle: c.angle,
            visible: c.visible,
        })
        .collect())
}

/// `og.play.entitiesWith`.
pub fn og_play_entities_with(world: u32, component: String) -> Result<Vec<u64>, String> {
    let eng = engine(world)?;
    let at = match running(world) {
        // SAFETY: The frame is published while its system runs.
        Some(f) => At::System(unsafe { f.ctx() }),
        None => At::World(eng.world_ref()?),
    };
    let mut entities = at.entities(&component)?;
    og_core::sort::sort_by_key(&mut entities, |e| (e.index(), e.generation()));
    Ok(entities.into_iter().map(Entity::to_bits).collect())
}

// ── Gameplay Tags ────────────────────────────────────────────────────────────

pub fn og_play_tag_add(world: u32, entity: f64, tag: String) -> Result<u32, String> {
    let eng = engine(world)?;
    let e = handle(entity);
    if e == 0 {
        return Err("entity 0 is not valid".into());
    }
    let count = lock(&eng.modules.play.state).tags.add(e, &tag);
    ensure_block(&eng, world);
    Ok(count)
}

pub fn og_play_tag_remove(world: u32, entity: f64, tag: String) -> Result<u32, String> {
    let eng = engine(world)?;
    let e = handle(entity);
    if e == 0 {
        return Err("entity 0 is not valid".into());
    }
    Ok(lock(&eng.modules.play.state).tags.remove(e, &tag))
}

pub fn og_play_tag_has(world: u32, entity: f64, tag: String) -> bool {
    engine(world)
        .map(|eng| lock(&eng.modules.play.state).tags.has(handle(entity), &tag))
        .unwrap_or(false)
}

pub fn og_play_tag_has_all(world: u32, entity: f64, tags: &[u8]) -> bool {
    let Ok(list) = wire::decode::<Vec<String>>(Some(tags), "tags") else {
        return false;
    };
    engine(world)
        .map(|eng| {
            lock(&eng.modules.play.state)
                .tags
                .has_all(handle(entity), &list)
        })
        .unwrap_or(false)
}

pub fn og_play_tag_has_any(world: u32, entity: f64, tags: &[u8]) -> bool {
    let Ok(list) = wire::decode::<Vec<String>>(Some(tags), "tags") else {
        return false;
    };
    engine(world)
        .map(|eng| {
            lock(&eng.modules.play.state)
                .tags
                .has_any(handle(entity), &list)
        })
        .unwrap_or(false)
}

pub fn og_play_tags(world: u32, entity: f64) -> Vec<String> {
    engine(world)
        .map(|eng| lock(&eng.modules.play.state).tags.list(handle(entity)))
        .unwrap_or_default()
}

// ── Attributes & Modifiers ───────────────────────────────────────────────────

fn map_attr_op(op: wire::AttrOp) -> AttrModifierOp {
    match op {
        wire::AttrOp::Add => AttrModifierOp::Add,
        wire::AttrOp::Percent => AttrModifierOp::Percent,
        wire::AttrOp::Multiply => AttrModifierOp::Multiply,
        wire::AttrOp::Override => AttrModifierOp::Override,
    }
}

pub fn og_play_attr_define(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let eng = engine(world)?;
    let d: wire::AttrDesc = wire::decode(desc, "desc")?;
    if d.entity == 0 {
        return Err("desc.entity 0 is not valid".into());
    }
    if d.name.is_empty() {
        return Err("desc.name must not be empty".into());
    }
    if !d.base.is_finite() || !d.min.is_finite() || !d.max.is_finite() {
        return Err("attribute base/min/max must be finite".into());
    }
    lock(&eng.modules.play.state)
        .attrs
        .define(d.entity, &d.name, d.base, d.min, d.max);
    ensure_block(&eng, world);
    Ok(())
}

pub fn og_play_attr_get(world: u32, entity: f64, name: String) -> Option<f32> {
    engine(world).ok().and_then(|eng| {
        lock(&eng.modules.play.state)
            .attrs
            .value(handle(entity), &name)
    })
}

pub fn og_play_attr_current(world: u32, entity: f64, name: String) -> Option<f32> {
    engine(world).ok().and_then(|eng| {
        lock(&eng.modules.play.state)
            .attrs
            .current(handle(entity), &name)
    })
}

pub fn og_play_attr_base(world: u32, entity: f64, name: String) -> Option<f32> {
    engine(world).ok().and_then(|eng| {
        lock(&eng.modules.play.state)
            .attrs
            .base(handle(entity), &name)
    })
}

pub fn og_play_attr_set_base(
    world: u32,
    entity: f64,
    name: String,
    base: f64,
) -> Result<bool, String> {
    let eng = engine(world)?;
    if !base.is_finite() {
        return Err("base must be finite".into());
    }
    Ok(lock(&eng.modules.play.state)
        .attrs
        .set_base(handle(entity), &name, base as f32))
}

pub fn og_play_attr_spend(
    world: u32,
    entity: f64,
    name: String,
    cost: f64,
) -> Result<bool, String> {
    let eng = engine(world)?;
    if !cost.is_finite() || cost < 0.0 {
        return Err("cost must be finite and non-negative".into());
    }
    Ok(lock(&eng.modules.play.state)
        .attrs
        .spend(handle(entity), &name, cost as f32))
}

pub fn og_play_attr_restore(
    world: u32,
    entity: f64,
    name: String,
    amount: f64,
) -> Result<f32, String> {
    let eng = engine(world)?;
    if !amount.is_finite() || amount < 0.0 {
        return Err("amount must be finite and non-negative".into());
    }
    Ok(lock(&eng.modules.play.state)
        .attrs
        .restore_pool(handle(entity), &name, amount as f32))
}

pub fn og_play_attr_add_modifier(world: u32, desc: Option<&[u8]>) -> Result<bool, String> {
    let eng = engine(world)?;
    let d: wire::AttrModifierDesc = wire::decode(desc, "desc")?;
    if !d.amount.is_finite() {
        return Err("desc.amount must be finite".into());
    }
    let ok = lock(&eng.modules.play.state).attrs.add_modifier(
        d.entity,
        &d.name,
        d.source,
        map_attr_op(d.op),
        d.amount,
        d.duration_ticks,
    );
    if ok {
        ensure_block(&eng, world);
    }
    Ok(ok)
}

pub fn og_play_attr_remove_modifier(
    world: u32,
    entity: f64,
    name: String,
    source: f64,
) -> Result<u32, String> {
    let eng = engine(world)?;
    Ok(lock(&eng.modules.play.state)
        .attrs
        .remove_modifier(handle(entity), &name, handle(source)))
}

// ── Smart Objects ────────────────────────────────────────────────────────────

pub fn og_play_smart_register(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let eng = engine(world)?;
    let d: wire::SmartObjectDesc = wire::decode(desc, "desc")?;
    if d.entity == 0 {
        return Err("desc.entity 0 is not valid".into());
    }
    let slots = if d.slots.is_empty() {
        vec![SmartSlot {
            offset: Vec3::ZERO,
            forward: Vec3::Z,
            required_tags: Vec::new(),
            blocked_tags: Vec::new(),
            claimed_by: 0,
            remaining_ticks: 0,
        }]
    } else {
        d.slots
            .into_iter()
            .map(|s| SmartSlot {
                offset: s.offset,
                forward: if s.forward.length_squared() > 1e-8 {
                    s.forward.normalize()
                } else {
                    Vec3::Z
                },
                required_tags: s.required_tags,
                blocked_tags: s.blocked_tags,
                claimed_by: 0,
                remaining_ticks: 0,
            })
            .collect()
    };
    lock(&eng.modules.play.state)
        .smart
        .register(d.entity, SmartObject { tag: d.tag, slots });
    ensure_block(&eng, world);
    Ok(())
}

pub fn og_play_smart_unregister(world: u32, entity: f64) -> Result<bool, String> {
    let eng = engine(world)?;
    Ok(lock(&eng.modules.play.state)
        .smart
        .unregister(handle(entity)))
}

pub fn og_play_smart_claim(
    world: u32,
    object: f64,
    user: f64,
    slot: i32,
    duration_ticks: u32,
) -> Result<Option<u32>, String> {
    let eng = engine(world)?;
    let obj = handle(object);
    let usr = handle(user);
    if obj == 0 || usr == 0 {
        return Err("object and user must be valid entities".into());
    }
    let mut st = lock(&eng.modules.play.state);
    let PlayState { smart, tags, .. } = &mut *st;
    let slot_opt = (slot >= 0).then_some(slot as u32);
    let claimed = smart.claim(obj, usr, slot_opt, duration_ticks, tags);
    drop(st);
    if claimed.is_some() {
        ensure_block(&eng, world);
    }
    Ok(claimed)
}

pub fn og_play_smart_release(world: u32, object: f64, user: f64) -> Result<u32, String> {
    let eng = engine(world)?;
    Ok(lock(&eng.modules.play.state)
        .smart
        .release(handle(object), handle(user)))
}

pub fn og_play_smart_find(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<Vec<wire::SmartMatch>, String> {
    let eng = engine(world)?;
    let d: wire::SmartFindDesc = wire::decode(desc, "desc")?;
    let center = finite(d.center, "desc.center")?;
    if !d.radius.is_finite() || d.radius < 0.0 {
        return Err("desc.radius must be finite and non-negative".into());
    }
    let at = match running(world) {
        // SAFETY: The frame is published while its system runs.
        Some(f) => At::System(unsafe { f.ctx() }),
        None => At::World(eng.world_ref()?),
    };
    let st = lock(&eng.modules.play.state);
    let found = st
        .smart
        .find_available(center, d.radius, &d.tag, d.user, &st.tags, |e| {
            at.position(Entity::from_bits(e)).ok()
        });
    Ok(found
        .into_iter()
        .map(|m| wire::SmartMatch {
            object: m.object,
            slot: m.slot,
            distance: m.distance,
            position: m.world_position,
            forward: m.forward,
        })
        .collect())
}

// ── Tactics (EQS & Attack Tickets) ───────────────────────────────────────────

pub fn og_play_eqs_query(world: u32, desc: Option<&[u8]>) -> Result<Vec<wire::EqsPoint>, String> {
    let eng = engine(world)?;
    let d: wire::EqsDesc = wire::decode(desc, "desc")?;
    let origin = finite(d.origin, "desc.origin")?;
    let target = finite(d.target, "desc.target")?;
    let target_forward = finite(d.target_forward, "desc.targetForward")?;
    let at = match running(world) {
        // SAFETY: The frame is published while its system runs.
        Some(f) => At::System(unsafe { f.ctx() }),
        None => At::World(eng.world_ref()?),
    };
    let query = if d.require_los {
        let physics = eng
            .state
            .borrow()
            .physics
            .clone()
            .ok_or("this engine has no physics")?;
        Some(
            match &at {
                At::System(_) => physics.tick_query(),
                At::World(w) => physics.query(w),
            }
            .map_err(|e| e.reason().to_string())?,
        )
    } else {
        None
    };
    let filter = QueryFilter {
        mask: d.filter.mask,
        include_sensors: d.filter.include_sensors,
        exclude: match d.filter.exclude {
            Some(0) => return Err("desc.filter.exclude: 0 is not an entity".into()),
            e => e.map(Entity::from_bits),
        },
        kind_flags: d.filter.kind_flags,
    };
    let nav_handle = d.nav_mesh;
    let q = EqsQuery {
        origin,
        target,
        target_forward,
        generator: match d.mode {
            wire::EqsMode::Ring => EqsGenerator::Ring {
                inner_radius: d.inner_radius,
                outer_radius: d.outer_radius,
                rings: d.rings,
                points_per_ring: d.points_per_ring,
            },
            wire::EqsMode::Grid => EqsGenerator::Grid {
                half_extent: d.outer_radius,
                spacing: d.spacing,
            },
        },
        ideal_distance: d.ideal_distance,
        distance_weight: d.distance_weight,
        facing_weight: d.facing_weight,
        require_los: d.require_los,
        require_nav: nav_handle != 0,
        limit: d.limit,
    };
    let nav_snap = |pt: Vec3| -> Option<Vec3> {
        if nav_handle == 0 {
            return Some(pt);
        }
        crate::bind::agents::with(world, |m| {
            let navs = m
                .navs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match navs.get(nav_handle) {
                Some(og_ai::nav::Nav::Mesh(mesh)) => mesh
                    .nearest(pt, Vec3::splat(2.0))
                    .map(|(_, snapped)| snapped),
                _ => None,
            }
        })
        .flatten()
    };
    let los = |from: Vec3, to: Vec3| -> bool {
        let Some(pq) = &query else { return true };
        let dir = to - from;
        let dist = dir.length();
        if dist <= 1e-4 {
            return true;
        }
        match pq.raycast(&RaycastDesc {
            origin: from,
            direction: dir / dist,
            max_distance: dist,
            solid: true,
            filter,
        }) {
            Ok(Some(hit)) => hit.distance >= dist - 1e-3,
            _ => true,
        }
    };
    Ok(run_eqs(&q, nav_snap, los)
        .into_iter()
        .map(|p| wire::EqsPoint {
            position: p.position,
            score: p.score,
            distance: p.distance,
            visible: p.visible,
        })
        .collect())
}

pub fn og_play_ticket_request(
    world: u32,
    target: f64,
    attacker: f64,
    budget: u32,
    weight: u32,
    ttl_ticks: u32,
) -> Result<bool, String> {
    let eng = engine(world)?;
    let w = if weight == 0 { 1 } else { weight };
    let granted = lock(&eng.modules.play.state).tickets.request(
        handle(target),
        handle(attacker),
        budget,
        w,
        ttl_ticks,
    );
    if granted {
        ensure_block(&eng, world);
    }
    Ok(granted)
}

pub fn og_play_ticket_release(world: u32, target: f64, attacker: f64) -> Result<bool, String> {
    let eng = engine(world)?;
    Ok(lock(&eng.modules.play.state)
        .tickets
        .release(handle(target), handle(attacker)))
}

// ── Surface Response Matrix ──────────────────────────────────────────────────

pub fn og_play_surface_define(
    world: u32,
    surface_tag: u32,
    event_kind: u32,
    response: Option<&[u8]>,
) -> Result<(), String> {
    let eng = engine(world)?;
    let r: wire::SurfaceResponse = wire::decode(response, "response")?;
    if !r.loudness.is_finite() || r.loudness < 0.0 {
        return Err("response.loudness must be finite and non-negative".into());
    }
    lock(&eng.modules.play.state).surfaces.define(
        surface_tag,
        event_kind,
        SurfaceResponse {
            vfx: r.vfx,
            sound: r.sound,
            decal: r.decal,
            loudness: r.loudness,
        },
    );
    ensure_block(&eng, world);
    Ok(())
}

pub fn og_play_surface_resolve(
    world: u32,
    surface_tag: u32,
    event_kind: u32,
) -> Option<wire::SurfaceResponse> {
    engine(world).ok().and_then(|eng| {
        lock(&eng.modules.play.state)
            .surfaces
            .resolve(surface_tag, event_kind)
            .map(|r| wire::SurfaceResponse {
                vfx: r.vfx.clone(),
                sound: r.sound.clone(),
                decal: r.decal.clone(),
                loudness: r.loudness,
            })
    })
}

// ── WorldFacts & Response Rules ──────────────────────────────────────────────

fn fact_from_wire(v: &WireValue) -> Result<FactValue, String> {
    let num = |v: &WireValue| match v {
        WireValue::Number(n) => Some(*n),
        _ => None,
    };
    match v {
        WireValue::Bool(b) => Ok(FactValue::Bool(*b)),
        WireValue::Number(n) => {
            if !n.is_finite() {
                return Err("fact number must be finite".into());
            }
            Ok(FactValue::Num(*n))
        }
        WireValue::String(s) => Ok(FactValue::Text(s.clone())),
        WireValue::Object(o) if o.contains_key("entity") => {
            let e = num(&o["entity"]).ok_or("fact entity must be a number")?;
            Ok(FactValue::Entity(handle(e)))
        }
        WireValue::Object(o) if o.contains_key("x") => {
            let x = num(&o["x"]).ok_or("fact vec3.x must be a number")? as f32;
            let y = o.get("y").and_then(num).unwrap_or(0.0) as f32;
            let z = o.get("z").and_then(num).unwrap_or(0.0) as f32;
            let v = Vec3::new(x, y, z);
            if !v.is_finite() {
                return Err("fact vec3 must be finite".into());
            }
            Ok(FactValue::Vec3(v))
        }
        _ => Err("fact value must be bool, number, string, {entity}, or {x,y,z}".into()),
    }
}

fn fact_to_wire(v: &FactValue) -> WireValue {
    match v {
        FactValue::Bool(b) => WireValue::Bool(*b),
        FactValue::Num(n) => WireValue::Number(*n),
        FactValue::Text(s) => WireValue::String(s.clone()),
        FactValue::Entity(e) => {
            WireValue::Object([("entity".into(), WireValue::Number(*e as f64))].into())
        }
        FactValue::Vec3(p) => WireValue::Object(
            [
                ("x".into(), WireValue::Number(p.x as f64)),
                ("y".into(), WireValue::Number(p.y as f64)),
                ("z".into(), WireValue::Number(p.z as f64)),
            ]
            .into(),
        ),
    }
}

fn map_criterion_op(op: wire::CriterionOp) -> CriterionOp {
    match op {
        wire::CriterionOp::Eq => CriterionOp::Eq,
        wire::CriterionOp::Neq => CriterionOp::Neq,
        wire::CriterionOp::Min => CriterionOp::Min,
        wire::CriterionOp::Max => CriterionOp::Max,
        wire::CriterionOp::Has => CriterionOp::Has,
    }
}

pub fn og_play_fact_set(world: u32, scope: f64, key: String, value: &[u8]) -> Result<(), String> {
    let eng = engine(world)?;
    if key.is_empty() {
        return Err("fact key must not be empty".into());
    }
    let wv: WireValue = wire::decode(Some(value), "value")?;
    let fv = fact_from_wire(&wv)?;
    lock(&eng.modules.play.state)
        .facts
        .set(handle(scope), key, fv);
    ensure_block(&eng, world);
    Ok(())
}

pub fn og_play_fact_get(world: u32, scope: f64, key: String) -> WireValue {
    engine(world)
        .ok()
        .and_then(|eng| {
            lock(&eng.modules.play.state)
                .facts
                .get_scoped(handle(scope), &key)
                .map(fact_to_wire)
        })
        .unwrap_or(WireValue::Null)
}

pub fn og_play_fact_remove(world: u32, scope: f64, key: String) -> Result<bool, String> {
    let eng = engine(world)?;
    Ok(lock(&eng.modules.play.state)
        .facts
        .remove(handle(scope), &key))
}

pub fn og_play_rule_add(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let eng = engine(world)?;
    let d: wire::ResponseRuleDesc = wire::decode(desc, "desc")?;
    if d.id.is_empty() || d.concept.is_empty() {
        return Err("rule id and concept must not be empty".into());
    }
    let mut criteria = Vec::with_capacity(d.criteria.len());
    for c in d.criteria {
        let op = map_criterion_op(c.op);
        let value = if op == CriterionOp::Has && matches!(c.value, WireValue::Null) {
            FactValue::Bool(true)
        } else {
            fact_from_wire(&c.value)?
        };
        criteria.push(Criterion {
            key: c.key,
            op,
            value,
        });
    }
    lock(&eng.modules.play.state).facts.add_rule(ResponseRule {
        id: d.id,
        concept: d.concept,
        priority: d.priority,
        criteria,
        response: d.response,
    });
    ensure_block(&eng, world);
    Ok(())
}

pub fn og_play_rule_match(world: u32, scope: f64, concept: String) -> Option<wire::ResponseMatch> {
    engine(world).ok().and_then(|eng| {
        lock(&eng.modules.play.state)
            .facts
            .match_rule(handle(scope), &concept)
            .map(|r| wire::ResponseMatch {
                id: r.id.clone(),
                response: r.response.clone(),
                specificity: r.criteria.len() as u32,
            })
    })
}

// ── cross-module read helpers (for og.mind & og.story) ───────────────────────

pub(crate) fn entity_tags(eng: &Engine, entity: u64) -> Vec<String> {
    lock(&eng.modules.play.state).tags.list(entity)
}

pub(crate) fn has_tag(eng: &Engine, entity: u64, tag: &str) -> bool {
    lock(&eng.modules.play.state).tags.has(entity, tag)
}

pub(crate) fn entity_attributes(eng: &Engine, entity: u64) -> Vec<(String, f32)> {
    lock(&eng.modules.play.state).attrs.entity_values(entity)
}

pub(crate) fn world_facts_snapshot(eng: &Engine, scope: u64) -> Vec<(String, WireValue)> {
    lock(&eng.modules.play.state)
        .facts
        .iter_scoped(scope)
        .into_iter()
        .map(|(k, v)| (k.to_string(), fact_to_wire(v)))
        .collect()
}

pub(crate) fn get_fact_for_story(eng: &Engine, scope: u64, key: &str) -> Option<og_story::Val> {
    lock(&eng.modules.play.state)
        .facts
        .get_scoped(scope, key)
        .map(|v| match v {
            FactValue::Bool(b) => og_story::Val::Bool(*b),
            FactValue::Num(n) => og_story::Val::Num(*n),
            FactValue::Text(s) => og_story::Val::Str(s.clone()),
            FactValue::Entity(e) => og_story::Val::Num(*e as f64),
            FactValue::Vec3(v) => og_story::Val::Str(format!("{},{},{}", v.x, v.y, v.z)),
        })
}

pub(crate) fn match_rule_response(eng: &Engine, scope: u64, concept: &str) -> Option<String> {
    lock(&eng.modules.play.state)
        .facts
        .match_rule(scope, concept)
        .map(|r| r.response.clone())
}

pub(crate) fn smart_object_available(eng: &Engine, target: u64, actor: u64, tag: &str) -> bool {
    let st = lock(&eng.modules.play.state);
    st.smart.is_available_for(target, actor, tag, &st.tags)
}
