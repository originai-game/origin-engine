//! `og.mind`: AI NPC cognitive bridge over `og.platform` (`mind.complete`),
//! bounded per-entity episodic memory (`og.mind` state block with per-entity
//! extract/restore for streaming cells), deterministic world-context assembly,
//! and affordance/tag-validated action dispatch.

use crate::engine::{Engine, engine, running};
use crate::host::wire::{
    self, MindActionDesc, MindActionResult, MindMemory, MindRequestDesc, WireValue,
};
use og_core::bytes::{ByteReader, ByteWriter};
use og_ecs::{Entity, StateBlock, World};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) const BLOCK_NAME: &str = "og.mind";
const MAX_MEMORIES: usize = 32;
const MAX_TAG_BYTES: usize = 64;
const MAX_TEXT_BYTES: usize = 512;

#[derive(Clone, Debug, PartialEq)]
struct MemoryEntry {
    tick: u32,
    tag: String,
    text: String,
    importance: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct MindStore {
    by_entity: BTreeMap<u64, Vec<MemoryEntry>>,
}

impl MindStore {
    fn remember(&mut self, entity: u64, tick: u32, tag: String, text: String, importance: f32) {
        let list = self.by_entity.entry(entity).or_default();
        list.push(MemoryEntry {
            tick,
            tag,
            text,
            importance: importance.clamp(0.0, 10.0),
        });
        if list.len() > MAX_MEMORIES {
            // Evict the lowest-importance (and oldest on tie) entry.
            if let Some((drop_idx, _)) = list.iter().enumerate().min_by(|(_, a), (_, b)| {
                a.importance
                    .total_cmp(&b.importance)
                    .then_with(|| a.tick.cmp(&b.tick))
            }) {
                list.remove(drop_idx);
            }
        }
    }

    fn recall(&self, entity: u64, limit: usize) -> Vec<MindMemory> {
        let Some(list) = self.by_entity.get(&entity) else {
            return Vec::new();
        };
        let mut sorted: Vec<&MemoryEntry> = list.iter().collect();
        sorted.sort_by(|a, b| {
            b.importance
                .total_cmp(&a.importance)
                .then_with(|| b.tick.cmp(&a.tick))
        });
        let take = if limit == 0 {
            sorted.len()
        } else {
            limit.min(sorted.len())
        };
        sorted
            .into_iter()
            .take(take)
            .map(|m| MindMemory {
                tick: m.tick,
                tag: m.tag.clone(),
                text: m.text.clone(),
                importance: m.importance,
            })
            .collect()
    }

    fn encode(&self, out: &mut Vec<u8>) {
        let mut w = ByteWriter::new(out);
        w.u32(self.by_entity.len() as u32);
        for (&entity, list) in &self.by_entity {
            w.u64(entity);
            w.u32(list.len() as u32);
            for m in list {
                w.u32(m.tick);
                w.str(&m.tag);
                w.str(&m.text);
                w.f32(m.importance);
            }
        }
    }

    fn decode(bytes: &[u8]) -> og_core::Result<Self> {
        let mut r = ByteReader::new(bytes, "og.mind state");
        let n = r.count(12)?;
        let mut by_entity = BTreeMap::new();
        for _ in 0..n {
            let entity = r.u64()?;
            let count = r.count(8)?;
            let mut list = Vec::with_capacity(count.min(MAX_MEMORIES));
            for _ in 0..count {
                let tick = r.u32()?;
                let tag = r.string()?;
                let text = r.string()?;
                let importance = r.f32()?;
                list.push(MemoryEntry {
                    tick,
                    tag,
                    text,
                    importance,
                });
            }
            if !list.is_empty() {
                by_entity.insert(entity, list);
            }
        }
        r.finish()?;
        Ok(Self { by_entity })
    }
}

#[derive(Clone, Default)]
pub(crate) struct ModuleState {
    store: Arc<Mutex<MindStore>>,
    attached: Arc<AtomicBool>,
}

fn lock(m: &Mutex<MindStore>) -> MutexGuard<'_, MindStore> {
    og_core::lock(m)
}

/// With the module's `attached`, which it clears when the world drops it (a
/// restore to before its first use), so the next use adds it again.
struct MindBlock(Arc<Mutex<MindStore>>, Arc<AtomicBool>);

