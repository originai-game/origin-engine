<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-World"></a>

### `World` (interface)

The world a system, a command or a game callback is handed. Game code never holds a world beyond the call it was passed to.

```rust
/// The world a system, a command or a game callback is handed. Game code never holds a world beyond the call it was passed to.
pub trait World {
  // members follow, each quoted below
```

<sub>Module `world` line 288</sub>

<a id="member-World-tick"></a>

#### `World.tick` (property)

Fixed steps taken since the world was created.

```ts
readonly tick: number
```

Binding symbol `og_world_get_tick` · publish builds: kept

```rust
/// Fixed steps taken since the world was created.
#[og::prop]
const tick: u32;
```

<sub>Module `world` line 290</sub>

<a id="member-World-spawn"></a>

#### `World.spawn`

Spawn an entity.

Also known as: instantiate, create entity, spawn object, Unity Instantiate, Godot add_child

```ts
World.spawn(desc?: SpawnDesc): Result<Entity>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SpawnDesc` | yes | Name, parent and initial transform. |

**Returns** `Result<Entity>`: The new entity, or why it was refused (a duplicate name, a dead parent).

Binding symbol `og_world_spawn` · publish builds: kept

```rust
/// Spawn an entity.
#[og::aliases("instantiate, create entity, spawn object, Unity Instantiate, Godot add_child")]
#[og::custom]
#[og::returns("The new entity, or why it was refused (a duplicate name, a dead parent).")]
fn spawn(
    /// Name, parent and initial transform.
    desc: SpawnDesc,
) -> Result<Entity>;
```

<sub>Module `world` line 293</sub>

<a id="member-World-despawn"></a>

#### `World.despawn`

Despawn an entity and its descendants. Its name is free again once the despawn applies: at once between ticks; inside a system when the system returns, so a later system of the same tick may spawn the name again but the despawning system itself may not.

Also known as: destroy entity, delete object, Unity Destroy, Godot queue_free

```ts
World.despawn(entity: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |

**Returns** `Result<void>`: Refused for a dead entity.

Binding symbol `og_world_despawn` · publish builds: kept

```rust
/// Despawn an entity and its descendants. Its name is free again once the despawn applies: at once between ticks; inside a system when the system returns, so a later system of the same tick may spawn the name again but the despawning system itself may not.
#[og::aliases("destroy entity, delete object, Unity Destroy, Godot queue_free")]
#[og::custom]
#[og::returns("Refused for a dead entity.")]
fn despawn(
    /// The entity.
    entity: Entity,
) -> Result<Void>;
```

<sub>Module `world` line 301</sub>

<a id="member-World-alive"></a>

#### `World.alive`

Whether an entity handle is live.

```ts
World.alive(entity: Entity): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |

**Returns** `boolean`.

Binding symbol `og_world_alive` · publish builds: kept

```rust
/// Whether an entity handle is live.
fn alive(
    /// The entity.
    entity: Entity,
) -> bool;
```

<sub>Module `world` line 309</sub>

<a id="member-World-has"></a>

#### `World.has`

Whether an entity has a component: what its archetype holds, as world.get reads it. Inside a system or hook too, whatever the caller's query declares (a hook has none); a structural change the caller made is seen once it applies, when the caller returns.

```ts
World.has<C extends AnyComponent>(entity: Entity, component: C): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |
| `component` | `C` | no | The component token. |

**Returns** `boolean`.

Binding symbol `og_world_has` · publish builds: kept

```rust
/// Whether an entity has a component: what its archetype holds, as world.get reads it. Inside a system or hook too, whatever the caller's query declares (a hook has none); a structural change the caller made is seen once it applies, when the caller returns.
fn has<C: AnyComponent>(
    /// The entity.
    entity: Entity,
    /// The component token.
    component: C,
) -> bool;
```

<sub>Module `world` line 314</sub>

<a id="member-World-insert"></a>

#### `World.insert`

Add a component to an entity, or overwrite it when present. A structural change. Every field is checked against its reflected min/max before the component is changed; an out-of-range value returns an error, never a clamped value.

```ts
World.insert<C extends AnyComponent>(entity: Entity, component: C, value?: Partial<Value<C>>): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |
| `component` | `C` | no | The component token. |
| `value` | `Partial<Value<C>>` | yes | Field values; omitted fields take their defaults. |

**Returns** `Result<void>`: Refused for a dead entity, an unregistered component or a field outside its reflected range.

Binding symbol `og_world_insert` · publish builds: kept

```rust
/// Add a component to an entity, or overwrite it when present. A structural change. Every field is checked against its reflected min/max before the component is changed; an out-of-range value returns an error, never a clamped value.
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
```

