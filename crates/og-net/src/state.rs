//! A world snapshot read without a world, for what lockstep compares.
//!
//! og-ecs writes the current snapshot shape with an exact engine build identity.
//! Each type carries its field table, so a snapshot describes itself:
//! [`Snapshot::decode`] reads one into entities with their components'
//! packed bytes, resources, event queues, names and state blocks, and
//! [`field_json`] reads any field by its type. Lockstep only reads snapshots
//! this engine build just took.
//!
//! Two peers' worlds are the same simulation when everything in
//! [`og_core::StateScope::Sim`] is equal. [`shared_hash`] streams the exact same
//! `OGHS` deterministic stream as `World::world_hash()`, filtering strictly by
//! each type's and state block's encoded `StateScope` (zero hardcoded name lists).
//! [`diff`] compares two snapshots the same way and names every entity,
//! component, field, resource and state block that differs.

use og_core::StateScope;
use og_core::bytes::ByteReader;
use og_core::reflect::{FieldSchema, FieldType, Layout, Schema};
use serde_json::{Map, Value};

mod hash;
mod restart;

pub use crate::protocol::diff::{DesyncDiffFact, SnapshotDiff, diff, diff_with_forms, field_json};
pub use hash::shared_hash;
pub use restart::{Forms, Ignore, Names, RestartDiff, restart_diff, restart_kept};

/// The most differences [`diff`] lists (it says how many more there were).
pub const MAX_DIFFERENCES: usize = 200;

const MAGIC: &[u8; 4] = b"OGWS";

fn decode_scope(byte: u8) -> Result<StateScope, String> {
    match byte {
        0 => Ok(StateScope::Sim),
        1 => Ok(StateScope::Session),
        other => Err(format!("snapshot: unknown state scope {other}")),
    }
}

/// One registered type, with its field table, packed layout and scope.
#[derive(Clone, Debug)]
pub struct Type {
    pub name: String,
    pub hash: u64,
    pub scope: StateScope,
    pub schema: Schema,
    pub layout: Layout,
}

/// One saved state block, with its scope.
#[derive(Clone, Debug)]
pub struct Block {
    pub name: String,
    pub scope: StateScope,
    pub bytes: Vec<u8>,
}

/// One live entity: its id bits and its components (type index, packed bytes).
#[derive(Clone, Debug)]
pub struct Row {
    pub entity: u64,
    pub components: Vec<(usize, Vec<u8>)>,
}

/// One event queue: the events delivered this tick and those for the next.
#[derive(Clone, Debug)]
pub struct Queue {
    pub ty: usize,
    pub current: Vec<Vec<u8>>,
    pub pending: Vec<Vec<u8>>,
}

/// A decoded snapshot.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub types: Vec<Type>,
    /// Every allocator slot: (generation, alive).
    pub slots: Vec<(u32, bool)>,
    pub free: Vec<u32>,
    /// Live entities in storage order (archetype creation order, then rows).
    pub rows: Vec<Row>,
    pub resources: Vec<(usize, Vec<u8>)>,
    pub events: Vec<Queue>,
    pub names: Vec<(u64, String)>,
    pub tags: Vec<(usize, Vec<u64>)>,
    pub blocks: Vec<Block>,
    /// The system a mid-tick snapshot was taken in.
    pub resume: Option<String>,
}

/// og-core's [`ByteReader`] with its errors as text; lengths and counts as `usize`.
#[derive(Clone)]
struct Reader<'a>(ByteReader<'a>);

fn text<T>(r: og_core::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader(ByteReader::new(bytes, "snapshot"))
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        text(self.0.take(n))
    }
    fn u8(&mut self) -> Result<u8, String> {
        text(self.0.u8())
    }
    fn u32(&mut self) -> Result<usize, String> {
        text(self.0.length())
    }
    fn u64(&mut self) -> Result<u64, String> {
        text(self.0.u64())
    }
    fn count(&mut self, min_item: usize) -> Result<usize, String> {
        text(self.0.count(min_item))
    }
    fn sized(&mut self) -> Result<&'a [u8], String> {
        text(self.0.sized())
    }
    fn str(&mut self) -> Result<String, String> {
        text(self.0.string())
    }
}

