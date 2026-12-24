//! The ECS side: the `og.AiAgent`, `og.Perception` and `og.Perceivable`
//! records, the `og.AiChanged` event, the registry of loaded behaviours and
//! the `og.ai` system, which runs before the game's systems:
//!
//! 1. **Perception**, for every agent with an `og.Perception`: the nearest
//!    `og.Perceivable` of another team within `sight`, inside the `fov`
//!    cone around its forward, not hidden behind a collider (a physics ray
//!    from eye to eye, `occluderMask` layers); a sound heard when a spatial
//!    source started (`og.SoundStarted`) or a game noise (`og.ai.noise`)
//!    within `hearing` × its loudness. The results are the component's
//!    written fields and the behaviour's built-in keys.
//! 2. **Thinking**, every `thinkEveryTicks` ticks: the behaviour tree or state
//!    machine, with the agent's memory and blackboard.
//! 3. **Acting**: the running action's target and speed go to the agent's
//!    `og.NavAgent` (og.nav plans and moves after the game's systems); no
//!    moving action stops it. Commands are queued for the host to run
//!    before the next tick, in agent order.
//!
//! The memories, blackboards and pending noises are the `og.ai` state
//! block, so snapshots replay an agent's decisions exactly.

mod block;

use crate::decide::agent::{AiActionStarted, AiActionStopped, AiAgent, AiChanged};
use crate::decide::asset::{Behaviour, Root, Value};
use crate::decide::tree::{self, AgentMem, Effects, NodeMem, Senses};
use crate::nav::Plane;
use crate::nav::system::Transform;
use crate::sense::{
    Hearing, NEVER, Noise, Parent, Perceivable, Perception, Seen, SightRay, SquadBlackboard,
    ThreatEntry, ThreatTable, lineage, world_position,
};
use block::AiBlock;
use og_core::IdMap;
use og_core::glam::{Vec2, Vec3};
use og_core::reflect::{FieldType, Str256};
use og_core::{Reflect, Result};
use og_ecs::{Entity, QueryDesc, SchemaId, StateBlock, SystemContext, SystemDesc, World};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The system's and the state block's name.
pub const SYSTEM_NAME: &str = "og.ai";

/// Where a think's game commands go as they are made: (command, args).
pub type CommandSink = Arc<dyn Fn(&str, Vec<String>) + Send + Sync>;

/// How og.ai joins a world.
#[derive(Clone)]
pub struct AiDesc {
    pub plane: Plane,
    pub ray: Option<SightRay>,
    /// Commands go here (the host's command channel) instead of the queue
    /// [`AiSystem::take_commands`] answers.
    pub sink: Option<CommandSink>,
    /// The behaviours to run (a hot reload keeps the engine's); a fresh
    /// registry when `None`.
    pub behaviours: Option<Arc<Mutex<Behaviours>>>,
    /// The world's sounds, heard the tick they start; without it agents
    /// hear only the game's noises ([`AiSystem::noise`]).
    pub hearing: Option<Hearing>,
}

/// A record's fields as packed bytes: name → (type, offset).
#[derive(Clone, Debug)]
struct RecordFields {
    id: SchemaId,
    component: bool,
    fields: BTreeMap<String, (FieldType, usize)>,
}

#[derive(Debug, Default)]
struct State {
    mems: IdMap<u64, AgentMem>,
    /// The way each agent last moved (perception's forward).
    forward: IdMap<u64, Vec3>,
    /// The tick each agent last saw and heard.
    seen_tick: IdMap<u64, u64>,
    heard_tick: IdMap<u64, u64>,
    noises: Vec<Noise>,
    /// How far og.WorldOrigin has moved the world's zero (R12): what the
    /// behaviours' authored points are offset by.
    origin: Vec3,
    /// Shared per-squad key-value blackboards.
    squads: SquadBlackboard,
    /// Per-agent multi-target threat tables.
    threats: IdMap<u64, ThreatTable>,
    commands: Vec<(String, Vec<String>)>,
    warnings: Vec<String>,
    warned: std::collections::BTreeSet<String>,
}

use og_core::hash::splitmix64;
use og_core::lock;

/// The behaviours an engine loaded, by handle.
#[derive(Debug, Default)]
pub struct Behaviours {
    pub entries: IdMap<u64, Arc<Behaviour>>,
    /// Per handle given, what it names ([`Behaviours::name`]).
    names: IdMap<u64, String>,
    next: u64,
}

impl Behaviours {
    pub fn insert(&mut self, b: Behaviour) -> u64 {
        self.next += 1;
        let h = self.next | (1u64 << 32);
        self.names
            .insert(h, format!("{} #{:016x}", b.name, b.asset_hash()));
        self.entries.insert(h, Arc::new(b));
        h
    }

    /// Frees behaviour `h`; its handle is never given again. Its name
    /// stays, so a snapshot taken while it lived still reads by it.
    pub fn remove(&mut self, h: u64) -> Option<Arc<Behaviour>> {
        self.entries.remove(&h)
    }

