//! The [`World`]: entities, archetype storage, resources, events and the
//! system schedule, advanced one fixed tick at a time by [`World::step`].

mod bundle;
mod entities;
mod queries;
mod resources;
mod systems;
mod tags;

pub(crate) use bundle::encode_bundle;
pub use bundle::{Bundle, BundleEncoder};
pub(crate) use queries::{referencing, spatial_points};
pub(crate) use resources::check_scale;

use crate::dirty::{ChangeTick, WriteClock};
use crate::entity::Entity;
use crate::hierarchy::HierarchyIndex;
use crate::persistent::PersistentIndex;
use crate::registry::{FieldRef, Registry, SchemaId, unknown_type};
use crate::schedule::System;
use crate::state::Block;
use crate::storage::Archetype;
use crate::tags::TagStorage;
use og_core::handle::HandleAllocator;
use og_core::reflect::{Reflect, Schema, schemas_to_json};
use og_core::{Error, ErrorKind, Result, Rng, StateScope, Time, TimeScale};
use std::cell::{Ref, RefCell};
use std::collections::BTreeMap;

/// The tick the last [`World::step`] in this process began, for a host's
/// crash report (a panic hook reads it); nothing in a tick reads it.
static LAST_TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The tick the last [`World::step`] in this process began (any world), 0
/// before the first: what a host's panic hook names as the panic's tick.
pub fn last_tick() -> u64 {
    LAST_TICK.load(std::sync::atomic::Ordering::Relaxed)
}

/// How to make a world. `Default` is 60 ticks per second, seed 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldDesc {
    /// Fixed ticks per second (`Time::dt` is its inverse). Must be at least 1.
    pub tick_rate: u32,
    /// Seed of the world's [`Rng`] resource.
    pub seed: u32,
}

impl Default for WorldDesc {
    fn default() -> Self {
        WorldDesc {
            tick_rate: 60,
            seed: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Location {
    pub archetype: u32,
    pub row: u32,
}

/// The longest entity name, in bytes.
pub const MAX_NAME: usize = 256;

/// Archetype index of an entity reserved by a running system and placed when
/// the system's commands are applied.
pub(crate) const PENDING: u32 = u32::MAX;

#[derive(Default)]
pub(crate) struct Entities {
    pub alloc: HandleAllocator,
    pub locations: Vec<Location>,
}

impl Entities {
    pub fn reserve(&mut self) -> Entity {
        let e = Entity(self.alloc.alloc());
        let index = e.index() as usize;
        if index >= self.locations.len() {
            self.locations.resize(
                index + 1,
                Location {
                    archetype: PENDING,
                    row: 0,
                },
            );
        }
        self.locations[index] = Location {
            archetype: PENDING,
            row: 0,
        };
        e
    }
}

pub(crate) enum ResourceValue {
    /// A Rust type's value (its type registered through `Reflect`).
    Typed(crate::registry::AnyValue),
    /// Packed bytes of a host-declared layout.
    Raw(Vec<u8>),
}

/// A resource's value with the write clock of its last mutable access, as
/// a column keeps it ([`World::write_clock`]); the stamp is not world state.
pub(crate) struct ResourceCell {
    value: RefCell<ResourceValue>,
    written: std::cell::Cell<u64>,
}

impl ResourceCell {
    pub fn new(value: ResourceValue, stamp: u64) -> ResourceCell {
        ResourceCell {
            value: RefCell::new(value),
            written: std::cell::Cell::new(stamp),
        }
    }

    pub fn borrow(&self) -> Ref<'_, ResourceValue> {
        self.value.borrow()
    }

    pub fn try_borrow(
        &self,
    ) -> std::result::Result<Ref<'_, ResourceValue>, std::cell::BorrowError> {
        self.value.try_borrow()
    }

    pub fn try_borrow_mut(
        &self,
        stamp: u64,
    ) -> std::result::Result<std::cell::RefMut<'_, ResourceValue>, std::cell::BorrowMutError> {
        let value = self.value.try_borrow_mut()?;
        self.written.set(stamp);
        Ok(value)
    }

    pub fn get_mut(&mut self, stamp: u64) -> &mut ResourceValue {
        self.written.set(stamp);
        self.value.get_mut()
    }

    /// The write clock at its last mutable access.
    pub fn written(&self) -> u64 {
        self.written.get()
    }
}