impl Snapshot {
    /// Reads a whole-world snapshot from this exact engine build.
    pub fn decode(bytes: &[u8]) -> Result<Snapshot, String> {
        let mut r = Reader::new(bytes);
        if r.take(4)? != MAGIC {
            return Err("not a world snapshot".into());
        }
        text(r.0.build_identity())?;
        if text(r.0.bool())? {
            return Err("snapshot: a selection is not a whole-world snapshot".into());
        }
        let n = r.count(12)?;
        let mut types = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.str()?;
            let hash = r.u64()?;
            let scope = decode_scope(r.u8()?)?;
            let fields = r.count(12)?;
            let mut list = Vec::with_capacity(fields);
            for _ in 0..fields {
                let fname = r.str()?;
                let tname = r.str()?;
                let ty = FieldType::parse(&tname)
                    .ok_or_else(|| format!("snapshot: '{name}.{fname}' has type '{tname}'"))?;
                let k = r.count(4)?;
                let mut f = FieldSchema::new(fname, ty);
                for _ in 0..k {
                    f.variants.push(r.str()?);
                }
                list.push(f);
            }
            let schema = Schema {
                name: name.clone(),
                doc: String::new(),
                fields: list,
            };
            let layout = Layout::of(&schema);
            types.push(Type {
                name,
                hash,
                scope,
                schema,
                layout,
            });
        }
        let type_at = |i: usize| -> Result<usize, String> {
            if i < types.len() {
                Ok(i)
            } else {
                Err(format!("snapshot: type index {i} out of range"))
            }
        };
        let slot_count = r.count(5)?;
        let mut slots = Vec::with_capacity(slot_count);
        for _ in 0..slot_count {
            let generation = r.u32()? as u32;
            slots.push((generation, r.u8()? == 1));
        }
        let free_count = r.count(4)?;
        let mut free = Vec::with_capacity(free_count);
        for _ in 0..free_count {
            free.push(r.u32()? as u32);
        }
        let arch_count = r.count(8)?;
        let mut rows = Vec::new();
        for _ in 0..arch_count {
            let k = r.count(4)?;
            let mut stored = Vec::with_capacity(k);
            for _ in 0..k {
                stored.push(type_at(r.u32()?)?);
            }
            let count = r.count(8)?;
            let first = rows.len();
            for _ in 0..count {
                rows.push(Row {
                    entity: r.u64()?,
                    components: stored.iter().map(|&t| (t, Vec::new())).collect(),
                });
            }
            for (c, &t) in stored.iter().enumerate() {
                let layout = &types[t].layout;
                for f in 0..layout.field_count() {
                    let size = layout.range(f).len();
                    let column = r.take(count * size)?;
                    for (i, row) in rows[first..].iter_mut().enumerate() {
                        row.components[c]
                            .1
                            .extend_from_slice(&column[i * size..(i + 1) * size]);
                    }
                }
            }
        }
        let n = r.count(8)?;
        let mut resources = Vec::with_capacity(n);
        for _ in 0..n {
            let t = type_at(r.u32()?)?;
            resources.push((t, r.sized()?.to_vec()));
        }
        let n = r.count(12)?;
        let mut events = Vec::with_capacity(n);
        for _ in 0..n {
            let ty = type_at(r.u32()?)?;
            let size = types[ty].layout.size();
            let mut lists = [Vec::new(), Vec::new()];
            for list in &mut lists {
                let k = r.count(size)?;
                for _ in 0..k {
                    list.push(r.take(size)?.to_vec());
                }
            }
            let [current, pending] = lists;
            events.push(Queue {
                ty,
                current,
                pending,
            });
        }
        let n = r.count(12)?;
        let mut names = Vec::with_capacity(n);
        for _ in 0..n {
            let e = r.u64()?;
            names.push((e, r.str()?));
        }
        let n = r.count(8)?;
        let mut tags = Vec::with_capacity(n);
        for _ in 0..n {
            let ty = type_at(r.u32()?)?;
            let word_count = r.count(8)?;
            let mut words = Vec::with_capacity(word_count);
            for _ in 0..word_count {
                words.push(r.u64()?);
            }
            tags.push((ty, words));
        }
        let mut blocks = Vec::new();
        {
            let n = r.count(9)?;
            for _ in 0..n {
                let name = r.str()?;
                let scope = decode_scope(r.u8()?)?;
                blocks.push(Block {
                    name,
                    scope,
                    bytes: r.sized()?.to_vec(),
                });
            }
        }
        let resume = match r.str()? {
            s if s.is_empty() => None,
            s => Some(s),
        };
        if !r.0.is_done() {
            return Err(format!("snapshot: {} trailing bytes", r.0.remaining()));
        }
        Ok(Snapshot {
            types,
            slots,
            free,
            rows,
            resources,
            events,
            names,
            tags,
            blocks,
            resume,
        })
    }

    pub(crate) fn type_name(&self, t: usize) -> &str {
        &self.types[t].name
    }

    pub(crate) fn is_session_type(&self, t: usize) -> bool {
        self.types[t].scope == StateScope::Session
    }

    /// An entity's probe id: its name, or `#index.generation`.
    pub fn entity_id(&self, entity: u64) -> String {
        match self.names.iter().find(|(e, _)| *e == entity) {
            Some((_, n)) => n.clone(),
            None => format!("#{}.{}", entity as u32, entity >> 32),
        }
    }

    /// One component's fields as JSON, by name.
    pub fn record_json(&self, t: usize, bytes: &[u8]) -> Value {
        let ty = &self.types[t];
        let mut out = Map::new();
        for (i, f) in ty.schema.fields.iter().enumerate() {
            let r = ty.layout.range(i);
            if let Some(b) = bytes.get(r) {
                out.insert(f.name.clone(), field_json(f, b));
            }
        }
        Value::Object(out)
    }
}