    /// What handle `h` names, independent of the order behaviours were
    /// loaded in: the behaviour's name and a binary hash of its contents
    /// (`patrol #1f…`); `None` for a handle this engine never gave.
    pub fn name(&self, h: u64) -> Option<String> {
        self.names.get(&h).cloned()
    }
    pub fn get(&self, h: u64) -> Option<Arc<Behaviour>> {
        self.entries.get(&h).cloned()
    }
}

/// og.ai on one world.
#[derive(Clone)]
pub struct AiSystem {
    pub behaviours: Arc<Mutex<Behaviours>>,
    state: Arc<Mutex<State>>,
}

impl AiSystem {
    /// Queues a noise heard by agents next tick.
    pub fn noise(&self, n: Noise) {
        lock(&self.state).noises.push(n);
    }

    /// Starts an agent's behaviour afresh at its next think, as a new
    /// behaviour would: a machine in its initial state (its `entry` run
    /// again), a tree at its root, every timer and cooldown reset, the
    /// blackboard back to the declared keys, the start point (wander's
    /// centre) where it then stands and what it saw and heard forgotten.
    /// Actions without a speed keep the speed it started with. False for an
    /// entity that has not thought yet (its first think starts afresh anyway).
    /// Ends an agent's running game actions (or only those named `action`)
    /// with `success`: each answers at the agent's next think. False when
    /// none is running.
    pub fn finish(&self, e: Entity, success: bool, action: Option<&str>) -> bool {
        let mut st = lock(&self.state);
        let Some(m) = st.mems.get_mut(&e.to_bits()) else {
            return false;
        };
        let Some(b) = lock(&self.behaviours).get(m.behaviour) else {
            return false;
        };
        let mut any = false;
        for (node, name) in tree::running_actions(&b, m) {
            if action.is_none_or(|a| a == name) {
                m.results.insert(node, success);
                any = true;
            }
        }
        any
    }

    pub fn restart(&self, e: Entity) -> bool {
        let mut st = lock(&self.state);
        let key = e.to_bits();
        st.seen_tick.remove(&key);
        st.heard_tick.remove(&key);
        match st.mems.get_mut(&key) {
            Some(m) => {
                m.started = false;
                true
            }
            None => false,
        }
    }

    /// The commands the last ticks queued, in order: run them before the next tick.
    pub fn take_commands(&self) -> Vec<(String, Vec<String>)> {
        std::mem::take(&mut lock(&self.state).commands)
    }