impl Drop for MindBlock {
    fn drop(&mut self) {
        self.1.store(false, Ordering::Relaxed);
    }
}

impl StateBlock for MindBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn lazy(&self) -> bool {
        true
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        lock(&self.0).encode(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> og_core::Result<Box<dyn Any + Send>> {
        Ok(Box::new(MindStore::decode(bytes)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *lock(&self.0) = decoded
            .and_then(|b| b.downcast::<MindStore>().ok())
            .map(|b| *b)
            .unwrap_or_default();
    }

    /// Memories hold no place in the world.
    fn shift(&mut self, _: &og_ecs::Shift) {}

    fn form(&self, bytes: &[u8]) -> og_core::Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Record, Records};
        let store = MindStore::decode(bytes)?;
        let mut out = Records::default();
        for (&entity, list) in &store.by_entity {
            for (i, m) in list.iter().enumerate() {
                out.entities.push(
                    Record::new(entity, "memory")
                        .key(Field::of(&i))
                        .field("tick", Field::Tick(u64::from(m.tick)))
                        .field("tag", Field::of(&m.tag))
                        .field("text", Field::of(&m.text))
                        .field("importance", Field::of(&m.importance)),
                );
            }
        }
        Ok(BlockForm::Entities(out))
    }

    fn extract_entities(&self, entities: &[Entity]) -> og_core::Result<Vec<(Entity, Vec<u8>)>> {
        let store = lock(&self.0);
        let mut out = Vec::new();
        for &e in entities {
            let Some(list) = store.by_entity.get(&e.to_bits()) else {
                continue;
            };
            let mut single = MindStore::default();
            single.by_entity.insert(e.to_bits(), list.clone());
            let mut buf = Vec::new();
            single.encode(&mut buf);
            out.push((e, buf));
        }
        Ok(out)
    }

    fn restore_entities(&mut self, rows: &[(Entity, Vec<u8>)]) -> og_core::Result<()> {
        let mut store = lock(&self.0);
        for (e, bytes) in rows {
            let decoded = MindStore::decode(bytes)?;
            if let Some((_, list)) = decoded.by_entity.into_iter().next() {
                store.by_entity.insert(e.to_bits(), list);
            }
        }
        Ok(())
    }
}

fn ensure_block_on_world(world: &mut World, state: &ModuleState) {
    if state.attached.load(Ordering::Relaxed) {
        return;
    }
    if world
        .add_state_block(
            BLOCK_NAME,
            Box::new(MindBlock(state.store.clone(), state.attached.clone())),
        )
        .is_ok()
    {
        state.attached.store(true, Ordering::Relaxed);
    }
}

/// og.mind's state block on `world`, for a restore of a save that holds it.
pub(crate) fn add_block(eng: &Engine, world: &mut World) {
    ensure_block_on_world(world, &eng.modules.mind);
}

fn ensure_block(eng: &Engine, world_id: u32) {
    let state = &eng.modules.mind;
    if state.attached.load(Ordering::Relaxed) {
        return;
    }
    if let Some(frame) = running(world_id) {
        let store = state.store.clone();
        let attached = state.attached.clone();
        // SAFETY: frame is active while its system runs.
        unsafe { frame.ctx() }.defer(move |w| {
            if !attached.load(Ordering::Relaxed)
                && w.add_state_block(BLOCK_NAME, Box::new(MindBlock(store, attached.clone())))
                    .is_ok()
            {
                attached.store(true, Ordering::Relaxed);
            }
            Ok(())
        });
    } else if let Ok(mut w) = eng.world() {
        ensure_block_on_world(&mut w, state);
    }
}

/// Cleans up episodic memory for despawned entities at tick start and ensures
/// the state block is attached if any memories were stored.
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    let mut store = lock(&eng.modules.mind.store);
    if !store.by_entity.is_empty() {
        store
            .by_entity
            .retain(|&bits, _| world.is_alive(Entity::from_bits(bits)));
        drop(store);
        ensure_block_on_world(world, &eng.modules.mind);
    }
}

fn tick_now(eng: &Engine, world_id: u32) -> u32 {
    if let Some(f) = running(world_id) {
        // SAFETY: frame is active while its system runs.
        return unsafe { f.ctx() }.time().tick as u32;
    }
    eng.world_ref().map_or(0, |w| w.time().tick as u32)
}

