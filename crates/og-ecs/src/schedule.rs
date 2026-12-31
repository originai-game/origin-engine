//! Systems and the schedule.
//!
//! A system is a [`SystemDesc`] (its name, the types it reads and writes, and
//! its queries) plus a function of a [`SystemContext`]. Registration resolves
//! every name and refuses a system whose queries read or write a component it
//! did not declare; at run time every access goes through the context, which
//! refuses anything outside the declaration. Systems run in registration
//! order, one after another; structural changes (spawn, insert, remove,
//! despawn) are commands applied when the system returns, so a system never
//! sees its own structural changes and the next system sees all of them.

use crate::entity::Entity;
use crate::query::{ArchetypeView, QueryAccess, QueryDesc, QueryIter};
use crate::query_plan::QueryPlan;
use crate::reactive::{ConditionFn, StateRun, StateWhen};
use crate::registry::SchemaId;
use crate::world::{Bundle, ResourceValue, World, busy, dead, encode_bundle, typed_ref};
use og_core::reflect::Reflect;
use og_core::{Error, ErrorKind, Result, Time};
use std::cell::{Ref, RefMut};
use std::sync::Arc;

/// A system's declaration. `reads`/`writes` name types (components,
/// resources, events); a write implies a read. `Time` is readable by every
/// system without a declaration and is never writable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemDesc {
    pub name: String,
    pub reads: Vec<String>,
    pub writes: Vec<String>,
    /// Queries the system iterates, by index, through [`SystemContext::query`].
    pub queries: Vec<QueryDesc>,
    /// Bound to a state machine's value: it runs only while the state holds
    /// it, or once on entering or leaving it ([`crate::reactive`]).
    pub state: Option<StateRun>,
}

impl SystemDesc {
    pub fn new(name: impl Into<String>) -> SystemDesc {
        SystemDesc {
            name: name.into(),
            ..SystemDesc::default()
        }
    }

    pub fn read<T: Reflect>(mut self) -> SystemDesc {
        self.reads.push(T::NAME.to_string());
        self
    }

    pub fn write<T: Reflect>(mut self) -> SystemDesc {
        self.writes.push(T::NAME.to_string());
        self
    }

    pub fn query(mut self, query: QueryDesc) -> SystemDesc {
        self.queries.push(query);
        self
    }

    /// Runs only while state machine `state` holds `value`.
    pub fn in_state(mut self, state: &str, value: &str) -> SystemDesc {
        self.state = Some(StateRun {
            state: state.into(),
            value: value.into(),
            when: StateWhen::During,
        });
        self
    }

    /// Runs once, as a tick begins, when `state` enters `value`.
    pub fn on_enter(mut self, state: &str, value: &str) -> SystemDesc {
        self.state = Some(StateRun {
            state: state.into(),
            value: value.into(),
            when: StateWhen::Enter,
        });
        self
    }

    /// Runs once, as a tick begins, when `state` leaves `value`.
    pub fn on_exit(mut self, state: &str, value: &str) -> SystemDesc {
        self.state = Some(StateRun {
            state: state.into(),
            value: value.into(),
            when: StateWhen::Exit,
        });
        self
    }
}