/// Flat byte-slab buffer for one phase (`current` or `pending`) of an [`EventQueue`].
/// Stores fixed-stride packed events contiguously without per-event `Vec<u8>` heap allocations.
#[derive(Clone, Default)]
pub(crate) struct EventSlab {
    data: Vec<u8>,
    stride: usize,
    count: usize,
}

impl EventSlab {
    #[inline]
    pub fn push(&mut self, bytes: &[u8]) {
        if self.count == 0 {
            self.stride = bytes.len();
        } else {
            debug_assert_eq!(self.stride, bytes.len());
        }
        self.data.extend_from_slice(bytes);
        self.count += 1;
    }

    #[inline]
    pub fn clear(&mut self) {
        self.data.clear();
        self.count = 0;
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &[u8]> + '_ {
        let stride = self.stride;
        let data = self.data.as_slice();
        (0..self.count).map(move |i| &data[i * stride..(i + 1) * stride])
    }

    #[inline]
    pub fn iter_mut(&mut self) -> EventSlabIterMut<'_> {
        EventSlabIterMut {
            data: self.data.as_mut_slice(),
            stride: self.stride,
            remaining: self.count,
        }
    }

    pub fn to_vecs(&self) -> Vec<Vec<u8>> {
        self.iter().map(|s| s.to_vec()).collect()
    }
}

pub(crate) struct EventSlabIterMut<'a> {
    data: &'a mut [u8],
    stride: usize,
    remaining: usize,
}

impl<'a> Iterator for EventSlabIterMut<'a> {
    type Item = &'a mut [u8];

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let slice = std::mem::take(&mut self.data);
        let (head, tail) = slice.split_at_mut(self.stride);
        self.data = tail;
        Some(head)
    }
}

/// Events of one type: `current` was delivered at the start of this tick,
/// `pending` is what has been sent since and is delivered at the next.
#[derive(Clone, Default)]
pub(crate) struct EventQueue {
    pub current: EventSlab,
    pub pending: EventSlab,
}

/// The simulation state and its schedule. See the crate docs for the model.
pub struct World {
    pub(crate) registry: Registry,
    pub(crate) entities: RefCell<Entities>,
    pub(crate) archetypes: Vec<Archetype>,
    pub(crate) archetype_by_types: BTreeMap<Vec<SchemaId>, u32>,
    /// Per `SchemaId` index of archetype indices holding that component (`O(1)` lookup).
    pub(crate) archetypes_by_component: Vec<Vec<usize>>,
    pub(crate) resources: Vec<Option<ResourceCell>>,
    pub(crate) events: Vec<RefCell<EventQueue>>,
    pub(crate) systems: Vec<System>,
    pub(crate) time_id: SchemaId,
    pub(crate) scale_id: SchemaId,
    /// Bumped by every operation that may move a column or an entity list.
    pub(crate) structural: u64,
    /// Bumped only by entity despawns (lets invariant entity-ref scans skip spawn/insert ticks).
    pub(crate) despawns: u64,
    /// Bumped by every restore (not world state).
    pub(crate) restores: u64,
    /// Entity names: one name per live entity, one entity per name.
    pub(crate) names: BTreeMap<Entity, String>,
    pub(crate) by_name: BTreeMap<String, Entity>,
    /// State blocks in registration order.
    pub(crate) blocks: Vec<Block>,
    /// How many of them the world was assembled with ([`Self::assembled`]).
    pub(crate) own_blocks: usize,
    /// The wall clock systems are timed with ([`World::set_clock`]).
    pub(crate) clock: Option<fn() -> f64>,
    /// Restored from a snapshot taken mid-tick: the system the next step
    /// starts at, completing that tick (world state: a snapshot carries it).
    pub(crate) resume: Option<usize>,
    /// Change detection, hooks and state machines (`reactive`).
    pub(crate) reactive: crate::reactive::Reactive,
    /// Derived frames inserted between a parent and its child's authored
    /// transform (animation sockets). The owning module saves its pose;
    /// this reader and its cache are installation, not snapshot state.
    pub(crate) parent_frames: Option<crate::transform::ParentFrames>,
    /// The event types the input path has delivered (og-input's sink, an
    /// og.input.intent): input, like og.KeyDown, not world state, so no
    /// snapshot carries it and a restore keeps it.
    pub(crate) input_events: RefCell<std::collections::BTreeSet<SchemaId>>,
    /// Per-world monotonic write clock (replaces process-global `AtomicU64`).
    pub(crate) write_clock: WriteClock,
    /// Persistent bidirectional `og.Parent` <-> children index (`O(subtree)` despawn).
    pub(crate) hierarchy: RefCell<HierarchyIndex>,
    /// Cached schema id of `og.Parent` once registered.
    pub(crate) parent_id: Option<SchemaId>,
    /// Persistent bidirectional `og.PersistentId` <-> `Entity` index (`O(1)` lookup).
    pub(crate) persistent_index: RefCell<PersistentIndex>,
    /// Cached schema id of `og.PersistentId` once registered.
    pub(crate) persistent_id: Option<SchemaId>,
    /// Sparse bitset storage for ZST tags (`add_tag`/`remove_tag`/`has_tag`).
    pub(crate) tags: TagStorage,
}