pub fn og_mind_remember(
    world: u32,
    entity: f64,
    tag: String,
    text: String,
    importance: f32,
) -> Result<(), String> {
    if tag.len() > MAX_TAG_BYTES {
        return Err(format!(
            "og.mind.remember: tag exceeds {MAX_TAG_BYTES} bytes"
        ));
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(format!(
            "og.mind.remember: text exceeds {MAX_TEXT_BYTES} bytes"
        ));
    }
    if !importance.is_finite() {
        return Err("og.mind.remember: importance must be finite".into());
    }
    let eng = engine(world)?;
    let bits = entity as u64;
    let tick = tick_now(&eng, world);
    lock(&eng.modules.mind.store).remember(bits, tick, tag, text, importance);
    ensure_block(&eng, world);
    Ok(())
}

pub fn og_mind_recall(world: u32, entity: f64, limit: u32) -> Vec<MindMemory> {
    let Ok(eng) = engine(world) else {
        return Vec::new();
    };
    lock(&eng.modules.mind.store).recall(entity as u64, limit as usize)
}

pub fn og_mind_forget(world: u32, entity: f64) {
    if let Ok(eng) = engine(world) {
        lock(&eng.modules.mind.store)
            .by_entity
            .remove(&(entity as u64));
    }
}

fn nearby_entities(eng: &Engine, world_id: u32, self_bits: u64, radius: f32) -> Vec<WireValue> {
    if !(radius.is_finite() && radius > 0.0) {
        return Vec::new();
    }
    let st = eng.state.borrow();
    let Some(tf_layout) = st.layouts.get("og.Transform").cloned() else {
        return Vec::new();
    };
    drop(st);
    let mut positions: Vec<(u64, glam::Vec3)> = Vec::new();
    let mut self_pos: Option<glam::Vec3> = None;

    let collect_from_world =
        |w: &World, positions: &mut Vec<(u64, glam::Vec3)>, self_pos: &mut Option<glam::Vec3>| {
            let Ok(tf_id) = w.id_by_name("og.Transform") else {
                return;
            };
            let q = og_ecs::QueryDesc {
                read: vec!["og.Transform".to_string()],
                ..Default::default()
            };
            let Ok(iter) = w.query(&q) else {
                return;
            };
            for arch in iter {
                for &e in arch.entities() {
                    if let Ok(bytes) = w.get_bytes(e, tf_id)
                        && let Ok(tf) = tf_layout.read::<wire::record::Transform>(&bytes)
                    {
                        let b = e.to_bits();
                        if b == self_bits {
                            *self_pos = Some(tf.position);
                        } else {
                            positions.push((b, tf.position));
                        }
                    }
                }
            }
        };

    if let Some(frame) = running(world_id) {
        // SAFETY: frame is active while its system runs.
        let ctx = unsafe { frame.ctx() };
        if let Ok(tf_id) = ctx.id_by_name("og.Transform") {
            let q = og_ecs::QueryDesc {
                read: vec!["og.Transform".to_string()],
                ..Default::default()
            };
            if let Ok(iter) = ctx.query_with(&q) {
                for arch in iter {
                    for &e in arch.entities() {
                        if let Ok(bytes) = ctx.get_bytes(e, tf_id)
                            && let Ok(tf) = tf_layout.read::<wire::record::Transform>(&bytes)
                        {
                            let b = e.to_bits();
                            if b == self_bits {
                                self_pos = Some(tf.position);
                            } else {
                                positions.push((b, tf.position));
                            }
                        }
                    }
                }
            }
        }
    } else if let Ok(w) = eng.world_ref() {
        collect_from_world(&w, &mut positions, &mut self_pos);
    }

    let Some(origin) = self_pos else {
        return Vec::new();
    };
    let r2 = radius * radius;
    let mut hits: Vec<(f32, u64)> = positions
        .into_iter()
        .filter_map(|(b, p)| {
            let d2 = origin.distance_squared(p);
            (d2 <= r2).then(|| (d2.sqrt(), b))
        })
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    hits.truncate(32);

    hits.into_iter()
        .map(|(dist, bits)| {
            let tags: Vec<WireValue> = crate::bind::play::entity_tags(eng, bits)
                .into_iter()
                .map(WireValue::String)
                .collect();
            let mut m = BTreeMap::new();
            m.insert("entity".into(), WireValue::Number(bits as f64));
            m.insert("distance".into(), WireValue::Number(f64::from(dist)));
            m.insert("tags".into(), WireValue::Array(tags));
            WireValue::Object(m)
        })
        .collect()
}