pub(crate) type SystemFn = Box<dyn Fn(&mut SystemContext<'_>) -> Result<()> + Send>;

pub(crate) struct System {
    pub name: String,
    /// Reads ∪ writes, sorted.
    pub reads: Vec<SchemaId>,
    pub writes: Vec<SchemaId>,
    pub queries: Vec<Arc<QueryAccess>>,
    /// Incrementally synced archetype-index cache parallel to `queries`.
    pub query_plans: Vec<QueryPlan>,
    /// The queries as declared, for [`SystemInfo`].
    pub desc_queries: Vec<QueryDesc>,
    /// Entities each query matched when the system last ran.
    pub matched: Vec<usize>,
    /// The world's structural count `matched` was counted at: counted
    /// again only after an entity moved, came or went.
    pub matched_at: Option<u64>,
    /// Whether any of its queries matched an entity on a tick it ran.
    pub ever_matched: bool,
    /// The tick the system last ran in.
    pub last_tick: Option<u64>,
    /// The clock's reading when its last run began, the wall-clock
    /// milliseconds of that run, of every run, and the runs timed (only
    /// while the world has a clock, [`World::set_clock`]).
    pub start: Option<f64>,
    pub ms: Option<f64>,
    pub total_ms: f64,
    pub runs: u64,
    pub run: SystemFn,
    /// The change tick of its last run (0 before it ran): its queries'
    /// change filters read what came after (world state).
    pub last_run: u64,
    /// Its state binding: (state machine, value, when).
    pub state: Option<(usize, u32, StateWhen)>,
    /// Its run condition, with its reads as read-only access.
    pub condition: Option<Box<(System, ConditionFn)>>,
}

/// What [`crate::World::system_info`] reports about one system.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemInfo {
    pub name: String,
    /// Declared reads that are not also writes, by type name in id order.
    pub reads: Vec<String>,
    /// Declared writes, by type name in id order.
    pub writes: Vec<String>,
    /// The declared queries.
    pub queries: Vec<QueryDesc>,
    /// Entities its queries matched when it last ran (summed over queries;
    /// an entity two queries match counts twice); 0 before it has run.
    pub matched: usize,
    /// The same, per query.
    pub query_matched: Vec<usize>,
    /// The tick it last ran in (`None` before the first tick). A tick that
    /// failed in an earlier system did not run it.
    pub last_tick: Option<u64>,
    /// The world's clock when its last timed run began (the same clock and
    /// origin as [`World::set_clock`]'s), so a trace lays the run where it
    /// ran; `None` before a timed run.
    pub start: Option<f64>,
    /// Wall-clock milliseconds of its last run, its commands applied (`None`
    /// before a run timed with the world's clock, [`World::set_clock`]).
    pub ms: Option<f64>,
    /// The milliseconds of every timed run summed, and those runs.
    pub total_ms: f64,
    pub runs: u64,
}

fn ids(world: &World, names: &[String], system: &str) -> Result<Vec<SchemaId>> {
    let mut out = Vec::with_capacity(names.len());
    for n in names {
        out.push(world.registry.id_by_name(n).map_err(|_| {
            Error::new(
                ErrorKind::NotFound,
                format!("system '{system}' declares unknown type '{n}'"),
            )
        })?);
    }
    og_core::sort::sort(&mut out);
    out.dedup();
    Ok(out)
}

impl System {
    pub fn resolve(world: &World, desc: SystemDesc, run: SystemFn) -> Result<System> {
        let name = desc.name.clone();
        if name.is_empty() {
            return Err(Error::new(ErrorKind::Invalid, "a system needs a name"));
        }
        if world.systems.iter().any(|s| s.name == name) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("a system named '{name}' is already scheduled"),
            ));
        }
        let writes = ids(world, &desc.writes, &name)?;
        if writes.contains(&world.scale_id) {
            return Err(Error::new(
                ErrorKind::Access,
                format!(
                    "system '{name}' declares a write to og.TimeScale; use set_time_scale and hit_stop"
                ),
            ));
        }
        if writes.contains(&world.time_id) {
            return Err(Error::new(
                ErrorKind::Access,
                format!(
                    "system '{name}' declares a write to Time; the world advances Time, systems read it"
                ),
            ));
        }
        let mut reads = ids(world, &desc.reads, &name)?;
        reads.extend(&writes);
        og_core::sort::sort(&mut reads);
        reads.dedup();
        let mut queries = Vec::with_capacity(desc.queries.len());
        let mut query_plans = Vec::with_capacity(desc.queries.len());
        for (i, q) in desc.queries.iter().enumerate() {
            let owner = format!("system '{name}' query {i}");
            let access = QueryAccess::resolve(&world.registry, q, &owner)?;
            for id in &access.writes {
                if writes.binary_search(id).is_err() {
                    return Err(Error::new(
                        ErrorKind::Access,
                        format!(
                            "{owner} writes '{}' but the system does not declare it in writes",
                            world.registry.name(*id)
                        ),
                    ));
                }
            }
            for id in &access.required {
                if reads.binary_search(id).is_err() {
                    return Err(Error::new(
                        ErrorKind::Access,
                        format!(
                            "{owner} reads '{}' but the system does not declare it in reads or writes",
                            world.registry.name(*id)
                        ),
                    ));
                }
            }
            let access = Arc::new(access);
            query_plans.push(QueryPlan::from_access(world, access.clone()));
            queries.push(access);
        }
        let state = match &desc.state {
            None => None,
            Some(run) => {
                let state = world
                    .state_index(&run.state)
                    .map_err(|e| e.context(format!("system '{name}'")))?;
                let value = world
                    .state_value(state, &run.value)
                    .map_err(|e| e.context(format!("system '{name}'")))?;
                Some((state, value, run.when))
            }
        };
        Ok(System {
            name,
            reads,
            writes,
            last_run: 0,
            state,
            condition: None,
            matched: vec![0; queries.len()],
            matched_at: None,
            ever_matched: false,
            queries,
            query_plans,
            desc_queries: desc.queries,
            last_tick: None,
            start: None,
            ms: None,
            total_ms: 0.0,
            runs: 0,
            run,
        })
    }
}

