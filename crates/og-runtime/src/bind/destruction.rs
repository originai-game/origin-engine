//! `og.destruction` ("Destruction"): props that break
//! into the chunks the cook cut them into (og-cook `cook/fracture.rs`).
//!
//! - **The asset** (`<model>#fracture`, og_physics::destruction::FractureAsset) is read
//!   with its model ([`load_asset`]), and each chunk's hull is given to
//!   physics as a convex mesh under [`hull_handle`]: the step that first
//!   collides with a chunk builds nothing.
//! - **The state** is world state: per og.Destructible its bonds' health
//!   (og_physics::destruction::Instance), its chunks' entities and bodies, and the
//!   damage queued by og.destruction.damage, .explode and .fracture, in the
//!   `og.destruction` state block (snapshots, restores, replays and the
//!   world hash carry it).
//! - **The system** runs after the game's systems and before og.physics:
//!   impacts (og.CollisionStarted) and the queued calls damage the bonds,
//!   the stress solver breaks what can no longer hold itself up, and every
//!   island of chunks whose membership changed is given its body: an
//!   anchored island is static colliders, a loose one a dynamic
//!   og.RigidBody on its first chunk with the rest as its compound children
//!   (og.Parent). Fixed f32 arithmetic in fixed orders only.
//! - **Drawing** ([`drawn`]): a fractured prop's model is not drawn; each
//!   of its chunks draws its node of the same model at the chunk's
//!   transform, with the model's look.
//!
//! The records are lazy (`crate::engine::lazy`): a world that never names them has
//! neither the system nor the block, so its saves and hash are unchanged.

use crate::engine::{Engine, Mount, engine};
use crate::host::codec::{Layout, RecordKind};
use crate::host::wire::{
    self, DamageDesc, DestructibleInfo, DestructibleMaterial, DestructionCapabilities,
    ExplosionDesc, record,
};
use glam::{Quat, Vec3};
use og_core::block_form::{self as bf, BlockForm, Field, Record};
use og_core::hash::mix64 as scramble;
use og_core::{Error, ErrorKind};
use og_ecs::{Entity, QueryDesc, SchemaId, StateBlock, SystemContext, SystemDesc, World};
use og_physics::destruction::prop::blast::{Explosion, blast_push, push_blasted_pieces};
use og_physics::destruction::prop::breaking::{
    Breaking, Hits, REST_EVERY, REST_SPEED, Settings, WEDGED_AFTER, break_masonry, crumble,
    islands_of, place_chunk, shed_crumbs, wear,
};
use og_physics::destruction::prop::budget::loose_islands;
use og_physics::destruction::prop::debris::{Crumb, Debris};
use og_physics::destruction::prop::materials::MATERIALS;
use og_physics::destruction::prop::pose::{
    Pose, frame_of_pose, place_on, pose_of_frame, relative, uniform,
};
pub(crate) use og_physics::destruction::prop::state::hull_handle;
use og_physics::destruction::prop::state::{
    ANCHORED, Assets, CAUSE_DAMAGE, CAUSE_EXPLOSION, CAUSE_IMPACT, CAUSE_SHATTER, CAUSE_STRESS, Op,
    Prop, State,
};
use og_physics::destruction::prop::support::supports_of;
use og_physics::destruction::{Damage, FractureAsset, Instance, Material, stress::StressLimits};
use serde_json::{Value, json};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

mod api;
mod asset;
mod damage;
mod draw;
mod islands;
mod push;
mod spawn;
mod tick;

pub use api::*;
pub(crate) use asset::*;
use damage::*;
pub(crate) use draw::*;
use islands::*;
use push::*;
use spawn::*;
use tick::*;

pub(crate) const SYSTEM: &str = "og.destruction";
pub(crate) const DESTRUCTIBLE: &str = "og.Destructible";
pub(crate) const CHUNK: &str = "og.Chunk";
pub(crate) const FRACTURED: &str = "og.Fractured";
pub(crate) const RESOURCE: &str = "og.Destruction";
/// Registered together (crate::engine::lazy's TOGETHER): naming one names all.
pub(crate) const RECORDS: [&str; 4] = [DESTRUCTIBLE, CHUNK, FRACTURED, RESOURCE];

