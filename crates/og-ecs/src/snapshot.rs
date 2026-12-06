//! Whole-world snapshot and restore, migrating restore, and the world hash.
//!
//! A snapshot is everything that determines what the world does next: the
//! type table, the entity allocator (every slot's generation and the free
//! list in reuse order), every archetype in creation order with its rows in
//! storage order (so iteration order survives), every resource (including
//! `Time` and the `Rng` states), both event queues and the entity names.
//! Systems are code and are not in it; restore into a world whose schedule
//! and registrations match.
//!
//! The current little-endian envelope is `OGWS`, a length-prefixed exact
//! engine build identity, a selection boolean and the reflected type table
//! (name, layout hash, fields and variants; no schema revision).
//! Whole-world snapshots then contain allocator, archetypes, resources,
//! events, names, state blocks and a resume-system string (empty between ticks).
//! Selections carry their type filter, entities, resources and names instead.
//! Other engine builds and unknown layouts are refused before world mutation.
//! The deterministic state hash uses a separate OGHS stream without an envelope
//! or engine build identity, including in its state blocks. It covers the type
//! names and layouts, allocator, ordered component rows, resources, events,
//! names, state blocks, reactive scheduling state and resume point.

use crate::entity::Entity;
use crate::registry::{Registry, SchemaId};
use crate::state::Block;
use crate::storage::Archetype;
use crate::world::{
    Entities, EventQueue, Location, MAX_NAME, PENDING, ResourceValue, World, resource_to_bytes,
};
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::handle::{HandleAllocator, RawHandle, SlotState};
use og_core::reflect::{FieldSchema, FieldType, Schema};
use og_core::{Error, ErrorKind, Result, SnapshotMode, StateScope};
use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;

const MAGIC: &[u8; 4] = b"OGWS";

fn field_type(name: &str) -> Option<FieldType> {
    FieldType::parse(name)
}

pub(crate) fn bad(reason: impl Into<String>) -> Error {
    Error::new(ErrorKind::Parse, format!("snapshot: {}", reason.into()))
}

/// What [`World::restore_migrating`] did beyond a plain restore. Entries
/// name types (`Type`) or fields (`Type.field`), in snapshot type order, then
/// field order. All empty means the snapshot fitted this world exactly.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MigrationReport {
    /// Types whose layout differs between the snapshot and this world; their
    /// components, resources and events were mapped field by field, by name.
    pub migrated: Vec<String>,
    /// Fields this world has and the snapshot's type lacked (or had with
    /// another field type): set to the field's default.
    pub added: Vec<String>,
    /// Fields the snapshot had and this world's type lacks (or has with
    /// another field type): dropped.
    pub removed: Vec<String>,
    /// Types in the snapshot this world does not register: their components,
    /// resources and events were dropped.
    pub dropped: Vec<String>,
    /// Anything else worth reading: a field whose type changed, enum values
    /// whose variant no longer exists (reset to the field's default), a type
    /// that gained a string field and so lost its components.
    pub warnings: Vec<String>,
}

impl MigrationReport {
    /// Whether the snapshot fitted this world exactly.
    pub fn is_exact(&self) -> bool {
        self.migrated.is_empty()
            && self.added.is_empty()
            && self.removed.is_empty()
            && self.dropped.is_empty()
            && self.warnings.is_empty()
    }
}

fn decode_scope(byte: u8) -> Result<StateScope> {
    match byte {
        0 => Ok(StateScope::Sim),
        1 => Ok(StateScope::Session),
        other => Err(bad(format!("unknown state scope {other}"))),
    }
}

/// One type of the snapshot's type table.
pub(crate) struct SnapType {
    pub(crate) name: String,
    pub(crate) hash: u64,
    pub(crate) scope: StateScope,
    /// The snapshot's own field table.
    pub(crate) schema: Schema,
    /// Packed size of each field, from the field table.
    pub(crate) sizes: Vec<usize>,
}

impl SnapType {
    fn size(&self) -> usize {
        self.sizes.iter().sum()
    }
}

pub(crate) struct SnapArchetype<'a> {
    /// Snapshot type indices in stored order.
    pub(crate) stored: Vec<usize>,
    pub(crate) entities: Vec<Entity>,
    /// Per stored type, per field: `rows × size` bytes.
    pub(crate) columns: Vec<Vec<&'a [u8]>>,
}

/// One event queue: snapshot type, current events, pending events.
pub(crate) type Queue<'a> = (usize, Vec<&'a [u8]>, Vec<&'a [u8]>);

/// A snapshot read and validated, its types not yet mapped onto this world.
pub(crate) struct Parsed<'a> {
    pub(crate) types: Vec<SnapType>,
    pub(crate) alloc: HandleAllocator,
    pub(crate) slot_count: usize,
    pub(crate) archetypes: Vec<SnapArchetype<'a>>,
    pub(crate) resources: Vec<(usize, &'a [u8])>,
    pub(crate) events: Vec<Queue<'a>>,
    pub(crate) names: Vec<(Entity, String)>,
    /// Sparse ZST tag bitsets: snapshot type index and live u64 words.
    pub(crate) tags: Vec<(usize, Vec<u64>)>,
    /// State blocks: name, scope, saved bytes.
    pub(crate) blocks: Vec<(&'a str, StateScope, &'a [u8])>,
    /// The system that took a mid-tick snapshot.
    pub(crate) resume: Option<&'a str>,
    /// A selection: the types an entity had to carry to be
    /// selected. Its allocator is empty and its entities are the saved ids.
    pub(crate) selection: Option<Vec<usize>>,
}

impl Parsed<'_> {
    /// Whether the snapshot holds data of its type `t`: a row of an
    /// archetype storing it, a resource value, or a current or pending
    /// event. The format keeps no per-type counts, so this reads the parsed
    /// rows. A type it holds nothing of cannot be misread whatever its
    /// layout, so a restore takes this world's layout for it.
    fn holds(&self, t: usize) -> bool {
        self.archetypes
            .iter()
            .any(|a| !a.entities.is_empty() && a.stored.contains(&t))
            || self.resources.iter().any(|&(r, _)| r == t)
            || self
                .events
                .iter()
                .any(|(e, current, pending)| *e == t && !(current.is_empty() && pending.is_empty()))
    }
}

fn not_registered(name: &str) -> Error {
    Error::new(
        ErrorKind::NotFound,
        format!("snapshot: type '{name}' is not registered in this world"),
    )
}

fn other_layout(name: &str) -> Error {
    Error::new(
        ErrorKind::Schema,
        format!("snapshot: type '{name}' has a different layout in this world"),
    )
}

/// Whether `now` only adds fields to `saved`: every saved field is still
/// there, of the same type (an enum with the same variants), and there is
/// at least one more.
pub(crate) fn only_added(saved: &Schema, now: &Schema) -> bool {
    now.fields.len() > saved.fields.len()
        && saved.fields.iter().all(|s| {
            now.fields
                .iter()
                .find(|f| f.name == s.name)
                .is_some_and(|f| f.ty == s.ty && f.variants == s.variants)
        })
}

