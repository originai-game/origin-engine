//! Binary world snapshots, restore and migration.
//!
//! Layout, little-endian, exact engine build identity:
//! `b"OGWS"` + build identity (`og_core::build_identity`) + selection flag (0 for whole world)
//! + type table (name, layout hash, state scope, field list) + allocator slots and free list
//! + archetypes (component type indices, entity bits, field columns) + resources + events
//! + names + sparse ZST tags + state blocks (name, state scope, bytes) + mid-tick resume marker.
//!
//! `World::restore` requires the snapshot to come from this exact engine build
//! and refuses a missing or changed type unless the snapshot holds no data of
//! it; `World::restore_migrating` maps fields by name, fills added fields with
//! defaults, drops removed types/fields and reports what changed in
//! [`MigrationReport`].

mod io;
mod migrate;
mod parse;
mod restore;

pub(crate) use migrate::plan;
pub use parse::snapshot_type_names;
pub(crate) use parse::{layout_difference, only_added, parse_any};

use crate::entity::Entity;
use og_core::handle::HandleAllocator;
use og_core::reflect::{FieldType, Schema};
use og_core::{Error, ErrorKind, Result, StateScope};

pub(super) const MAGIC: &[u8; 4] = b"OGWS";

pub(super) fn field_type(name: &str) -> Option<FieldType> {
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

pub(super) fn decode_scope(byte: u8) -> Result<StateScope> {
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
    pub(super) fn holds(&self, t: usize) -> bool {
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
