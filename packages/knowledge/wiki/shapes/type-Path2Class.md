<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shapes`](../shapes.md) · [index](../index.md)

<a id="type-Path2Class"></a>

### `Path2Class` (interface)

og.Path2: `new og.Path2(points?)`.

```rust
/// og.Path2: `new og.Path2(points?)`.
pub trait Path2Class {
  // members follow, each quoted below
```

<sub>Module `shapes` line 183</sub>

<a id="member-Path2Class-new"></a>

#### `Path2Class.new`

A path, through the points when given (setFromPoints).

```ts
Path2Class.new(points?: readonly Vector2[] | null): Path2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `points` | `readonly Vector2[] \| null` | yes | Points to start from. |

**Returns** `Path2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A path, through the points when given (setFromPoints).
#[og::host(false)]
fn new(
    /// Points to start from.
    #[og::optional]
    points: Option<List<Vector2>>,
) -> Path2;
```

<sub>Module `shapes` line 185</sub>