/// How a saved type's fields differ from this world's: ` (Game.coins
/// added; Game.gold removed; Game.speed f32 -> f64)`, empty when only the
/// metadata differs.
pub(crate) fn layout_difference(saved: &Schema, now: &Schema) -> String {
    let mut parts = Vec::new();
    let added: Vec<String> = now
        .fields
        .iter()
        .filter(|f| !saved.fields.iter().any(|s| s.name == f.name))
        .map(|f| format!("{}.{}", now.name, f.name))
        .collect();
    let removed: Vec<String> = saved
        .fields
        .iter()
        .filter(|s| !now.fields.iter().any(|f| f.name == s.name))
        .map(|s| format!("{}.{}", now.name, s.name))
        .collect();
    if !added.is_empty() {
        parts.push(format!("{} added", added.join(", ")));
    }
    if !removed.is_empty() {
        parts.push(format!("{} removed", removed.join(", ")));
    }
    for f in &now.fields {
        if let Some(s) = saved.fields.iter().find(|s| s.name == f.name) {
            if s.ty != f.ty {
                parts.push(format!(
                    "{}.{} {} -> {}",
                    now.name,
                    f.name,
                    s.ty.name(),
                    f.ty.name()
                ));
            } else if s.variants != f.variants {
                parts.push(format!("{}.{}'s variants changed", now.name, f.name));
            }
        }
    }
    if parts.is_empty() {
        let order = saved
            .fields
            .iter()
            .map(|f| &f.name)
            .ne(now.fields.iter().map(|f| &f.name));
        if order {
            parts.push(format!("{}'s fields are in another order", now.name));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join("; "))
    }
}

/// The resources section: `u32 n, n × { u32 type, str bytes }`.
fn read_resources<'a>(
    r: &mut ByteReader<'a>,
    types: &[SnapType],
) -> Result<Vec<(usize, &'a [u8])>> {
    let resource_count = r.count(8)?;
    let mut resources: Vec<(usize, &[u8])> = Vec::with_capacity(resource_count);
    for _ in 0..resource_count {
        let t = r.length()?;
        if t >= types.len() {
            return Err(bad(format!("type index {t} out of range")));
        }
        let data = r.sized()?;
        if data.len() != types[t].size() {
            return Err(bad(format!(
                "resource '{}' is {} bytes, its layout {}",
                types[t].name,
                data.len(),
                types[t].size()
            )));
        }
        if resources.iter().any(|(u, _)| *u == t) {
            return Err(bad(format!("resource '{}' appears twice", types[t].name)));
        }
        resources.push((t, data));
    }
    Ok(resources)
}

/// The rest of a selection after its type table: the filter, the
/// archetypes (any entity ids, each once), the resources and the names.
fn parse_selection<'a>(mut r: ByteReader<'a>, types: Vec<SnapType>) -> Result<Parsed<'a>> {
    let type_at = |i: usize| -> Result<usize> {
        if i < types.len() {
            Ok(i)
        } else {
            Err(bad(format!("type index {i} out of range")))
        }
    };
    let k = r.count(4)?;
    let mut filter = Vec::with_capacity(k);
    for _ in 0..k {
        filter.push(type_at(r.length()?)?);
    }
    let arch_count = r.count(8)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut ids = std::collections::BTreeSet::new();
    let mut archetypes = Vec::with_capacity(arch_count);
    for a in 0..arch_count {
        let k = r.count(4)?;
        let mut stored = Vec::with_capacity(k);
        for _ in 0..k {
            stored.push(type_at(r.length()?)?);
        }
        let mut sorted = stored.clone();
        og_core::sort::sort(&mut sorted);
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return Err(bad(format!("archetype {a} repeats a type")));
        }
        let rows = r.count(8)?;
        let mut entities = Vec::with_capacity(rows);
        for _ in 0..rows {
            let e = Entity(RawHandle::from_bits(r.u64()?));
            if e.to_bits() == 0 || !seen.insert(e.index()) {
                return Err(bad(format!("entity {e} appears twice, or is 0")));
            }
            ids.insert(e);
            entities.push(e);
        }
        let mut columns = Vec::with_capacity(k);
        for &t in &stored {
            let mut fields = Vec::with_capacity(types[t].sizes.len());
            for &size in &types[t].sizes {
                let len = rows
                    .checked_mul(size)
                    .ok_or_else(|| bad("column size overflows"))?;
                fields.push(r.take(len)?);
            }
            columns.push(fields);
        }
        archetypes.push(SnapArchetype {
            stored,
            entities,
            columns,
        });
    }
    let resources = read_resources(&mut r, &types)?;
    let n = r.count(12)?;
    let mut names: Vec<(Entity, String)> = Vec::with_capacity(n);
    for _ in 0..n {
        let e = Entity(RawHandle::from_bits(r.u64()?));
        let name = r.str()?;
        if !ids.contains(&e) {
            return Err(bad(format!(
                "name '{name}' belongs to {e}, which is not selected"
            )));
        }
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(bad(format!("an entity name of {} bytes", name.len())));
        }
        if names.last().is_some_and(|(last, _)| *last >= e) {
            return Err(bad("names are not in entity order, or an entity has two"));
        }
        if names.iter().any(|(_, n)| n == name) {
            return Err(bad(format!("name '{name}' appears twice")));
        }
        names.push((e, name.to_owned()));
    }
    if !r.is_done() {
        return Err(bad(format!("{} trailing bytes", r.remaining())));
    }
    Ok(Parsed {
        types,
        alloc: HandleAllocator::default(),
        slot_count: 0,
        archetypes,
        resources,
        events: Vec::new(),
        names,
        tags: Vec::new(),
        blocks: Vec::new(),
        resume: None,
        selection: Some(filter),
    })
}

/// [`parse_any`] of a whole world's snapshot: a selection is refused.
fn parse<'a>(registry: &Registry, bytes: &'a [u8]) -> Result<Parsed<'a>> {
    let parsed = parse_any(registry, bytes)?;
    if parsed.selection.is_some() {
        return Err(Error::new(
            ErrorKind::Invalid,
            "snapshot: a selection (World::snapshot_selection), not a whole world: restore it with World::restore_selection",
        ));
    }
    Ok(parsed)
}

/// The names of the types a snapshot's (or a selection's) type table
/// lists, in its order, without reading the rest: a host registers a type
/// it registers lazily before restoring a snapshot that holds it.
pub fn snapshot_type_names(bytes: &[u8]) -> Result<Vec<String>> {
    let mut r = ByteReader::new(bytes, "snapshot");
    if r.take(4)? != MAGIC {
        return Err(bad("not a world snapshot (magic)"));
    }
    r.build_identity()?;
    r.bool()?; // Whole world or selection; both carry the current type table.
    let n = r.count(12)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(r.str()?.to_owned());
        r.u64()?;
        decode_scope(r.u8()?)?;
        {
            for _ in 0..r.count(12)? {
                r.sized()?;
                r.sized()?;
                for _ in 0..r.count(4)? {
                    r.sized()?;
                }
            }
        }
    }
    Ok(out)
}

