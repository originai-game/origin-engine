<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shapes`](../shapes.md) · [index](../index.md)

<a id="type-Shape"></a>

### `Shape` (interface)

An outline with holes, as three.js Shape.

Also known as: three.js Shape, 2D path, polygon with holes, outline, Godot Path2D, vector shape

Extends [`Path2`](../shapes/type-Path2.md#type-Path2): every member of it is a member here.

```rust
/// An outline with holes, as three.js Shape.
#[og::aliases("three.js Shape, 2D path, polygon with holes, outline, Godot Path2D, vector shape")]
pub trait Shape: Path2 {
  // members follow, each quoted below
```

<sub>Module `shapes` line 167</sub>

<a id="member-Shape-holes"></a>

#### `Shape.holes` (property)

The holes: `shape.holes.push(hole)`.

```ts
readonly holes: PathList
```

```rust
/// The holes: `shape.holes.push(hole)`.
#[og::prop]
#[og::host(false)]
const holes: PathList;
```

<sub>Module `shapes` line 170</sub>

<a id="member-Shape-extractPoints"></a>

#### `Shape.extractPoints`

The outline's and the holes' points, as three.js Shape.extractPoints.

```ts
Shape.extractPoints(divisions?: number): ShapePoints
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `divisions` | `number` | yes | Divisions per curve. Default `12`. |

**Returns** `ShapePoints`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The outline's and the holes' points, as three.js Shape.extractPoints.
#[og::host(false)]
fn extractPoints(
    /// Divisions per curve.
    #[og::default(12)]
    divisions: u32,
) -> ShapePoints;
```

<sub>Module `shapes` line 174</sub>
