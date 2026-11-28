<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SaveEdit"></a>

### `SaveEdit` (interface)

A current-engine save opened for explicit game-owned editing (world.openSave), every type with its saved fields. Each edit changes the save, not the world; world.restore takes the result and validates layouts strictly. An edit refused changes nothing. Entity ids are the saved world's.

```rust
/// A current-engine save opened for explicit game-owned editing (world.openSave), every type with its saved fields. Each edit changes the save, not the world; world.restore takes the result and validates layouts strictly. An edit refused changes nothing. Entity ids are the saved world's.
pub trait SaveEdit {
  // members follow, each quoted below
```

<sub>Module `world` line 128</sub>

<a id="member-SaveEdit-version"></a>

#### `SaveEdit.version` (property)

The game's save version the save was written at (1 for a save of a game that never declared one).

```ts
readonly version: number
```

Binding symbol `og_save_edit_get_version` · publish builds: kept

```rust
/// The game's save version the save was written at (1 for a save of a game that never declared one).
#[og::prop]
const version: u32;
```

<sub>Module `world` line 130</sub>

<a id="member-SaveEdit-types"></a>

#### `SaveEdit.types`

The types the save holds, in its table's order.

```ts
SaveEdit.types(): Result<readonly SaveType[]>
```

**Returns** `Result<readonly SaveType[]>`: Refused once the save is closed.

Binding symbol `og_save_edit_types` · publish builds: kept

```rust
/// The types the save holds, in its table's order.
#[og::returns("Refused once the save is closed.")]
fn types() -> Result<List<SaveType>>;
```

<sub>Module `world` line 133</sub>

<a id="member-SaveEdit-has"></a>

#### `SaveEdit.has`

Whether the save holds a type.

```ts
SaveEdit.has(name: string): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The type's name. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the save holds a type.
#[og::host(false)]
fn has(
    /// The type's name.
    name: String,
) -> bool;
```

<sub>Module `world` line 136</sub>

<a id="member-SaveEdit-records"></a>

#### `SaveEdit.records`

A type's saved values: its components by entity in storage order, then its resource.

