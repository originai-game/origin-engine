<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-RayMath"></a>

### `RayMath` (interface)

Pure functions over Ray, as three.js Ray's methods. The value `ray`. Each intersection answers the nearest point at or after the origin, or null.

```rust
/// Pure functions over Ray, as three.js Ray's methods. The value `ray`. Each intersection answers the nearest point at or after the origin, or null.
pub trait RayMath {
  // members follow, each quoted below
```

<sub>Module `math` line 593</sub>

<a id="member-RayMath-at"></a>

#### `RayMath.at`

The point t along the ray, as three.js Ray.at.

```ts
RayMath.at(ray: Ray, t: number): Vector3
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `ray` | `Ray` | no | The ray. |
| `t` | `number` | no | The distance along the direction, in metres. |

**Returns** `Vector3`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The point t along the ray, as three.js Ray.at.
#[og::host(false)]
fn at(
    /// The ray.
    ray: Ray,
    /// The distance along the direction, in metres.
    t: f32,
) -> Vector3;
```

<sub>Module `math` line 595</sub>

<a id="member-RayMath-distanceToPoint"></a>

#### `RayMath.distanceToPoint`

The distance from p to the nearest point of the ray, as three.js Ray.distanceToPoint.

```ts
RayMath.distanceToPoint(ray: Ray, p: Vector3): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `ray` | `Ray` | no | The ray. |
| `p` | `Vector3` | no | The point. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The distance from p to the nearest point of the ray, as three.js Ray.distanceToPoint.
#[og::host(false)]
fn distanceToPoint(
    /// The ray.
    ray: Ray,
    /// The point.
    p: Vector3,
) -> f32;
```

<sub>Module `math` line 603</sub>

<a id="member-RayMath-intersectBox"></a>

#### `RayMath.intersectBox`

Where the ray enters the box (where it leaves, when it starts inside), as three.js Ray.intersectBox.

```ts
RayMath.intersectBox(ray: Ray, box: Box3): Vector3 | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `ray` | `Ray` | no | The ray. |
| `box` | `Box3` | no | The box. |

**Returns** `Vector3 | null`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Where the ray enters the box (where it leaves, when it starts inside), as three.js Ray.intersectBox.
#[og::host(false)]
fn intersectBox(
    /// The ray.
    ray: Ray,
    /// The box.
    r#box: Box3,
) -> Option<Vector3>;
```

<sub>Module `math` line 611</sub>

<a id="member-RayMath-intersectSphere"></a>

#### `RayMath.intersectSphere`

Where the ray meets the sphere (where it leaves, when it starts inside), as three.js Ray.intersectSphere.

```ts
RayMath.intersectSphere(ray: Ray, sphere: Sphere): Vector3 | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `ray` | `Ray` | no | The ray. |
| `sphere` | `Sphere` | no | The sphere. |

**Returns** `Vector3 | null`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Where the ray meets the sphere (where it leaves, when it starts inside), as three.js Ray.intersectSphere.
#[og::host(false)]
fn intersectSphere(
    /// The ray.
    ray: Ray,
    /// The sphere.
    sphere: Sphere,
) -> Option<Vector3>;
```

<sub>Module `math` line 619</sub>

<a id="member-RayMath-intersectPlane"></a>

#### `RayMath.intersectPlane`

Where the ray meets the plane (its origin when it lies in the plane), as three.js Ray.intersectPlane; null when parallel or pointing away.

```ts
RayMath.intersectPlane(ray: Ray, plane: Plane): Vector3 | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `ray` | `Ray` | no | The ray. |
| `plane` | `Plane` | no | The plane. |

**Returns** `Vector3 | null`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Where the ray meets the plane (its origin when it lies in the plane), as three.js Ray.intersectPlane; null when parallel or pointing away.
#[og::host(false)]
fn intersectPlane(
    /// The ray.
    ray: Ray,
    /// The plane.
    plane: Plane,
) -> Option<Vector3>;
```

<sub>Module `math` line 627</sub>

<a id="member-RayMath-intersectTriangle"></a>

#### `RayMath.intersectTriangle`

Where the ray meets the triangle a, b, c, as three.js Ray.intersectTriangle; with backfaceCulling a triangle facing away (clockwise from the origin) is missed.

```ts
RayMath.intersectTriangle(ray: Ray, a: Vector3, b: Vector3, c: Vector3, backfaceCulling?: boolean): Vector3 | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `ray` | `Ray` | no | The ray. |
| `a` | `Vector3` | no | The first corner. |
| `b` | `Vector3` | no | The second corner. |
| `c` | `Vector3` | no | The third corner. |
| `backfaceCulling` | `boolean` | yes | Miss triangles facing away. Default `false`. |

**Returns** `Vector3 | null`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Where the ray meets the triangle a, b, c, as three.js Ray.intersectTriangle; with backfaceCulling a triangle facing away (clockwise from the origin) is missed.
#[og::host(false)]
fn intersectTriangle(
    /// The ray.
    ray: Ray,
    /// The first corner.
    a: Vector3,
    /// The second corner.
    b: Vector3,
    /// The third corner.
    c: Vector3,
    /// Miss triangles facing away.
    #[og::default(false)]
    backfaceCulling: bool,
) -> Option<Vector3>;
```

<sub>Module `math` line 635</sub>