pub(crate) enum Command {
    Spawn(Entity, Vec<(SchemaId, Vec<u8>)>),
    Insert(Entity, SchemaId, Vec<u8>),
    Remove(Entity, SchemaId),
    Despawn(Entity),
    /// A name for an entity, given (to one this batch spawns, or a live one)
    /// when the system returns.
    Name(Entity, String),
    /// A state transition asked for (state machine, value).
    State(usize, u32),
    /// Work on the whole world ([`SystemContext::defer`]).
    Run(Deferred),
}

/// What [`SystemContext::defer`] queues.
pub(crate) type Deferred = Box<dyn FnOnce(&mut World) -> Result<()>>;

/// What a running system can see and do: exactly what it declared.
pub struct SystemContext<'w> {
    world: &'w World,
    system: &'w System,
    commands: &'w mut Vec<Command>,
}

impl<'w> SystemContext<'w> {
    pub(crate) fn new(
        world: &'w World,
        system: &'w System,
        commands: &'w mut Vec<Command>,
    ) -> Self {
        SystemContext {
            world,
            system,
            commands,
        }
    }

    /// The whole world as [`World::snapshot`] writes it, as this system sees
    /// it: what earlier systems wrote this tick is in it; the structural
    /// changes this system queued (they apply when it returns) are not. It
    /// names this system, so a world restored from it completes the tick:
    /// its next step runs the systems after this one, then ends the tick
    /// (make it the system's last write of the tick for a replay to match).
    pub fn snapshot(&self) -> Vec<u8> {
        self.world.snapshot_in_system(&self.system.name)
    }

    /// Deterministic 64-bit hash of the world's `StateScope::Sim` state as
    /// this system sees it, with zero heap allocations ([`World::world_hash`]).
    pub fn world_hash(&self) -> u64 {
        self.world.world_hash_in_system(&self.system.name)
    }

    /// [`World::snapshot_selection`] as this system sees the world.
    pub fn snapshot_selection(
        &self,
        with: &[crate::SchemaId],
        resources: &[crate::SchemaId],
    ) -> Result<Vec<u8>> {
        self.world.selection_in_system(with, resources)
    }

    /// [`World::blocks_to_add`] for a restore this system asks for.
    pub fn blocks_to_add(&self, bytes: &[u8]) -> Result<Vec<String>> {
        self.world.blocks_to_add(bytes)
    }

    /// [`World::check_snapshot`] for a restore this system asks for.
    pub fn check_snapshot(&self, bytes: &[u8], migrate: bool) -> Result<()> {
        self.world.check_snapshot(bytes, migrate)
    }

    /// [`World::check_snapshot_replacing`] for a restore this system asks for.
    pub fn check_snapshot_replacing(
        &self,
        bytes: &[u8],
        migrate: bool,
        replaced: &[&str],
        grown: &dyn Fn(&str) -> bool,
    ) -> Result<bool> {
        self.world
            .check_snapshot_replacing(bytes, migrate, replaced, grown)
    }

    pub fn name(&self) -> &str {
        &self.system.name
    }

    /// The clock of the tick being run.
    pub fn time(&self) -> Time {
        self.world.time()
    }

    /// Posed parent frames supplied by engine modules, like the clock an
    /// engine service rather than a component view held by this system.
    pub fn parent_frames(&self) -> Result<og_core::IdMap<u64, og_core::glam::Mat4>> {
        self.world.parent_frames()
    }

    /// Borrows the cached posed parent frames without cloning the map.
    pub fn with_parent_frames<R>(
        &self,
        f: impl FnOnce(&og_core::IdMap<u64, og_core::glam::Mat4>) -> R,
    ) -> Result<R> {
        self.world.with_parent_frames(f)
    }