pub(super) fn two_mut<T>(v: &mut [T], a: usize, b: usize) -> (&mut T, &mut T) {
    assert_ne!(a, b);
    if a < b {
        let (left, right) = v.split_at_mut(b);
        (&mut left[a], &mut right[0])
    } else {
        let (left, right) = v.split_at_mut(a);
        (&mut right[0], &mut left[b])
    }
}

impl World {
    /// A world with `Time` and `Rng` registered (schema names `og.Time` and
    /// `og.Rng`) and present as resources.
    pub fn new(desc: &WorldDesc) -> Result<World> {
        if desc.tick_rate == 0 {
            return Err(Error::new(
                ErrorKind::Invalid,
                "tick_rate must be at least 1",
            ));
        }
        let mut world = World {
            registry: Registry::default(),
            entities: RefCell::new(Entities::default()),
            archetypes: Vec::new(),
            archetype_by_types: BTreeMap::new(),
            archetypes_by_component: Vec::new(),
            resources: Vec::new(),
            events: Vec::new(),
            systems: Vec::new(),
            time_id: SchemaId(0),
            scale_id: SchemaId(0),
            structural: 0,
            despawns: 0,
            restores: 0,
            names: BTreeMap::new(),
            by_name: BTreeMap::new(),
            blocks: Vec::new(),
            own_blocks: usize::MAX,
            clock: None,
            resume: None,
            reactive: Default::default(),
            parent_frames: None,
            input_events: RefCell::new(std::collections::BTreeSet::new()),
            write_clock: WriteClock::default(),
            hierarchy: RefCell::new(HierarchyIndex::default()),
            parent_id: None,
            persistent_index: RefCell::new(PersistentIndex::default()),
            persistent_id: None,
            tags: TagStorage::default(),
        };
        world.archetype_for(Vec::new());
        world.time_id = world.register::<Time>()?;
        world.register::<Rng>()?;
        world.scale_id = world.register::<TimeScale>()?;
        world.insert_resource(Time::from_rate(desc.tick_rate))?;
        world.insert_resource(Rng::new(desc.seed))?;
        world.insert_resource(TimeScale::default())?;
        Ok(world)
    }

    // ---- registry ---------------------------------------------------------

    fn grow_tables(&mut self) {
        let n = self.registry.len();
        self.resources.resize_with(n, || None);
        self.events.resize_with(n, Default::default);
        self.archetypes_by_component.resize_with(n, Vec::new);
    }

    pub(crate) fn rebuild_archetype_index(&mut self) {
        let n = self.registry.len();
        self.archetypes_by_component.clear();
        self.archetypes_by_component.resize_with(n, Vec::new);
        for (idx, arch) in self.archetypes.iter().enumerate() {
            for &id in &arch.types {
                let slot = id.0 as usize;
                if slot >= self.archetypes_by_component.len() {
                    self.archetypes_by_component.resize_with(slot + 1, Vec::new);
                }
                self.archetypes_by_component[slot].push(idx);
            }
        }
    }

    #[inline]
    pub(crate) fn archetypes_with(&self, id: SchemaId) -> &[usize] {
        self.archetypes_by_component
            .get(id.0 as usize)
            .map_or(&[], Vec::as_slice)
    }

    /// Registers a Rust type as a component, resource or event type
    /// (idempotent) with default [`StateScope::Sim`].
    pub fn register<T: Reflect>(&mut self) -> Result<SchemaId> {
        self.register_scoped::<T>(StateScope::Sim)
    }

