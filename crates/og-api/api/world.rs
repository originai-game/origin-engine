//! The world: an archetype ECS. Entities are generational handles; components are columns in engine memory.
//! Structural changes (spawn, despawn, insert, remove) invalidate typed views; the API refuses a stale view.
#![og::module(world, core(Entity, SpawnDesc, QueryDesc, World, Query, ArchetypeView))]

/// An entity: an index and a generation. The value is index + generation * 2^32, with the generation below 2^21, so it stays an exact JavaScript number.
/// Generations start at 1, so 0 is never a live entity.
#[og::handle]
pub struct Entity;

/// An Entity field: (index, generation) pairs.
#[og::column(array = Uint32Array, stride = 2, value = Entity)]
pub struct Entity;

/// How to spawn an entity. `{}` spawns an unnamed entity at the origin with a Transform.
#[og::desc]
pub struct SpawnDesc {
    /// A unique name; the probe and the command channel address the entity by it. Empty leaves it unnamed.
    pub name: String,
    /// The parent entity; the new entity's Transform is then relative to it. It gives the new entity an og.Parent, so inside a system og.Parent must be among the system's writes (as og.Transform must, unless `bare`).
    pub parent: Option<Entity>,
    /// The initial Transform.position.
    #[og::unit(m)]
    pub position: Vector3,
    /// The initial Transform.quaternion.
    pub quaternion: Quaternion,
    /// The initial Transform.scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// Spawn without a Transform: a pure data entity.
    pub bare: bool,
    /// Where a person would change it (`src/enemies.ts:42`), the probe's source of it (pick, marks). Outside a publish build (which keeps none) the runtime fills in the game line calling spawn (the first stack frame outside the engine and node_modules); a given value wins, so a helper may name its caller.
    pub source: String,
}

/// How world.restore takes a save.
#[og::desc]
pub struct RestoreDesc {
    /// Take the save's input too (og.Input, og.Pointers, og.Gamepad, og.PointerLock: keys, buttons and pointers held and this tick's edges) instead of keeping the host's, so the world is the one saved, hash and all. A selection keeps the host's input either way.
    pub session: bool,
}

/// What world.snapshot saves. `{}` (or no desc) saves the whole world; naming tags or resources saves a selection: the entities that carry every component of `with` (with all their components and names) and the resources `resources` names, nothing else. world.restore of a selection replaces the live entities that carry those tags by the saved ones (spawned anew in saved order, their Entity fields pointed at the new ids), sets those resources and leaves the rest of the world as it is.
#[og::desc]
pub struct SnapshotDesc {
    /// The tags: an entity carrying all of them is saved. Empty with `resources` empty: the whole world.
    pub with: List<AnyComponent>,
    /// The resources a selection keeps (settings, progress).
    pub resources: List<AnyResource>,
}

/// A type a save holds, as it was saved.
pub struct SaveType {
    /// Its reflected name (`Wallet`, `og.Transform`).
    pub name: String,
    /// Its fields, in saved order.
    pub fields: List<String>,
}

/// One saved value of a type: a component of an entity, or (entity null) the type's resource.
pub struct SaveRecord {
    /// The saved entity, or null for the resource.
    pub entity: Option<Entity>,
    /// The value's fields by name, as saved.
    pub value: WireValue,
}

/// How SaveEdit.setRecords writes a type.
#[og::desc]
pub struct SetRecordsDesc {
    /// The type to write them as, one this build declares; empty: the type itself (as this build declares it).
    pub into: String,
    /// The new values; a field a record leaves out takes its default, a key the type lacks is refused.
    pub records: List<SaveRecord>,
}

/// How SaveEdit.transform writes what it returns.
#[og::desc]
pub struct TransformDesc {
    /// The type to write the results as, one this build declares; empty: the type itself.
    pub into: String,
}

/// An entity a migration adds to a save.
#[og::desc]
pub struct SaveSpawnDesc {
    /// A unique name; empty leaves it unnamed.
    pub name: String,
    /// Its components by type name, each a value of the type as this build declares it (`{ "og.Transform": {}, Chest: { gold: 5 } }`).
    pub components: WireValue,
}

/// A value's new form: called once per saved value of the type, in storage order.
#[og::callback]
pub fn RecordFn(
    /// The old record: its fields by name, as saved.
    value: WireValue,
    /// Its entity, or null for the type's resource.
    entity: Option<Entity>,
) -> WireValue {
}

