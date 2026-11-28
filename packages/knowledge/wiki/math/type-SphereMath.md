<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-SphereMath"></a>

### `SphereMath` (interface)

Pure functions over Sphere, as three.js Sphere's methods, each returning a new value. The value `sphere`.

```rust
/// Pure functions over Sphere, as three.js Sphere's methods, each returning a new value. The value `sphere`.
pub trait SphereMath {
  // members follow, each quoted below
```

<sub>Module `math` line 435</sub>

<a id="member-SphereMath-fromPoints"></a>

#### `SphereMath.fromPoints`

A sphere around the points, as three.js Sphere.setFromPoints: centred on their bounding box's centre, with the radius of the farthest point.

```ts
SphereMath.fromPoints(points: readonly Vector3[]): Sphere
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `points` | `readonly Vector3[]` | no | The points. |

**Returns** `Sphere`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A sphere around the points, as three.js Sphere.setFromPoints: centred on their bounding box's centre, with the radius of the farthest point.
#[og::host(false)]
fn fromPoints(
    /// The points.
    points: List<Vector3>,
) -> Sphere;
```

<sub>Module `math` line 437</sub>

<a id="member-SphereMath-containsPoint"></a>

#### `SphereMath.containsPoint`

Whether p is inside or on the sphere, as three.js Sphere.containsPoint.

```ts
SphereMath.containsPoint(sphere: Sphere, p: Vector3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `sphere` | `Sphere` | no | The sphere. |
| `p` | `Vector3` | no | The point. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether p is inside or on the sphere, as three.js Sphere.containsPoint.
#[og::host(false)]
fn containsPoint(
    /// The sphere.
    sphere: Sphere,
    /// The point.
    p: Vector3,
) -> bool;
```

<sub>Module `math` line 443</sub>

<a id="member-SphereMath-distanceToPoint"></a>

#### `SphereMath.distanceToPoint`

The distance from the surface to p, negative inside, as three.js Sphere.distanceToPoint.

```ts
SphereMath.distanceToPoint(sphere: Sphere, p: Vector3): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `sphere` | `Sphere` | no | The sphere. |
| `p` | `Vector3` | no | The point. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The distance from the surface to p, negative inside, as three.js Sphere.distanceToPoint.
#[og::host(false)]
fn distanceToPoint(
    /// The sphere.
    sphere: Sphere,
    /// The point.
    p: Vector3,
) -> f32;
```

<sub>Module `math` line 451</sub>

<a id="member-SphereMath-intersectsSphere"></a>

#### `SphereMath.intersectsSphere`

Whether two spheres overlap or touch, as three.js Sphere.intersectsSphere.

```ts
SphereMath.intersectsSphere(a: Sphere, b: Sphere): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Sphere` | no | The first sphere. |
| `b` | `Sphere` | no | The second sphere. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether two spheres overlap or touch, as three.js Sphere.intersectsSphere.
#[og::host(false)]
fn intersectsSphere(
    /// The first sphere.
    a: Sphere,
    /// The second sphere.
    b: Sphere,
) -> bool;
```

<sub>Module `math` line 459</sub>

<a id="member-SphereMath-intersectsBox"></a>

#### `SphereMath.intersectsBox`

Whether the sphere and the box overlap, as three.js Sphere.intersectsBox.

```ts
SphereMath.intersectsBox(sphere: Sphere, box: Box3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `sphere` | `Sphere` | no | The sphere. |
| `box` | `Box3` | no | The box. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the sphere and the box overlap, as three.js Sphere.intersectsBox.
#[og::host(false)]
fn intersectsBox(
    /// The sphere.
    sphere: Sphere,
    /// The box.
    r#box: Box3,
) -> bool;
```

<sub>Module `math` line 467</sub>

<a id="member-SphereMath-getBoundingBox"></a>

#### `SphereMath.getBoundingBox`

The box around the sphere, as three.js Sphere.getBoundingBox.

```ts
SphereMath.getBoundingBox(sphere: Sphere): Box3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `sphere` | `Sphere` | no | The sphere. |

**Returns** `Box3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The box around the sphere, as three.js Sphere.getBoundingBox.
#[og::host(false)]
fn getBoundingBox(
    /// The sphere.
    sphere: Sphere,
) -> Box3;
```

<sub>Module `math` line 475</sub>

<a id="member-SphereMath-applyMatrix4"></a>

#### `SphereMath.applyMatrix4`

The sphere transformed by m (its radius by m's largest axis scale), as three.js Sphere.applyMatrix4.

```ts
SphereMath.applyMatrix4(sphere: Sphere, m: Matrix4): Sphere
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `sphere` | `Sphere` | no | The sphere. |
| `m` | `Matrix4` | no | The transform. |

**Returns** `Sphere`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The sphere transformed by m (its radius by m's largest axis scale), as three.js Sphere.applyMatrix4.
#[og::host(false)]
fn applyMatrix4(
    /// The sphere.
    sphere: Sphere,
    /// The transform.
    m: Matrix4,
) -> Sphere;
```

<sub>Module `math` line 481</sub>