    /// Registers a Rust type with an explicit [`StateScope`].
    pub fn register_scoped<T: Reflect>(&mut self, scope: StateScope) -> Result<SchemaId> {
        let (id, _) = self.registry.register_scoped::<T>(scope)?;
        if T::NAME == "og.Parent" {
            self.parent_id = Some(id);
        }
        if T::NAME == "og.PersistentId" {
            self.persistent_id = Some(id);
            self.rebuild_persistent_index();
        }
        self.grow_tables();
        // A host value of the layout the Rust type adopted becomes typed.
        let stamp = self.write_clock.next();
        if let Some(slot) = self.resources[id.0 as usize].as_mut()
            && let ResourceValue::Raw(bytes) = slot.get_mut(stamp)
        {
            let value = self.registry.decode::<T>(id, bytes)?;
            *slot.get_mut(self.write_clock.next()) = ResourceValue::Typed(Box::new(value));
        }
        Ok(id)
    }

    /// Registers a layout declared by a host (a TypeScript `defineComponent`)
    /// by its schema with default [`StateScope::Sim`].
    pub fn register_schema(&mut self, schema: Schema) -> Result<SchemaId> {
        self.register_schema_scoped(schema, StateScope::Sim)
    }

    /// Registers a host-declared schema with an explicit [`StateScope`].
    pub fn register_schema_scoped(
        &mut self,
        schema: Schema,
        scope: StateScope,
    ) -> Result<SchemaId> {
        let is_parent = schema.name == "og.Parent";
        let is_persistent = schema.name == "og.PersistentId";
        let (id, _) = self.registry.register_schema_scoped(schema, scope)?;
        if is_parent {
            self.parent_id = Some(id);
        }
        if is_persistent {
            self.persistent_id = Some(id);
        }
        self.grow_tables();
        Ok(id)
    }

    /// Returns the [`StateScope`] of a registered type.
    pub fn scope_of(&self, id: SchemaId) -> Result<StateScope> {
        self.registry.check(id)?;
        Ok(self.registry.scope(id))
    }

    /// Overrides the [`StateScope`] of a registered type.
    pub fn set_scope(&mut self, id: SchemaId, scope: StateScope) -> Result<()> {
        self.registry.set_scope(id, scope)
    }

    /// The id of a registered Rust type.
    pub fn id<T: Reflect>(&self) -> Result<SchemaId> {
        self.registry.id_of::<T>()
    }

    /// The id of the type registered as `name`. A resource the world came by
    /// after a snapshot it was restored to counts as not registered, as it was
    /// then, until a value is inserted ([`Self::undone`] still finds it).
    pub fn id_by_name(&self, name: &str) -> Result<SchemaId> {
        let id = self.registry.id_by_name(name)?;
        if self.registry.info(id).undone {
            return Err(unknown_type(name));
        }
        Ok(id)
    }

    /// The id of resource `name` if a restore took it back to before the world
    /// had it.
    pub fn undone(&self, name: &str) -> Option<SchemaId> {
        let id = self.registry.id_by_name(name).ok()?;
        self.registry.info(id).undone.then_some(id)
    }

    pub fn schema(&self, id: SchemaId) -> Result<&Schema> {
        self.registry.check(id)?;
        Ok(&self.registry.info(id).schema)
    }

    /// How many types are registered (ids are `0..type_count()`).
    pub fn type_count(&self) -> usize {
        self.registry.len()
    }

    /// Reads component `id` archetype by archetype, between ticks, for
    /// checks that never write (the default invariants): each archetype's
    /// entities, the bytes of each of the component's field columns in
    /// field order, and the rows whose value changed after change tick
    /// `since` (`None`: every row, as for a component the world does not
    /// track). An archetype none of whose columns of the component was
    /// written after write clock `written_after` ([`Self::write_clock`]),
    /// one holding component `without`, one with no such row, and one a
    /// view holds a column of mutably are skipped.
    pub fn scan_component(
        &self,
        id: SchemaId,
        since: Option<u64>,
        written_after: Option<u64>,
        without: Option<SchemaId>,
        mut f: impl FnMut(&[Entity], &[&[u8]], Option<&[u32]>),
    ) {
        for &arch_idx in self.archetypes_with(id) {
            let arch = &self.archetypes[arch_idx];
            let Some(position) = arch.position(id) else {
                continue;
            };
            if without.is_some_and(|w| arch.has(w)) {
                continue;
            }
            if arch.entities.is_empty() {
                continue;
            }
            let rows: Option<Vec<u32>> = since.and_then(|s| {
                arch.ticks[position].as_ref().map(|t| {
                    (0..t.changed.len() as u32)
                        .filter(|&r| t.changed[r as usize] > s)
                        .collect()
                })
            });
            if rows.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            let borrowed: Vec<_> = arch
                .columns_of(position)
                .filter_map(|c| arch.columns[c].try_borrow().ok())
                .collect();
            if borrowed.len() != arch.columns_of(position).len() {
                continue;
            }
            if written_after.is_some_and(|w| borrowed.iter().all(|c| c.written() <= w)) {
                continue;
            }
            let cols: Vec<&[u8]> = borrowed.iter().map(|c| c.bytes()).collect();
            f(&arch.entities, &cols, rows.as_deref());
        }
    }