    /// Warnings since the last call (each once per engine), naming the fix.
    pub fn take_warnings(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.state).warnings)
    }

    pub fn has_warnings(&self) -> bool {
        !lock(&self.state).warnings.is_empty()
    }

    /// A blackboard value of an agent (declared, set or built in as of its last think).
    pub fn get(&self, e: Entity, key: &str) -> Option<Value> {
        lock(&self.state)
            .mems
            .get(&e.to_bits())
            .and_then(|m| m.keys.get(key).cloned())
    }

    /// Sets a blackboard value; false for an agent that has not thought yet.
    pub fn set(&self, e: Entity, key: &str, value: Value) -> bool {
        match lock(&self.state).mems.get_mut(&e.to_bits()) {
            Some(m) => {
                m.keys.insert(key.to_string(), value);
                true
            }
            None => false,
        }
    }

    /// Sets a blackboard value, creating an unstarted [`AgentMem`] if the agent
    /// has not thought yet (spawn-tick `og.ai.set()` support).
    pub fn set_upsert(&self, e: Entity, key: &str, value: Value) {
        let mut st = lock(&self.state);
        st.mems
            .entry(e.to_bits())
            .or_default()
            .keys
            .insert(key.to_string(), value);
    }

    /// Writes a key to a shared squad blackboard.
    pub fn squad_set(&self, squad_id: u32, key: &str, value: Value) {
        lock(&self.state).squads.set(squad_id, key, value);
    }

    /// Reads a key from a shared squad blackboard.
    pub fn squad_get(&self, squad_id: u32, key: &str) -> Option<Value> {
        lock(&self.state).squads.get(squad_id, key)
    }

    /// Clears a squad's blackboard entries.
    pub fn squad_clear(&self, squad_id: u32) {
        lock(&self.state).squads.clear_squad(squad_id);
    }

    /// Adds threat for `target` on `agent`'s multi-target [`ThreatTable`].
    pub fn threat_add(&self, agent: Entity, target: Entity, amount: f32, tick: u64) {
        lock(&self.state)
            .threats
            .entry(agent.to_bits())
            .or_default()
            .add_threat(target.to_bits(), amount, tick);
    }

    /// Decays all threats on `agent`'s [`ThreatTable`].
    pub fn threat_decay(&self, agent: Entity, dt: f32, rate: f32) {
        let mut st = lock(&self.state);
        if let Some(table) = st.threats.get_mut(&agent.to_bits()) {
            table.decay(dt, rate);
            if table.is_empty() {
                st.threats.remove(&agent.to_bits());
            }
        }
    }

    /// Returns the highest-threat entry for `agent`, if any.
    pub fn threat_top(&self, agent: Entity) -> Option<ThreatEntry> {
        lock(&self.state)
            .threats
            .get(&agent.to_bits())
            .and_then(ThreatTable::top)
    }

    /// Clears all threats on `agent`.
    pub fn threat_clear(&self, agent: Entity) {
        lock(&self.state).threats.remove(&agent.to_bits());
    }

    /// What an agent is doing, for the probe's dumps: its behaviour, state,
    /// the path to its running node, status and blackboard.
    pub fn describe(&self, e: Entity) -> Option<Description> {
        let st = lock(&self.state);
        let mem = st.mems.get(&e.to_bits())?;
        let _ = mem;
        Some(Description { mem: mem.clone() })
    }

    /// The memory of an agent, with its behaviour for names.
    pub fn memory(&self, e: Entity) -> Option<AgentMem> {
        lock(&self.state).mems.get(&e.to_bits()).cloned()
    }

    /// Seam 5 read-only diagnostic snapshot of one AI agent (`dump_ai`).
    pub fn agent_fact(
        &self,
        e: Entity,
        target: Option<[f32; 3]>,
        stuck_ticks: u32,
    ) -> Option<AiAgentFact> {
        let st = lock(&self.state);
        let mem = st.mems.get(&e.to_bits())?.clone();
        drop(st);
        let b = lock(&self.behaviours).get(mem.behaviour);
        let desc = Description { mem: mem.clone() };
        let (behaviour, state, active_node_path) = match b.as_deref() {
            Some(b) => (b.name.clone(), desc.state_name(b), desc.path(b)),
            None => (String::new(), String::new(), String::new()),
        };
        let blackboard_top: Vec<(String, serde_json::Value)> = mem
            .keys
            .iter()
            .take(16)
            .map(|(k, v)| {
                let jv = match v {
                    Value::Num(n) => serde_json::json!(n),
                    Value::Bool(b) => serde_json::json!(b),
                    Value::Vec(p) => serde_json::json!([p.x, p.y, p.z]),
                    Value::Entity(id) => serde_json::json!(id),
                    Value::Text(s) => serde_json::json!(s),
                };
                (k.clone(), jv)
            })
            .collect();
        Some(AiAgentFact {
            entity: e.to_bits(),
            behaviour,
            state,
            active_node_path,
            status: mem.status,
            target,
            blackboard_top,
            stuck_ticks,
        })
    }
}

/// Seam 5 read-only diagnostic snapshot of one AI agent (`dump_ai`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAgentFact {
    pub entity: u64,
    pub behaviour: String,
    pub state: String,
    pub active_node_path: String,
    pub status: u32,
    pub target: Option<[f32; 3]>,
    pub blackboard_top: Vec<(String, serde_json::Value)>,
    pub stuck_ticks: u32,
}

/// An agent's memory, as [`AiSystem::describe`] answers it.
#[derive(Clone, Debug)]
pub struct Description {
    pub mem: AgentMem,
}

impl Description {
    /// The state's name (a machine) or "" (a tree).
    pub fn state_name(&self, b: &Behaviour) -> String {
        match &b.root {
            Root::Machine { states, .. } => states
                .get(self.mem.state as usize)
                .map_or(String::new(), |s| s.name.clone()),
            Root::Tree(_) => String::new(),
        }
    }
    /// `ReactiveFallback > ReactiveSequence chase > chase`.
    pub fn path(&self, b: &Behaviour) -> String {
        self.mem
            .path
            .iter()
            .map(|&n| b.node_name(n as usize))
            .collect::<Vec<_>>()
            .join(" > ")
    }
}