/// The most breakFx and hitFx bursts spawned in one tick.
const MAX_BURSTS: usize = 8;

// ── the state ────────────────────────────────────────────────────────────────

/// og.destruction on one engine: the state its world's block saves (shared
/// with its system and its calls), its models' fracture assets, and the
/// physics its system queries (what a loose island rests on), set with the
/// world's.
#[derive(Clone, Default)]
pub(crate) struct ModuleState {
    state: Arc<Mutex<State>>,
    pub(crate) assets: Arc<Mutex<Assets>>,
    pub(super) physics: Arc<Mutex<Option<og_physics::PhysicsSystem>>>,
    /// Whether the world runs the og.destruction system: what an explosion
    /// asks before it queues, from inside a system too (where the world's
    /// system list is out of reach).
    pub(crate) enabled: Arc<AtomicBool>,
}

/// The physics an engine's destruction queries (made with its world).
pub(crate) fn set_physics(m: &ModuleState, physics: &og_physics::PhysicsSystem) {
    *lock(&m.physics) = Some(physics.clone());
}

/// The physics of an engine (og.destruction2d registers its meshes there).
pub(crate) fn physics(m: &ModuleState) -> Option<og_physics::PhysicsSystem> {
    lock(&m.physics).clone()
}

/// Engine `id`'s og.destruction.
fn module(id: u32) -> Result<ModuleState, String> {
    Ok(crate::engine::engine(id)?.modules.destruction.clone())
}

use og_core::lock;

fn invalid(m: impl Into<String>) -> Error {
    Error::new(ErrorKind::Invalid, m.into())
}

// ── the system ───────────────────────────────────────────────────────────────

/// The records the system reads and writes.
struct Ls {
    effects: crate::bind::vfx::Registry,
    destructible: (SchemaId, Layout),
    chunk: (SchemaId, Layout),
    fractured: (SchemaId, Layout),
    resource: (SchemaId, Layout),
    model: (SchemaId, Layout),
    transform: (SchemaId, Layout),
    parent: (SchemaId, Layout),
    rigid: (SchemaId, Layout),
    velocity: (SchemaId, Layout),
    collider: (SchemaId, Layout),
    particles: (SchemaId, Layout),
    collision: (SchemaId, Layout),
    physics: (SchemaId, Layout),
}

const READS: [&str; 3] = ["og.CollisionStarted", "og.Physics", "og.MatrixWorld"];
const WRITES: [&str; 7] = [
    "og.Model",
    "og.Transform",
    "og.Parent",
    "og.RigidBody",
    "og.Velocity",
    "og.Collider",
    "og.ParticleSystem",
];