impl Snapshot {
    fn name_of(&self, entity: u64) -> Option<&str> {
        self.names
            .iter()
            .find(|(e, _)| *e == entity)
            .map(|(_, n)| n.as_str())
    }

    /// The entity a row's og.Parent names; `None` without one (or 0).
    fn parent_of(&self, row: &Row) -> Option<u64> {
        let (t, bytes) = row
            .components
            .iter()
            .find(|(t, _)| self.type_name(*t) == "og.Parent")?;
        let ty = &self.types[*t];
        let i = ty.schema.fields.iter().position(|f| f.name == "entity")?;
        let b: [u8; 8] = bytes.get(ty.layout.range(i))?.try_into().ok()?;
        Some(u64::from_le_bytes(b)).filter(|&e| e != 0)
    }

    /// The type names of a row's components, sorted: its component set.
    fn set_of(&self, row: &Row) -> Vec<&str> {
        let mut set: Vec<&str> = row
            .components
            .iter()
            .map(|(t, _)| self.type_name(*t))
            .collect();
        set.sort_unstable();
        set
    }

    /// og.Time.tick, the clock a module's tick fields are on; `None`
    /// without og.Time.
    pub fn clock(&self) -> Option<u64> {
        let t = self.types.iter().position(|t| t.name == "og.Time")?;
        let (_, bytes) = self.resources.iter().find(|(r, _)| *r == t)?;
        let ty = &self.types[t];
        let i = ty.schema.fields.iter().position(|f| f.name == "tick")?;
        let b = bytes.get(ty.layout.range(i))?;
        match ty.schema.fields[i].ty {
            FieldType::U32 => Some(u32::from_le_bytes(b.try_into().ok()?) as u64),
            FieldType::U64 => Some(u64::from_le_bytes(b.try_into().ok()?)),
            _ => None,
        }
    }

    /// og.Time's elapsed seconds, the clock a world time (unit `time`) is on;
    /// computed as `tick / rate` when `og.Time` stores `tick` and `rate`
    /// without an explicit `elapsed` field. `None` without `og.Time`.
    pub fn elapsed(&self) -> Option<f64> {
        let t = self.types.iter().position(|t| t.name == "og.Time")?;
        let (_, bytes) = self.resources.iter().find(|(r, _)| *r == t)?;
        let ty = &self.types[t];
        if let Some(i) = ty.schema.fields.iter().position(|f| f.name == "elapsed") {
            let b = bytes.get(ty.layout.range(i))?;
            return match ty.schema.fields[i].ty {
                FieldType::F64 => Some(f64::from_le_bytes(b.try_into().ok()?)),
                FieldType::F32 => Some(f64::from(f32::from_le_bytes(b.try_into().ok()?))),
                _ => None,
            };
        }
        let tick = self.clock()?;
        let r = ty.schema.fields.iter().position(|f| f.name == "rate")?;
        let rb = bytes.get(ty.layout.range(r))?;
        let rate = match ty.schema.fields[r].ty {
            FieldType::U32 => u32::from_le_bytes(rb.try_into().ok()?) as f64,
            FieldType::U64 => u64::from_le_bytes(rb.try_into().ok()?) as f64,
            FieldType::F32 => f64::from(f32::from_le_bytes(rb.try_into().ok()?)),
            FieldType::F64 => f64::from_le_bytes(rb.try_into().ok()?),
            _ => return None,
        };
        if rate > 0.0 {
            Some(tick as f64 / rate)
        } else {
            None
        }
    }