    /// Every registered schema, in id order.
    pub fn schemas(&self) -> Vec<Schema> {
        self.registry
            .types
            .iter()
            .map(|t| t.schema.clone())
            .collect()
    }

    /// The `og schema` JSON of every registered type.
    pub fn schemas_json(&self) -> String {
        schemas_to_json(&self.schemas())
    }

    /// A field of a registered Rust type, for column access.
    pub fn field<T: Reflect>(&self, name: &str) -> Result<FieldRef> {
        self.registry.field(self.id::<T>()?, name)
    }

    pub fn field_by_id(&self, id: SchemaId, name: &str) -> Result<FieldRef> {
        self.registry.field(id, name)
    }

    // ---- structure ----------------------------------------------------------

    /// A counter bumped by every operation that may move a column or an
    /// entity list: a spawn, a despawn, an insert that adds a component, a
    /// remove, a restore (each applied command counts as its operation).
    /// Overwriting a component, writing through a view, resources, events,
    /// names and `Time` do not change it. Views taken while it holds a value
    /// are valid until it changes. It counts operations on this `World`
    /// value; it is not world state (not in snapshots or the hash).
    pub fn structural_changes(&self) -> u64 {
        self.structural
    }

    /// Monotonic count of entity despawns on this `World` (not world state).
    pub fn despawn_count(&self) -> u64 {
        self.despawns
    }

    /// How many times this `World` value was restored from a snapshot (not
    /// world state): a reader keeping change ticks reads everything again
    /// after one, since a restored row's change tick belongs to the
    /// snapshot's history, not this world's.
    pub fn restores(&self) -> u64 {
        self.restores
    }

    /// The per-world monotonic write clock: every column or resource written
    /// after this call returns has a later write stamp ([`Self::scan_component`]'s
    /// `written_after`). Not world state.
    pub fn write_clock(&self) -> u64 {
        self.write_clock.current()
    }

    /// The world's current [`ChangeTick`] wrapper.
    pub fn change_tick_typed(&self) -> ChangeTick {
        ChangeTick(self.reactive.change_tick)
    }
}

pub(crate) fn dead(e: Entity) -> Error {
    Error::new(ErrorKind::DeadHandle, format!("entity {e} is not alive"))
}

pub(crate) fn busy(name: &str) -> Error {
    Error::new(
        ErrorKind::Access,
        format!(
            "'{name}' is borrowed by the running code (a column or resource view is still held)"
        ),
    )
}

pub(crate) fn no_resource(name: &str) -> Error {
    Error::new(
        ErrorKind::NotFound,
        format!("no '{name}' resource in the world"),
    )
}

pub(crate) fn typed_ref<'a, T: Reflect>(cell: &'a ResourceCell, name: &str) -> Result<Ref<'a, T>> {
    let value = cell.try_borrow().map_err(|_| busy(name))?;
    Ref::filter_map(value, |v| match v {
        ResourceValue::Typed(b) => b.downcast_ref::<T>(),
        ResourceValue::Raw(_) => None,
    })
    .map_err(|_| no_resource(name))
}

pub(crate) fn resource_to_bytes(
    registry: &Registry,
    id: SchemaId,
    value: &ResourceValue,
) -> Result<Vec<u8>> {
    let info = registry.info(id);
    match value {
        ResourceValue::Raw(bytes) => Ok(bytes.clone()),
        ResourceValue::Typed(any) => {
            let rust = info
                .rust
                .as_ref()
                .expect("typed resources have a Rust type");
            (rust.encode)(&info.layout, any.as_ref())
        }
    }
}
