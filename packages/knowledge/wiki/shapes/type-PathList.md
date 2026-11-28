<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shapes`](../shapes.md) · [index](../index.md)

<a id="type-PathList"></a>

### `PathList` (interface)

A shape's holes, as three.js Shape.holes: an array; push a path to add a hole.

```rust
/// A shape's holes, as three.js Shape.holes: an array; push a path to add a hole.
pub trait PathList {
  // members follow, each quoted below
```

<sub>Module `shapes` line 5</sub>

<a id="member-PathList-length"></a>

#### `PathList.length` (property)

How many holes.

```ts
readonly length: number
```

```rust
/// How many holes.
#[og::prop]
#[og::host(false)]
const length: u32;
```

<sub>Module `shapes` line 7</sub>

<a id="member-PathList-push"></a>

#### `PathList.push`

Add a hole (Array.push).

```ts
PathList.push(path: Path2): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `path` | `Path2` | no | The hole's outline, either winding. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Add a hole (Array.push).
#[og::host(false)]
fn push(
    /// The hole's outline, either winding.
    path: Path2,
) -> u32;
```

<sub>Module `shapes` line 11</sub>