/// Reads and validates a whole-world snapshot or a selection.
pub(crate) fn parse_any<'a>(_registry: &Registry, bytes: &'a [u8]) -> Result<Parsed<'a>> {
    let mut r = ByteReader::new(bytes, "snapshot");
    if r.take(4)? != MAGIC {
        return Err(bad("not a world snapshot (magic)"));
    }
    r.build_identity()?;
    let selection = r.bool()?;

    let type_count = r.count(12)?;
    let mut types: Vec<SnapType> = Vec::with_capacity(type_count);
    for _ in 0..type_count {
        let name = r.str()?.to_owned();
        let hash = r.u64()?;
        let scope = decode_scope(r.u8()?)?;
        let (schema, sizes) = {
            let n = r.count(12)?;
            let mut fields = Vec::with_capacity(n);
            for _ in 0..n {
                let fname = r.str()?;
                let tname = r.str()?;
                let ty = field_type(tname).ok_or_else(|| {
                    bad(format!("field '{name}.{fname}' has unknown type '{tname}'"))
                })?;
                let k = r.count(4)?;
                let mut variants = Vec::with_capacity(k);
                for _ in 0..k {
                    variants.push(r.str()?.to_owned());
                }
                let mut f = FieldSchema::new(fname, ty);
                f.variants = variants;
                fields.push(f);
            }
            let schema = Schema {
                name: name.clone(),
                doc: String::new(),
                fields,
            };
            if schema.layout_hash() != hash {
                return Err(bad(format!(
                    "the field table of '{name}' does not match its layout hash"
                )));
            }
            let sizes = schema.fields.iter().map(|f| f.ty.size()).collect();
            (schema, sizes)
        };
        if types.iter().any(|t| t.name == name) {
            return Err(bad(format!("type '{name}' appears twice")));
        }
        types.push(SnapType {
            name,
            hash,
            scope,
            schema,
            sizes,
        });
    }
    let type_count = types.len();
    let type_at = |i: usize| -> Result<usize> {
        if i < type_count {
            Ok(i)
        } else {
            Err(bad(format!("type index {i} out of range")))
        }
    };

    if selection {
        return parse_selection(r, types);
    }

    // Entity allocator.
    let slot_count = r.count(5)?;
    let mut slots = Vec::with_capacity(slot_count);
    for _ in 0..slot_count {
        let generation = r.length()? as u32;
        let alive = match r.u8()? {
            0 => false,
            1 => true,
            v => return Err(bad(format!("slot liveness byte {v}"))),
        };
        slots.push(SlotState { generation, alive });
    }
    let free_count = r.count(4)?;
    let mut free = Vec::with_capacity(free_count);
    for _ in 0..free_count {
        free.push(r.length()? as u32);
    }
    let alloc = HandleAllocator::from_parts(&slots, &free).map_err(|e| bad(e.reason()))?;

    // Archetypes, in creation order.
    let arch_count = r.count(8)?;
    if arch_count == 0 {
        return Err(bad("no archetypes (the empty archetype is always present)"));
    }
    let mut seen = vec![false; slot_count];
    let mut archetypes = Vec::with_capacity(arch_count);
    let mut placed = 0usize;
    for a in 0..arch_count {
        let k = r.count(4)?;
        let mut stored = Vec::with_capacity(k);
        for _ in 0..k {
            stored.push(type_at(r.length()?)?);
        }
        let mut sorted = stored.clone();
        og_core::sort::sort(&mut sorted);
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return Err(bad(format!("archetype {a} repeats a type")));
        }
        if (a == 0) != stored.is_empty() {
            return Err(bad("archetype 0 must be the empty archetype, and only it"));
        }
        let rows = r.count(8)?;
        let mut entities = Vec::with_capacity(rows);
        for _ in 0..rows {
            let e = Entity(RawHandle::from_bits(r.u64()?));
            if !alloc.is_alive(e.0) {
                return Err(bad(format!(
                    "archetype {a} holds entity {e}, which is not alive"
                )));
            }
            let s = &mut seen[e.index() as usize];
            if *s {
                return Err(bad(format!("entity {e} appears twice")));
            }
            *s = true;
            entities.push(e);
        }
        placed += rows;
        let mut columns = Vec::with_capacity(k);
        for &t in &stored {
            let mut fields = Vec::with_capacity(types[t].sizes.len());
            for &size in &types[t].sizes {
                let len = rows
                    .checked_mul(size)
                    .ok_or_else(|| bad("column size overflows"))?;
                fields.push(r.take(len)?);
            }
            columns.push(fields);
        }
        archetypes.push(SnapArchetype {
            stored,
            entities,
            columns,
        });
    }
    if placed != alloc.len() {
        return Err(bad(format!(
            "{} entities are alive but {placed} are stored",
            alloc.len()
        )));
    }

    let resources = read_resources(&mut r, &types)?;

    // Events.
    let queue_count = r.count(12)?;
    let mut events: Vec<Queue<'_>> = Vec::with_capacity(queue_count);
    for _ in 0..queue_count {
        let t = type_at(r.length()?)?;
        if events.iter().any(|(u, _, _)| *u == t) {
            return Err(bad(format!(
                "event queue '{}' appears twice",
                types[t].name
            )));
        }
        let size = types[t].size();
        let mut lists: [Vec<&[u8]>; 2] = [Vec::new(), Vec::new()];
        for list in &mut lists {
            let n = r.count(size)?;
            if size == 0 && n > 1 << 24 {
                return Err(bad(format!("{n} field-less events")));
            }
            for _ in 0..n {
                list.push(r.take(size)?);
            }
        }
        let [current, pending] = lists;
        events.push((t, current, pending));
    }

    // Entity names.
    let mut names: Vec<(Entity, String)> = Vec::new();
    {
        let n = r.count(12)?;
        for _ in 0..n {
            let e = Entity(RawHandle::from_bits(r.u64()?));
            let name = r.str()?;
            if !alloc.is_alive(e.0) {
                return Err(bad(format!(
                    "name '{name}' belongs to {e}, which is not alive"
                )));
            }
            if name.is_empty() || name.len() > MAX_NAME {
                return Err(bad(format!("an entity name of {} bytes", name.len())));
            }
            if names.last().is_some_and(|(last, _)| *last >= e) {
                return Err(bad("names are not in entity order, or an entity has two"));
            }
            if names.iter().any(|(_, n)| n == name) {
                return Err(bad(format!("name '{name}' appears twice")));
            }
            names.push((e, name.to_owned()));
        }
    }
    // Sparse ZST tag bitsets.
    let mut tags: Vec<(usize, Vec<u64>)> = Vec::new();
    {
        let n = r.count(8)?;
        for _ in 0..n {
            let t = type_at(r.length()?)?;
            let word_count = r.count(8)?;
            let mut words = Vec::with_capacity(word_count);
            for _ in 0..word_count {
                words.push(r.u64()?);
            }
            tags.push((t, words));
        }
    }
    let mut blocks: Vec<(&str, StateScope, &[u8])> = Vec::new();
    {
        let n = r.count(9)?;
        for _ in 0..n {
            let name = r.str()?;
            let scope = decode_scope(r.u8()?)?;
            if blocks.iter().any(|(b, ..)| *b == name) {
                return Err(bad(format!("state block '{name}' appears twice")));
            }
            blocks.push((name, scope, r.sized()?));
        }
    }
    let resume = r.str()?;
    let resume = (!resume.is_empty()).then_some(resume);
    if !r.is_done() {
        return Err(bad(format!("{} trailing bytes", r.remaining())));
    }
    Ok(Parsed {
        types,
        alloc,
        slot_count,
        archetypes,
        resources,
        events,
        names,
        tags,
        blocks,
        resume,
        selection: None,
    })
}