/// Registers the records, adds `og.ai` (call it before the game's
/// systems) and its state block. `records` are every component and
/// resource name the world has, which checks may read.
pub fn install(world: &mut World, records: &[String], desc: AiDesc) -> Result<AiSystem> {
    world.register::<Transform>()?;
    world.register::<crate::nav::NavAgent>()?;
    world.register::<crate::nav::system::Velocity>()?;
    world.register::<AiAgent>()?;
    world.register::<Perception>()?;
    world.register::<Perceivable>()?;
    world.register::<Parent>()?;
    world.register::<AiChanged>()?;
    let mut table: BTreeMap<String, RecordFields> = BTreeMap::new();
    let mut reads: Vec<String> = Vec::new();
    for name in records {
        let Ok(id) = world.id_by_name(name) else {
            continue;
        };
        let Ok(schema) = world.schema(id) else {
            continue;
        };
        let component = !world.has_resource_id(id);
        let mut offset = 0;
        let mut fields = BTreeMap::new();
        for f in &schema.fields {
            fields.insert(f.name.clone(), (f.ty, offset));
            offset += f.ty.size();
        }
        table.insert(
            name.clone(),
            RecordFields {
                id,
                component,
                fields,
            },
        );
        reads.push(name.clone());
    }
    let sys = AiSystem {
        behaviours: desc.behaviours.clone().unwrap_or_default(),
        state: Arc::new(Mutex::new(State::default())),
    };
    let run_sys = sys.clone();
    let mut sd = SystemDesc::new(SYSTEM_NAME)
        .write::<AiAgent>()
        .write::<Perception>()
        .read::<Perceivable>()
        .read::<Parent>()
        .read::<Transform>()
        .write::<crate::nav::NavAgent>()
        .read::<crate::nav::system::Velocity>()
        .write::<AiChanged>()
        .query(QueryDesc::new().write::<AiAgent>().read::<Transform>())
        .query(QueryDesc::new().read::<Perceivable>().read::<Transform>());
    let heard = desc.hearing.iter().flat_map(|h| h.reads.iter().cloned());
    for r in heard.chain(reads) {
        if !sd.reads.contains(&r) && !sd.writes.contains(&r) {
            sd.reads.push(r);
        }
    }
    let table = Arc::new(table);
    world.add_system(sd, move |ctx| run(ctx, &run_sys, &desc, &table))?;
    world.add_state_block(SYSTEM_NAME, Box::new(AiBlock(sys.clone())))?;
    Ok(sys)
}

fn read_field(
    ctx: &SystemContext<'_>,
    table: &BTreeMap<String, RecordFields>,
    e: Entity,
    operand: &str,
) -> Option<Value> {
    let (rec, rest) = operand.split_once('.')?;
    let r = table.get(rec)?;
    let (field, lane) = match rest.rsplit_once('.') {
        Some((f, l)) if matches!(l, "x" | "y" | "z" | "w") => (f, Some(l)),
        _ => (rest, None),
    };
    let &(ty, offset) = r.fields.get(field)?;
    let bytes = if r.component {
        ctx.get_bytes(e, r.id).ok()?
    } else {
        ctx.resource_bytes(r.id).ok()?
    };
    if offset + ty.size() > bytes.len() {
        return None;
    }
    let f32_at = |o: usize| f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let lane_i = match lane {
        Some("x") | None => 0,
        Some("y") => 1,
        Some("z") => 2,
        _ => 3,
    };
    Some(match ty {
        FieldType::F32 => Value::Num(f32_at(offset) as f64),
        FieldType::F64 => Value::Num(f64::from_le_bytes(
            bytes[offset..offset + 8].try_into().unwrap(),
        )),
        FieldType::I32 => {
            Value::Num(i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as f64)
        }
        FieldType::U32 | FieldType::Enum => {
            Value::Num(u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as f64)
        }
        FieldType::I64 => {
            Value::Num(i64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap()) as f64)
        }
        FieldType::U64 => Value::Entity(u64::from_le_bytes(
            bytes[offset..offset + 8].try_into().unwrap(),
        )),
        FieldType::Bool => Value::Bool(bytes[offset] != 0),
        FieldType::Vec2 | FieldType::Vec3 | FieldType::Vec4 | FieldType::Quat => {
            if lane.is_some() {
                Value::Num(f32_at(offset + lane_i * 4) as f64)
            } else {
                let n = ty.lanes().min(3);
                let mut v = [0.0f32; 3];
                for (k, x) in v.iter_mut().enumerate().take(n) {
                    *x = f32_at(offset + k * 4);
                }
                Value::Vec(Vec3::from_array(v))
            }
        }
        _ => return None,
    })
}