/// Where one saved value goes when its type splits.
#[og::callback]
pub fn SplitFn(
    /// The old record.
    value: WireValue,
    /// Its entity, or null for the resource.
    entity: Option<Entity>,
) -> WireValue {
}

/// One step of a game's save migration: changes the save from SaveMigration.from to the next version.
#[og::callback]
pub fn MigrateFn(
    /// The save, open for editing.
    save: SaveEdit,
) -> Result<Void> {
}

/// A game's explicit save edit (GameDesc.migrations): run on a current-engine save of version `from` on its way to GameDesc.saveVersion. Engine records and state are never upgraded.
pub struct SaveMigration {
    /// The save version it migrates from, to from + 1; from 1 to GameDesc.saveVersion - 1, each at most once.
    pub from: u32,
    /// The step.
    pub migrate: MigrateFn,
}

/// A current-engine save opened for explicit game-owned editing (world.openSave), every type with its saved fields. Each edit changes the save, not the world; world.restore takes the result and validates layouts strictly. An edit refused changes nothing. Entity ids are the saved world's.
pub trait SaveEdit {
    /// The game's save version the save was written at (1 for a save of a game that never declared one).
    #[og::prop]
    const version: u32;
    /// The types the save holds, in its table's order.
    #[og::returns("Refused once the save is closed.")]
    fn types() -> Result<List<SaveType>>;
    /// Whether the save holds a type.
    #[og::host(false)]
    fn has(
        /// The type's name.
        name: String,
    ) -> bool;
    /// A type's saved values: its components by entity in storage order, then its resource.
    #[og::returns("Refused for a type the save does not hold.")]
    fn records(
        /// The type's name.
        name: String,
    ) -> Result<List<SaveRecord>>;
    /// Replace a type's values (its components, its resource) with records written as this build's type `into`: the old type's values and queued events go, an entity keeps its other components and its place. A type the save does not hold is added (a component a new version gives saved entities).
    #[og::returns(
        "Refused, with nothing changed, for a type this build does not declare, a record that does not fit it, or an entity the save does not hold."
    )]
    fn setRecords(
        /// The saved type to replace.
        name: String,
        /// The type to write and the records.
        desc: SetRecordsDesc,
    ) -> Result<Void>;
    /// Rewrite every value of a type through `map`, which sees the old record: records(name), then setRecords with what map returned. With `into`, the type becomes that one (a rename that reshapes).
    #[og::host(false)]
    #[og::returns("Refused as setRecords is, or when map throws.")]
    fn transform(
        /// The saved type.
        name: String,
        /// The old record to the new one.
        map: RecordFn,
        /// The type the results are written as.
        desc: TransformDesc,
    ) -> Result<Void>;
    /// Split a type into several: each saved value is handed to `map`, whose answer names the new types' records; the old type goes. Every restore of the same save migrates to the same world and hash; it holds the records a world built at the new version holds, but its hash may differ from that world's by empty archetypes, so compare a split's result record by record, not by hash.
    #[og::host(false)]
    #[og::returns("Refused as setRecords is, or when map throws.")]
    fn split(
        /// The saved type.
        name: String,
        /// The old record to the new types' records.
        map: SplitFn,
    ) -> Result<Void>;
    /// Give a saved type another name, its fields and values as they are (a later restore maps them field by field against the type of the new name).
    #[og::returns("Refused for a name the save lacks, or one it already has.")]
    fn renameType(
        /// The saved name.
        from: String,
        /// The new name.
        to: String,
    ) -> Result<Void>;
    /// Give a saved type's field another name, its values as they are: `gold` saved, `coins` declared now, and every balance arrives.
    #[og::returns("Refused for a type or field the save lacks, or a name the type already has.")]
    fn renameField(
        /// The saved type.
        name: String,
        /// The saved field.
        from: String,
        /// The new name.
        to: String,
    ) -> Result<Void>;
    /// Remove a type from the save: its components, resource and queued events.
    #[og::returns("Refused for a type the save does not hold.")]
    fn dropType(
        /// The saved type.
        name: String,
    ) -> Result<Void>;
    /// Add an entity to the save, with components of this build's types: a whole save gives it the id the next spawn would take, a selection the next free one.
    #[og::returns(
        "Refused for a taken name, a type this build does not declare or a value that does not fit it."
    )]
    fn spawn(
        /// Its name and components.
        desc: SaveSpawnDesc,
    ) -> Result<Entity>;
    /// The save as text, at GameDesc.saveVersion: what world.restore takes.
    fn text() -> Result<String>;
    /// Let go of the open save. world.restore closes the ones it opens.
    fn close();
}