```ts
SaveEdit.records(name: string): Result<readonly SaveRecord[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The type's name. |

**Returns** `Result<readonly SaveRecord[]>`: Refused for a type the save does not hold.

Binding symbol `og_save_edit_records` · publish builds: kept

```rust
/// A type's saved values: its components by entity in storage order, then its resource.
#[og::returns("Refused for a type the save does not hold.")]
fn records(
    /// The type's name.
    name: String,
) -> Result<List<SaveRecord>>;
```

<sub>Module `world` line 142</sub>

<a id="member-SaveEdit-setRecords"></a>

#### `SaveEdit.setRecords`

Replace a type's values (its components, its resource) with records written as this build's type `into`: the old type's values and queued events go, an entity keeps its other components and its place. A type the save does not hold is added (a component a new version gives saved entities).

```ts
SaveEdit.setRecords(name: string, desc?: SetRecordsDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The saved type to replace. |
| `desc` | `SetRecordsDesc` | yes | The type to write and the records. |

**Returns** `Result<void>`: Refused, with nothing changed, for a type this build does not declare, a record that does not fit it, or an entity the save does not hold.

Binding symbol `og_save_edit_set_records` · publish builds: kept

```rust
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
```

<sub>Module `world` line 148</sub>

<a id="member-SaveEdit-transform"></a>

#### `SaveEdit.transform`

Rewrite every value of a type through `map`, which sees the old record: records(name), then setRecords with what map returned. With `into`, the type becomes that one (a rename that reshapes).

```ts
SaveEdit.transform(name: string, map: RecordFn, desc?: TransformDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The saved type. |
| `map` | `RecordFn` | no | The old record to the new one. |
| `desc` | `TransformDesc` | yes | The type the results are written as. |

**Returns** `Result<void>`: Refused as setRecords is, or when map throws.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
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
```

<sub>Module `world` line 158</sub>

<a id="member-SaveEdit-split"></a>

#### `SaveEdit.split`

Split a type into several: each saved value is handed to `map`, whose answer names the new types' records; the old type goes. Every restore of the same save migrates to the same world and hash; it holds the records a world built at the new version holds, but its hash may differ from that world's by empty archetypes, so compare a split's result record by record, not by hash.

```ts
SaveEdit.split(name: string, map: SplitFn): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The saved type. |
| `map` | `SplitFn` | no | The old record to the new types' records. |

**Returns** `Result<void>`: Refused as setRecords is, or when map throws.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Split a type into several: each saved value is handed to `map`, whose answer names the new types' records; the old type goes. Every restore of the same save migrates to the same world and hash; it holds the records a world built at the new version holds, but its hash may differ from that world's by empty archetypes, so compare a split's result record by record, not by hash.
#[og::host(false)]
#[og::returns("Refused as setRecords is, or when map throws.")]
fn split(
    /// The saved type.
    name: String,
    /// The old record to the new types' records.
    map: SplitFn,
) -> Result<Void>;
```

<sub>Module `world` line 169</sub>

<a id="member-SaveEdit-renameType"></a>

#### `SaveEdit.renameType`

Give a saved type another name, its fields and values as they are (a later restore maps them field by field against the type of the new name).

```ts
SaveEdit.renameType(from: string, to: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `from` | `string` | no | The saved name. |
| `to` | `string` | no | The new name. |

**Returns** `Result<void>`: Refused for a name the save lacks, or one it already has.

Binding symbol `og_save_edit_rename_type` · publish builds: kept

```rust
/// Give a saved type another name, its fields and values as they are (a later restore maps them field by field against the type of the new name).
#[og::returns("Refused for a name the save lacks, or one it already has.")]
fn renameType(
    /// The saved name.
    from: String,
    /// The new name.
    to: String,
) -> Result<Void>;
```

<sub>Module `world` line 178</sub>

<a id="member-SaveEdit-renameField"></a>

#### `SaveEdit.renameField`

Give a saved type's field another name, its values as they are: `gold` saved, `coins` declared now, and every balance arrives.

```ts
SaveEdit.renameField(name: string, from: string, to: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The saved type. |
| `from` | `string` | no | The saved field. |
| `to` | `string` | no | The new name. |

**Returns** `Result<void>`: Refused for a type or field the save lacks, or a name the type already has.

Binding symbol `og_save_edit_rename_field` · publish builds: kept

```rust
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
```

<sub>Module `world` line 186</sub>

<a id="member-SaveEdit-dropType"></a>

#### `SaveEdit.dropType`

Remove a type from the save: its components, resource and queued events.

```ts
SaveEdit.dropType(name: string): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `name` | `string` | no | The saved type. |

**Returns** `Result<void>`: Refused for a type the save does not hold.

Binding symbol `og_save_edit_drop_type` · publish builds: kept

```rust
/// Remove a type from the save: its components, resource and queued events.
#[og::returns("Refused for a type the save does not hold.")]
fn dropType(
    /// The saved type.
    name: String,
) -> Result<Void>;
```

<sub>Module `world` line 196</sub>

<a id="member-SaveEdit-spawn"></a>

#### `SaveEdit.spawn`

Add an entity to the save, with components of this build's types: a whole save gives it the id the next spawn would take, a selection the next free one.

```ts
SaveEdit.spawn(desc?: SaveSpawnDesc): Result<Entity>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SaveSpawnDesc` | yes | Its name and components. |

**Returns** `Result<Entity>`: Refused for a taken name, a type this build does not declare or a value that does not fit it.

Binding symbol `og_save_edit_spawn` · publish builds: kept

```rust
/// Add an entity to the save, with components of this build's types: a whole save gives it the id the next spawn would take, a selection the next free one.
#[og::returns(
    "Refused for a taken name, a type this build does not declare or a value that does not fit it."
)]
fn spawn(
    /// Its name and components.
    desc: SaveSpawnDesc,
) -> Result<Entity>;
```

<sub>Module `world` line 202</sub>

<a id="member-SaveEdit-text"></a>

#### `SaveEdit.text`

The save as text, at GameDesc.saveVersion: what world.restore takes.

```ts
SaveEdit.text(): Result<string>
```

**Returns** `Result<string>`.

Binding symbol `og_save_edit_text` · publish builds: kept

```rust
/// The save as text, at GameDesc.saveVersion: what world.restore takes.
fn text() -> Result<String>;
```

<sub>Module `world` line 210</sub>

<a id="member-SaveEdit-close"></a>

#### `SaveEdit.close`

Let go of the open save. world.restore closes the ones it opens.

```ts
SaveEdit.close(): void
```

**Returns** `void`.

Binding symbol `og_save_edit_close` · publish builds: kept

```rust
/// Let go of the open save. world.restore closes the ones it opens.
fn close();
```

<sub>Module `world` line 212</sub>
