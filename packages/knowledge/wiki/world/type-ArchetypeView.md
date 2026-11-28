<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-ArchetypeView"></a>

### `ArchetypeView` (interface)

One archetype's columns for this tick. Views are invalidated by structural changes; using a stale view throws with the tick and the system it belonged to.

```rust
/// One archetype's columns for this tick. Views are invalidated by structural changes; using a stale view throws with the tick and the system it belonged to.
#[og::custom]
pub trait ArchetypeView {
  // members follow, each quoted below
```

<sub>Module `world` line 513</sub>

<a id="member-ArchetypeView-count"></a>

#### `ArchetypeView.count` (property)

The number of entities in the archetype.

```ts
readonly count: number
```

Binding symbol `og_archetype_view_get_count` · publish builds: kept

```rust
/// The number of entities in the archetype.
#[og::prop]
const count: u32;
```

<sub>Module `world` line 516</sub>

<a id="member-ArchetypeView-tick"></a>

#### `ArchetypeView.tick` (property)

The tick this view belongs to.

```ts
readonly tick: number
```

Binding symbol `og_archetype_view_get_tick` · publish builds: kept

```rust
/// The tick this view belongs to.
#[og::prop]
const tick: u32;
```

<sub>Module `world` line 519</sub>

<a id="member-ArchetypeView-entities"></a>

#### `ArchetypeView.entities` (property)

The entities as (index, generation) pairs: entity i is at 2i and 2i + 1. These are not handles: for a handle use entity(i) (world.despawn, get, set, insert and remove refuse a bare index, naming the call).

```ts
readonly entities: Uint32Array
```

Binding symbol `og_archetype_view_get_entities` · publish builds: kept

```rust
/// The entities as (index, generation) pairs: entity i is at 2i and 2i + 1. These are not handles: for a handle use entity(i) (world.despawn, get, set, insert and remove refuse a bare index, naming the call).
#[og::prop]
const entities: Uint32Array;
```

<sub>Module `world` line 522</sub>

<a id="member-ArchetypeView-rows"></a>

#### `ArchetypeView.rows` (property)

The rows the query's change filters pass (SystemDesc.changed, added, removed; QueryDesc's), in row order; every row, 0 to count - 1, for a query without them. Columns still hold every row: loop over rows and index the columns with them.

```ts
readonly rows: Uint32Array
```

Binding symbol `og_archetype_view_get_rows` · publish builds: kept

```rust
/// The rows the query's change filters pass (SystemDesc.changed, added, removed; QueryDesc's), in row order; every row, 0 to count - 1, for a query without them. Columns still hold every row: loop over rows and index the columns with them.
#[og::prop]
const rows: Uint32Array;
```

<sub>Module `world` line 525</sub>

<a id="member-ArchetypeView-entity"></a>

#### `ArchetypeView.entity`

The handle of entity i.

```ts
ArchetypeView.entity(index: number): Entity
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `index` | `number` | no | The row, from 0 to count - 1. |

**Returns** `Entity`.

Binding symbol `og_archetype_view_entity` · publish builds: kept

```rust
/// The handle of entity i.
fn entity(
    /// The row, from 0 to count - 1.
    index: u32,
) -> Entity;
```

<sub>Module `world` line 528</sub>

<a id="member-ArchetypeView-handle"></a>

#### `ArchetypeView.handle`

The handle a field of entity i holds (an Entity, a TableRow, an asset), typed as the field's value: what world.get answers for it, without reading the whole component. Its column holds two u32 words a row, not handles. Throws for a field that holds no single handle, as column does for a component the system did not declare.

Also known as: read handle column, table row from column, entity field from column

```ts
ArchetypeView.handle<C extends AnyComponent, K extends HandleField<C>>(component: C, field: K, index: number): Value<C>[K]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `component` | `C` | no | The component token. |
| `field` | `K` | no | The field, such as `row`. |
| `index` | `number` | no | The row, from 0 to count - 1. |

**Returns** `Value<C>[K]`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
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
```

<sub>Module `world` line 533</sub>

<a id="member-ArchetypeView-has"></a>

#### `ArchetypeView.has`

Whether the archetype carries a component.

```ts
ArchetypeView.has<C extends AnyComponent>(component: C): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `component` | `C` | no | The component token. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the archetype carries a component.
#[og::host(false)]
fn has<C: AnyComponent>(
    /// The component token.
    component: C,
) -> bool;
```

<sub>Module `world` line 544</sub>

<a id="member-ArchetypeView-column"></a>

#### `ArchetypeView.column`

The typed views of a component's fields: one typed array per field, `count * stride` long.

Writing requires the component among the system's writes; reading among its reads or writes.

```ts
ArchetypeView.column<C extends AnyComponent>(component: C): View<C>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `component` | `C` | no | The component token. |

**Returns** `View<C>`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The typed views of a component's fields: one typed array per field, `count * stride` long.
/// Writing requires the component among the system's writes; reading among its reads or writes.
#[og::host(false)]
fn column<C: AnyComponent>(
    /// The component token.
    component: C,
) -> View<C>;
```

<sub>Module `world` line 550</sub>

<a id="member-ArchetypeView-addScaled"></a>

#### `ArchetypeView.addScaled`

target += source * scale, row by row, in the engine: the integrate step (position += velocity * dt) as one call per archetype instead of a loop over its entities in JavaScript. It covers the rows the query's change filters pass (rows), every row without them.

Both fields are f32 or f32 vectors of the same width (Vector2, Vector3, Vector4). The target's component must be among the system's writes, the source's among its reads or writes. Each element is computed in double precision and rounded once, so the result is the same bits as `t[i] += s[i] * scale` over the columns in JavaScript.

```ts
ArchetypeView.addScaled<C extends AnyComponent, S extends AnyComponent>(target: C, targetField: string, source: S, sourceField: string, scale: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `target` | `C` | no | The component written. |
| `targetField` | `string` | no | The target's field, such as `position`. |
| `source` | `S` | no | The component read (it may be the target). |
| `sourceField` | `string` | no | The source's field, such as `v`. |
| `scale` | `number` | no | The factor, such as time.dt. |

**Returns** `Result<void>`: Refused, with nothing changed, for a field that is missing or not f32, fields of different widths, a component the system did not declare or the archetype lacks, or a stale view.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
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
```

<sub>Module `world` line 557</sub>
