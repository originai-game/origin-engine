<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Vector3Math"></a>

### `Vector3Math` (interface)

Pure functions over Vector3, as three.js Vector3's methods of the same names: each returns a new value and changes none of its arguments. The value `vec3`: `vec3.add(a, b)`.

No member reads Math.sin, Math.pow or the clock: results are the same bits on every host, so a system may store them in world state.

```rust
/// Pure functions over Vector3, as three.js Vector3's methods of the same names: each returns a new value and changes none of its arguments. The value `vec3`: `vec3.add(a, b)`.
/// No member reads Math.sin, Math.pow or the clock: results are the same bits on every host, so a system may store them in world state.
pub trait Vector3Math {
  // members follow, each quoted below
```

<sub>Module `math` line 92</sub>

<a id="member-Vector3Math-add"></a>

#### `Vector3Math.add`

a + b, as three.js Vector3.addVectors.

```ts
Vector3Math.add(a: Vector3, b: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The first vector. |
| `b` | `Vector3` | no | The second vector. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a + b, as three.js Vector3.addVectors.
#[og::host(false)]
fn add(
    /// The first vector.
    a: Vector3,
    /// The second vector.
    b: Vector3,
) -> Vector3;
```

<sub>Module `math` line 95</sub>

<a id="member-Vector3Math-sub"></a>

#### `Vector3Math.sub`

a - b, as three.js Vector3.subVectors.

```ts
Vector3Math.sub(a: Vector3, b: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The vector subtracted from. |
| `b` | `Vector3` | no | The vector subtracted. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a - b, as three.js Vector3.subVectors.
#[og::host(false)]
fn sub(
    /// The vector subtracted from.
    a: Vector3,
    /// The vector subtracted.
    b: Vector3,
) -> Vector3;
```

<sub>Module `math` line 103</sub>

<a id="member-Vector3Math-scale"></a>

#### `Vector3Math.scale`

v * s, as three.js Vector3.multiplyScalar.

```ts
Vector3Math.scale(v: Vector3, s: number): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector3` | no | The vector. |
| `s` | `number` | no | The factor. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// v * s, as three.js Vector3.multiplyScalar.
#[og::host(false)]
fn scale(
    /// The vector.
    v: Vector3,
    /// The factor.
    s: f32,
) -> Vector3;
```

<sub>Module `math` line 111</sub>

<a id="member-Vector3Math-dot"></a>

#### `Vector3Math.dot`

The dot product, as three.js Vector3.dot.

```ts
Vector3Math.dot(a: Vector3, b: Vector3): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The first vector. |
| `b` | `Vector3` | no | The second vector. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The dot product, as three.js Vector3.dot.
#[og::host(false)]
fn dot(
    /// The first vector.
    a: Vector3,
    /// The second vector.
    b: Vector3,
) -> f32;
```

<sub>Module `math` line 119</sub>

<a id="member-Vector3Math-cross"></a>

#### `Vector3Math.cross`

The cross product a x b (right-handed), as three.js Vector3.crossVectors.

```ts
Vector3Math.cross(a: Vector3, b: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The first vector. |
| `b` | `Vector3` | no | The second vector. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The cross product a x b (right-handed), as three.js Vector3.crossVectors.
#[og::host(false)]
fn cross(
    /// The first vector.
    a: Vector3,
    /// The second vector.
    b: Vector3,
) -> Vector3;
```

<sub>Module `math` line 127</sub>

<a id="member-Vector3Math-length"></a>

#### `Vector3Math.length`

The Euclidean length, as three.js Vector3.length.

```ts
Vector3Math.length(v: Vector3): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector3` | no | The vector. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The Euclidean length, as three.js Vector3.length.
#[og::host(false)]
fn length(
    /// The vector.
    v: Vector3,
) -> f32;
```

<sub>Module `math` line 135</sub>

<a id="member-Vector3Math-normalize"></a>

#### `Vector3Math.normalize`

The unit vector along v, as three.js Vector3.normalize; the zero vector stays zero.

```ts
Vector3Math.normalize(v: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector3` | no | The vector. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The unit vector along v, as three.js Vector3.normalize; the zero vector stays zero.
#[og::host(false)]
fn normalize(
    /// The vector.
    v: Vector3,
) -> Vector3;
```

<sub>Module `math` line 141</sub>

<a id="member-Vector3Math-lerp"></a>

#### `Vector3Math.lerp`

a + (b - a) * t, as three.js Vector3.lerpVectors.

```ts
Vector3Math.lerp(a: Vector3, b: Vector3, t: number): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The value at t = 0. |
| `b` | `Vector3` | no | The value at t = 1. |
| `t` | `number` | no | The fraction (not clamped). |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a + (b - a) * t, as three.js Vector3.lerpVectors.
#[og::host(false)]
fn lerp(
    /// The value at t = 0.
    a: Vector3,
    /// The value at t = 1.
    b: Vector3,
    /// The fraction (not clamped).
    t: f32,
) -> Vector3;
```

<sub>Module `math` line 147</sub>

<a id="member-Vector3Math-distance"></a>

#### `Vector3Math.distance`

The distance between two points, as three.js Vector3.distanceTo.

```ts
Vector3Math.distance(a: Vector3, b: Vector3): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The first point. |
| `b` | `Vector3` | no | The second point. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The distance between two points, as three.js Vector3.distanceTo.
#[og::host(false)]
fn distance(
    /// The first point.
    a: Vector3,
    /// The second point.
    b: Vector3,
) -> f32;
```

<sub>Module `math` line 157</sub>

<a id="member-Vector3Math-applyQuaternion"></a>

#### `Vector3Math.applyQuaternion`

v rotated by q, as three.js Vector3.applyQuaternion.

```ts
Vector3Math.applyQuaternion(v: Vector3, q: Quaternion): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `v` | `Vector3` | no | The vector. |
| `q` | `Quaternion` | no | The unit quaternion. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// v rotated by q, as three.js Vector3.applyQuaternion.
#[og::host(false)]
fn applyQuaternion(
    /// The vector.
    v: Vector3,
    /// The unit quaternion.
    q: Quaternion,
) -> Vector3;
```

<sub>Module `math` line 165</sub>