/// Where a restored world's next step starts: after the system that took
/// a mid-tick snapshot. `None` for a snapshot between ticks; refused for a
/// system this world does not schedule (dropped, with a warning, when
/// `report` is given: the restored world starts the next tick afresh).
fn resume_at(
    world: &World,
    resume: Option<&str>,
    report: Option<&mut MigrationReport>,
) -> Result<Option<usize>> {
    let Some(name) = resume else {
        return Ok(None);
    };
    match world.systems.iter().position(|s| s.name == name) {
        Some(i) => Ok(Some(i + 1)),
        None => match report {
            Some(r) => {
                r.warnings.push(format!(
                    "the snapshot was taken inside system {name}, which this world does not schedule; it starts the next tick afresh"
                ));
                Ok(None)
            }
            None => Err(Error::new(
                ErrorKind::NotFound,
                format!(
                    "snapshot: it was taken inside system '{name}', which this world does not schedule, so the rest of that tick cannot run"
                ),
            )),
        },
    }
}

enum BlockAction {
    Apply(Option<Box<dyn Any + Send>>),
    Keep,
}

/// Each block's decoded state from a snapshot. A `StateScope::Session` block
/// absent from a `SimOnly` snapshot keeps its live session state.
fn decode_blocks(
    blocks: &[Block],
    saved: &[(&str, StateScope, &[u8])],
    mut report: Option<&mut MigrationReport>,
) -> Result<Vec<BlockAction>> {
    for (name, _, _) in saved {
        if *name != crate::reactive::BLOCK && !blocks.iter().any(|b| b.name == *name) {
            match report.as_deref_mut() {
                Some(r) => r.dropped.push(format!("state block {name}")),
                None => {
                    return Err(Error::new(
                        ErrorKind::NotFound,
                        format!("snapshot: state block '{name}' is not added to this world"),
                    ));
                }
            }
        }
    }
    blocks
        .iter()
        .map(|b| match saved.iter().find(|(n, ..)| *n == b.name) {
            Some((_, _, bytes)) => b
                .block
                .decode(bytes)
                .map(|d| BlockAction::Apply(Some(d)))
                .map_err(|e| e.context(format!("snapshot: state block '{}'", b.name))),
            None if b.block.scope() == StateScope::Session => Ok(BlockAction::Keep),
            None => {
                if let Some(r) = report.as_deref_mut() {
                    r.warnings.push(format!(
                        "state block {} is not in the snapshot; it starts empty",
                        b.name
                    ));
                }
                Ok(BlockAction::Apply(None))
            }
        })
        .collect()
}

/// Where one field of this world's type comes from.
#[derive(Clone, Debug)]
enum Source {
    /// The snapshot field with this index, byte for byte.
    Copy(usize),
    /// The snapshot enum field with this index, its indices mapped by
    /// variant name (`None`: the variant is gone, use the default).
    Enum(usize, Vec<Option<u32>>),
    /// The snapshot string field with this index, of another capacity:
    /// its text when it fits, else the default (empty).
    Text(usize),
    /// The snapshot list field with this index, of another capacity (the
    /// same element type): its elements when they fit, else the default
    /// (empty). Never truncated.
    List(usize),
    /// The field's default.
    Default,
}

/// How one snapshot type becomes one of this world's types.
pub(crate) struct Plan {
    pub(crate) target: SchemaId,
    /// `None`: the layouts are identical, copy everything.
    fields: Option<Vec<Source>>,
    /// Byte ranges of the snapshot type's fields.
    source_ranges: Vec<std::ops::Range<usize>>,
    /// The snapshot type's field types.
    source_types: Vec<FieldType>,
    /// This world's field types.
    types: Vec<FieldType>,
    /// Default bytes of each of this world's fields.
    defaults: Vec<Vec<u8>>,
}

impl Plan {
    fn mapped_enum(&self, k: usize, map: &[Option<u32>], raw: &[u8], out: &mut Vec<u8>) {
        let i = u32::from_le_bytes(raw.try_into().expect("an enum is 4 bytes"));
        match map.get(i as usize).copied().flatten() {
            Some(j) => out.extend_from_slice(&j.to_le_bytes()),
            None => out.extend_from_slice(&self.defaults[k]),
        }
    }

    /// A string of another capacity as field `k`: its text, zero-padded,
    /// or the default when the text does not fit.
    fn text(&self, k: usize, raw: &[u8], out: &mut Vec<u8>) {
        let size = self.defaults[k].len();
        let text = og_core::unpack_str(raw).as_bytes();
        if text.len() <= size {
            out.extend_from_slice(text);
            out.resize(out.len() + size - text.len(), 0);
        } else {
            out.extend_from_slice(&self.defaults[k]);
        }
    }

    /// A list of another capacity as field `k`: its count lane and
    /// elements, zero-padded, or the default when it holds more than fit.
    fn list(&self, k: usize, f: usize, raw: &[u8], out: &mut Vec<u8>) {
        let (ty, size) = (self.types[k], self.defaults[k].len());
        let lane = ty.scalar().size();
        match og_core::list_len(self.source_types[f], raw) {
            Some(n) if lane * (n + 1) <= size => {
                out.extend_from_slice(&raw[..lane * (n + 1)]);
                out.resize(out.len() + size - lane * (n + 1), 0);
            }
            _ => out.extend_from_slice(&self.defaults[k]),
        }
    }

    /// One packed value of the snapshot type as this world's type.
    pub(crate) fn convert(&self, value: &[u8], out: &mut Vec<u8>) {
        let Some(fields) = &self.fields else {
            out.extend_from_slice(value);
            return;
        };
        for (k, source) in fields.iter().enumerate() {
            match source {
                Source::Copy(f) => out.extend_from_slice(&value[self.source_ranges[*f].clone()]),
                Source::Enum(f, map) => {
                    self.mapped_enum(k, map, &value[self.source_ranges[*f].clone()], out)
                }
                Source::Text(f) => self.text(k, &value[self.source_ranges[*f].clone()], out),
                Source::List(f) => self.list(k, *f, &value[self.source_ranges[*f].clone()], out),
                Source::Default => out.extend_from_slice(&self.defaults[k]),
            }
        }
    }

