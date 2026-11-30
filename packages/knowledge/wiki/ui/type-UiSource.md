<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiSource"></a>

### `UiSource` (interface)

A store's stable checkpoint identity. Stores are created in a named scope.

```rust
/// A store's stable checkpoint identity. Stores are created in a named scope.
pub trait UiSource {
  // members follow, each quoted below
```

<sub>Module `ui` line 809</sub>

<a id="member-UiSource-scope"></a>

#### `UiSource.scope` (property)

The owning scope.

```ts
readonly scope: string
```

```rust
/// The owning scope.
#[og::prop]
#[og::host(false)]
const scope: String;
```

<sub>Module `ui` line 811</sub>

<a id="member-UiSource-id"></a>

#### `UiSource.id` (property)

The store ID within that scope.

```ts
readonly id: string
```

```rust
/// The store ID within that scope.
#[og::prop]
#[og::host(false)]
const id: String;
```

<sub>Module `ui` line 815</sub>