    /// An entity's path: its og.Parent chain's ids joined by `/`
    /// (`level/door`, `#4.1`).
    pub fn entity_path(&self, entity: u64) -> String {
        let parent = self.types.iter().position(|t| t.name == "og.Parent");
        let mut parts = vec![self.entity_id(entity)];
        let mut at = entity;
        while let Some(p) = parent
            && parts.len() < 32
        {
            let Some(row) = self.rows.iter().find(|r| r.entity == at) else {
                break;
            };
            let Some((_, b)) = row.components.iter().find(|(t, _)| *t == p) else {
                break;
            };
            let Some(bits) = b.get(..8) else { break };
            at = u64::from_le_bytes(bits.try_into().expect("8 bytes"));
            if !self.rows.iter().any(|r| r.entity == at) {
                break;
            }
            parts.push(self.entity_id(at));
        }
        parts.reverse();
        parts.join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ty(name: &str, fields: &[&str]) -> Type {
        let schema = Schema {
            name: name.into(),
            doc: String::new(),
            fields: fields
                .iter()
                .map(|f| FieldSchema::new(*f, FieldType::F32))
                .collect(),
        };
        Type {
            name: name.into(),
            hash: og_core::hash::hash_bytes(fields.join(",").as_bytes()),
            scope: StateScope::Sim,
            layout: Layout::of(&schema),
            schema,
        }
    }

    fn floats(xs: &[f32]) -> Vec<u8> {
        xs.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// Two entities with a Position each (one with a Speed too) and an
    /// og.Time-like resource, in the older engine's types.
    fn world() -> Snapshot {
        Snapshot {
            types: vec![
                ty("Position", &["x", "y"]),
                ty("Speed", &["v"]),
                ty("Clock", &["t"]),
            ],
            slots: vec![(0, true), (0, true)],
            free: vec![],
            rows: vec![
                Row {
                    entity: 0,
                    components: vec![(0, floats(&[1.0, 2.0]))],
                },
                Row {
                    entity: 1,
                    components: vec![(0, floats(&[3.0, 4.0])), (1, floats(&[5.0]))],
                },
            ],
            resources: vec![(2, floats(&[0.5]))],
            events: vec![],
            names: vec![(1, "player".into())],
            tags: vec![],
            blocks: vec![Block {
                name: "og.physics".into(),
                scope: StateScope::Sim,
                bytes: vec![1, 2, 3],
            }],
            resume: None,
        }
    }

    #[test]
    fn storage_order_leaves_the_portable_hash_alone() {
        let old = world();
        let table = old.portable_table();
        // Types registered in another order, archetypes and rows stored in
        // another order, an entity's components in another order.
        let mut new = world();
        new.types = vec![
            ty("Clock", &["t"]),
            ty("Speed", &["v"]),
            ty("Position", &["x", "y"]),
        ];
        new.rows = vec![
            Row {
                entity: 1,
                components: vec![(1, floats(&[5.0])), (2, floats(&[3.0, 4.0]))],
            },
            Row {
                entity: 0,
                components: vec![(2, floats(&[1.0, 2.0]))],
            },
        ];
        new.resources = vec![(0, floats(&[0.5]))];
        assert_eq!(old.portable_hash(&table), new.portable_hash(&table));
        // A component moved to the other entity is a different world.
        let mut swapped = new.clone();
        swapped.rows[0].components.remove(0);
        swapped.rows[1].components.push((1, floats(&[5.0])));
        assert_ne!(old.portable_hash(&table), swapped.portable_hash(&table));
    }
}