    /// Field `k` of this world's type for `rows` rows, from the snapshot
    /// type's columns.
    fn column(&self, k: usize, rows: usize, columns: &[&[u8]], out: &mut Vec<u8>) {
        match self.fields.as_ref().map(|f| &f[k]) {
            None => out.extend_from_slice(columns[k]),
            Some(Source::Copy(f)) => out.extend_from_slice(columns[*f]),
            Some(Source::Enum(f, map)) => {
                for raw in columns[*f].as_chunks::<4>().0 {
                    self.mapped_enum(k, map, raw, out);
                }
            }
            Some(Source::Text(f)) => {
                let n = self.source_ranges[*f].len();
                for raw in columns[*f].chunks_exact(n) {
                    self.text(k, raw, out);
                }
            }
            Some(Source::List(f)) => {
                let n = self.source_ranges[*f].len();
                for raw in columns[*f].chunks_exact(n) {
                    self.list(k, *f, raw, out);
                }
            }
            Some(Source::Default) => {
                for _ in 0..rows {
                    out.extend_from_slice(&self.defaults[k]);
                }
            }
        }
    }
}

pub(crate) fn plan(
    registry: &Registry,
    t: &SnapType,
    target: SchemaId,
    report: &mut MigrationReport,
) -> Result<Plan> {
    let info = registry.info(target);
    let mut offset = 0;
    let source_ranges = t
        .sizes
        .iter()
        .map(|&n| {
            offset += n;
            offset - n..offset
        })
        .collect();
    let defaults = info
        .schema
        .fields
        .iter()
        .map(FieldSchema::default_bytes)
        .collect();
    let types = info.schema.fields.iter().map(|f| f.ty).collect();
    let source_types = t.schema.fields.iter().map(|f| f.ty).collect();
    if info.layout_hash == t.hash {
        return Ok(Plan {
            target,
            fields: None,
            source_ranges,
            source_types,
            types,
            defaults,
        });
    }
    let snap = &t.schema;
    report.migrated.push(t.name.clone());
    let mut fields = Vec::with_capacity(info.schema.fields.len());
    for f in &info.schema.fields {
        let at = format!("{}.{}", t.name, f.name);
        let source = match snap.field_index(&f.name) {
            None => {
                report.added.push(at);
                Source::Default
            }
            Some(i)
                if snap.fields[i].ty.is_string()
                    && f.ty.is_string()
                    && snap.fields[i].ty != f.ty =>
            {
                if snap.fields[i].ty.size() > f.ty.size() {
                    report.warnings.push(format!(
                        "{at} changed from {} to {}; a text longer than {} bytes starts empty",
                        snap.fields[i].ty.name(),
                        f.ty.name(),
                        f.ty.size()
                    ));
                }
                Source::Text(i)
            }
            Some(i)
                if snap.fields[i].ty.is_list()
                    && f.ty.is_list()
                    && snap.fields[i].ty.scalar() == f.ty.scalar()
                    && snap.fields[i].ty != f.ty =>
            {
                if snap.fields[i].ty.lanes() > f.ty.lanes() {
                    report.warnings.push(format!(
                        "{at} changed from {} to {}; a list longer than {} starts empty",
                        snap.fields[i].ty.name(),
                        f.ty.name(),
                        f.ty.lanes() - 1
                    ));
                }
                Source::List(i)
            }
            Some(i) if snap.fields[i].ty != f.ty => {
                report.warnings.push(format!(
                    "{at} changed type from {} to {}; it starts at its default",
                    snap.fields[i].ty.name(),
                    f.ty.name()
                ));
                report.removed.push(at.clone());
                report.added.push(at);
                Source::Default
            }
            Some(i) if f.ty == FieldType::Enum && snap.fields[i].variants != f.variants => {
                let map: Vec<Option<u32>> = snap.fields[i]
                    .variants
                    .iter()
                    .map(|v| f.variants.iter().position(|w| w == v).map(|j| j as u32))
                    .collect();
                let gone: Vec<&str> = snap.fields[i]
                    .variants
                    .iter()
                    .zip(&map)
                    .filter(|(_, m)| m.is_none())
                    .map(|(v, _)| v.as_str())
                    .collect();
                if !gone.is_empty() {
                    report.warnings.push(format!(
                        "{at}: variant(s) {} no longer exist; values holding them start at the default",
                        gone.join(", ")
                    ));
                }
                Source::Enum(i, map)
            }
            Some(i) => Source::Copy(i),
        };
        fields.push(source);
    }
    for f in &snap.fields {
        if info.schema.field_index(&f.name).is_none() {
            report.removed.push(format!("{}.{}", t.name, f.name));
        }
    }
    Ok(Plan {
        target,
        fields: Some(fields),
        source_ranges,
        source_types,
        types,
        defaults,
    })
}

fn resource_value(registry: &Registry, id: SchemaId, data: &[u8]) -> Result<ResourceValue> {
    let info = registry.info(id);
    Ok(match &info.rust {
        Some(rust) => ResourceValue::Typed((rust.decode)(&info.layout, data)?),
        None => ResourceValue::Raw(data.to_vec()),
    })
}

/// The restored state, committed only once all of it is built.
struct State {
    alloc: HandleAllocator,
    locations: Vec<Location>,
    archetypes: Vec<Archetype>,
    by_types: BTreeMap<Vec<SchemaId>, u32>,
    resources: Vec<Option<crate::world::ResourceCell>>,
    events: Vec<RefCell<EventQueue>>,
    names: Vec<(Entity, String)>,
    /// Sparse ZST tag bitsets restored into `World::tags`.
    tags: Vec<(SchemaId, Vec<u64>)>,
    /// Per state block, in added order.
    blocks: Vec<BlockAction>,
    /// The reactive block (`reactive`), when the snapshot had one.
    reactive: Option<crate::reactive::SavedReactive>,
    /// The system the next step starts at (a mid-tick snapshot).
    resume: Option<usize>,
}