fn run(
    ctx: &mut SystemContext<'_>,
    sys: &AiSystem,
    desc: &AiDesc,
    table: &BTreeMap<String, RecordFields>,
) -> Result<()> {
    let plane = desc.plane;
    let time = ctx.time();
    let tick = time.tick;
    // og.AiActionStarted and og.AiActionStopped are sent only once a
    // behaviour with a game action registered them.
    let actions = ctx.id_by_name(AiActionStarted::NAME).is_ok()
        && ctx.id_by_name(AiActionStopped::NAME).is_ok();
    let rate = time.rate as f32;
    let mut agents: Vec<Entity> = Vec::new();
    for a in ctx.query(0)? {
        agents.extend_from_slice(a.entities());
    }
    let mut targets: Vec<Seen> = Vec::new();
    for a in ctx.query(1)? {
        for &e in a.entities() {
            let p = ctx.get::<Perceivable>(e)?;
            let wpos = world_position(ctx, e);
            targets.push(Seen {
                e,
                pos: wpos + Vec3::Y * p.eye_height,
                team: p.team,
            });
        }
    }
    let mut perceptions: Vec<Option<Perception>> = Vec::with_capacity(agents.len());
    let mut max_sight = 0.0f32;
    for &e in &agents {
        let p = ctx.try_get::<Perception>(e)?;
        if let Some(p) = p
            && p.sight.is_finite()
        {
            max_sight = max_sight.max(p.sight);
        }
        perceptions.push(p);
    }
    let cell_size = max_sight.clamp(8.0, 64.0);
    let mut target_grid: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (ti, t) in targets.iter().enumerate() {
        let p2 = plane.to_plane(t.pos);
        let cell = (
            (p2.x / cell_size).floor() as i32,
            (p2.y / cell_size).floor() as i32,
        );
        target_grid.entry(cell).or_default().push(ti);
    }
    let mut st = lock(&sys.state);
    // Sounds: spatial sources that started (delivered this tick), and game
    // noises; each with the entities that do not hear it (its source and
    // the source's parents).
    let mut noises = std::mem::take(&mut st.noises);
    if let Some(hearing) = &desc.hearing {
        for (e, loudness) in (hearing.sounds)(ctx)? {
            if !ctx.is_alive(e) || ctx.get::<Transform>(e).is_err() {
                continue;
            }
            noises.push(Noise {
                position: world_position(ctx, e),
                loudness: loudness.clamp(0.0, 4.0),
                source: e.to_bits(),
                tag: 0,
            });
        }
    }
    let makers: Vec<Vec<u64>> = noises.iter().map(|n| lineage(ctx, n.source)).collect();
    if agents.is_empty() {
        st.mems.clear();
        st.forward.clear();
        st.seen_tick.clear();
        st.heard_tick.clear();
        st.threats.clear();
        st.squads.clear();
        return Ok(());
    }
    let alive: std::collections::BTreeSet<u64> =
        og_core::sort::set(agents.iter().map(|e| e.to_bits()));
    st.mems.retain(|k, _| alive.contains(k));
    st.forward.retain(|k, _| alive.contains(k));
    st.seen_tick.retain(|k, _| alive.contains(k));
    st.heard_tick.retain(|k, _| alive.contains(k));
    st.threats.retain(|k, _| alive.contains(k));
    for squad in st.squads.squads.values_mut() {
        squad.retain(|_, v| match *v {
            Value::Entity(id) => {
                let e = Entity::from_bits(id);
                e.generation() == 0 || ctx.is_alive(e)
            }
            _ => true,
        });
    }
    st.squads.squads.retain(|_, squad| !squad.is_empty());
    for table in st.threats.values_mut() {
        table.retain_targets(|te| {
            let e = Entity::from_bits(te);
            e.generation() == 0 || ctx.is_alive(e)
        });
    }
    let behaviours = lock(&sys.behaviours);
    for (ai_idx, &e) in agents.iter().enumerate() {
        let key = e.to_bits();
        let xf = ctx.get::<Transform>(e)?;
        let pos = world_position(ctx, e);
        let nav = ctx.try_get::<crate::nav::NavAgent>(e)?;
        // 1. Perception (spatial hash grid over world-space perceivables).
        let mut perception = perceptions[ai_idx];
        if let Some(mut p) = perception {
            let orig_p = p;
            let eye = pos + Vec3::Y * p.eye_height;
            let moving = nav
                .map(|a| plane.to_plane(a.velocity))
                .filter(|v| v.length_squared() > 0.0025);
            let fwd2 = if p.forward != Vec3::ZERO {
                plane.to_plane(p.forward)
            } else if let Some(v) = moving {
                st.forward.insert(key, plane.to_world(v, 0.0));
                v
            } else {
                // The way it last moved; before it ever has, the way it faces
                // (og.nav's faceMovement convention: +Z in 3D, +X in 2D).
                st.forward.get(&key).map_or_else(
                    || {
                        let axis = match plane {
                            Plane::Xz => og_core::facing::FORWARD,
                            Plane::Xy => og_core::facing::FORWARD_2D,
                        };
                        plane.to_plane(xf.quaternion.normalize() * axis)
                    },
                    |f| plane.to_plane(*f),
                )
            };
            let fwd_dir = fwd2.normalize_or_zero();
            let cos_half = og_core::math::cos((p.fov.clamp(0.0, 360.0) * 0.5).to_radians());
            let vfov = if p.vertical_fov > 0.0 {
                p.vertical_fov
            } else {
                p.fov
            };
            let sin_v_half = og_core::math::sin((vfov.clamp(0.0, 360.0) * 0.5).to_radians());
            let mut best: Option<(f32, Entity, Vec3)> = None;
            if p.sight.is_finite() && p.sight > 0.0 && !target_grid.is_empty() {
                let eye2 = plane.to_plane(eye);
                let cx = (eye2.x / cell_size).floor() as i32;
                let cy = (eye2.y / cell_size).floor() as i32;
                let reach = ((p.sight / cell_size).ceil() as i32).clamp(0, 512);
                for gy in (cy - reach)..=(cy + reach) {
                    for gx in (cx - reach)..=(cx + reach) {
                        let Some(bucket) = target_grid.get(&(gx, gy)) else {
                            continue;
                        };
                        for &ti in bucket {
                            let t = &targets[ti];
                            if t.e == e || t.team == p.team {
                                continue;
                            }
                            let d = t.pos - eye;
                            let dist = d.length();
                            if dist > p.sight {
                                continue;
                            }
                            if p.fov < 360.0 && fwd_dir != Vec2::ZERO && dist > 1e-4 {
                                let dir = plane.to_plane(d).normalize_or_zero();
                                if dir.dot(fwd_dir) < cos_half {
                                    continue;
                                }
                            }
                            if plane == Plane::Xz
                                && vfov < 180.0
                                && dist > 1e-4
                                && (d.y / dist).abs() > sin_v_half
                            {
                                continue;
                            }
                            // The ray last: only a nearer one than the best
                            // is worth asking whether a wall hides it.
                            let nearer = best.is_none_or(|(bd, be, _)| {
                                dist < bd || (dist == bd && t.e.to_bits() < be.to_bits())
                            });
                            if !nearer {
                                continue;
                            }
                            if p.occlude
                                && dist > 1e-4
                                && let Some(ray) = &desc.ray
                                && let Some((hd, of)) = ray(eye, d / dist, dist, p.occluder_mask, e)
                                && !of.contains(&t.e)
                                && hd < dist - 0.05
                            {
                                continue;
                            }
                            best = Some((dist, t.e, t.pos));
                        }
                    }
                }
            }
            let dt_step = 1.0 / rate.max(1.0);
            match best {
                Some((_, te, tp)) => {
                    if p.awareness_rate > 0.0 {
                        p.awareness = (p.awareness + p.awareness_rate * dt_step).min(1.0);
                    } else {
                        p.awareness = 1.0;
                    }
                    if p.awareness >= 1.0 {
                        p.sees = true;
                        p.target = te.to_bits();
                        p.last_seen = tp;
                        st.seen_tick.insert(key, tick);
                        st.threats
                            .entry(key)
                            .or_default()
                            .add_threat(te.to_bits(), dt_step, tick);
                        st.squads
                            .set(p.team, "lastTarget", Value::Entity(te.to_bits()));
                        st.squads.set(p.team, "lastTargetPosition", Value::Vec(tp));
                    } else {
                        p.sees = false;
                        p.last_seen = tp;
                    }
                }
                None => {
                    p.sees = false;
                    if p.awareness_rate > 0.0 {
                        p.awareness = (p.awareness - p.awareness_rate * 0.5 * dt_step).max(0.0);
                    } else {
                        p.awareness = 0.0;
                    }
                    let since = st
                        .seen_tick
                        .get(&key)
                        .map_or(NEVER, |t| (tick - t) as f32 / rate);
                    if since > p.memory {
                        p.target = 0;
                    }
                    if let Some(table) = st.threats.get_mut(&key) {
                        table.decay(dt_step, 0.25);
                    }
                }
            }
            p.since_seen = if p.sees {
                0.0
            } else {
                st.seen_tick
                    .get(&key)
                    .map_or(NEVER, |t| (tick - t) as f32 / rate)
            };
            p.heard = false;
            let mut loudest: Option<(f32, f32, Vec3, u64)> = None;
            let wall_atten = p.wall_attenuation.clamp(0.0, 1.0);
            for (nz, makers) in noises.iter().zip(&makers) {
                if makers.contains(&key) || !nz.loudness.is_finite() || nz.loudness <= 0.0 {
                    continue;
                }
                let delta = nz.position - eye;
                let d = nz.position.distance(pos);
                // Heard at `loudness`, and over the loudest so far: by perceived
                // loudness (`loudness / max(d, 0.1)`), ties to the nearer.
                let perceived = |loudness: f32| {
                    let perceived = loudness / d.max(0.1);
                    (loudness > 0.0
                        && d <= p.hearing * loudness
                        && loudest.is_none_or(|(lp, ld, _, _)| {
                            perceived > lp || (perceived == lp && d < ld)
                        }))
                    .then_some(perceived)
                };
                // A wall only muffles: what is not heard without one needs no ray.
                if perceived(nz.loudness).is_none() {
                    continue;
                }
                let mut effective_loudness = nz.loudness;
                if p.occlude
                    && wall_atten < 1.0
                    && d > 0.1
                    && let Some(ray) = &desc.ray
                    && let Some((hd, of)) =
                        ray(eye, delta.normalize_or_zero(), d, p.occluder_mask, e)
                    && !of.contains(&Entity::from_bits(nz.source))
                    && hd < d - 0.05
                {
                    effective_loudness *= wall_atten;
                }
                if let Some(perceived) = perceived(effective_loudness) {
                    loudest = Some((perceived, d, nz.position, nz.source));
                }
            }
            if let Some((_, _, at, src)) = loudest {
                p.heard = true;
                p.heard_at = at;
                st.heard_tick.insert(key, tick);
                if src != 0 {
                    st.threats
                        .entry(key)
                        .or_default()
                        .add_threat(src, 0.5 * dt_step, tick);
                }
                st.squads.set(p.team, "lastHeardAt", Value::Vec(at));
            }
            p.since_heard = if p.heard {
                0.0
            } else {
                st.heard_tick
                    .get(&key)
                    .map_or(NEVER, |t| (tick - t) as f32 / rate)
            };
            if p != orig_p {
                ctx.set(e, p)?;
            }
            perception = Some(p);
        }
        // 2. Thinking.
        let mut agent = ctx.get::<AiAgent>(e)?;
        if !agent.active || agent.behaviour == 0 {
            continue;
        }
        let Some(b) = behaviours.get(agent.behaviour) else {
            let w = format!(
                "og.AiAgent.behaviour {} is not a loaded behaviour: load one with og.ai.load",
                agent.behaviour
            );
            if st.warned.insert(w.clone()) {
                st.warnings.push(w);
            }
            continue;
        };
        let every = agent.think_every_ticks.max(1) as u64;
        if (tick % every) != (splitmix64(key) % every) {
            continue;
        }
        let mut mem = st.mems.remove(&key).unwrap_or_default();
        let origin = st.origin;
        let mut interrupted: Vec<(u32, String)> = Vec::new();
        if !mem.started || mem.behaviour != agent.behaviour || mem.nodes.len() != b.nodes.len() {
            // A first think, another behaviour or a restart: start afresh, at
            // the speed it started with unless this is its first think.
            let pre_keys = if !mem.started && mem.behaviour == 0 {
                std::mem::take(&mut mem.keys)
            } else {
                BTreeMap::new()
            };
            let speed = if mem.behaviour != 0 {
                mem.base_speed
            } else {
                nav.map_or(3.5, |a| a.speed)
            };
            // Game actions the old memory was running stop, interrupted.
            if let Some(old) = behaviours.get(mem.behaviour) {
                for (node, name) in tree::running_actions(&old, &mem) {
                    interrupted.push((node, name));
                }
            }
            mem = AgentMem {
                behaviour: agent.behaviour,
                keys: pre_keys,
                ..AgentMem::default()
            };
            tree::start(&b, &mut mem, pos, speed, tick);
        }
        let locate = |h: u64| -> Option<Vec3> {
            let t = Entity::from_bits(h);
            if !ctx.is_alive(t) || ctx.get::<Transform>(t).is_err() {
                return None;
            }
            Some(world_position(ctx, t))
        };
        let top_threat = st.threats.get(&key).and_then(ThreatTable::top);
        let squad_id = perception.map_or(0, |p| p.team);
        let squads = &st.squads;
        let elapsed = (tick - mem.state_since) as f64 / rate as f64;
        let resolve = |k: &str, mem: &AgentMem| -> Option<Value> {
            let p = perception;
            let lazy_target_pos = || {
                p.and_then(|p| {
                    if p.target != 0 {
                        locate(p.target).filter(|_| p.sees).or(Some(p.last_seen))
                    } else {
                        None
                    }
                })
            };
            match k {
                "self" => Some(Value::Entity(key)),
                "position" => Some(Value::Vec(pos)),
                "sees" => Some(Value::Bool(p.is_some_and(|p| p.sees))),
                "heard" => Some(Value::Bool(p.is_some_and(|p| p.heard))),
                "target" => Some(match p {
                    Some(p) if p.target != 0 => Value::Entity(p.target),
                    _ => Value::Entity(0),
                }),
                "topThreat" => Some(Value::Entity(top_threat.map_or(0, |t| t.entity))),
                "topThreatScore" => Some(Value::Num(top_threat.map_or(0.0, |t| t.threat as f64))),
                "awareness" => Some(Value::Num(p.map_or(0.0, |p| p.awareness as f64))),
                "targetPosition" => Some(Value::Vec(lazy_target_pos().unwrap_or(pos))),
                "targetDistance" => Some(Value::Num(
                    lazy_target_pos().map_or(NEVER as f64, |t| t.distance(pos) as f64),
                )),
                "lastSeen" => Some(Value::Vec(p.map_or(pos, |p| p.last_seen))),
                "sinceSeen" => Some(Value::Num(p.map_or(NEVER, |p| p.since_seen) as f64)),
                "heardAt" => Some(Value::Vec(p.map_or(pos, |p| p.heard_at))),
                "sinceHeard" => Some(Value::Num(p.map_or(NEVER, |p| p.since_heard) as f64)),
                "elapsed" => Some(Value::Num(elapsed)),
                _ => {
                    if let Some(sk) = k.strip_prefix("squad.")
                        && let Some(v) = squads.get(squad_id, sk)
                    {
                        return Some(v);
                    }
                    mem.keys
                        .get(k)
                        .cloned()
                        .or_else(|| read_field(ctx, table, e, k))
                }
            }
        };
        let senses = Senses {
            plane,
            tick,
            rate,
            entity: key,
            position: pos,
            nav_status: nav.map_or(0, |a| a.status),
            nav_target: nav.map_or(Vec3::ZERO, |a| a.target),
            stop_distance: nav.map_or(0.1, |a| a.stop_distance),
            origin,
            resolve: &resolve,
            locate: &locate,
        };
        let mut fx = Effects::default();
        let before = (mem.state, mem.leaf);
        let status = tree::think(&b, &mut mem, &senses, &mut fx);
        // Built-in keys as of this think, for game code and dumps.
        for k in crate::asset::BUILTIN_KEYS {
            if let Some(v) = resolve(k, &mem) {
                if let Some(slot) = mem.keys.get_mut(*k) {
                    *slot = v;
                } else {
                    mem.keys.insert((*k).to_string(), v);
                }
            }
        }
        // 3. Acting.
        if let Some(mut a) = nav {
            match fx.motion.target {
                Some(t) => {
                    a.target = t;
                    a.seeking = true;
                    a.standoff = fx.motion.standoff;
                    if let Some(s) = fx.motion.speed {
                        a.speed = s;
                    }
                }
                None => a.seeking = false,
            }
            ctx.set(e, a)?;
        }
        agent.status = status.code();
        agent.state = mem.state;
        agent.node = mem.leaf;
        if (mem.state, mem.leaf) != before {
            agent.changes += 1;
            ctx.send(AiChanged {
                entity: key,
                state: mem.state,
                node: mem.leaf,
                status: agent.status,
            })?;
        }
        ctx.set(e, agent)?;
        // Game actions: what stopped (a restart's first), then what started.
        if actions {
            // The parse bounds a name under 64 bytes and the arguments
            // under 256, so nothing is cut.
            let text = |t: &str| Str256::new(t).unwrap_or_default();
            let stops = interrupted
                .into_iter()
                .map(|(n, name)| (n, name, tree::AI_INTERRUPTED))
                .chain(std::mem::take(&mut fx.stopped));
            for (node, name, result) in stops {
                ctx.send(AiActionStopped {
                    entity: key,
                    node,
                    name: text(&name),
                    result,
                })?;
            }
            for (node, name, args) in std::mem::take(&mut fx.started) {
                ctx.send(AiActionStarted {
                    entity: key,
                    node,
                    name: text(&name),
                    args: text(&args.join(" ")),
                })?;
            }
        }
        match &desc.sink {
            Some(sink) => {
                for (c, a) in fx.commands {
                    sink(&c, a);
                }
            }
            None => st.commands.extend(fx.commands),
        }
        for w in fx.warnings {
            if st.warned.insert(w.clone()) {
                st.warnings.push(w);
            }
        }
        st.mems.insert(key, mem);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decide::asset::{Action, Check, Kind, Node, Op};

    #[test]
    fn spawn_tick_set_upsert_survives_first_think() {
        let mut world = World::new(&og_ecs::WorldDesc::default()).unwrap();
        let sys = install(
            &mut world,
            &[],
            AiDesc {
                plane: Plane::Xz,
                ray: None,
                sink: None,
                behaviours: None,
                hearing: None,
            },
        )
        .unwrap();
        let b = Behaviour {
            name: "guard".into(),
            keys: vec![("alert".into(), Value::Num(0.0))],
            routes: Vec::new(),
            nodes: vec![
                Node {
                    kind: Kind::Check(Check {
                        operand: "alert".into(),
                        op: Op::AtLeast,
                        value: Value::Num(5.0),
                        against: None,
                    }),
                    name: "check_alert".into(),
                    children: Vec::new(),
                },
                Node {
                    kind: Kind::Action(Action::Stop),
                    name: "stop".into(),
                    children: Vec::new(),
                },
                Node {
                    kind: Kind::Sequence,
                    name: "root".into(),
                    children: vec![0, 1],
                },
            ],
            root: Root::Tree(2),
            subtrees: Vec::new(),
        };
        let bh = lock(&sys.behaviours).insert(b);
        let e = world
            .spawn((
                Transform::default(),
                AiAgent {
                    behaviour: bh,
                    ..AiAgent::default()
                },
            ))
            .unwrap();
        // Spawn-tick upsert BEFORE any tick runs!
        sys.set_upsert(e, "alert", Value::Num(10.0));
        sys.squad_set(1, "rally", Value::Vec(Vec3::new(3.0, 0.0, 4.0)));
        sys.threat_add(e, Entity::from_bits(99), 50.0, 0);

        world.step().unwrap();

        assert_eq!(sys.get(e, "alert"), Some(Value::Num(10.0)));
        assert_eq!(world.get::<AiAgent>(e).unwrap().status, crate::AI_SUCCESS);
        assert_eq!(
            sys.squad_get(1, "rally"),
            Some(Value::Vec(Vec3::new(3.0, 0.0, 4.0)))
        );
        assert_eq!(sys.threat_top(e).map(|t| t.entity), Some(99));
    }
}