/// A world.restore applied: sent as the tick after it starts (after a mid-tick save, the first whole tick), not when the restore applies, so the world between the two hashes as the save did; read through world.events. The world came back as saved, request numbers and resources the session filled included; the session did not, so a system that reads this resets what belongs to the session.
#[og::event]
pub struct WorldRestored {
    /// The tick the world was at when the restore applied.
    #[og::unit(ticks)]
    pub from: u32,
    /// The saved tick: og.Time's tick right after the restore.
    #[og::unit(ticks)]
    pub tick: u32,
}

/// Which entities a query matches. The change filters (changed, added, removed) narrow an archetype's rows to those that pass every filter (ArchetypeView.rows) and read what happened since the last tick began; a component is tracked once a system filters on it (SystemDesc.changed, added, removed), and filtering on one no system tracks is refused.
#[og::desc]
pub struct QueryDesc {
    /// Components an entity must have.
    pub with: List<AnyComponent>,
    /// Components an entity must not have.
    pub without: List<AnyComponent>,
    /// Components (required, as `with`) whose value changed: a write that leaves a value as it was is not a change.
    pub changed: List<AnyComponent>,
    /// Components (required, as `with`) added: spawned with, or inserted into an entity without them.
    pub added: List<AnyComponent>,
    /// Components the entity lost (removed; a despawned entity is in no archetype, so it is in world.removed only).
    pub removed: List<AnyComponent>,
}

/// Which entities world.spatial places: every live entity with an og.Transform (and every component of `with`, none of `without`), at its og.Transform.position (relative to its parent, for a child).
#[og::desc]
pub struct SpatialDesc {
    /// Components an entity must have to be placed.
    pub with: List<AnyComponent>,
    /// Components an entity must not have.
    pub without: List<AnyComponent>,
    /// The hash's cell size; 0 picks one from the entities' spread. Answers never depend on it, only speed.
    #[og::min(0)]
    #[og::unit(m)]
    pub cell: f32,
}

/// One entity a spatial query found.
pub struct Neighbour {
    /// The entity.
    pub entity: Entity,
    /// Its distance from the query's centre.
    #[og::unit(m)]
    pub distance: f64,
}

/// A spatial hash of entities' positions as they were when world.spatial built it: it does not follow later moves (build it again after they move). Answers are ordered by distance, then by entity, so equal distances come out alike on every run and host. Valid for the system call or the call outside systems it was built in.
pub trait SpatialIndex {
    /// The entities it holds.
    #[og::prop]
    const count: u32;
    /// Every entity at most `radius` from `center`, nearest first.
    #[og::aliases(
        "radius query, nearby entities, within distance, range query, Unity Physics.OverlapSphere, neighbours"
    )]
    fn within(
        /// The centre.
        center: Vector3,
        /// The radius in metres; a negative one finds nothing.
        radius: f32,
    ) -> List<Neighbour>;
    /// The `count` entities nearest `center`, nearest first; fewer when it holds fewer.
    fn nearest(
        /// The centre.
        center: Vector3,
        /// How many.
        count: u32,
    ) -> List<Neighbour>;
}