    /// A simulation matrix including the module-supplied parent frames.
    pub fn matrix_world(&self, entity: Entity) -> Result<og_core::glam::Mat4> {
        self.world.matrix_world(entity)
    }

    /// What the entity's og.Parent names, which its matrix goes through.
    pub fn parent_of(&self, child: Entity) -> Option<Entity> {
        self.world.parent_of(child)
    }

    /// The entities `parent` is the og.Parent of, like [`Self::parent_of`].
    pub fn children_of(&self, parent: Entity) -> Vec<Entity> {
        self.world.children_of(parent)
    }

    /// The component types `e` has (archetype membership, not component
    /// data, so no declaration is needed). `DeadHandle` for a dead entity.
    pub fn components_of(&self, e: Entity) -> Result<Vec<SchemaId>> {
        self.world.components_of(e)
    }

    /// Slow motion and hit stop, readable by every system.
    pub fn time_scale(&self) -> og_core::TimeScale {
        self.world.time_scale()
    }

    /// The scaled length of this tick: what physics, animation and tweens
    /// advance by (0 during a hit stop).
    pub fn scaled_dt(&self) -> f32 {
        self.world.scaled_dt()
    }

    /// The time groups' scales (og.TimeGroups) once the world uses them;
    /// `None` keeps every entity on the global scale. Like Time, readable by
    /// every system without a declaration. Read once per run, then
    /// [`Self::group_dt`] per entity.
    pub fn time_groups(&self) -> Option<og_core::TimeGroups> {
        self.world.time_groups()
    }

    /// `dt` times the pace of `e`'s time group (its og.TimeGroup, read as
    /// an engine service): `dt` itself without `groups` or a group.
    pub fn group_dt(&self, groups: Option<&og_core::TimeGroups>, e: Entity, dt: f32) -> f32 {
        groups.map_or(dt, |g| dt * self.world.group_pace(g, e))
    }

    /// How fast `e`'s particles and composed effects play
    /// ([`crate::World::effect_pace`]).
    pub fn effect_pace(&self, groups: Option<&og_core::TimeGroups>, e: Entity, held: bool) -> f32 {
        self.world
            .effect_pace(&self.world.time_scale(), groups, e, held)
    }

    /// Sets a time group's scale (og.TimeGroups, once registered); any
    /// system may, as it may the global scale. Later systems of this tick
    /// see it.
    pub fn set_group_scale(&self, group: u32, scale: f32) -> Result<()> {
        self.edit_time_groups(|g| g.set(group, scale))
    }

    /// Starts or extends one time group's hit stop of `ticks` ticks (any
    /// system may, once og.TimeGroups is registered).
    pub fn group_hit_stop(&self, group: u32, ticks: u32) -> Result<()> {
        self.edit_time_groups(|g| g.stop(group, ticks))
    }

    /// Edits the time groups in place, as an engine service.
    pub fn edit_time_groups(
        &self,
        f: impl FnOnce(&mut og_core::TimeGroups) -> Result<()>,
    ) -> Result<()> {
        let name = og_core::TimeGroups::NAME;
        let id = self.world.id::<og_core::TimeGroups>()?;
        let cell = self.world.resource_cell(id)?;
        let mut value = cell
            .try_borrow_mut(self.world.write_clock.next())
            .map_err(|_| crate::world::busy(name))?;
        match &mut *value {
            crate::world::ResourceValue::Typed(b) => {
                match b.downcast_mut::<og_core::TimeGroups>() {
                    Some(g) => f(g),
                    None => Err(crate::world::no_resource(name)),
                }
            }
            crate::world::ResourceValue::Raw(_) => Err(crate::world::no_resource(name)),
        }
    }

    /// Sets the global time scale; any system may (an engine service, like
    /// reading `Time`). Later systems of this tick see it.
    pub fn set_time_scale(&self, scale: f32) -> Result<()> {
        let scale = crate::world::check_scale(scale)?;
        self.edit_time_scale(|s| s.scale = scale)
    }

    /// Starts or extends a hit stop of `ticks` ticks (any system may).
    pub fn hit_stop(&self, ticks: u32) -> Result<()> {
        self.edit_time_scale(|s| s.hit_stop = s.hit_stop.max(ticks))
    }

    /// Sets what the slow-motion elements playing make of the pace
    /// ([`og_core::TimeScale::pace`]): og.vfx's.
    pub fn set_pace(&self, pace: f32) -> Result<()> {
        self.edit_time_scale(|s| s.pace = pace)
    }

