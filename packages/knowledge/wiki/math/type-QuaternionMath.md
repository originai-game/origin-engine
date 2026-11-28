<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-QuaternionMath"></a>

### `QuaternionMath` (interface)

Pure functions over Quaternion, as three.js Quaternion's methods, each returning a new value. The value `quat`: `quat.multiply(a, b)`. The same bits on every host (trigonometry from + - * / and sqrt).

```rust
/// Pure functions over Quaternion, as three.js Quaternion's methods, each returning a new value. The value `quat`: `quat.multiply(a, b)`. The same bits on every host (trigonometry from + - * / and sqrt).
pub trait QuaternionMath {
  // members follow, each quoted below
```

<sub>Module `math` line 259</sub>

<a id="member-QuaternionMath-multiply"></a>

#### `QuaternionMath.multiply`

a * b: b's rotation, then a's, as three.js Quaternion.multiplyQuaternions.

```ts
QuaternionMath.multiply(a: Quaternion, b: Quaternion): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Quaternion` | no | The rotation applied second. |
| `b` | `Quaternion` | no | The rotation applied first. |

**Returns** `Quaternion`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// a * b: b's rotation, then a's, as three.js Quaternion.multiplyQuaternions.
#[og::host(false)]
fn multiply(
    /// The rotation applied second.
    a: Quaternion,
    /// The rotation applied first.
    b: Quaternion,
) -> Quaternion;
```

<sub>Module `math` line 261</sub>

<a id="member-QuaternionMath-slerp"></a>

#### `QuaternionMath.slerp`

The spherical interpolation from a to b by t along the shorter arc, as three.js Quaternion.slerpQuaternions.

```ts
QuaternionMath.slerp(a: Quaternion, b: Quaternion, t: number): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Quaternion` | no | The value at t = 0. |
| `b` | `Quaternion` | no | The value at t = 1. |
| `t` | `number` | no | The fraction, 0 to 1. |

**Returns** `Quaternion`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The spherical interpolation from a to b by t along the shorter arc, as three.js Quaternion.slerpQuaternions.
#[og::host(false)]
fn slerp(
    /// The value at t = 0.
    a: Quaternion,
    /// The value at t = 1.
    b: Quaternion,
    /// The fraction, 0 to 1.
    t: f32,
) -> Quaternion;
```

<sub>Module `math` line 269</sub>

<a id="member-QuaternionMath-fromEuler"></a>

#### `QuaternionMath.fromEuler`

The rotation of Euler angles, as three.js Quaternion.setFromEuler: the x, y and z of `angles` in radians, applied in `order` (three.js Euler.order, intrinsic: "XYZ" turns about x, then the turned y, then the turned z).

```ts
QuaternionMath.fromEuler(angles: Vector3, order?: string): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `angles` | `Vector3` | no | The angles about x, y and z, in radians. |
| `order` | `string` | yes | "XYZ", "YXZ", "ZXY", "ZYX", "YZX" or "XZY". Default `"XYZ"`. |

**Returns** `Quaternion`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The rotation of Euler angles, as three.js Quaternion.setFromEuler: the x, y and z of `angles` in radians, applied in `order` (three.js Euler.order, intrinsic: "XYZ" turns about x, then the turned y, then the turned z).
#[og::host(false)]
fn fromEuler(
    /// The angles about x, y and z, in radians.
    angles: Vector3,
    /// "XYZ", "YXZ", "ZXY", "ZYX", "YZX" or "XZY".
    #[og::default("XYZ")]
    order: String,
) -> Quaternion;
```

<sub>Module `math` line 279</sub>

<a id="member-QuaternionMath-invert"></a>

#### `QuaternionMath.invert`

The inverse rotation (the conjugate of a unit quaternion), as three.js Quaternion.invert.

```ts
QuaternionMath.invert(q: Quaternion): Quaternion
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `q` | `Quaternion` | no | The rotation. |

**Returns** `Quaternion`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The inverse rotation (the conjugate of a unit quaternion), as three.js Quaternion.invert.
#[og::host(false)]
fn invert(
    /// The rotation.
    q: Quaternion,
) -> Quaternion;
```

<sub>Module `math` line 288</sub>

<a id="member-QuaternionMath-rotate"></a>

#### `QuaternionMath.rotate`

The vector v turned by q: vec3.applyQuaternion(v, q), from the rotation's side.

```ts
QuaternionMath.rotate(q: Quaternion, v: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `q` | `Quaternion` | no | The rotation. |
| `v` | `Vector3` | no | The vector. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The vector v turned by q: vec3.applyQuaternion(v, q), from the rotation's side.
#[og::host(false)]
fn rotate(
    /// The rotation.
    q: Quaternion,
    /// The vector.
    v: Vector3,
) -> Vector3;
```

<sub>Module `math` line 294</sub>