/// The world a system, a command or a game callback is handed. Game code never holds a world beyond the call it was passed to.
pub trait World {
    /// Fixed steps taken since the world was created.
    #[og::prop]
    const tick: u32;
    /// Spawn an entity.
    #[og::aliases("instantiate, create entity, spawn object, Unity Instantiate, Godot add_child")]
    #[og::custom]
    #[og::returns("The new entity, or why it was refused (a duplicate name, a dead parent).")]
    fn spawn(
        /// Name, parent and initial transform.
        desc: SpawnDesc,
    ) -> Result<Entity>;
    /// Despawn an entity and its descendants. Its name is free again once the despawn applies: at once between ticks; inside a system when the system returns, so a later system of the same tick may spawn the name again but the despawning system itself may not.
    #[og::aliases("destroy entity, delete object, Unity Destroy, Godot queue_free")]
    #[og::custom]
    #[og::returns("Refused for a dead entity.")]
    fn despawn(
        /// The entity.
        entity: Entity,
    ) -> Result<Void>;
    /// Whether an entity handle is live.
    fn alive(
        /// The entity.
        entity: Entity,
    ) -> bool;
    /// Whether an entity has a component: what its archetype holds, as world.get reads it. Inside a system or hook too, whatever the caller's query declares (a hook has none); a structural change the caller made is seen once it applies, when the caller returns.
    fn has<C: AnyComponent>(
        /// The entity.
        entity: Entity,
        /// The component token.
        component: C,
    ) -> bool;
    /// Add a component to an entity, or overwrite it when present. A structural change. Every field is checked against its reflected min/max before the component is changed; an out-of-range value returns an error, never a clamped value. Inside a system the component must be among its writes (undeclared: thrown, or in a publish build refused).
    #[og::custom]
    #[og::returns(
        "Refused for a dead entity, an unregistered component or a field outside its reflected range."
    )]
    fn insert<C: AnyComponent>(
        /// The entity.
        entity: Entity,
        /// The component token.
        component: C,
        /// Field values; omitted fields take their defaults.
        #[og::optional]
        value: Partial<Value<C>>,
    ) -> Result<Void>;
    /// Remove a component from an entity. A structural change. Inside a system the component must be among its writes (undeclared: thrown, or in a publish build refused).
    #[og::custom]
    #[og::returns("Refused for a dead entity or a component it does not have.")]
    fn remove<C: AnyComponent>(
        /// The entity.
        entity: Entity,
        /// The component token.
        component: C,
    ) -> Result<Void>;
    /// Copy one entity's component value. For bulk work use a system's typed views. Inside a system the component must be among its reads or writes (undeclared: thrown, or in a publish build refused), so a refusal is never mistaken for an entity without it.
    #[og::custom]
    fn get<C: AnyComponent>(
        /// The entity.
        entity: Entity,
        /// The component token.
        component: C,
    ) -> Result<Value<C>>;
    /// Write some fields of one entity's component. Inside a system the component must be among its writes (undeclared: thrown, or in a publish build refused).
    #[og::custom]
    #[og::returns("Refused for a dead entity or a component it does not have.")]
    fn set<C: AnyComponent>(
        /// The entity.
        entity: Entity,
        /// The component token.
        component: C,
        /// The fields to write.
        value: Partial<Value<C>>,
    ) -> Result<Void>;
    /// A resource's live value: the same handle every time, its fields typed reads and writes of the resource's packed record (no JSON; ease strings in the host timing codec). A read after an engine call or a system boundary sees the engine's value; writes reach the engine before the next engine call and when the system or command returns. Inside a system the resource must be among its reads or writes (writes to set a field): undeclared, it throws in a dev or release build naming the system and resource and fails the tick; a publish build refuses it and logs once per system.
    #[og::custom]
    #[og::returns(
        "Refused for an unregistered resource (or, in a publish build, one the running system did not declare)."
    )]
    fn resource<R: AnyResource>(
        /// The resource token.
        resource: R,
    ) -> Result<Value<R>>;
    /// The entities whose og.Parent is `entity`, in entity order (index, then generation). Any system may ask: it reads only the hierarchy.
    #[og::returns("Empty for a dead entity or one without children.")]
    fn children(
        /// The parent.
        entity: Entity,
    ) -> List<Entity>;
    /// Entities that lost a component: removed from them, or despawned with it. Inside a system, since the system last ran (the component among its reads or writes); between ticks, since the last tick began. The world keeps a tick's removals through the next tick. The component must be tracked (a system filters on it: SystemDesc.changed, added or removed).
    #[og::custom]
    #[og::returns("In entity order; refused for a component no system tracks.")]
    fn removed<C: AnyComponent>(
        /// The component token.
        component: C,
    ) -> Result<List<Entity>>;
    /// A spatial hash of the entities SpatialDesc selects, for radius and k-nearest queries on entities without colliders (og.physics answers those with). Inside a system, og.Transform must be among its reads or writes; the index holds the positions as the system sees them when it is built.
    #[og::custom]
    fn spatial(
        /// Which entities, and the cell size.
        #[og::optional]
        desc: SpatialDesc,
    ) -> Result<SpatialIndex>;
    /// A state machine's current value (GameDesc.states).
    #[og::returns("Null for a name GameDesc.states does not declare.")]
    fn state(
        /// The state machine.
        name: String,
    ) -> Option<String>;
    /// Ask a state machine to move to a value as the next tick begins: that tick runs the systems leaving the old value (SystemDesc.when exit), then those entering the new one (enter), then its systems, those bound to a value (during) only while the machine holds it. The last ask before the tick wins; asking for the value it holds cancels one asked for. Any system may ask.
    #[og::returns("Refused for an unknown state machine or value.")]
    fn setState(
        /// The state machine.
        name: String,
        /// One of its values.
        value: String,
    ) -> Result<Void>;
    /// The entity with a name.
    #[og::returns("Null when no live entity has the name.")]
    fn find(
        /// The current name, given at spawn or by setName.
        name: String,
    ) -> Option<Entity>;
    /// The live entity carrying `og.PersistentId(hi, lo)` in O(1), surviving cell unload/reload and save/restore.
    #[og::returns("Null when no live entity carries that persistent id (or hi == 0 and lo == 0).")]
    fn findPersistent(
        /// High 32 bits of the persistent identity.
        hi: u32,
        /// Low 32 bits of the persistent identity.
        lo: u32,
    ) -> Option<Entity>;
    /// Mint a new deterministic, non-zero, collision-free `og.PersistentId` from the world's `og.Rng`. Inside a system, `og.Rng` must be among its writes.
    #[og::returns("A fresh PersistentId, or why it was refused.")]
    fn mintPersistentId() -> Result<PersistentId>;
    /// Where an entity came from when it was placed from a prefab: its og.PrefabLink (the prefab, its node, the instance's root).
    #[og::returns("Null for an entity not placed from a prefab, or a dead one.")]
    fn prefabOf(
        /// The entity.
        entity: Entity,
    ) -> Option<PrefabLink>;
    /// An entity's name.
    #[og::returns("Null for an unnamed or dead entity.")]
    fn nameOf(
        /// The entity.
        entity: Entity,
    ) -> Option<String>;
    /// Name or rename a live entity without replacing it. find and nameOf see the new name immediately and the old name is freed. In a system the ECS change applies when the system returns, before later systems and their snapshots; any system may name. Names are saved and hashed.
    #[og::aliases("rename entity, live rename, change entity name")]
    #[og::returns(
        "Refused for a dead entity, an invalid name, or a name held by another entity or a pending scene instance. Naming it with its own name succeeds."
    )]
    fn setName(
        /// The live entity.
        entity: Entity,
        /// Non-empty, at most 256 UTF-8 bytes, not starting with #; no whitespace, :, ; or =.
        name: String,
    ) -> Result<Void>;
    /// A query over the current archetypes, for commands and callbacks (GameDesc.start, a command, a UI callback). Inside a system it is refused, by design: a system receives its one query (every component of its reads and writes) as its first argument; loop over another archetype in a system of its own.
    #[og::custom]
    fn query(
        /// The components to match.
        desc: QueryDesc,
    ) -> Result<Query>;
    /// The events of one type, oldest first. Inside a system: those emitted during the previous tick (by any system, before or after this one) or by the host since, the same list for every system of the tick; between ticks: those emitted since the last tick, which the next tick delivers. Inside a system the event must be among its reads or writes (undeclared: thrown, or in a publish build refused and logged once).
    #[og::custom]
    fn events<E: AnyEvent>(
        /// The event token.
        event: E,
    ) -> List<Value<E>>;
    /// Emit an event; every reader sees it during the next tick, whatever the systems' order (a system after the sender in this tick does not), while a component the sender writes is seen at once. Inside a system the event must be among its writes (undeclared: thrown, or in a publish build refused and logged once).
    #[og::custom]
    fn emit<E: AnyEvent>(
        /// The event token.
        event: E,
        /// The event's fields.
        payload: Value<E>,
    ) -> Result<Void>;
    /// Spawn a loaded scene, prefab or glTF asset into the world: a root entity from the desc, then (for a scene or prefab) every entity under it with its components (a scene's with their names, a prefab's unnamed, each with an og.PrefabLink to it), or (for a glTF) a Model on the root.
    /// Scene entity names must be free: a name already in use refuses the whole instantiation before anything spawns.
    /// Inside a system the root is spawned as world.spawn spawns one there, and what is under it is in the world when the system returns.
    #[og::custom]
    #[og::returns(
        "The root entity, or why it was refused (an asset still loading, a failed asset)."
    )]
    fn instantiate(
        /// A ready asset from og.load.
        asset: Asset,
        /// Name, parent and transform of the root entity.
        desc: SpawnDesc,
    ) -> Result<Entity>;
    /// The world as og-save: text: entities, components, names, resources, pending events, module state, schema hashes, and GameDesc.saveVersion. Compatibility is validated strictly by format version, checksum, and per-schema layout hashes (across engine builds whose schemas match). Available in every build with identical text on both hosts. SnapshotDesc selects tagged entities or resources. Inside a system it captures mid-tick state without queued structural changes; restore completes that tick. Make this the system's last write. Between ticks it captures the world between ticks. It holds the og.ui.scope stores (except those created with `{ session: true }`), so GameDesc.ui's registration, which is still declaring them, may not call it; a handler registration attaches (a button's press) may, as it may world.restore. For a retry within this session use world.saveCheckpoint and world.restoreCheckpoint instead of storing the text yourself.
    #[og::aliases(
        "save game, savegame, checkpoint, serialise the world, persist state, quick save"
    )]
    #[og::custom]
    #[og::returns(
        "The save, or why not (the world could not be read, or SnapshotDesc names a type this world does not register)."
    )]
    fn snapshot(
        /// The whole world, or a selection: tagged entities and chosen resources.
        #[og::optional]
        desc: SnapshotDesc,
    ) -> Result<String>;
    /// Save a named checkpoint for this world session. Call `world.saveCheckpoint("start")` last in GameDesc.start for a repeatable new game, or last in a system for a retry. Reusing the name replaces it only on success. Checkpoints survive restore but are not part of a snapshot, replay hash or platform save. For persistent saves use world.snapshot and og.platform.saveSlot.
    #[og::aliases("restart level, new game, retry, save checkpoint, quicksave")]
    #[og::host(false)]
    #[og::returns("Refused for an empty name or as world.snapshot is refused.")]
    fn saveCheckpoint(
        /// A stable name, such as `start` or `boss`.
        name: String,
        /// The whole world by default, or a selection as in world.snapshot.
        #[og::optional]
        desc: SnapshotDesc,
    ) -> Result<Void>;
    /// Restore a session checkpoint without consuming it. `world.restoreCheckpoint("start")` returns to the start saved by world.saveCheckpoint. The timing, og.WorldRestored event and run-time asset lifetimes are the same as world.restore.
    #[og::aliases("restart level, play again, retry checkpoint, load checkpoint, quickload")]
    #[og::host(false)]
    #[og::returns("Refused if this session has no such checkpoint or as world.restore is refused.")]
    fn restoreCheckpoint(
        /// The name passed to world.saveCheckpoint.
        name: String,
    ) -> Result<Void>;
    /// Open a save for editing (SaveEdit), without restoring it. GameDesc.migrations may explicitly edit game-owned records (including unloaded persisted StreamCells) before strict layout validation.
    #[og::custom]
    #[og::returns(
        "Refused for text world.snapshot did not write, or a save of a newer GameDesc.saveVersion."
    )]
    fn openSave(
        /// The text world.snapshot returned.
        save: String,
    ) -> Result<SaveEdit>;
    /// Replace the world with a snapshot; a selection replaces only its tagged entities and resources. Changed saved layouts are refused unless explicitly migrated by GameDesc.migrations; a refusal or throw refuses the restore. The session stays unless requested. Applies at tick end inside a system, before the next tick in a command, otherwise at once; the next tick delivers og.WorldRestored. The og.ui.scope stores take their saved values as it applies: at once, by the time this call returns; otherwise as the next tick starts, before any of its systems runs. A mid-tick save resumes its tick. Load collider meshes first. An asset made at run time and freed since the snapshot stays freed (a run-time tilemap, world state, is made again): a restored component naming one names a dead handle and draws, plays or plans as with 0 until the game makes the asset again (on og.WorldRestored) and names the new handle, which a restart check reads as the old when the same call made it from the same arguments.
    #[og::custom]
    #[og::returns(
        "Refused, with nothing changed, for text world.snapshot did not write, a newer saveVersion, a refused game edit, an unloaded collider mesh, or a changed saved layout: the reason names the incompatibility."
    )]
    fn restore(
        /// The text world.snapshot returned.
        save: String,
        /// Whether to restore the saved input instead of keeping the host's.
        desc: RestoreDesc,
    ) -> Result<Void>;
}