    fn edit_time_scale(&self, f: impl FnOnce(&mut og_core::TimeScale)) -> Result<()> {
        let name = og_core::TimeScale::NAME;
        let cell = self.world.resource_cell(self.world.scale_id)?;
        let mut value = cell
            .try_borrow_mut(self.world.write_clock.next())
            .map_err(|_| crate::world::busy(name))?;
        match &mut *value {
            crate::world::ResourceValue::Typed(b) => match b.downcast_mut::<og_core::TimeScale>() {
                Some(s) => {
                    f(s);
                    Ok(())
                }
                None => Err(crate::world::no_resource(name)),
            },
            crate::world::ResourceValue::Raw(_) => Err(crate::world::no_resource(name)),
        }
    }

    /// The id of a registered Rust type.
    pub fn id<T: Reflect>(&self) -> Result<SchemaId> {
        self.world.id::<T>()
    }

    /// The id of a registered type by name (no declaration needed: it reads
    /// no data).
    pub fn id_by_name(&self, name: &str) -> Result<SchemaId> {
        self.world.id_by_name(name)
    }

    fn require(&self, id: SchemaId, write: bool) -> Result<()> {
        let list = if write {
            &self.system.writes
        } else {
            &self.system.reads
        };
        if list.binary_search(&id).is_ok()
            || (!write && (id == self.world.time_id || id == self.world.scale_id))
        {
            return Ok(());
        }
        Err(Error::new(
            ErrorKind::Access,
            format!(
                "system '{}' did not declare {} access to '{}'",
                self.system.name,
                if write { "write" } else { "read" },
                self.world.registry.name(id)
            ),
        ))
    }

    /// How many queries the system declares (its default one, or each of
    /// its named ones): [`Self::query`] takes 0 to this less one.
    pub fn query_count(&self) -> usize {
        self.system.query_plans.len()
    }