<sub>Module `world` line 321</sub>

<a id="member-World-remove"></a>

#### `World.remove`

Remove a component from an entity. A structural change.

```ts
World.remove<C extends AnyComponent>(entity: Entity, component: C): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |
| `component` | `C` | no | The component token. |

**Returns** `Result<void>`: Refused for a dead entity or a component it does not have.

Binding symbol `og_world_remove` · publish builds: kept

```rust
/// Remove a component from an entity. A structural change.
#[og::custom]
#[og::returns("Refused for a dead entity or a component it does not have.")]
fn remove<C: AnyComponent>(
    /// The entity.
    entity: Entity,
    /// The component token.
    component: C,
) -> Result<Void>;
```

<sub>Module `world` line 335</sub>

<a id="member-World-get"></a>

#### `World.get`

Copy one entity's component value. For bulk work use a system's typed views.

```ts
World.get<C extends AnyComponent>(entity: Entity, component: C): Result<Value<C>>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |
| `component` | `C` | no | The component token. |

**Returns** `Result<Value<C>>`.

Binding symbol `og_world_get` · publish builds: kept

```rust
/// Copy one entity's component value. For bulk work use a system's typed views.
#[og::custom]
fn get<C: AnyComponent>(
    /// The entity.
    entity: Entity,
    /// The component token.
    component: C,
) -> Result<Value<C>>;
```

<sub>Module `world` line 344</sub>

<a id="member-World-set"></a>

#### `World.set`

Write some fields of one entity's component.

```ts
World.set<C extends AnyComponent>(entity: Entity, component: C, value: Partial<Value<C>>): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |
| `component` | `C` | no | The component token. |
| `value` | `Partial<Value<C>>` | no | The fields to write. |

**Returns** `Result<void>`: Refused for a dead entity or a component it does not have.

Binding symbol `og_world_set` · publish builds: kept

```rust
/// Write some fields of one entity's component.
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
```

<sub>Module `world` line 352</sub>

<a id="member-World-resource"></a>

#### `World.resource`

A resource's live value: the same handle every time, its fields typed reads and writes of the resource's packed record (no JSON; ease strings in the host timing codec). A read after an engine call or a system boundary sees the engine's value; writes reach the engine before the next engine call and when the system or command returns. Inside a system the resource must be among its reads or writes (writes to set a field): undeclared, it throws in a dev or release build naming the system and resource and fails the tick; a publish build refuses it and logs once per system.

```ts
World.resource<R extends AnyResource>(resource: R): Result<Value<R>>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `resource` | `R` | no | The resource token. |

**Returns** `Result<Value<R>>`: Refused for an unregistered resource (or, in a publish build, one the running system did not declare).

Binding symbol `og_world_resource` · publish builds: kept

```rust
/// A resource's live value: the same handle every time, its fields typed reads and writes of the resource's packed record (no JSON; ease strings in the host timing codec). A read after an engine call or a system boundary sees the engine's value; writes reach the engine before the next engine call and when the system or command returns. Inside a system the resource must be among its reads or writes (writes to set a field): undeclared, it throws in a dev or release build naming the system and resource and fails the tick; a publish build refuses it and logs once per system.
#[og::custom]
#[og::returns(
    "Refused for an unregistered resource (or, in a publish build, one the running system did not declare)."
)]
fn resource<R: AnyResource>(
    /// The resource token.
    resource: R,
) -> Result<Value<R>>;
```

<sub>Module `world` line 363</sub>

<a id="member-World-children"></a>

#### `World.children`

The entities whose og.Parent is `entity`, in entity order (index, then generation). Any system may ask: it reads only the hierarchy.