/// Registers the `og.destruction` system and its state block once every
/// one of [`RECORDS`] is (crate::engine::lazy registers them one after another).
pub(crate) fn enable(world: &mut World, mount: Mount<'_>) -> og_core::Result<()> {
    if world.systems().contains(&SYSTEM) || RECORDS.iter().any(|n| world.id_by_name(n).is_err()) {
        return Ok(());
    }
    let layout = |n: &str, kind: RecordKind| -> og_core::Result<(SchemaId, Layout)> {
        let id = world.id_by_name(n).map_err(|_| {
            invalid(format!(
                "og.Destructible needs {n}: destruction is the 3D profile's, with og.physics"
            ))
        })?;
        // The IDL's layout, with its defaults (a schema read back has none).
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
    use RecordKind::{Component as C, Event as E, Resource as R};
    let ls = Ls {
        effects: mount.modules.vfx.0.clone(),
        destructible: layout(DESTRUCTIBLE, C)?,
        chunk: layout(CHUNK, C)?,
        fractured: layout(FRACTURED, E)?,
        resource: layout(RESOURCE, R)?,
        model: layout("og.Model", C)?,
        transform: layout("og.Transform", C)?,
        parent: layout("og.Parent", C)?,
        rigid: layout("og.RigidBody", C)?,
        velocity: layout("og.Velocity", C)?,
        collider: layout("og.Collider", C)?,
        particles: layout("og.ParticleSystem", C)?,
        collision: layout("og.CollisionStarted", E)?,
        physics: layout("og.Physics", R)?,
    };
    let m = mount.modules.destruction.clone();
    *lock(&m.state) = State::default();
    let enabled = m.enabled.clone();
    let s = |v: &[&str]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    // og.Vfx, for breakVfx and hitVfx, when the game already plays
    // composed effects (else og.vfx grants it when it does).
    let vfx: Vec<String> = s(&[crate::bind::vfx::COMPONENT])
        .into_iter()
        .filter(|n| world.id_by_name(n).is_ok())
        .collect();
    world.add_system(
        SystemDesc {
            name: SYSTEM.into(),
            reads: s(&READS),
            writes: [s(&RECORDS), s(&WRITES), vfx].concat(),
            queries: vec![QueryDesc {
                write: vec![DESTRUCTIBLE.to_string()],
                ..QueryDesc::default()
            }],
            ..Default::default()
        },
        move |ctx| run(ctx, &m, &ls),
    )?;
    if world.systems().contains(&"og.physics") {
        world.move_system_before(SYSTEM, "og.physics")?;
    }
    enabled.store(true, Ordering::Relaxed);
    Ok(())
}

/// Adds og.destruction's state block (`registry::ATTACH`).
pub(crate) fn attach(mount: Mount<'_>, world: &mut World) -> Result<(), String> {
    world
        .add_state_block(
            SYSTEM,
            Box::new(Block(mount.modules.destruction.state.clone())),
        )
        .map_err(|e| e.reason().to_string())
}

/// Layout::encode with the tick's error type.
trait Enc {
    fn enc(&self, base: Option<&[u8]>, value: Option<&Value>) -> og_core::Result<Vec<u8>>;
}

impl Enc for Layout {
    fn enc(&self, base: Option<&[u8]>, value: Option<&Value>) -> og_core::Result<Vec<u8>> {
        self.encode(base, value).map_err(invalid)
    }
}

fn jv(p: Vec3) -> Value {
    json!({ "x": p.x, "y": p.y, "z": p.z })
}

fn jq(q: Quat) -> Value {
    json!({ "x": q.x, "y": q.y, "z": q.z, "w": q.w })
}

/// A row read through its IDL type, with the tick's error type.
fn row<T: wire::FromPacked + Default>(l: &Layout, bytes: &[u8]) -> og_core::Result<T> {
    l.read(bytes).map_err(invalid)
}

/// An og.Destructible's row as the tick's settings.
fn settings_of(v: &record::Destructible) -> Settings {
    Settings {
        mat: Material {
            toughness: v.toughness.max(1e-3),
            limits: StressLimits::from_strength(v.strength, v.friction, v.tension.clamp(0.0, 1.0)),
            density: v.density.max(1.0),
        },
        threshold: v.impact_threshold.max(0.0),
        radius: v.impact_radius.max(0.01),
        anchored: v.anchored,
        break_fx: v.break_fx,
        hit_fx: v.hit_fx,
        break_vfx: v.break_vfx,
        hit_vfx: v.hit_vfx,
        debris: v.debris,
    }
}

/// The world pose of `e`: its og.Transform after its og.Parent's (a
/// chunk's body), as og_core::math::world_pose composes it.
fn world_pose(ctx: &SystemContext<'_>, l: &Ls, e: Entity) -> Option<Pose> {
    let pose = |e: Entity| -> Option<Pose> {
        let t: record::Transform =
            row(&l.transform.1, &ctx.get_bytes(e, l.transform.0).ok()?).ok()?;
        Some((t.position, t.quaternion.normalize(), t.scale))
    };
    let parent = |e: Entity| -> Option<Entity> {
        let p = ctx.try_get::<og_ecs::transform::Parent>(e).ok()??;
        let b = p.entity;
        (b != 0).then(|| Entity::from_bits(b))
    };
    let local = pose(e)?;
    Some(og_core::math::world_pose(e, local, parent, pose))
}

// ── the state block ──────────────────────────────────────────────────────────

struct Block(Arc<Mutex<State>>);

impl StateBlock for Block {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |out: &mut Vec<u8>| {
            lock(&self.0).save(out);
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }
    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        Ok(Box::new(State::decode(bytes)?))
    }
    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *lock(&self.0) = decoded
            .and_then(|d| d.downcast::<State>().ok())
            .map(|b| *b)
            .unwrap_or_default();
    }
    /// Per og.Destructible: its `prop` (chunk entities and bodies as
    /// entities), its queued damage and fracture calls (`op`, keyed by
    /// their place in the queue), its fine pieces (`debris`) and grit
    /// (`crumb`) by index; per breakFx or hitFx burst entity its `fx`.
    /// Explosions name no entity: global, with their place in the queue.
    fn form(&self, bytes: &[u8]) -> og_core::Result<BlockForm> {
        let s = State::decode(bytes)?;
        let mut out = bf::Records::default();
        for (&e, p) in &s.props {
            out.entities
                .push(Record::new(e, "prop").members(p, &["entities", "body"]));
        }
        for (&e, p) in &s.orphan_chunks {
            out.entities
                .push(Record::new(e, "orphan").members(p, &["entities", "body"]));
        }
        let mut explosions = Vec::new();
        for (i, op) in s.ops.iter().enumerate() {
            match op {
                Op::Damage { entity, .. } | Op::Fracture { entity } => {
                    // `{"Damage": {..}}`: the call's name, then its fields
                    // but the entity (the record's).
                    let mut rec = Record::new(*entity, "op").key(Field::of(&i));
                    if let Ok(Value::Object(tagged)) = serde_json::to_value(op) {
                        for (name, args) in tagged {
                            rec = rec.field("call", Field::of(&name));
                            if let Value::Object(mut args) = args {
                                args.remove("entity");
                                rec = rec.members(&args, &[]);
                            }
                        }
                    }
                    out.entities.push(rec);
                }
                Op::Explode { .. } => explosions.push(json!({ "at": i, "op": op })),
            }
        }
        out.global
            .push(("explosions".into(), Field::of(&explosions)));
        for &(e, until) in &s.fx {
            out.entities
                .push(Record::new(e, "fx").field("until", Field::of(&until)));
        }
        let mut seen: BTreeMap<(u64, &str), usize> = BTreeMap::new();
        let mut index = |prop: u64, kind: &'static str| {
            let n = seen.entry((prop, kind)).or_default();
            *n += 1;
            Field::of(&(*n - 1))
        };
        for d in &s.debris {
            let key = index(d.prop, "debris");
            out.entities
                .push(Record::new(d.prop, "debris").key(key).members(d, &["prop"]));
        }
        for c in &s.crumbs {
            let key = index(c.prop, "crumb");
            out.entities
                .push(Record::new(c.prop, "crumb").key(key).members(c, &["prop"]));
        }
        Ok(BlockForm::Entities(out))
    }
    fn shift(&mut self, s: &og_ecs::Shift) {
        lock(&self.0).shift(s.d);
    }
    fn extract_entities(&self, entities: &[Entity]) -> og_core::Result<Vec<(Entity, Vec<u8>)>> {
        let st = lock(&self.0);
        let mut out = Vec::new();
        for &e in entities {
            let Some(prop) = st.props.get(&e.to_bits()) else {
                continue;
            };
            let mut saved = prop.clone();
            // Chunk entities/bodies are despawned with the cell; clear transient handles
            // while preserving full bond health and fracture state.
            saved.entities.fill(0);
            saved.body.fill(0);
            saved.placed = false;
            let bytes = bincode::serialize(&saved).map_err(|err| invalid(err.to_string()))?;
            out.push((e, bytes));
        }
        Ok(out)
    }
    fn restore_entities(&mut self, rows: &[(Entity, Vec<u8>)]) -> og_core::Result<()> {
        let mut st = lock(&self.0);
        for (e, bytes) in rows {
            let prop: Prop = bincode::deserialize(bytes).map_err(|err| invalid(err.to_string()))?;
            st.props.insert(e.to_bits(), prop);
        }
        Ok(())
    }
}
