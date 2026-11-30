<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiScope"></a>

### `UiScope` (interface)

Named presentation stores for one world, following the svelte/store contract: the TSX UI reads them. Re-register the same IDs on reload to preserve source values. Store generics describe the game's TypeScript values without a static wire-domain constraint; source writes and checkpoints validate serialization at runtime.

```rust
/// Named presentation stores for one world, following the svelte/store contract: the TSX UI reads them. Re-register the same IDs on reload to preserve source values. Store generics describe the game's TypeScript values without a static wire-domain constraint; source writes and checkpoints validate serialization at runtime.
pub trait UiScope {
  // members follow, each quoted below
```

<sub>Module `ui` line 828</sub>

<a id="member-UiScope-id"></a>

#### `UiScope.id` (property)

The stable scope ID.

```ts
readonly id: string
```

```rust
/// The stable scope ID.
#[og::prop]
#[og::host(false)]
const id: String;
```

<sub>Module `ui` line 830</sub>

<a id="member-UiScope-writable"></a>

#### `UiScope.writable`

Create a named writable store with subscribe, set and update. Re-registration preserves its checkpointed value. Failures are reported by takeErrors; setters also return Result.

```ts
UiScope.writable<T>(id: string, initial: T): UiWritable<T>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | An explicit, nonempty stable store ID. |
| `initial` | `T` | no | The initial serializable value, used only for a new store. |

**Returns** `UiWritable<T>`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Create a named writable store with subscribe, set and update. Re-registration preserves its checkpointed value. Failures are reported by takeErrors; setters also return Result.
#[og::host(false)]
fn writable<T: WireValue>(
    /// An explicit, nonempty stable store ID.
    id: String,
    /// The initial serializable value, used only for a new store.
    initial: T,
) -> UiWritable<T>;
```

<sub>Module `ui` line 834</sub>

<a id="member-UiScope-readable"></a>

#### `UiScope.readable`

Create a named readable store. start runs when its first subscriber arrives and its cleanup runs when the last leaves. No promises, timers or wall-clock work in a tick.

```ts
UiScope.readable<T>(id: string, initial: T, start?: UiStart<T>): UiReadable<T>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The stable store ID. |
| `initial` | `T` | no | The initial serializable value. |
| `start` | `UiStart<T>` | yes | The synchronous start/stop notifier. |

**Returns** `UiReadable<T>`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Create a named readable store. start runs when its first subscriber arrives and its cleanup runs when the last leaves. No promises, timers or wall-clock work in a tick.
#[og::host(false)]
fn readable<T: WireValue>(
    /// The stable store ID.
    id: String,
    /// The initial serializable value.
    initial: T,
    /// The synchronous start/stop notifier.
    #[og::optional]
    start: UiStart<T>,
) -> UiReadable<T>;
```

<sub>Module `ui` line 842</sub>

<a id="member-UiScope-derived"></a>

#### `UiScope.derived`

Derive a store synchronously from one store or a tuple of stores. Inputs are explicit and settle before subscribers run; undeclared reads and reentrant writes report errors in every build. Failure preserves the last good value, or the optional initial fallback; without either it reports an error and yields undefined.

```ts
UiScope.derived<S extends UiStores, T>(id: string, stores: S, compute: UiDerive<S, T>, initial?: T): UiReadable<T>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The stable derived store ID, also its callback reload identity. |
| `stores` | `S` | no | One named store or a readonly tuple of named stores from this world. |
| `compute` | `UiDerive<S, T>` | no | A pure synchronous function of the input values. |
| `initial` | `T` | yes | An optional fallback if the first computation fails. |

**Returns** `UiReadable<T>`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Derive a store synchronously from one store or a tuple of stores. Inputs are explicit and settle before subscribers run; undeclared reads and reentrant writes report errors in every build. Failure preserves the last good value, or the optional initial fallback; without either it reports an error and yields undefined.
#[og::host(false)]
fn derived<S: UiStores, T: WireValue>(
    /// The stable derived store ID, also its callback reload identity.
    id: String,
    /// One named store or a readonly tuple of named stores from this world.
    stores: S,
    /// A pure synchronous function of the input values.
    compute: UiDerive<S, T>,
    /// An optional fallback if the first computation fails.
    #[og::optional]
    initial: T,
) -> UiReadable<T>;
```

<sub>Module `ui` line 853</sub>

<a id="member-UiScope-get"></a>

#### `UiScope.get`

Read a store by subscribing and immediately unsubscribing, as svelte/store get does.

```ts
UiScope.get<T>(store: UiReadable<T>): T
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `store` | `UiReadable<T>` | no | The named store. |

**Returns** `T`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Read a store by subscribing and immediately unsubscribing, as svelte/store get does.
#[og::host(false)]
fn get<T: WireValue>(
    /// The named store.
    store: UiReadable<T>,
) -> T;
```

<sub>Module `ui` line 866</sub>

<a id="member-UiScope-collection"></a>

#### `UiScope.collection`

The engine-specific store: ordered rows with stable string keys, plus insert, remove, move and field patch. Duplicate keys and key-changing patches are refused. Re-registration keeps data and order.

```ts
UiScope.collection<T>(id: string, items: readonly T[], desc?: UiCollectionDesc): UiCollection<T>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `id` | `string` | no | The stable collection ID. |
| `items` | `readonly T[]` | no | Initial rows, used only for a new collection. |
| `desc` | `UiCollectionDesc` | yes | The key field. |

**Returns** `UiCollection<T>`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The engine-specific store: ordered rows with stable string keys, plus insert, remove, move and field patch. Duplicate keys and key-changing patches are refused. Re-registration keeps data and order.
#[og::host(false)]
fn collection<T: WireValue>(
    /// The stable collection ID.
    id: String,
    /// Initial rows, used only for a new collection.
    items: List<T>,
    /// The key field.
    #[og::optional]
    desc: UiCollectionDesc,
) -> UiCollection<T>;
```

<sub>Module `ui` line 872</sub>

<a id="member-UiScope-takeErrors"></a>

#### `UiScope.takeErrors`

Drain operation and scheduler errors naming scope and store. Errors are reported in publish too; the scheduler never throws into the engine.

```ts
UiScope.takeErrors(): readonly string[]
```

**Returns** `readonly string[]`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Drain operation and scheduler errors naming scope and store. Errors are reported in publish too; the scheduler never throws into the engine.
#[og::host(false)]
fn takeErrors() -> List<String>;
```

<sub>Module `ui` line 883</sub>

<a id="member-UiScope-dispose"></a>

#### `UiScope.dispose`

Remove the scope's stores and subscriptions and run start/stop cleanups.

```ts
UiScope.dispose(): Result<void>
```

**Returns** `Result<void>`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Remove the scope's stores and subscriptions and run start/stop cleanups.
#[og::host(false)]
fn dispose() -> Result<Void>;
```

<sub>Module `ui` line 886</sub>
