//! The IDL's `ai` module over og-ai: behaviours (cooked or structured),
//! blackboard access, noises and descriptions. The behaviour registry is
//! the engine's (`agents::Modules::behaviours`); og.ai's system and memories are
//! the world's.

use crate::engine::engine;
use crate::host::wire::{self, AiDescription, BehaviourInfo, ToJson, WireValue};
use og_ai::{AiSystem, Behaviour, Root, Value as AiValue};
use og_core::glam::Vec3;
use og_core::lock;
use og_ecs::{Entity, World};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn handle(h: f64) -> u64 {
    if h.is_finite() && h >= 0.0 {
        h as u64
    } else {
        0
    }
}

fn system(engine: u32) -> Option<AiSystem> {
    crate::bind::agents::with(engine, |m| m.ai.clone()).flatten()
}

fn info(h: u64, b: &Behaviour) -> BehaviourInfo {
    let (kind, states) = match &b.root {
        Root::Tree(_) => ("tree", Vec::new()),
        Root::Machine { states, .. } => {
            ("machine", states.iter().map(|s| s.name.clone()).collect())
        }
    };
    BehaviourInfo {
        behaviour: h,
        name: b.name.clone(),
        kind: kind.into(),
        states,
        nodes: b.nodes.iter().map(|n| n.name.clone()).collect(),
        keys: b.keys.iter().map(|k| k.0.clone()).collect(),
        subtrees: b.subtrees.clone(),
    }
}

fn insert(world: u32, b: Behaviour, borrowed: Option<&mut World>) -> Result<BehaviourInfo, String> {
    join_actions(world, &b, borrowed)?;
    let reg = registry(world)?;
    let mut r = lock(&reg);
    let h = r.insert(b);
    let b = r.get(h).expect("just inserted");
    Ok(info(h, &b))
}

fn registry(world: u32) -> Result<Arc<Mutex<og_ai::Behaviours>>, String> {
    crate::bind::agents::with(world, |m| m.behaviours.clone())
        .ok_or_else(|| format!("no engine {world}"))
}

/// A behaviour with a game action: og.AiActionStarted and
/// og.AiActionStopped join the world (lazy records).
fn join_actions(world: u32, b: &Behaviour, mut borrowed: Option<&mut World>) -> Result<(), String> {
    if og_ai::has_actions(b) {
        let eng = engine(world)?;
        for name in ["og.AiActionStarted", "og.AiActionStopped"] {
            match borrowed.as_deref_mut() {
                Some(world) => crate::engine::lazy::ensure(&eng, world, name)?,
                None => crate::engine::lazy::ensure(&eng, &mut *eng.world()?, name)?,
            }
        }
    }
    Ok(())
}

/// A cooked behaviour, with its subtree nodes already resolved.
fn cooked(world: u32, path: &str) -> Result<(Behaviour, Option<usize>), String> {
    let eng = engine(world)?;
    let id = og_bundle::runtime::asset_id(path).to_string();
    let assets = eng.assets.borrow();
    let owner = assets.source(&id, None).ok();
    let (bytes, bundle) = assets.blob(&id)?;
    let data = bundle
        .behaviour_data(&id, bytes.bytes())
        .map_err(|e| e.to_string())?;
    Ok((Behaviour::from_bytes(&data)?, owner))
}

pub fn og_ai_load(world: u32, path: String) -> Result<crate::host::wire::BehaviourInfo, String> {
    load(world, &path, None)
}

/// A scene relocation may already own the world's exclusive borrow.
pub(crate) fn load(
    world: u32,
    path: &str,
    borrowed: Option<&mut World>,
) -> Result<BehaviourInfo, String> {
    (|| {
        let id = og_bundle::runtime::asset_id(path).to_string();
        let (b, owner) = cooked(world, &id).map_err(|e| format!("{id}: {e}"))?;
        // Loading it again answers the same handle while its bundle is
        // open; a cook that changed it (a hot reload) answers a new one.
        let cached =
            crate::bind::agents::with(world, |m| m.behaviour_assets.get(&id).copied()).flatten();
        let was = cached.and_then(|h| Some((h, lock(&*registry(world).ok()?).get(h)?)));
        if let Some((h, was)) = was
            && was.asset_hash() == b.asset_hash()
        {
            join_actions(world, &was, borrowed)?;
            return Ok(info(h, &was));
        }
        let answer = insert(world, b, borrowed)?;
        crate::bind::agents::with(world, |m| {
            m.behaviour_assets.insert(id, answer.behaviour);
            if let Some(bundle) = owner {
                m.behaviour_bundles.insert(answer.behaviour, bundle);
            }
        });
        Ok(answer)
    })()
}