impl World {
    /// The snapshot writer. `running` is the system taking the snapshot
    /// ([`crate::SystemContext::snapshot`]): a column it holds mutably is
    /// read as it is, and the snapshot resumes after it. Otherwise a world
    /// restored mid-tick and not stepped since resumes where it would.
    fn write_columns(&self, running: Option<&str>, mode: SnapshotMode) -> Vec<u8> {
        let unguarded = running.is_some();
        let sim_only = mode == SnapshotMode::SimOnly;
        let include_type =
            |id: SchemaId| -> bool { !sim_only || self.registry.info(id).scope == StateScope::Sim };
        let resume = running.or_else(|| {
            self.resume
                .and_then(|k| k.checked_sub(1))
                .and_then(|i| self.systems.get(i))
                .map(|s| s.name.as_str())
        });
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.bytes(MAGIC);
        w.build_identity();
        w.bool(false);

        let mut type_map: Vec<Option<usize>> = Vec::with_capacity(self.registry.len());
        let mut included_types = 0usize;
        for (i, t) in self.registry.types.iter().enumerate() {
            if !sim_only || t.scope == StateScope::Sim {
                type_map.push(Some(included_types));
                included_types += 1;
            } else {
                let _ = i;
                type_map.push(None);
            }
        }
        w.length(included_types);
        for t in &self.registry.types {
            if sim_only && t.scope != StateScope::Sim {
                continue;
            }
            w.sized(t.schema.name.as_bytes());
            w.u64(t.layout_hash);
            w.u8(t.scope as u8);
            w.length(t.schema.fields.len());
            for f in &t.schema.fields {
                w.sized(f.name.as_bytes());
                w.sized(f.ty.name().as_bytes());
                w.length(f.variants.len());
                for v in &f.variants {
                    w.sized(v.as_bytes());
                }
            }
        }

        let entities = self.entities.borrow();
        let pending = |i: usize| {
            unguarded
                && entities
                    .locations
                    .get(i)
                    .is_some_and(|l| l.archetype == PENDING)
        };
        w.length(entities.alloc.slot_count());
        let mut freed = Vec::new();
        for (i, slot) in entities.alloc.slots().enumerate() {
            if slot.alive && pending(i) {
                w.length(slot.generation as usize + 1);
                w.u8(0);
                if slot.generation + 1 < og_core::handle::RETIRED_GENERATION {
                    freed.push(i);
                }
            } else {
                w.length(slot.generation as usize);
                w.u8(u8::from(slot.alive));
            }
        }
        w.length(entities.alloc.free_list().len() + freed.len());
        for &i in entities.alloc.free_list() {
            w.length(i as usize);
        }
        for i in freed.into_iter().rev() {
            w.length(i);
        }

        w.length(self.archetypes.len());
        for arch in &self.archetypes {
            let kept_count = arch.types.iter().filter(|&&id| include_type(id)).count();
            w.length(kept_count);
            for &id in &arch.types {
                if let Some(mapped) = type_map[id.0 as usize] {
                    w.length(mapped);
                }
            }
            w.length(arch.len());
            for e in &arch.entities {
                w.u64(e.to_bits());
            }
            for (pos, &id) in arch.types.iter().enumerate() {
                if !include_type(id) {
                    continue;
                }
                for c_idx in arch.columns_of(pos) {
                    let c = &arch.columns[c_idx];
                    match c.try_borrow() {
                        Ok(col) => w.bytes(col.bytes()),
                        Err(_) if unguarded => {
                            // SAFETY: only the running system holds a column
                            // mutably (its typed views), and it is not running
                            // while this does.
                            w.bytes(unsafe { &*c.as_ptr() }.bytes());
                        }
                        Err(_) => panic!("a column is borrowed outside a system"),
                    }
                }
            }
        }

        let present: Vec<(usize, usize)> = (0..self.resources.len())
            .filter_map(|i| {
                self.resources[i]
                    .is_some()
                    .then(|| type_map[i].map(|m| (i, m)))
                    .flatten()
            })
            .collect();
        w.length(present.len());
        for (i, mapped) in present {
            let id = SchemaId(i as u32);
            let value = self.resources[i].as_ref().expect("present").borrow();
            let bytes = resource_to_bytes(&self.registry, id, &value)
                .expect("resources were validated against their layout on insert");
            w.length(mapped);
            w.sized(&bytes);
        }

        let queues: Vec<(usize, usize)> = (0..self.events.len())
            .filter_map(|i| {
                let mapped = type_map[i]?;
                let q = self.events[i].borrow();
                (!q.current.is_empty() || !q.pending.is_empty()).then_some((i, mapped))
            })
            .collect();
        w.length(queues.len());
        for (i, mapped) in queues {
            let q = self.events[i].borrow();
            w.length(mapped);
            for list in [&q.current, &q.pending] {
                w.length(list.len());
                for e in list.iter() {
                    w.bytes(e);
                }
            }
        }

        w.length(self.names.len());
        for (e, name) in &self.names {
            w.u64(e.to_bits());
            w.sized(name.as_bytes());
        }

        let live_tags: Vec<(usize, &[u64])> = self
            .tags
            .iter_sets()
            .filter_map(|(id, words)| {
                let mapped = type_map[id.0 as usize]?;
                let live = words
                    .iter()
                    .rposition(|&x| x != 0)
                    .map_or(0, |last| last + 1);
                (live > 0).then_some((mapped, &words[..live]))
            })
            .collect();
        w.length(live_tags.len());
        for (mapped, words) in live_tags {
            w.length(mapped);
            w.length(words.len());
            for &word in words {
                w.u64(word);
            }
        }

        let reactive = self.reactive.enabled();
        let kept_blocks = self
            .blocks
            .iter()
            .filter(|b| !sim_only || b.block.scope() == StateScope::Sim)
            .count();
        w.length(kept_blocks + usize::from(reactive));
        let mut saved = Vec::new();
        for b in &self.blocks {
            if sim_only && b.block.scope() != StateScope::Sim {
                continue;
            }
            saved.clear();
            b.block
                .save(&mut saved)
                .expect("in-memory Vec<u8> write is infallible");
            w.sized(b.name.as_bytes());
            w.u8(b.block.scope() as u8);
            w.sized(&saved);
        }
        if reactive {
            w.sized(crate::reactive::BLOCK.as_bytes());
            w.u8(StateScope::Sim as u8);
            w.sized(&self.save_reactive(unguarded));
        }

        w.sized(resume.unwrap_or_default().as_bytes());
        out
    }

    /// The whole world as current bytes, including state blocks. See the
    /// module docs for what is included.
    pub fn snapshot(&self) -> Vec<u8> {
        self.write_columns(None, SnapshotMode::Full)
    }

    /// [`Self::snapshot`] from inside a running system, whose columns its
    /// host holds while it runs ([`crate::SystemContext::snapshot`]).
    pub(crate) fn snapshot_in_system(&self, system: &str) -> Vec<u8> {
        self.write_columns(Some(system), SnapshotMode::Full)
    }

    /// Whether [`Self::restore`] (or, with `migrate`, [`Self::restore_migrating`])
    /// would take `bytes`, without changing anything: the same refusals,
    /// a type of another layout naming the fields that differ.
    pub fn check_snapshot(&self, bytes: &[u8], migrate: bool) -> Result<()> {
        self.check_snapshot_replacing(bytes, migrate, &[], &|_| false)
            .map(|_| ())
    }