/// A set of matched archetypes. Iterate archetypes, never entities one by one.
#[og::custom]
pub trait Query {
    /// The matched archetypes this tick.
    #[og::host(false)]
    fn archetypes() -> List<ArchetypeView>;
    /// The number of matched entities.
    fn count() -> u32;
}

/// Callback invoked for each matching row in `ArchetypeView.forEachRow`.
#[og::callback]
pub fn RowFn(
    /// Row index in the archetype's typed arrays (0 to count - 1).
    row: u32,
    /// Generational entity handle at this row.
    entity: Entity,
) {
}

/// One archetype's columns for this tick. Views are invalidated by structural changes; using a stale view throws `OgError` (`STALE_VIEW`) with the tick and the system it belonged to.
#[og::custom]
pub trait ArchetypeView {
    /// The number of entities in the archetype.
    #[og::prop]
    const count: u32;
    /// The tick this view belongs to.
    #[og::prop]
    const tick: u32;
    /// The entities as (index, generation) pairs: entity i is at 2i and 2i + 1. These are not handles: for a handle use entity(i) (world.despawn, get, set, insert and remove refuse a bare index, naming the call). A view of the engine's own list, like a column: read it, never write it.
    #[og::prop]
    #[og::host(false)]
    const entities: Uint32Array;
    /// The rows the query's change filters pass (SystemDesc.changed, added, removed; QueryDesc's), in row order; every row, 0 to count - 1, for a query without them. Columns still hold every row: loop over rows and index the columns with them.
    #[og::prop]
    const rows: Uint32Array;
    /// The handle of entity i.
    fn entity(
        /// The row, from 0 to count - 1.
        index: u32,
    ) -> Entity;
    /// Bounds-checked handle of entity i; throws `OgError` (`OUT_OF_RANGE`) if `index >= count`.
    #[og::host(false)]
    fn entityAt(
        /// The row, from 0 to count - 1.
        index: u32,
    ) -> Entity;
    /// Row-safe iteration over every passing row in `rows`, invoking `run(row, entity)` without allocations.
    #[og::host(false)]
    fn forEachRow(
        /// Callback invoked for each row index and its entity handle.
        run: RowFn,
    );
    /// Explicitly release all column borrows held by this view so later `world.get`/`world.set` calls in the same system do not hit a borrow conflict.
    #[og::host(false)]
    fn release();
    /// The handle a field of entity i holds (an Entity, a TableRow, an asset), typed as the field's value: what world.get answers for it, without reading the whole component. Its column holds two u32 words a row, not handles. Throws for a field that holds no single handle, as column does for a component the system did not declare.
    #[og::aliases("read handle column, table row from column, entity field from column")]
    #[og::host(false)]
    fn handle<C: AnyComponent, K: HandleField<C>>(
        /// The component token.
        component: C,
        /// The field, such as `row`.
        field: K,
        /// The row, from 0 to count - 1.
        index: u32,
    ) -> FieldValue<C, K>;
    /// Whether the archetype carries a component.
    #[og::host(false)]
    fn has<C: AnyComponent>(
        /// The component token.
        component: C,
    ) -> bool;
    /// The typed views of a component's fields: one typed array per field, `count * stride` long.
    /// Writing requires the component among the system's writes; reading among its reads or writes.
    #[og::host(false)]
    fn column<C: AnyComponent>(
        /// The component token.
        component: C,
    ) -> View<C>;
    /// target += source * scale, row by row, in the engine: the integrate step (position += velocity * dt) as one call per archetype instead of a loop over its entities in JavaScript. It covers the rows the query's change filters pass (rows), every row without them.
    /// Both fields are f32 or f32 vectors of the same width (Vector2, Vector3, Vector4). The target's component must be among the system's writes, the source's among its reads or writes. Each element is computed in double precision and rounded once, so the result is the same bits as `t[i] += s[i] * scale` over the columns in JavaScript.
    #[og::host(false)]
    #[og::returns(
        "Refused, with nothing changed, for a field that is missing or not f32, fields of different widths, a component the system did not declare or the archetype lacks, or a stale view."
    )]
    fn addScaled<C: AnyComponent, S: AnyComponent>(
        /// The component written.
        target: C,
        /// The target's field, such as `position`.
        targetField: String,
        /// The component read (it may be the target).
        source: S,
        /// The source's field, such as `v`.
        sourceField: String,
        /// The factor, such as time.dt.
        scale: f64,
    ) -> Result<Void>;
}
