<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Vector2Math"></a>

### `Vector2Math` (interface)

Pure functions over Vector2, as three.js Vector2's methods of the same names, each returning a new value. The value `vec2`: `vec2.add(a, b)`. The same bits on every host.

```rust
/// Pure functions over Vector2, as three.js Vector2's methods of the same names, each returning a new value. The value `vec2`: `vec2.add(a, b)`. The same bits on every host.
pub trait Vector2Math {
  // members follow, each quoted below
```

<sub>Module `math` line 175</sub>

<a id="member-Vector2Math-add"></a>

#### `Vector2Math.add`

a + b, as three.js Vector2.addVectors.

```ts
Vector2Math.add(a: Vector2, b: Vector2): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector2` | no | The first vector. |
| `b` | `Vector2` | no | The second vector. |

**Returns** `Vector2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a + b, as three.js Vector2.addVectors.
#[og::host(false)]
fn add(
    /// The first vector.
    a: Vector2,
    /// The second vector.
    b: Vector2,
) -> Vector2;
```

<sub>Module `math` line 177</sub>

<a id="member-Vector2Math-sub"></a>

#### `Vector2Math.sub`

a - b, as three.js Vector2.subVectors.

```ts
Vector2Math.sub(a: Vector2, b: Vector2): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector2` | no | The vector subtracted from. |
| `b` | `Vector2` | no | The vector subtracted. |

**Returns** `Vector2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a - b, as three.js Vector2.subVectors.
#[og::host(false)]
fn sub(
    /// The vector subtracted from.
    a: Vector2,
    /// The vector subtracted.
    b: Vector2,
) -> Vector2;
```

<sub>Module `math` line 185</sub>

<a id="member-Vector2Math-scale"></a>

#### `Vector2Math.scale`

v * s, as three.js Vector2.multiplyScalar.

```ts
Vector2Math.scale(v: Vector2, s: number): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector2` | no | The vector. |
| `s` | `number` | no | The factor. |

**Returns** `Vector2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// v * s, as three.js Vector2.multiplyScalar.
#[og::host(false)]
fn scale(
    /// The vector.
    v: Vector2,
    /// The factor.
    s: f32,
) -> Vector2;
```

<sub>Module `math` line 193</sub>

<a id="member-Vector2Math-dot"></a>

#### `Vector2Math.dot`

The dot product, as three.js Vector2.dot.

```ts
Vector2Math.dot(a: Vector2, b: Vector2): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector2` | no | The first vector. |
| `b` | `Vector2` | no | The second vector. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The dot product, as three.js Vector2.dot.
#[og::host(false)]
fn dot(
    /// The first vector.
    a: Vector2,
    /// The second vector.
    b: Vector2,
) -> f32;
```

<sub>Module `math` line 201</sub>

<a id="member-Vector2Math-cross"></a>

#### `Vector2Math.cross`

The 2D cross product a.x * b.y - a.y * b.x (the z of the 3D cross product), as three.js Vector2.cross: positive when b is counter-clockwise of a.

```ts
Vector2Math.cross(a: Vector2, b: Vector2): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector2` | no | The first vector. |
| `b` | `Vector2` | no | The second vector. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The 2D cross product a.x * b.y - a.y * b.x (the z of the 3D cross product), as three.js Vector2.cross: positive when b is counter-clockwise of a.
#[og::host(false)]
fn cross(
    /// The first vector.
    a: Vector2,
    /// The second vector.
    b: Vector2,
) -> f32;
```

<sub>Module `math` line 209</sub>

<a id="member-Vector2Math-length"></a>

#### `Vector2Math.length`

The Euclidean length, as three.js Vector2.length.

```ts
Vector2Math.length(v: Vector2): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector2` | no | The vector. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The Euclidean length, as three.js Vector2.length.
#[og::host(false)]
fn length(
    /// The vector.
    v: Vector2,
) -> f32;
```

<sub>Module `math` line 217</sub>

<a id="member-Vector2Math-normalize"></a>

#### `Vector2Math.normalize`

The unit vector along v, as three.js Vector2.normalize; the zero vector stays zero.

```ts
Vector2Math.normalize(v: Vector2): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector2` | no | The vector. |

**Returns** `Vector2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The unit vector along v, as three.js Vector2.normalize; the zero vector stays zero.
#[og::host(false)]
fn normalize(
    /// The vector.
    v: Vector2,
) -> Vector2;
```

<sub>Module `math` line 223</sub>

<a id="member-Vector2Math-lerp"></a>

#### `Vector2Math.lerp`

a + (b - a) * t, as three.js Vector2.lerpVectors.

```ts
Vector2Math.lerp(a: Vector2, b: Vector2, t: number): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector2` | no | The value at t = 0. |
| `b` | `Vector2` | no | The value at t = 1. |
| `t` | `number` | no | The fraction (not clamped). |

**Returns** `Vector2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a + (b - a) * t, as three.js Vector2.lerpVectors.
#[og::host(false)]
fn lerp(
    /// The value at t = 0.
    a: Vector2,
    /// The value at t = 1.
    b: Vector2,
    /// The fraction (not clamped).
    t: f32,
) -> Vector2;
```

<sub>Module `math` line 229</sub>

<a id="member-Vector2Math-distance"></a>

#### `Vector2Math.distance`

The distance between two points, as three.js Vector2.distanceTo.

```ts
Vector2Math.distance(a: Vector2, b: Vector2): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector2` | no | The first point. |
| `b` | `Vector2` | no | The second point. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The distance between two points, as three.js Vector2.distanceTo.
#[og::host(false)]
fn distance(
    /// The first point.
    a: Vector2,
    /// The second point.
    b: Vector2,
) -> f32;
```

<sub>Module `math` line 239</sub>

<a id="member-Vector2Math-rotateAround"></a>

#### `Vector2Math.rotateAround`

v rotated counter-clockwise by angle about center, as three.js Vector2.rotateAround (the 2D form of applyQuaternion).

```ts
Vector2Math.rotateAround(v: Vector2, center: Vector2, angle: number): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector2` | no | The point. |
| `center` | `Vector2` | no | The pivot. |
| `angle` | `number` | no | The angle in radians, counter-clockwise. |

**Returns** `Vector2`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// v rotated counter-clockwise by angle about center, as three.js Vector2.rotateAround (the 2D form of applyQuaternion).
#[og::host(false)]
fn rotateAround(
    /// The point.
    v: Vector2,
    /// The pivot.
    center: Vector2,
    /// The angle in radians, counter-clockwise.
    angle: f32,
) -> Vector2;
```

<sub>Module `math` line 247</sub>