    /// [`Self::check_snapshot`] for a caller that overwrites the types
    /// `replaced` names after the restore (a save's host session: the
    /// input it keeps): those may have another layout without a refusal.
    /// A type `grown` accepts (a host's own records, whose new fields have
    /// declared defaults) may also have fields this world added since the
    /// snapshot, each of its saved fields still here with its type: the
    /// restore gives the added ones their defaults. Answers whether one of
    /// either differed, so the restore must be [`Self::restore_migrating`]
    /// (which, for every other type, then equals [`Self::restore`]).
    pub fn check_snapshot_replacing(
        &self,
        bytes: &[u8],
        migrate: bool,
        replaced: &[&str],
        grown: &dyn Fn(&str) -> bool,
    ) -> Result<bool> {
        let parsed = parse(&self.registry, bytes)?;
        if migrate {
            let mut report = MigrationReport::default();
            for t in &parsed.types {
                if let Ok(id) = self.registry.id_by_name(&t.name) {
                    plan(&self.registry, t, id, &mut report)?;
                }
            }
            decode_blocks(&self.blocks, &parsed.blocks, Some(&mut report))?;
            self.saved_reactive(&parsed, Some(&mut report))?;
            return Ok(!report.is_exact());
        }
        resume_at(self, parsed.resume, None)?;
        let mut differs = false;
        for (i, t) in parsed.types.iter().enumerate() {
            let id = self
                .registry
                .id_by_name(&t.name)
                .map_err(|_| not_registered(&t.name))?;
            let info = self.registry.info(id);
            if info.layout_hash != t.hash && !parsed.holds(i) {
                // Nothing of it saved: nothing to misread (Parsed::holds).
            } else if info.layout_hash != t.hash
                && (replaced.contains(&t.name.as_str())
                    || grown(&t.name) && only_added(&t.schema, &info.schema))
            {
                differs = true;
            } else if info.layout_hash != t.hash {
                let detail = layout_difference(&t.schema, &info.schema);
                return Err(Error::new(
                    ErrorKind::Schema,
                    format!(
                        "snapshot: type '{}' has a different layout in this world{detail}",
                        t.name
                    ),
                ));
            }
        }
        decode_blocks(&self.blocks, &parsed.blocks, None)?;
        self.saved_reactive(&parsed, None)?;
        Ok(differs)
    }

    /// Snapshots the world filtered by [`SnapshotMode`]: `Full` keeps every
    /// scope (equivalent to [`Self::snapshot`]); `SimOnly` retains only
    /// [`StateScope::Sim`] types, columns, resources, events, tags, and blocks
    /// for rollback and lockstep.
    pub fn snapshot_with_mode(&self, mode: SnapshotMode) -> Vec<u8> {
        self.write_columns(None, mode)
    }

    /// Convenience wrapper for [`SnapshotMode::SimOnly`].
    pub fn snapshot_sim(&self) -> Vec<u8> {
        self.write_columns(None, SnapshotMode::SimOnly)
    }

    /// Replaces the world's state (entities, components, resources, events,
    /// names, state blocks) with a snapshot's. Systems and registrations stay. Refused,
    /// with nothing changed, when the snapshot is malformed or names a type
    /// this world lacks or has with another layout; a type the snapshot
    /// holds no data of (no component row, resource value or event) may
    /// differ, and keeps this world's layout.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<()> {
        let parsed = parse(&self.registry, bytes)?;
        let mut map = Vec::with_capacity(parsed.types.len());
        for (i, t) in parsed.types.iter().enumerate() {
            let id = self
                .registry
                .id_by_name(&t.name)
                .map_err(|_| not_registered(&t.name))?;
            // A type the snapshot holds nothing of takes this world's layout.
            if self.registry.info(id).layout_hash != t.hash && parsed.holds(i) {
                return Err(other_layout(&t.name));
            }
            map.push(id);
        }

        let mut locations = vec![
            Location {
                archetype: PENDING,
                row: 0
            };
            parsed.slot_count
        ];
        let mut archetypes = Vec::with_capacity(parsed.archetypes.len());
        let mut by_types = BTreeMap::new();
        for (a, snap) in parsed.archetypes.iter().enumerate() {
            let stored: Vec<SchemaId> = snap.stored.iter().map(|&t| map[t]).collect();
            let mut types = stored.clone();
            og_core::sort::sort(&mut types);
            if by_types.insert(types.clone(), a as u32).is_some() {
                return Err(bad(format!("archetype {a} duplicates another")));
            }
            let stamp = self.write_clock.next();
            let mut arch = Archetype::new(types, &self.registry, stamp);
            let rows = snap.entities.len();
            for (row, e) in snap.entities.iter().enumerate() {
                locations[e.index() as usize] = Location {
                    archetype: a as u32,
                    row: row as u32,
                };
            }
            arch.entities = snap.entities.clone();
            for (s, id) in stored.iter().enumerate() {
                let position = arch.position(*id).expect("own type");
                for (c, data) in arch.columns_of(position).zip(&snap.columns[s]) {
                    arch.columns[c].get_mut().fill_from(rows, data, stamp);
                }
            }
            archetypes.push(arch);
        }

        let mut in_snapshot = vec![false; self.registry.len()];
        for &id in &map {
            in_snapshot[id.0 as usize] = true;
        }
        let mut resources: Vec<Option<crate::world::ResourceCell>> =
            (0..self.registry.len()).map(|_| None).collect();
        for &(t, data) in &parsed.resources {
            let id = map[t];
            resources[id.0 as usize] = Some(crate::world::ResourceCell::new(
                resource_value(&self.registry, id, data)?,
                self.write_clock.next(),
            ));
        }
        if resources[self.time_id.0 as usize].is_none() {
            return Err(bad("no Time resource"));
        }

        let mut events: Vec<RefCell<EventQueue>> = (0..self.registry.len())
            .map(|_| Default::default())
            .collect();
        for (t, current, pending) in &parsed.events {
            let queue = events[map[*t].0 as usize].get_mut();
            queue.current = current.iter().map(|b| b.to_vec()).collect();
            queue.pending = pending.iter().map(|b| b.to_vec()).collect();
        }
        let blocks = decode_blocks(&self.blocks, &parsed.blocks, None)?;
        let reactive = self.saved_reactive(&parsed, None)?;
        let resume = resume_at(self, parsed.resume, None)?;
        let tags: Vec<(SchemaId, Vec<u64>)> = parsed
            .tags
            .into_iter()
            .map(|(t, words)| (map[t], words))
            .collect();

        // Preserve live StateScope::Session resources and event queues omitted from a SimOnly snapshot.
        for (i, &present) in in_snapshot.iter().enumerate() {
            if !present && self.registry.info(SchemaId(i as u32)).scope == StateScope::Session {
                resources[i] = self.resources[i].take();
                events[i] = std::mem::take(&mut self.events[i]);
            }
        }

