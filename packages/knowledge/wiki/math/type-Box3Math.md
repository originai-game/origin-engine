<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-Box3Math"></a>

### `Box3Math` (interface)

Pure functions over Box3, as three.js Box3's methods, each returning a new value. The value `box3`.

```rust
/// Pure functions over Box3, as three.js Box3's methods, each returning a new value. The value `box3`.
pub trait Box3Math {
  // members follow, each quoted below
```

<sub>Module `math` line 348</sub>

<a id="member-Box3Math-empty"></a>

#### `Box3Math.empty`

The empty box (min +Infinity, max -Infinity), as new three.js Box3(): expandByPoint and union grow it.

```ts
Box3Math.empty(): Box3
```

**Returns** `Box3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The empty box (min +Infinity, max -Infinity), as new three.js Box3(): expandByPoint and union grow it.
#[og::host(false)]
fn empty() -> Box3;
```

<sub>Module `math` line 350</sub>

<a id="member-Box3Math-fromPoints"></a>

#### `Box3Math.fromPoints`

The smallest box holding every point, as three.js Box3.setFromPoints; no points is the empty box.

```ts
Box3Math.fromPoints(points: readonly Vector3[]): Box3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `points` | `readonly Vector3[]` | no | The points. |

**Returns** `Box3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The smallest box holding every point, as three.js Box3.setFromPoints; no points is the empty box.
#[og::host(false)]
fn fromPoints(
    /// The points.
    points: List<Vector3>,
) -> Box3;
```

<sub>Module `math` line 353</sub>

<a id="member-Box3Math-isEmpty"></a>

#### `Box3Math.isEmpty`

Whether the box holds no point (min above max on some axis), as three.js Box3.isEmpty.

```ts
Box3Math.isEmpty(box: Box3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the box holds no point (min above max on some axis), as three.js Box3.isEmpty.
#[og::host(false)]
fn isEmpty(
    /// The box.
    r#box: Box3,
) -> bool;
```

<sub>Module `math` line 359</sub>

<a id="member-Box3Math-containsPoint"></a>

#### `Box3Math.containsPoint`

Whether p is inside or on the box, as three.js Box3.containsPoint.

```ts
Box3Math.containsPoint(box: Box3, p: Vector3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |
| `p` | `Vector3` | no | The point. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether p is inside or on the box, as three.js Box3.containsPoint.
#[og::host(false)]
fn containsPoint(
    /// The box.
    r#box: Box3,
    /// The point.
    p: Vector3,
) -> bool;
```

<sub>Module `math` line 365</sub>

<a id="member-Box3Math-containsBox"></a>

#### `Box3Math.containsBox`

Whether other lies wholly inside box, as three.js Box3.containsBox.

```ts
Box3Math.containsBox(box: Box3, other: Box3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The outer box. |
| `other` | `Box3` | no | The inner box. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether other lies wholly inside box, as three.js Box3.containsBox.
#[og::host(false)]
fn containsBox(
    /// The outer box.
    r#box: Box3,
    /// The inner box.
    other: Box3,
) -> bool;
```

<sub>Module `math` line 373</sub>

<a id="member-Box3Math-intersectsBox"></a>

#### `Box3Math.intersectsBox`

Whether two boxes overlap or touch, as three.js Box3.intersectsBox.

```ts
Box3Math.intersectsBox(a: Box3, b: Box3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Box3` | no | The first box. |
| `b` | `Box3` | no | The second box. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether two boxes overlap or touch, as three.js Box3.intersectsBox.
#[og::host(false)]
fn intersectsBox(
    /// The first box.
    a: Box3,
    /// The second box.
    b: Box3,
) -> bool;
```

<sub>Module `math` line 381</sub>

<a id="member-Box3Math-intersectsSphere"></a>

#### `Box3Math.intersectsSphere`

Whether the box and the sphere overlap, as three.js Box3.intersectsSphere.

```ts
Box3Math.intersectsSphere(box: Box3, sphere: Sphere): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |
| `sphere` | `Sphere` | no | The sphere. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the box and the sphere overlap, as three.js Box3.intersectsSphere.
#[og::host(false)]
fn intersectsSphere(
    /// The box.
    r#box: Box3,
    /// The sphere.
    sphere: Sphere,
) -> bool;
```

<sub>Module `math` line 389</sub>

<a id="member-Box3Math-expandByPoint"></a>

#### `Box3Math.expandByPoint`

The box grown to hold p, as three.js Box3.expandByPoint.

```ts
Box3Math.expandByPoint(box: Box3, p: Vector3): Box3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |
| `p` | `Vector3` | no | The point. |

**Returns** `Box3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The box grown to hold p, as three.js Box3.expandByPoint.
#[og::host(false)]
fn expandByPoint(
    /// The box.
    r#box: Box3,
    /// The point.
    p: Vector3,
) -> Box3;
```

<sub>Module `math` line 397</sub>

<a id="member-Box3Math-union"></a>

#### `Box3Math.union`

The smallest box holding both, as three.js Box3.union.

```ts
Box3Math.union(a: Box3, b: Box3): Box3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Box3` | no | The first box. |
| `b` | `Box3` | no | The second box. |

**Returns** `Box3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The smallest box holding both, as three.js Box3.union.
#[og::host(false)]
fn union(
    /// The first box.
    a: Box3,
    /// The second box.
    b: Box3,
) -> Box3;
```

<sub>Module `math` line 405</sub>

<a id="member-Box3Math-getCenter"></a>

#### `Box3Math.getCenter`

The centre, as three.js Box3.getCenter; the empty box's is the origin.

```ts
Box3Math.getCenter(box: Box3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The centre, as three.js Box3.getCenter; the empty box's is the origin.
#[og::host(false)]
fn getCenter(
    /// The box.
    r#box: Box3,
) -> Vector3;
```

<sub>Module `math` line 413</sub>

<a id="member-Box3Math-getSize"></a>

#### `Box3Math.getSize`

The size along each axis, as three.js Box3.getSize; the empty box's is zero.

```ts
Box3Math.getSize(box: Box3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The size along each axis, as three.js Box3.getSize; the empty box's is zero.
#[og::host(false)]
fn getSize(
    /// The box.
    r#box: Box3,
) -> Vector3;
```

<sub>Module `math` line 419</sub>

<a id="member-Box3Math-applyMatrix4"></a>

#### `Box3Math.applyMatrix4`

The box holding the eight corners transformed by m, as three.js Box3.applyMatrix4.

```ts
Box3Math.applyMatrix4(box: Box3, m: Matrix4): Box3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `box` | `Box3` | no | The box. |
| `m` | `Matrix4` | no | The transform. |

**Returns** `Box3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The box holding the eight corners transformed by m, as three.js Box3.applyMatrix4.
#[og::host(false)]
fn applyMatrix4(
    /// The box.
    r#box: Box3,
    /// The transform.
    m: Matrix4,
) -> Box3;
```

<sub>Module `math` line 425</sub>