pub fn og_mind_context(world: u32, entity: f64, radius: f32, max_memories: u32) -> WireValue {
    let Ok(eng) = engine(world) else {
        return WireValue::Null;
    };
    let bits = entity as u64;
    let mut root = BTreeMap::new();
    root.insert("entity".into(), WireValue::Number(bits as f64));
    root.insert(
        "tick".into(),
        WireValue::Number(f64::from(tick_now(&eng, world))),
    );

    let tags: Vec<WireValue> = crate::bind::play::entity_tags(&eng, bits)
        .into_iter()
        .map(WireValue::String)
        .collect();
    root.insert("tags".into(), WireValue::Array(tags));

    let mut attrs = BTreeMap::new();
    for (k, v) in crate::bind::play::entity_attributes(&eng, bits) {
        attrs.insert(k, WireValue::Number(f64::from(v)));
    }
    root.insert("attributes".into(), WireValue::Object(attrs));

    let mut facts = BTreeMap::new();
    for (k, v) in crate::bind::play::world_facts_snapshot(&eng, bits) {
        facts.insert(k, v);
    }
    root.insert("facts".into(), WireValue::Object(facts));

    let quests: Vec<WireValue> = crate::bind::story::active_quest_ids(&eng)
        .into_iter()
        .map(WireValue::String)
        .collect();
    root.insert("quests".into(), WireValue::Array(quests));

    let mems: Vec<WireValue> = lock(&eng.modules.mind.store)
        .recall(bits, max_memories as usize)
        .into_iter()
        .map(|m| {
            let mut o = BTreeMap::new();
            o.insert("tick".into(), WireValue::Number(f64::from(m.tick)));
            o.insert("tag".into(), WireValue::String(m.tag));
            o.insert("text".into(), WireValue::String(m.text));
            o.insert(
                "importance".into(),
                WireValue::Number(f64::from(m.importance)),
            );
            WireValue::Object(o)
        })
        .collect();
    root.insert("memories".into(), WireValue::Array(mems));

    root.insert(
        "nearby".into(),
        WireValue::Array(nearby_entities(&eng, world, bits, radius)),
    );

    WireValue::Object(root)
}

pub fn og_mind_request(world: u32, entity: f64, desc: Option<&[u8]>) -> Result<u32, String> {
    let d: MindRequestDesc = wire::decode(desc, "desc")?;
    if d.prompt.trim().is_empty() {
        return Err("og.mind.request: desc.prompt must not be empty".into());
    }
    let ctx = og_mind_context(world, entity, d.radius, d.max_memories);
    let mut args = BTreeMap::new();
    args.insert("entity".into(), WireValue::Number(entity));
    args.insert("prompt".into(), WireValue::String(d.prompt));
    args.insert("context".into(), ctx);
    if !matches!(d.extra, WireValue::Null) {
        args.insert("extra".into(), d.extra);
    }
    crate::host::platform::request(world, "mind.complete", WireValue::Object(args))
}

