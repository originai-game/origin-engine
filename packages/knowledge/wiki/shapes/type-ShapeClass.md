<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shapes`](../shapes.md) · [index](../index.md)

<a id="type-ShapeClass"></a>

### `ShapeClass` (interface)

og.Shape: `new og.Shape(points?)`.

```rust
/// og.Shape: `new og.Shape(points?)`.
pub trait ShapeClass {
  // members follow, each quoted below
```

<sub>Module `shapes` line 194</sub>

<a id="member-ShapeClass-new"></a>

#### `ShapeClass.new`

A shape, through the points when given (setFromPoints).

```ts
ShapeClass.new(points?: readonly Vector2[] | null): Shape
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `points` | `readonly Vector2[] \| null` | yes | Points to start from. |

**Returns** `Shape`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A shape, through the points when given (setFromPoints).
#[og::host(false)]
fn new(
    /// Points to start from.
    #[og::optional]
    points: Option<List<Vector2>>,
) -> Shape;
```

<sub>Module `shapes` line 196</sub>