pub fn og_ai_create(
    world: u32,
    definition: &[u8],
) -> Result<crate::host::wire::BehaviourInfo, String> {
    engine(world)?;
    let val = wire::decode::<WireValue>(Some(definition), "definition")?;
    let input: og_ai::definition::Behaviour =
        serde_json::from_value(val.to_json()).map_err(|e| e.to_string())?;
    let behaviour =
        Behaviour::from_definition(input, &mut |id| Ok((id.clone(), cooked(world, &id)?.0)))?;
    insert(world, behaviour, None)
}

pub fn og_ai_finish(world: u32, entity: f64, success: bool, action: Option<String>) -> bool {
    system(world).is_some_and(|s| {
        s.finish(
            Entity::from_bits(handle(entity)),
            success,
            action.as_deref(),
        )
    })
}

fn to_wire(v: AiValue) -> WireValue {
    match v {
        AiValue::Num(n) => WireValue::Number(n),
        AiValue::Bool(b) => WireValue::Bool(b),
        AiValue::Vec(v) => WireValue::Object(
            [
                ("x".into(), WireValue::Number(v.x as f64)),
                ("y".into(), WireValue::Number(v.y as f64)),
                ("z".into(), WireValue::Number(v.z as f64)),
            ]
            .into(),
        ),
        AiValue::Entity(e) => {
            WireValue::Object([("entity".into(), WireValue::Number(e as f64))].into())
        }
        AiValue::Text(s) => WireValue::String(s),
    }
}

fn from_wire(v: &WireValue) -> Option<AiValue> {
    let number = |v: &WireValue| match v {
        WireValue::Number(n) => Some(*n),
        _ => None,
    };
    match v {
        WireValue::Number(n) => Some(AiValue::Num(*n)),
        WireValue::Bool(b) => Some(AiValue::Bool(*b)),
        WireValue::String(s) => Some(AiValue::Text(s.clone())),
        WireValue::Object(o) if o.contains_key("entity") => {
            Some(AiValue::Entity(number(&o["entity"])? as u64))
        }
        WireValue::Object(o) => Some(AiValue::Vec(Vec3::new(
            number(o.get("x")?)? as f32,
            o.get("y").and_then(number).unwrap_or(0.0) as f32,
            o.get("z").and_then(number).unwrap_or(0.0) as f32,
        ))),
        _ => None,
    }
}

pub fn og_ai_get(world: u32, entity: f64, key: String) -> Option<WireValue> {
    system(world)
        .and_then(|s| s.get(Entity::from_bits(handle(entity)), &key))
        .map(to_wire)
}

pub fn og_ai_set(world: u32, entity: f64, key: String, value: &[u8]) -> Result<(), String> {
    if og_ai::BUILTIN_KEYS.contains(&key.as_str()) {
        return Err(format!(
            "'{key}' is written by og.ai every think; set a key of your own"
        ));
    }
    let v = from_wire(&wire::decode::<WireValue>(Some(value), "value")?)
        .ok_or("the value is a number, a boolean, a point {x, y, z} or an entity {entity}")?;
    let s = system(world).ok_or("this world has no og.ai")?;
    let e = Entity::from_bits(handle(entity));
    if s.set(e, &key, v.clone()) {
        return Ok(());
    }
    // Spawn-tick `og.ai.set()`: auto-upsert Memory for an alive `og.AiAgent`
    // entity before its first think rather than failing on the spawn tick.
    if crate::engine::running(world).is_none() {
        let eng = engine(world)?;
        let w = eng.world_ref()?;
        if !w.is_alive(e) || w.get::<og_ai::AiAgent>(e).is_err() {
            return Err("the entity is not an alive og.AiAgent".into());
        }
    }
    s.set_upsert(e, &key, v);
    Ok(())
}

/// `og.ai.restart`: the agent's behaviour starts afresh at its next think.
pub fn og_ai_restart(world: u32, entity: f64) -> Result<(), String> {
    match system(world) {
        Some(s) => {
            s.restart(Entity::from_bits(handle(entity)));
            Ok(())
        }
        None => Err("this world has no og.ai".to_string()),
    }
}

/// A noise agents may hear next tick.
pub(crate) fn noise(
    world: u32,
    position: glam::Vec3,
    loudness: f32,
    source: u64,
    tag: u32,
) -> Result<(), String> {
    let s = system(world).ok_or("this world has no og.ai")?;
    s.noise(og_ai::Noise {
        position,
        loudness: loudness.clamp(0.0, 100.0),
        source,
        tag,
    });
    Ok(())
}