pub fn og_mind_dispatch_action(world: u32, entity: f64, desc: Option<&[u8]>) -> MindActionResult {
    let d: MindActionDesc = match wire::decode(desc, "desc") {
        Ok(d) => d,
        Err(e) => {
            return MindActionResult {
                accepted: false,
                reason: e,
            };
        }
    };
    if d.action.trim().is_empty() {
        return MindActionResult {
            accepted: false,
            reason: "action must not be empty".into(),
        };
    }
    let Ok(eng) = engine(world) else {
        return MindActionResult {
            accepted: false,
            reason: "world is not available".into(),
        };
    };
    let actor_bits = entity as u64;
    let target_bits = d.target;

    // Liveness checks (inside or outside system tick).
    let is_alive = |bits: u64| -> bool {
        let e = Entity::from_bits(bits);
        if let Some(f) = running(world) {
            // SAFETY: frame is active while its system runs.
            unsafe { f.ctx() }.is_alive(e)
        } else {
            eng.world_ref().is_ok_and(|w| w.is_alive(e))
        }
    };

    if !is_alive(actor_bits) {
        return MindActionResult {
            accepted: false,
            reason: format!("actor entity {actor_bits} is not alive"),
        };
    }
    if target_bits != 0 && !is_alive(target_bits) {
        return MindActionResult {
            accepted: false,
            reason: format!("target entity {target_bits} is not alive"),
        };
    }
    if !d.required_tag.is_empty() && !crate::bind::play::has_tag(&eng, actor_bits, &d.required_tag)
    {
        return MindActionResult {
            accepted: false,
            reason: format!("actor lacks required tag '{}'", d.required_tag),
        };
    }
    if !d.required_smart_tag.is_empty() {
        let check_target = if target_bits != 0 {
            target_bits
        } else {
            actor_bits
        };
        if !crate::bind::play::smart_object_available(
            &eng,
            check_target,
            actor_bits,
            &d.required_smart_tag,
        ) {
            return MindActionResult {
                accepted: false,
                reason: format!(
                    "smart object affordance '{}' unavailable on entity {check_target}",
                    d.required_smart_tag
                ),
            };
        }
    }

    MindActionResult {
        accepted: true,
        reason: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::wire::{ToJson, encode_value};
    use crate::{
        Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_game_game,
        og_host_begin_bundle, og_play_fact_set, og_world_despawn, og_world_restore,
        og_world_snapshot, og_world_spawn, set_hooks,
    };
    use serde_json::{Value, json};
    use std::rc::Rc;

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

    fn make_engine() -> u32 {
        set_hooks(Rc::new(NoHooks));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        og_engine_create(game, &wire(json!({}))).unwrap()
    }

    fn texts(memories: &[MindMemory]) -> Vec<&str> {
        memories.iter().map(|m| m.text.as_str()).collect()
    }

    #[test]
    fn memories_rank_by_importance_then_recency_are_saved_and_die_with_their_entity() {
        let world = make_engine();
        let npc = og_world_spawn(world, Some(&wire(json!({ "name": "npc" })))).unwrap() as f64;
        og_mind_remember(
            world,
            npc,
            "seen".into(),
            "A stranger at the gate".into(),
            2.0,
        )
        .unwrap();
        assert!(og_engine_advance(world, 1).ok);
        og_mind_remember(
            world,
            npc,
            "hurt".into(),
            "The stranger struck me".into(),
            8.0,
        )
        .unwrap();
        og_mind_remember(world, npc, "seen".into(), "Rain".into(), 2.0).unwrap();
        assert!(og_mind_remember(world, npc, "x".repeat(65), "y".into(), 1.0).is_err());
        assert!(og_mind_remember(world, npc, "x".into(), "y".into(), f32::NAN).is_err());

        let all = og_mind_recall(world, npc, 0);
        assert_eq!(
            texts(&all),
            ["The stranger struck me", "Rain", "A stranger at the gate"]
        );
        assert_eq!(
            texts(&og_mind_recall(world, npc, 1)),
            ["The stranger struck me"]
        );

        // The context a request carries: the entity's facts and its top memories.
        og_play_fact_set(world, 0.0, "alarm".into(), &wire(json!(true))).unwrap();
        let context = og_mind_context(world, npc, 10.0, 2).to_json();
        assert_eq!(context["facts"]["alarm"], json!(true));
        assert_eq!(context["memories"].as_array().unwrap().len(), 2);
        assert_eq!(context["memories"][0]["tag"], json!("hurt"));

        // Memories and facts are the world's: a save holds them, and a
        // session that has used neither yet takes them.
        let save = og_world_snapshot(world, None).unwrap();
        let restored = make_engine();
        og_world_restore(restored, save, None).unwrap();
        assert_eq!(og_mind_recall(restored, npc, 0), all);
        assert_eq!(
            crate::og_play_fact_get(restored, 0.0, "alarm".into()).to_json(),
            json!(true)
        );

        og_world_despawn(world, npc).unwrap();
        assert!(og_engine_advance(world, 1).ok);
        assert!(og_mind_recall(world, npc, 0).is_empty());
    }
}