        self.commit(State {
            alloc: parsed.alloc,
            locations,
            archetypes,
            by_types,
            resources,
            events,
            names: parsed.names,
            tags,
            blocks,
            reactive,
            resume,
        });
        Ok(())
    }

    /// Restores a snapshot taken by a world whose types have since changed
    /// (a hot reload): types are mapped by name and, where a layout differs,
    /// fields by name. A field this world added starts at its default, a
    /// field the snapshot had and this world dropped is dropped, a field
    /// whose type changed starts at its default, enum values are mapped by
    /// variant name, and a type this world no longer registers is dropped
    /// with its components, resources and events. A resource of a type the
    /// snapshot does not know keeps its current value. Entity ids, iteration
    /// order (archetypes that only a dropped type kept apart are merged, in
    /// snapshot order), names, `Time` and the rng states are kept.
    ///
    /// Refused, with nothing changed, for a malformed snapshot or another
    /// engine build. The report says what was mapped; for a snapshot that
    /// fits exactly it is empty and the result equals [`Self::restore`].
    pub fn restore_migrating(&mut self, bytes: &[u8]) -> Result<MigrationReport> {
        let parsed = parse(&self.registry, bytes)?;
        let mut report = MigrationReport::default();
        let mut plans: Vec<Option<Plan>> = Vec::with_capacity(parsed.types.len());
        for t in &parsed.types {
            let Ok(id) = self.registry.id_by_name(&t.name) else {
                report.dropped.push(t.name.clone());
                plans.push(None);
                continue;
            };
            let p = plan(&self.registry, t, id, &mut report)?;
            plans.push(Some(p));
        }
        let storable = |t: usize| plans[t].as_ref();

        let mut locations = vec![
            Location {
                archetype: PENDING,
                row: 0
            };
            parsed.slot_count
        ];
        let mut archetypes: Vec<Archetype> = Vec::new();
        let mut by_types: BTreeMap<Vec<SchemaId>, u32> = BTreeMap::new();
        let mut buf = Vec::new();
        for snap in &parsed.archetypes {
            // (index in snap.stored, plan) of the types that survive.
            let mut kept: Vec<(usize, &Plan)> = snap
                .stored
                .iter()
                .enumerate()
                .filter_map(|(s, &t)| storable(t).map(|p| (s, p)))
                .collect();
            og_core::sort::sort_by_key(&mut kept, |(_, p)| p.target);
            let types: Vec<SchemaId> = kept.iter().map(|(_, p)| p.target).collect();
            let stamp = self.write_clock.next();
            let a = match by_types.get(&types) {
                Some(&a) => a,
                None => {
                    let a = archetypes.len() as u32;
                    archetypes.push(Archetype::new(types.clone(), &self.registry, stamp));
                    by_types.insert(types, a);
                    a
                }
            };
            let arch = &mut archetypes[a as usize];
            let rows = snap.entities.len();
            for e in &snap.entities {
                locations[e.index() as usize] = Location {
                    archetype: a,
                    row: arch.entities.len() as u32,
                };
                arch.entities.push(*e);
            }
            for (position, (s, p)) in kept.iter().enumerate() {
                for (k, c) in arch.columns_of(position).enumerate() {
                    buf.clear();
                    p.column(k, rows, &snap.columns[*s], &mut buf);
                    arch.columns[c].get_mut().extend_from(rows, &buf, stamp);
                }
            }
        }

        let mut resources: Vec<Option<crate::world::ResourceCell>> =
            (0..self.registry.len()).map(|_| None).collect();
        for &(t, data) in &parsed.resources {
            let Some(p) = storable(t) else { continue };
            buf.clear();
            p.convert(data, &mut buf);
            let value = resource_value(&self.registry, p.target, &buf)?;
            resources[p.target.0 as usize] = Some(crate::world::ResourceCell::new(
                value,
                self.write_clock.next(),
            ));
        }
        // Types the snapshot does not know keep their current resource.
        let unknown: Vec<usize> = (0..self.registry.len())
            .filter(|&i| {
                let name = &self.registry.types[i].schema.name;
                !parsed.types.iter().any(|t| &t.name == name)
            })
            .collect();
        let time = self.time_id.0 as usize;
        if resources[time].is_none() && !(unknown.contains(&time) && self.resources[time].is_some())
        {
            return Err(bad("no Time resource"));
        }

        let mut events: Vec<RefCell<EventQueue>> = (0..self.registry.len())
            .map(|_| Default::default())
            .collect();
        for (t, current, pending) in &parsed.events {
            let Some(p) = &plans[*t] else { continue };
            let size = self.registry.info(p.target).layout.size();
            let queue = events[p.target.0 as usize].get_mut();
            for (from, to) in [(current, &mut queue.current), (pending, &mut queue.pending)] {
                for value in from {
                    let mut out = Vec::with_capacity(size);
                    p.convert(value, &mut out);
                    to.push(out);
                }
            }
        }

        let blocks = decode_blocks(&self.blocks, &parsed.blocks, Some(&mut report))?;
        let reactive = self.saved_reactive(&parsed, Some(&mut report))?;
        let resume = resume_at(self, parsed.resume, Some(&mut report))?;
        let tags: Vec<(SchemaId, Vec<u64>)> = parsed
            .tags
            .into_iter()
            .filter_map(|(t, words)| storable(t).map(|p| (p.target, words)))
            .collect();

        // Nothing below fails.
        for i in unknown {
            resources[i] = self.resources[i].take();
        }
        self.commit(State {
            alloc: parsed.alloc,
            locations,
            archetypes,
            by_types,
            resources,
            events,
            names: parsed.names,
            tags,
            blocks,
            reactive,
            resume,
        });
        Ok(report)
    }

    fn commit(&mut self, state: State) {
        *self.entities.get_mut() = Entities {
            alloc: state.alloc,
            locations: state.locations,
        };
        self.archetypes = state.archetypes;
        self.archetype_by_types = state.by_types;
        self.resources = state.resources;
        self.events = state.events;
        self.by_name = og_core::sort::map(state.names.iter().map(|(e, n)| (n.clone(), *e)));
        self.names = og_core::sort::map(state.names);
        for (b, action) in self.blocks.iter_mut().zip(state.blocks) {
            if let BlockAction::Apply(decoded) = action {
                b.block.apply(decoded);
            }
        }
        self.resume = state.resume;
        self.apply_reactive(state.reactive);
        self.tags.clear();
        for (id, words) in state.tags {
            self.tags.set_words(id, words);
        }
        self.rebuild_hierarchy();
        self.structural += 1;
        self.restores += 1;
    }

    /// The snapshot's reactive block, decoded against this world.
    fn saved_reactive(
        &self,
        parsed: &Parsed<'_>,
        report: Option<&mut MigrationReport>,
    ) -> Result<Option<crate::reactive::SavedReactive>> {
        parsed
            .blocks
            .iter()
            .find(|(n, ..)| *n == crate::reactive::BLOCK)
            .map(|(_, _, bytes)| self.decode_reactive(bytes, report))
            .transpose()
    }
}
