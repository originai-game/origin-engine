<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-PlaneMath"></a>

### `PlaneMath` (interface)

Pure functions over Plane, as three.js Plane's methods, each returning a new value. The value `plane`.

```rust
/// Pure functions over Plane, as three.js Plane's methods, each returning a new value. The value `plane`.
pub trait PlaneMath {
  // members follow, each quoted below
```

<sub>Module `math` line 491</sub>

<a id="member-PlaneMath-fromNormalAndCoplanarPoint"></a>

#### `PlaneMath.fromNormalAndCoplanarPoint`

The plane through p with the normal n (normalised), as three.js Plane.setFromNormalAndCoplanarPoint.

```ts
PlaneMath.fromNormalAndCoplanarPoint(n: Vector3, p: Vector3): Plane
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `n` | `Vector3` | no | The normal. |
| `p` | `Vector3` | no | A point on the plane. |

**Returns** `Plane`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The plane through p with the normal n (normalised), as three.js Plane.setFromNormalAndCoplanarPoint.
#[og::host(false)]
fn fromNormalAndCoplanarPoint(
    /// The normal.
    n: Vector3,
    /// A point on the plane.
    p: Vector3,
) -> Plane;
```

<sub>Module `math` line 493</sub>

<a id="member-PlaneMath-fromCoplanarPoints"></a>

#### `PlaneMath.fromCoplanarPoints`

The plane through a, b and c, its normal (b - a) x (c - a) normalised (counter-clockwise points face you), as three.js Plane.setFromCoplanarPoints.

```ts
PlaneMath.fromCoplanarPoints(a: Vector3, b: Vector3, c: Vector3): Plane
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `a` | `Vector3` | no | The first point. |
| `b` | `Vector3` | no | The second point. |
| `c` | `Vector3` | no | The third point. |

**Returns** `Plane`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The plane through a, b and c, its normal (b - a) x (c - a) normalised (counter-clockwise points face you), as three.js Plane.setFromCoplanarPoints.
#[og::host(false)]
fn fromCoplanarPoints(
    /// The first point.
    a: Vector3,
    /// The second point.
    b: Vector3,
    /// The third point.
    c: Vector3,
) -> Plane;
```

<sub>Module `math` line 501</sub>

<a id="member-PlaneMath-normalize"></a>

#### `PlaneMath.normalize`

The same plane with a unit normal, as three.js Plane.normalize.

```ts
PlaneMath.normalize(plane: Plane): Plane
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `plane` | `Plane` | no | The plane. |

**Returns** `Plane`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The same plane with a unit normal, as three.js Plane.normalize.
#[og::host(false)]
fn normalize(
    /// The plane.
    plane: Plane,
) -> Plane;
```

<sub>Module `math` line 511</sub>

<a id="member-PlaneMath-distanceToPoint"></a>

#### `PlaneMath.distanceToPoint`

The signed distance from the plane to p, positive on the normal's side, as three.js Plane.distanceToPoint.

```ts
PlaneMath.distanceToPoint(plane: Plane, p: Vector3): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `plane` | `Plane` | no | The plane. |
| `p` | `Vector3` | no | The point. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The signed distance from the plane to p, positive on the normal's side, as three.js Plane.distanceToPoint.
#[og::host(false)]
fn distanceToPoint(
    /// The plane.
    plane: Plane,
    /// The point.
    p: Vector3,
) -> f32;
```

<sub>Module `math` line 517</sub>

<a id="member-PlaneMath-projectPoint"></a>

#### `PlaneMath.projectPoint`

The point of the plane nearest p, as three.js Plane.projectPoint.

```ts
PlaneMath.projectPoint(plane: Plane, p: Vector3): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `plane` | `Plane` | no | The plane. |
| `p` | `Vector3` | no | The point. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The point of the plane nearest p, as three.js Plane.projectPoint.
#[og::host(false)]
fn projectPoint(
    /// The plane.
    plane: Plane,
    /// The point.
    p: Vector3,
) -> Vector3;
```

<sub>Module `math` line 525</sub>

<a id="member-PlaneMath-intersectsBox"></a>

#### `PlaneMath.intersectsBox`

Whether the plane passes through the box, as three.js Plane.intersectsBox.

```ts
PlaneMath.intersectsBox(plane: Plane, box: Box3): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `plane` | `Plane` | no | The plane. |
| `box` | `Box3` | no | The box. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the plane passes through the box, as three.js Plane.intersectsBox.
#[og::host(false)]
fn intersectsBox(
    /// The plane.
    plane: Plane,
    /// The box.
    r#box: Box3,
) -> bool;
```

<sub>Module `math` line 533</sub>

<a id="member-PlaneMath-intersectsSphere"></a>

#### `PlaneMath.intersectsSphere`

Whether the plane passes through the sphere, as three.js Plane.intersectsSphere.

```ts
PlaneMath.intersectsSphere(plane: Plane, sphere: Sphere): boolean
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `plane` | `Plane` | no | The plane. |
| `sphere` | `Sphere` | no | The sphere. |

**Returns** `boolean`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Whether the plane passes through the sphere, as three.js Plane.intersectsSphere.
#[og::host(false)]
fn intersectsSphere(
    /// The plane.
    plane: Plane,
    /// The sphere.
    sphere: Sphere,
) -> bool;
```

<sub>Module `math` line 541</sub>