    /// The archetypes of declared query `index`. A query with change
    /// filters reads what changed since this system last ran, and hands
    /// each archetype's matching rows ([`crate::ArchetypeView::rows`]).
    pub fn query(&self, index: usize) -> Result<QueryIter<'w>> {
        let plan = self.system.query_plans.get(index).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!(
                    "system '{}' declares {} queries, not {}",
                    self.system.name,
                    self.system.queries.len(),
                    index + 1
                ),
            )
        })?;
        Ok(QueryIter::from_plan(
            self.world,
            plan.access.clone(),
            &plan.matched,
            self.system.last_run,
        ))
    }

    /// Direct `O(1)` lookup of a specific world archetype by index for declared query `query_index`.
    pub fn archetype_at(
        &self,
        query_index: usize,
        world_arch_idx: usize,
    ) -> Result<ArchetypeView<'w>> {
        let access = self.system.queries.get(query_index).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!(
                    "system '{}' declares {} queries, not {}",
                    self.system.name,
                    self.system.queries.len(),
                    query_index + 1
                ),
            )
        })?;
        ArchetypeView::direct(self.world, world_arch_idx, access.clone()).ok_or_else(|| {
            Error::new(
                ErrorKind::NotFound,
                format!("archetype {world_arch_idx} no longer present in query {query_index}"),
            )
        })
    }

    /// The archetypes `desc` matches, for a query the system could not
    /// declare when it was scheduled (one over a type registered later,
    /// and granted to it with [`World::grant`]). Every type it reads or
    /// writes must be declared or granted, read or written as `desc` says;
    /// change filters are refused (only declared queries track changes).
    pub fn query_with(&self, desc: &QueryDesc) -> Result<QueryIter<'w>> {
        let owner = format!("system '{}'", self.system.name);
        let access = QueryAccess::resolve(&self.world.registry, desc, &owner)?;
        if access.filters() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("{owner}: a query made while it runs cannot filter by change"),
            ));
        }
        for id in &access.required {
            self.require(*id, false)?;
        }
        for id in &access.writes {
            self.require(*id, true)?;
        }
        Ok(QueryIter::new(
            self.world,
            Arc::new(access),
            self.system.last_run,
        ))
    }

    /// The change tick of this system's last run (0 before it ran).
    pub fn last_run(&self) -> u64 {
        self.system.last_run
    }

    /// Entities that lost component `id` since this system last ran
    /// (removed, or despawned), in entity order, from the removals the world
    /// keeps (a tick's and the next's): `id` must be tracked and declared
    /// read.
    pub fn removed(&self, id: SchemaId) -> Result<Vec<Entity>> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        if !self.world.is_tracked(id) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "'{}' is not tracked: a system filtering on it (or World::track) tracks it",
                    self.world.registry.name(id)
                ),
            ));
        }
        Ok(self.world.removed_since(id, self.system.last_run))
    }

    /// A spatial index of the entities `desc` selects, at their
    /// `desc.field` value as this system sees it now (its own writes
    /// included): `desc.field`'s component must be declared read.
    pub fn spatial(&self, desc: &crate::SpatialDesc) -> Result<crate::SpatialHash> {
        self.world.registry.check(desc.field.component)?;
        self.require(desc.field.component, false)?;
        crate::world::spatial_points(self.world, desc)
    }

    /// [`World::referencing`] as this system sees the world: entity links
    /// are structure, readable by every system (as [`Self::components_of`]).
    pub fn referencing(&self, field: crate::FieldRef, target: Entity) -> Result<Vec<Entity>> {
        crate::world::referencing(self.world, field, target)
    }

    /// A state machine's current value (any system may read it).
    pub fn state(&self, name: &str) -> Result<&'w str> {
        self.world.state(name)
    }

    /// Asks state machine `name` to move to `value` as the next tick
    /// begins, when the system returns (any system may).
    pub fn set_state(&mut self, name: &str, value: &str) -> Result<()> {
        let state = self.world.state_index(name)?;
        let value = self.world.state_value(state, value)?;
        self.commands.push(Command::State(state, value));
        Ok(())
    }

    pub fn resource<T: Reflect>(&self) -> Result<Ref<'w, T>> {
        let id = self.world.id::<T>()?;
        self.require(id, false)?;
        typed_ref(self.world.resource_cell(id)?, T::NAME)
    }

    pub fn resource_mut<T: Reflect>(&self) -> Result<RefMut<'w, T>> {
        let id = self.world.id::<T>()?;
        self.require(id, true)?;
        let cell = self.world.resource_cell(id)?;
        let value = cell
            .try_borrow_mut(self.world.write_clock.next())
            .map_err(|_| crate::world::busy(T::NAME))?;
        RefMut::filter_map(value, |v| match v {
            ResourceValue::Typed(b) => b.downcast_mut::<T>(),
            ResourceValue::Raw(_) => None,
        })
        .map_err(|_| crate::world::no_resource(T::NAME))
    }

    /// A copy of resource `T` decoded from its packed bytes (declared read):
    /// the read of a record resource, whose schema's name `T`'s is.
    pub fn resource_copy<T: Reflect>(&self) -> Result<T> {
        let id = self.world.id_by_name(T::NAME)?;
        self.require(id, false)?;
        let bytes = self.world.resource_bytes(id)?;
        self.world.registry.decode(id, &bytes)
    }

    /// Events of type `T` delivered this tick (sent during the previous tick
    /// or by the host before this one).
    pub fn events<T: Reflect>(&self) -> Result<Vec<T>> {
        let id = self.world.id::<T>()?;
        self.require(id, false)?;
        let queue = self.world.events[id.0 as usize].borrow();
        queue
            .current
            .iter()
            .map(|b| self.world.registry.decode(id, b))
            .collect()
    }

    /// Sends event `T`; it is delivered at the next tick.
    pub fn send<T: Reflect>(&self, event: T) -> Result<()> {
        let id = self.world.id::<T>()?;
        self.require(id, true)?;
        let bytes = self.world.registry.encode(id, &event)?;
        self.world.registry.check_value(id, &bytes)?;
        self.world.events[id.0 as usize]
            .borrow_mut()
            .pending
            .push(&bytes);
        Ok(())
    }

    pub fn is_alive(&self, e: Entity) -> bool {
        self.world.is_alive(e)
    }

    /// A copy of component `T` of any entity (declared read).
    pub fn get<T: Reflect>(&self, e: Entity) -> Result<T> {
        let id = self.world.id::<T>()?;
        self.require(id, false)?;
        self.world.get(e)
    }

    /// Reads component `T` of `e` if present (declared read), returning `Ok(None)`
    /// without allocating an error when `e` is dead or lacks `T`.
    pub fn try_get<T: Reflect>(&self, e: Entity) -> Result<Option<T>> {
        let id = self.world.id::<T>()?;
        self.require(id, false)?;
        self.world.try_get(e)
    }

    /// Overwrites component `T` of an entity that has it, immediately
    /// (declared write; not a structural change).
    pub fn set<T: Reflect>(&self, e: Entity, value: T) -> Result<()> {
        let id = self.world.id::<T>()?;
        self.require(id, true)?;
        let bytes = self.world.registry.encode(id, &value)?;
        self.world.set_in_place(e, id, &bytes)
    }

    /// Spawns an entity when the system returns. The id is usable at once
    /// in this system's other commands.
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> Result<Entity> {
        let components = self
            .world
            .prepare(encode_bundle(&self.world.registry, bundle)?)?;
        for (id, _) in &components {
            self.require(*id, true)?;
        }
        let e = self.world.entities.borrow_mut().reserve();
        self.commands.push(Command::Spawn(e, components));
        Ok(e)
    }

    /// Adds or overwrites component `T` of `e` when the system returns.
    pub fn insert<T: Reflect>(&mut self, e: Entity, value: T) -> Result<()> {
        let id = self.world.id::<T>()?;
        self.require(id, true)?;
        if !self.world.is_alive(e) {
            return Err(dead(e));
        }
        let bytes = self.world.registry.encode(id, &value)?;
        self.world.registry.check_value(id, &bytes)?;
        self.commands.push(Command::Insert(e, id, bytes));
        Ok(())
    }

    /// Removes component `T` from `e` when the system returns.
    pub fn remove<T: Reflect>(&mut self, e: Entity) -> Result<()> {
        let id = self.world.id::<T>()?;
        self.require(id, true)?;
        if !self.world.is_alive(e) {
            return Err(dead(e));
        }
        self.commands.push(Command::Remove(e, id));
        Ok(())
    }

    // ---- packed bytes: the host form of the calls above, by SchemaId -----

    /// Spawns an entity from packed component bytes when the system returns
    /// (the byte form of [`Self::spawn`]; every component declared written).
    pub fn spawn_bytes(&mut self, components: Vec<(SchemaId, Vec<u8>)>) -> Result<Entity> {
        let components = self.world.prepare(components)?;
        for (id, _) in &components {
            self.require(*id, true)?;
        }
        let e = self.world.entities.borrow_mut().reserve();
        self.commands.push(Command::Spawn(e, components));
        Ok(e)
    }

    /// Adds or overwrites component `id` of `e` from packed bytes when the
    /// system returns (declared write).
    pub fn insert_bytes(&mut self, e: Entity, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.world.registry.check(id)?;
        self.require(id, true)?;
        if !self.world.is_alive(e) {
            return Err(dead(e));
        }
        self.world.registry.check_value(id, bytes)?;
        self.commands.push(Command::Insert(e, id, bytes.to_vec()));
        Ok(())
    }

    /// Removes component `id` from `e` when the system returns (declared
    /// write).
    pub fn remove_id(&mut self, e: Entity, id: SchemaId) -> Result<()> {
        self.world.registry.check(id)?;
        self.require(id, true)?;
        if !self.world.is_alive(e) {
            return Err(dead(e));
        }
        self.commands.push(Command::Remove(e, id));
        Ok(())
    }

    /// Packed bytes of component `id` of any entity (declared read).
    pub fn get_bytes(&self, e: Entity, id: SchemaId) -> Result<Vec<u8>> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        self.world.get_bytes(e, id)
    }

    /// Packed bytes of component `id` of `e`, written into a caller-owned buffer (declared read).
    pub fn get_bytes_into(&self, e: Entity, id: SchemaId, out: &mut Vec<u8>) -> Result<()> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        self.world.get_bytes_into(e, id, out)
    }

    /// Overwrites component `id` of an entity that has it from packed bytes,
    /// immediately (declared write; not a structural change).
    pub fn set_bytes(&self, e: Entity, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.world.registry.check(id)?;
        self.require(id, true)?;
        self.world.set_in_place(e, id, bytes)
    }

    /// Packed bytes of resource `id` (declared read; `Time` always).
    pub fn resource_bytes(&self, id: SchemaId) -> Result<Vec<u8>> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        self.world.resource_bytes(id)
    }

    /// [`World::resource_written`] of resource `id` (declared read).
    pub fn resource_written(&self, id: SchemaId) -> Result<Option<u64>> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        Ok(self.world.resource_written(id))
    }

    /// Overwrites resource `id`, which must be present, from packed bytes,
    /// immediately (declared write; never `Time`).
    pub fn set_resource_bytes(&self, id: SchemaId, bytes: &[u8]) -> Result<()> {
        let registry = &self.world.registry;
        registry.check(id)?;
        self.require(id, true)?;
        registry.check_value(id, bytes)?;
        let name = registry.name(id);
        let cell = self.world.resource_cell(id)?;
        let mut value = cell
            .try_borrow_mut(self.world.write_clock.next())
            .map_err(|_| busy(name))?;
        let info = registry.info(id);
        *value = match &info.rust {
            Some(rust) => ResourceValue::Typed((rust.decode)(&info.layout, bytes)?),
            None => ResourceValue::Raw(bytes.to_vec()),
        };
        Ok(())
    }

    /// Packed bytes of the events of `id` delivered this tick, in the order
    /// they were sent (declared read).
    pub fn events_bytes(&self, id: SchemaId) -> Result<Vec<Vec<u8>>> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        let queue = self.world.events[id.0 as usize]
            .try_borrow()
            .map_err(|_| busy(self.world.registry.name(id)))?;
        Ok(queue.current.to_vecs())
    }

    /// [`World::note_input_event`] from inside a system.
    pub fn note_input_event(&self, id: SchemaId) {
        self.world.note_input_event(id);
    }

    /// Sends event `id` from packed bytes; it is delivered at the next tick
    /// (declared write).
    pub fn send_bytes(&self, id: SchemaId, bytes: &[u8]) -> Result<()> {
        self.world.registry.check(id)?;
        self.require(id, true)?;
        self.world.registry.check_value(id, bytes)?;
        self.world.events[id.0 as usize]
            .try_borrow_mut()
            .map_err(|_| busy(self.world.registry.name(id)))?
            .pending
            .push(bytes);
        Ok(())
    }

    /// Whether resource `id` is present (declared read).
    pub fn has_resource_id(&self, id: SchemaId) -> Result<bool> {
        self.world.registry.check(id)?;
        self.require(id, false)?;
        Ok(self.world.has_resource_id(id))
    }

    /// The name of an entity, if it has one (names are readable by every
    /// system; one given in a system goes in when that system returns).
    pub fn name_of(&self, e: Entity) -> Option<&'w str> {
        self.world.name(e)
    }

    /// The live entity holding a name.
    pub fn find(&self, name: &str) -> Option<Entity> {
        self.world.find(name)
    }

    /// The live entity holding `PersistentId(hi, lo)`.
    pub fn find_persistent(&self, hi: u32, lo: u32) -> Option<Entity> {
        self.world.find_persistent(hi, lo)
    }

    /// The `PersistentId` of `e`, if present and non-zero.
    pub fn persistent_id_of(&self, e: Entity) -> Option<crate::persistent::PersistentId> {
        self.world.persistent_id_of(e)
    }

    /// Names `e` when the system returns, after the spawns it queued before
    /// (any system may name), so the systems after it and a snapshot they
    /// take have the name. A name another entity holds by then is not
    /// given ([`World::set_name`]'s refusal): check [`Self::find`] first.
    pub fn set_name(&mut self, e: Entity, name: &str) {
        self.commands.push(Command::Name(e, name.to_string()));
    }

    /// Runs `f` on the whole world when the system returns, in order with
    /// the changes the system queued before and after it (any system may:
    /// what `f` writes is not among the system's declared writes, so it is
    /// for work the engine does on a system's behalf, such as placing a
    /// scene under an entity the system spawned). An `Err` stops the tick
    /// as a failed command does.
    pub fn defer(&mut self, f: impl FnOnce(&mut World) -> Result<()> + 'static) {
        self.commands.push(Command::Run(Box::new(f)));
    }

    /// Despawns `e` when the system returns (any system may despawn). A
    /// second despawn of `e` in the same batch is a no-op; an `insert` or
    /// `remove` of `e` queued after it fails when applied and stops the tick.
    pub fn despawn(&mut self, e: Entity) -> Result<()> {
        if !self.world.is_alive(e) {
            return Err(dead(e));
        }
        self.commands.push(Command::Despawn(e));
        Ok(())
    }
}