```ts
World.children(entity: Entity): readonly Entity[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The parent. |

**Returns** `readonly Entity[]`: Empty for a dead entity or one without children.

Binding symbol `og_world_children` · publish builds: kept

```rust
/// The entities whose og.Parent is `entity`, in entity order (index, then generation). Any system may ask: it reads only the hierarchy.
#[og::returns("Empty for a dead entity or one without children.")]
fn children(
    /// The parent.
    entity: Entity,
) -> List<Entity>;
```

<sub>Module `world` line 372</sub>

<a id="member-World-removed"></a>

#### `World.removed`

Entities that lost a component: removed from them, or despawned with it. Inside a system, since the system last ran (the component among its reads or writes); between ticks, since the last tick began. The world keeps a tick's removals through the next tick. The component must be tracked (a system filters on it: SystemDesc.changed, added or removed).

```ts
World.removed<C extends AnyComponent>(component: C): Result<readonly Entity[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `component` | `C` | no | The component token. |

**Returns** `Result<readonly Entity[]>`: In entity order; refused for a component no system tracks.

Binding symbol `og_world_removed` · publish builds: kept

```rust
/// Entities that lost a component: removed from them, or despawned with it. Inside a system, since the system last ran (the component among its reads or writes); between ticks, since the last tick began. The world keeps a tick's removals through the next tick. The component must be tracked (a system filters on it: SystemDesc.changed, added or removed).
#[og::custom]
#[og::returns("In entity order; refused for a component no system tracks.")]
fn removed<C: AnyComponent>(
    /// The component token.
    component: C,
) -> Result<List<Entity>>;
```

<sub>Module `world` line 378</sub>

<a id="member-World-spatial"></a>

#### `World.spatial`

A spatial hash of the entities SpatialDesc selects, for radius and k-nearest queries on entities without colliders (og.physics answers those with). Inside a system, og.Transform must be among its reads or writes; the index holds the positions as the system sees them when it is built.

```ts
World.spatial(desc?: SpatialDesc): Result<SpatialIndex>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SpatialDesc` | yes | Which entities, and the cell size. |

**Returns** `Result<SpatialIndex>`.

Binding symbol `og_world_spatial` · publish builds: kept

```rust
/// A spatial hash of the entities SpatialDesc selects, for radius and k-nearest queries on entities without colliders (og.physics answers those with). Inside a system, og.Transform must be among its reads or writes; the index holds the positions as the system sees them when it is built.
#[og::custom]
fn spatial(
    /// Which entities, and the cell size.
    #[og::optional]
    desc: SpatialDesc,
) -> Result<SpatialIndex>;
```

<sub>Module `world` line 385</sub>

<a id="member-World-state"></a>

#### `World.state`

A state machine's current value (GameDesc.states).

```ts
World.state(name: string): string | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The state machine. |

**Returns** `string | null`: Null for a name GameDesc.states does not declare.

Binding symbol `og_world_state` · publish builds: kept

```rust
/// A state machine's current value (GameDesc.states).
#[og::returns("Null for a name GameDesc.states does not declare.")]
fn state(
    /// The state machine.
    name: String,
) -> Option<String>;
```

<sub>Module `world` line 392</sub>

<a id="member-World-setState"></a>

#### `World.setState`

Ask a state machine to move to a value as the next tick begins: that tick runs the systems leaving the old value (SystemDesc.when exit), then those entering the new one (enter), then its systems, those bound to a value (during) only while the machine holds it. The last ask before the tick wins; asking for the value it holds cancels one asked for. Any system may ask.

```ts
World.setState(name: string, value: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The state machine. |
| `value` | `string` | no | One of its values. |

**Returns** `Result<void>`: Refused for an unknown state machine or value.

Binding symbol `og_world_set_state` · publish builds: kept

```rust
/// Ask a state machine to move to a value as the next tick begins: that tick runs the systems leaving the old value (SystemDesc.when exit), then those entering the new one (enter), then its systems, those bound to a value (during) only while the machine holds it. The last ask before the tick wins; asking for the value it holds cancels one asked for. Any system may ask.
#[og::returns("Refused for an unknown state machine or value.")]
fn setState(
    /// The state machine.
    name: String,
    /// One of its values.
    value: String,
) -> Result<Void>;
```

<sub>Module `world` line 398</sub>

<a id="member-World-find"></a>

#### `World.find`

The entity with a name.

```ts
World.find(name: string): Entity | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The current name, given at spawn or by setName. |

**Returns** `Entity | null`: Null when no live entity has the name.

Binding symbol `og_world_find` · publish builds: kept

```rust
/// The entity with a name.
#[og::returns("Null when no live entity has the name.")]
fn find(
    /// The current name, given at spawn or by setName.
    name: String,
) -> Option<Entity>;
```

<sub>Module `world` line 406</sub>

<a id="member-World-prefabOf"></a>

#### `World.prefabOf`

Where an entity came from when it was placed from a prefab: its og.PrefabLink (the prefab, its node, the instance's root).

```ts
World.prefabOf(entity: Entity): PrefabLink | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |

**Returns** `PrefabLink | null`: Null for an entity not placed from a prefab, or a dead one.

Binding symbol `og_world_prefab_of` · publish builds: kept

```rust
/// Where an entity came from when it was placed from a prefab: its og.PrefabLink (the prefab, its node, the instance's root).
#[og::returns("Null for an entity not placed from a prefab, or a dead one.")]
fn prefabOf(
    /// The entity.
    entity: Entity,
) -> Option<PrefabLink>;
```

<sub>Module `world` line 412</sub>

<a id="member-World-nameOf"></a>

#### `World.nameOf`

An entity's name.

```ts
World.nameOf(entity: Entity): string | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The entity. |

**Returns** `string | null`: Null for an unnamed or dead entity.

Binding symbol `og_world_name_of` · publish builds: kept

```rust
/// An entity's name.
#[og::returns("Null for an unnamed or dead entity.")]
fn nameOf(
    /// The entity.
    entity: Entity,
) -> Option<String>;
```

<sub>Module `world` line 418</sub>

<a id="member-World-setName"></a>

#### `World.setName`

Name or rename a live entity without replacing it. find and nameOf see the new name immediately and the old name is freed. In a system the ECS change applies when the system returns, before later systems and their snapshots; any system may name. Names are saved and hashed.

Also known as: rename entity, live rename, change entity name

```ts
World.setName(entity: Entity, name: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `entity` | `Entity` | no | The live entity. |
| `name` | `string` | no | Non-empty, at most 256 UTF-8 bytes, not starting with #; no whitespace, :, ; or =. |

**Returns** `Result<void>`: Refused for a dead entity, an invalid name, or a name held by another entity or a pending scene instance. Naming it with its own name succeeds.

Binding symbol `og_world_set_name` · publish builds: kept

```rust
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
```

<sub>Module `world` line 424</sub>

<a id="member-World-query"></a>

#### `World.query`

A query over the current archetypes, for commands and callbacks (GameDesc.start, a command, a UI callback). Inside a system it is refused, by design: a system receives its one query (every component of its reads and writes) as its first argument; loop over another archetype in a system of its own.

```ts
World.query(desc?: QueryDesc): Result<Query>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `QueryDesc` | yes | The components to match. |

**Returns** `Result<Query>`.

Binding symbol `og_world_query` · publish builds: kept

```rust
/// A query over the current archetypes, for commands and callbacks (GameDesc.start, a command, a UI callback). Inside a system it is refused, by design: a system receives its one query (every component of its reads and writes) as its first argument; loop over another archetype in a system of its own.
#[og::custom]
fn query(
    /// The components to match.
    desc: QueryDesc,
) -> Result<Query>;
```

<sub>Module `world` line 435</sub>

<a id="member-World-events"></a>

#### `World.events`

The events of one type emitted during the previous tick and this one, oldest first. Inside a system the event must be among its reads or writes (undeclared: thrown, or in a publish build refused and logged once).

```ts
World.events<E extends AnyEvent>(event: E): readonly Value<E>[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `event` | `E` | no | The event token. |

**Returns** `readonly Value<E>[]`.

Binding symbol `og_world_events` · publish builds: kept

```rust
/// The events of one type emitted during the previous tick and this one, oldest first. Inside a system the event must be among its reads or writes (undeclared: thrown, or in a publish build refused and logged once).
#[og::custom]
fn events<E: AnyEvent>(
    /// The event token.
    event: E,
) -> List<Value<E>>;
```

<sub>Module `world` line 441</sub>

<a id="member-World-emit"></a>

#### `World.emit`

Emit an event; readers see it this tick and the next. Inside a system the event must be among its writes (undeclared: thrown, or in a publish build refused and logged once).

```ts
World.emit<E extends AnyEvent>(event: E, payload: Value<E>): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `event` | `E` | no | The event token. |
| `payload` | `Value<E>` | no | The event's fields. |

**Returns** `Result<void>`.

Binding symbol `og_world_emit` · publish builds: kept

```rust
/// Emit an event; readers see it this tick and the next. Inside a system the event must be among its writes (undeclared: thrown, or in a publish build refused and logged once).
#[og::custom]
fn emit<E: AnyEvent>(
    /// The event token.
    event: E,
    /// The event's fields.
    payload: Value<E>,
) -> Result<Void>;
```

<sub>Module `world` line 447</sub>

<a id="member-World-instantiate"></a>

#### `World.instantiate`

Spawn a loaded scene, prefab or glTF asset into the world: a root entity from the desc, then (for a scene or prefab) every entity under it with its components (a scene's with their names, a prefab's unnamed, each with an og.PrefabLink to it), or (for a glTF) a Model on the root.

Scene entity names must be free: a name already in use refuses the whole instantiation before anything spawns.

Inside a system the root is spawned as world.spawn spawns one there, and what is under it is in the world when the system returns.

```ts
World.instantiate(asset: Asset, desc?: SpawnDesc): Result<Entity>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `asset` | `Asset` | no | A ready asset from og.load. |
| `desc` | `SpawnDesc` | yes | Name, parent and transform of the root entity. |

**Returns** `Result<Entity>`: The root entity, or why it was refused (an asset still loading, a failed asset).

Binding symbol `og_world_instantiate` · publish builds: kept

```rust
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
```

<sub>Module `world` line 455</sub>

<a id="member-World-snapshot"></a>

#### `World.snapshot`

The world as og-save: text: entities, components, names, resources, pending events, module state, schema hashes, the exact engine build identity and GameDesc.saveVersion. Another engine build or saved layout is refused, never upgraded. Available in every build with identical text on both hosts. SnapshotDesc selects tagged entities or resources. Inside a system it captures mid-tick state without queued structural changes; restore completes that tick. Make this the system's last write. Between ticks it captures the world between ticks.

Also known as: save game, savegame, checkpoint, serialise the world, persist state, quick save

```ts
World.snapshot(desc?: SnapshotDesc): Result<string>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SnapshotDesc` | yes | The whole world, or a selection: tagged entities and chosen resources. |

**Returns** `Result<string>`: The save, or why not (the world could not be read, or SnapshotDesc names a type this world does not register).

Binding symbol `og_world_snapshot` · publish builds: kept

```rust
/// The world as og-save: text: entities, components, names, resources, pending events, module state, schema hashes, the exact engine build identity and GameDesc.saveVersion. Another engine build or saved layout is refused, never upgraded. Available in every build with identical text on both hosts. SnapshotDesc selects tagged entities or resources. Inside a system it captures mid-tick state without queued structural changes; restore completes that tick. Make this the system's last write. Between ticks it captures the world between ticks.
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
```

<sub>Module `world` line 468</sub>

<a id="member-World-openSave"></a>

#### `World.openSave`

Open a current-engine save for editing (SaveEdit), without restoring it. Other engine build identities are refused; the engine never upgrades its records or module state. GameDesc.migrations may explicitly edit game-owned records before strict layout validation.

```ts
World.openSave(save: string): Result<SaveEdit>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `save` | `string` | no | The text world.snapshot returned. |

**Returns** `Result<SaveEdit>`: Refused for text world.snapshot did not write, or a save of a newer GameDesc.saveVersion.

Binding symbol `og_world_open_save` · publish builds: kept

```rust
/// Open a current-engine save for editing (SaveEdit), without restoring it. Other engine build identities are refused; the engine never upgrades its records or module state. GameDesc.migrations may explicitly edit game-owned records before strict layout validation.
#[og::custom]
#[og::returns(
    "Refused for text world.snapshot did not write, or a save of a newer GameDesc.saveVersion."
)]
fn openSave(
    /// The text world.snapshot returned.
    save: String,
) -> Result<SaveEdit>;
```

<sub>Module `world` line 481</sub>

<a id="member-World-restore"></a>

#### `World.restore`

Replace the world with a current-engine snapshot; a selection replaces only its tagged entities and resources. Other engine build identities and saved layouts are refused, never automatically upgraded. GameDesc.migrations may explicitly edit game-owned data; a refusal or throw refuses the restore. The session stays unless requested. Applies at tick end inside a system, before the next tick in a command, otherwise at once; the next tick delivers og.WorldRestored. A mid-tick save resumes its tick. Load collider meshes first.

```ts
World.restore(save: string, desc?: RestoreDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `save` | `string` | no | The text world.snapshot returned. |
| `desc` | `RestoreDesc` | yes | Whether to restore the saved input instead of keeping the host's. |

**Returns** `Result<void>`: Refused, with nothing changed, for text world.snapshot did not write, another engine build identity, a newer saveVersion, a refused game edit, an unloaded collider mesh, or a changed saved layout: the reason names the incompatibility.

Binding symbol `og_world_restore` · publish builds: kept

```rust
/// Replace the world with a current-engine snapshot; a selection replaces only its tagged entities and resources. Other engine build identities and saved layouts are refused, never automatically upgraded. GameDesc.migrations may explicitly edit game-owned data; a refusal or throw refuses the restore. The session stays unless requested. Applies at tick end inside a system, before the next tick in a command, otherwise at once; the next tick delivers og.WorldRestored. A mid-tick save resumes its tick. Load collider meshes first.
#[og::custom]
#[og::returns(
    "Refused, with nothing changed, for text world.snapshot did not write, another engine build identity, a newer saveVersion, a refused game edit, an unloaded collider mesh, or a changed saved layout: the reason names the incompatibility."
)]
fn restore(
    /// The text world.snapshot returned.
    save: String,
    /// Whether to restore the saved input instead of keeping the host's.
    desc: RestoreDesc,
) -> Result<Void>;
```

<sub>Module `world` line 490</sub>