pub fn og_ai_noise(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let r = (|| -> Result<(), String> {
        let d: crate::host::wire::NoiseDesc = crate::host::wire::decode(desc, "desc")?;
        noise(world, d.position, d.loudness, d.source, d.tag)
    })();
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

fn describe_value(
    world_id: u32,
    e: Entity,
    perception: Option<(bool, u64)>,
) -> Option<AiDescription> {
    let s = system(world_id)?;
    let mem = s.memory(e)?;
    let reg = crate::bind::agents::with(world_id, |m| m.behaviours.clone())?;
    let b: Arc<Behaviour> = reg
        .lock()
        .unwrap_or_else(|x| x.into_inner())
        .get(mem.behaviour)?;
    let d = s.describe(e)?;
    let (kind, state) = match &b.root {
        Root::Tree(_) => ("tree", String::new()),
        Root::Machine { .. } => ("machine", d.state_name(&b)),
    };
    let status = ["idle", "running", "success", "failure"]
        .get(mem.status as usize)
        .copied()
        .unwrap_or("idle");
    let blackboard = mem
        .keys
        .iter()
        .map(|(k, v)| (k.clone(), to_wire(v.clone())))
        .collect();
    let (sees, target) = perception.unwrap_or((false, 0));
    Some(AiDescription {
        behaviour: b.name.clone(),
        kind: kind.into(),
        state,
        node: b.node_name(mem.leaf as usize).into(),
        path: d.path(&b),
        status: status.into(),
        blackboard: WireValue::Object(blackboard),
        sees,
        target,
    })
}

fn perception_of(world: &World, e: Entity) -> Option<(bool, u64)> {
    world
        .get::<og_ai::Perception>(e)
        .ok()
        .map(|p| (p.sees, p.target))
}

pub fn og_ai_describe(world: u32, entity: f64) -> Option<crate::host::wire::AiDescription> {
    let e = Entity::from_bits(handle(entity));
    let p = engine(world).ok().and_then(|eng| {
        if crate::engine::running(world).is_some() {
            return None;
        }
        eng.world_ref().ok().and_then(|w| perception_of(&w, e))
    });
    describe_value(world, e, p)
}

pub fn og_ai_threat_add(world: u32, agent: f64, target: f64, amount: f64) -> Result<(), String> {
    let s = system(world).ok_or("this world has no og.ai")?;
    let tick = engine(world)
        .ok()
        .and_then(|eng| eng.world_ref().ok().map(|w| w.time().tick))
        .unwrap_or(0);
    s.threat_add(
        Entity::from_bits(handle(agent)),
        Entity::from_bits(handle(target)),
        amount as f32,
        tick,
    );
    Ok(())
}

pub fn og_ai_threat_top(world: u32, agent: f64) -> Option<crate::host::wire::ThreatInfo> {
    let s = system(world)?;
    let t = s.threat_top(Entity::from_bits(handle(agent)))?;
    Some(crate::host::wire::ThreatInfo {
        entity: t.entity,
        threat: t.threat,
        last_tick: t.last_tick as u32,
    })
}

pub fn og_ai_threat_clear(world: u32, agent: f64) -> Result<(), String> {
    let s = system(world).ok_or("this world has no og.ai")?;
    s.threat_clear(Entity::from_bits(handle(agent)));
    Ok(())
}

pub fn og_ai_squad_set(world: u32, squad: u32, key: String, value: &[u8]) -> Result<(), String> {
    let v = from_wire(&wire::decode::<WireValue>(Some(value), "value")?).ok_or(
        "the value is a number, a boolean, a string, a point {x, y, z} or an entity {entity}",
    )?;
    let s = system(world).ok_or("this world has no og.ai")?;
    s.squad_set(squad, &key, v);
    Ok(())
}

pub fn og_ai_squad_get(world: u32, squad: u32, key: String) -> Option<WireValue> {
    system(world)
        .and_then(|s| s.squad_get(squad, &key))
        .map(to_wire)
}

pub fn og_ai_squad_clear(world: u32, squad: u32) -> Result<(), String> {
    let s = system(world).ok_or("this world has no og.ai")?;
    s.squad_clear(squad);
    Ok(())
}

/// `dump_ai`'s JSON.
pub(crate) fn describe_json(engine: u32, world: &World, e: Entity) -> Option<Value> {
    let mut v = describe_value(engine, e, perception_of(world, e))?.to_json();
    v["entity"] = json!(og_probe::Names.id_of(world, e));
    if let Ok(p) = world.get::<og_ai::Perception>(e) {
        v["perception"] = json!({
            "sees": p.sees, "target": p.target, "lastSeen": [p.last_seen.x, p.last_seen.y, p.last_seen.z],
            "sinceSeen": p.since_seen, "heard": p.heard, "sinceHeard": p.since_heard,
        });
    }
    if let Ok(a) = world.get::<og_ai::AiAgent>(e) {
        v["changes"] = json!(a.changes);
    }
    Some(v)
}

/// The lazy events og.ai sends (crate::engine::lazy): granted to its system.
pub(crate) fn enable_action_started(w: &mut World) -> og_core::Result<()> {
    og_ai::enable_action_started(w)
}

pub(crate) fn enable_action_stopped(w: &mut World) -> og_core::Result<()> {
    og_ai::enable_action_stopped(w)
}
