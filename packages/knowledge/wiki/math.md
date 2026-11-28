<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `math` module

Plain math values in the three.js vocabulary. They are data: the engine owns the operations, so results are identical on every host.

- **TypeScript**: functions are none at module level (its members live on the types below); components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Plain math values in the three.js vocabulary. They are data: the engine owns the operations, so results are identical on every host.
#![og::module(math, place = top)]
  // declarations follow, each on its own page
```

<sub>Module `math` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`Vector2`](math/type-Vector2.md) | struct |  | A 2D vector, as three.js Vector2. |
| [`Vector3`](math/type-Vector3.md) | struct |  | A 3D vector, as three.js Vector3. |
| [`Quaternion`](math/type-Quaternion.md) | struct |  | A unit quaternion rotation, as three.js Quaternion. |
| [`Matrix4`](math/type-Matrix4.md) | struct |  | A 4x4 matrix, as three.js Matrix4: sixteen elements in column-major order. |
| [`Color`](math/type-Color.md) | struct |  | A linear RGB colour, as three.js Color with colour management on. |
| [`Ray`](math/type-Ray.md) | struct |  | A ray, as three.js Ray. |
| [`Box3`](math/type-Box3.md) | struct |  | An axis-aligned box, as three.js Box3. |
| [`Sphere`](math/type-Sphere.md) | struct |  | A sphere, as three.js Sphere. |
| [`Plane`](math/type-Plane.md) | struct |  | A plane, as three.js Plane: the points p with dot(normal, p) + constant = 0; normal is unit length, and the positive side is where it points. |
| [`Frustum`](math/type-Frustum.md) | struct |  | A view volume, as three.js Frustum: six planes whose normals point inwards (right, left, bottom, top, far, near, three.js's order). |
| [`Vector3Math`](math/type-Vector3Math.md) | interface |  | Pure functions over Vector3, as three.js Vector3's methods of the same names: each returns a new value and changes none of its arguments. |
| [`Vector2Math`](math/type-Vector2Math.md) | interface |  | Pure functions over Vector2, as three.js Vector2's methods of the same names, each returning a new value. |
| [`QuaternionMath`](math/type-QuaternionMath.md) | interface |  | Pure functions over Quaternion, as three.js Quaternion's methods, each returning a new value. |
| [`Matrix4Math`](math/type-Matrix4Math.md) | interface |  | Pure functions over Matrix4 (column-major elements, as three.js), each returning a new value. |
| [`Box3Math`](math/type-Box3Math.md) | interface |  | Pure functions over Box3, as three.js Box3's methods, each returning a new value. |
| [`SphereMath`](math/type-SphereMath.md) | interface |  | Pure functions over Sphere, as three.js Sphere's methods, each returning a new value. |
| [`PlaneMath`](math/type-PlaneMath.md) | interface |  | Pure functions over Plane, as three.js Plane's methods, each returning a new value. |
| [`FrustumMath`](math/type-FrustumMath.md) | interface |  | Pure functions over Frustum, as three.js Frustum's methods. |
| [`RayMath`](math/type-RayMath.md) | interface |  | Pure functions over Ray, as three.js Ray's methods. |
| [`ColorMath`](math/type-ColorMath.md) | interface |  | Pure functions over Color (linear RGB), as three.js Color's methods with colour management on: hex and HSL are sRGB, converted to and from linear as three.js does. |
| [`ScalarMath`](math/type-ScalarMath.md) | interface |  | JavaScript's Math functions whose results differ between JavaScript engines (Math.sin, Math.pow and the rest are only approximations, and V8, JavaScriptCore and SpiderMonkey round them differently), … |
| [`vec3`](#value-vec3) | value |  | Vector3's pure functions: `vec3.add(a, b)`, `vec3.normalize(v)`, `vec3.applyQuaternion(v, q)`. |
| [`vec2`](#value-vec2) | value |  | Vector2's pure functions: `vec2.add(a, b)`, `vec2.rotateAround(v, c, angle)`. |
| [`quat`](#value-quat) | value |  | Quaternion's pure functions: `quat.multiply(a, b)`, `quat.slerp(a, b, t)`, `quat.fromEuler({ x, y, z })`. |
| [`mat4`](#value-mat4) | value |  | Matrix4's pure functions: `mat4.multiply(a, b)`, `mat4.invert(m)`, `mat4.transformPoint(m, p)`. |
| [`box3`](#value-box3) | value |  | Box3's pure functions: `box3.fromPoints(points)`, `box3.intersectsBox(a, b)`. |
| [`sphere`](#value-sphere) | value |  | Sphere's pure functions: `sphere.containsPoint(s, p)`. |
| [`plane`](#value-plane) | value |  | Plane's pure functions: `plane.distanceToPoint(pl, p)`. |
| [`frustum`](#value-frustum) | value |  | Frustum's pure functions: `frustum.fromCamera(camera, aspect)`, `frustum.intersectsBox(f, box)`. |
| [`ray`](#value-ray) | value |  | Ray's pure functions: `ray.intersectBox(r, box)`, `ray.intersectTriangle(r, a, b, c)`. |
| [`color`](#value-color) | value |  | Color's pure functions: `color.fromHex(0xff8800)`, `color.toHex(c)`, `color.fromHsl(h, s, l)`. |
| [`math`](#value-math) | value |  | Math's functions with the same bits on every host: `math.sin(a)`, `math.atan2(y, x)`, `math.pow(x, y)`, `math.sqrt(x)`. |

## Values

Provided by the TypeScript runtime: no binding symbol.

<a id="value-vec3"></a>

### `vec3`

Vector3's pure functions: `vec3.add(a, b)`, `vec3.normalize(v)`, `vec3.applyQuaternion(v, q)`.

```ts
const vec3: Vector3Math
```

```rust
/// Vector3's pure functions: `vec3.add(a, b)`, `vec3.normalize(v)`, `vec3.applyQuaternion(v, q)`.
#[og::value]
pub const vec3: Vector3Math = value;
```

<sub>Module `math` line 763</sub>

<a id="value-vec2"></a>

### `vec2`

Vector2's pure functions: `vec2.add(a, b)`, `vec2.rotateAround(v, c, angle)`.

```ts
const vec2: Vector2Math
```

```rust
/// Vector2's pure functions: `vec2.add(a, b)`, `vec2.rotateAround(v, c, angle)`.
#[og::value]
pub const vec2: Vector2Math = value;
```

<sub>Module `math` line 767</sub>

<a id="value-quat"></a>

### `quat`

Quaternion's pure functions: `quat.multiply(a, b)`, `quat.slerp(a, b, t)`, `quat.fromEuler({ x, y, z })`.

```ts
const quat: QuaternionMath
```

```rust
/// Quaternion's pure functions: `quat.multiply(a, b)`, `quat.slerp(a, b, t)`, `quat.fromEuler({ x, y, z })`.
#[og::value]
pub const quat: QuaternionMath = value;
```

<sub>Module `math` line 771</sub>

<a id="value-mat4"></a>

### `mat4`

Matrix4's pure functions: `mat4.multiply(a, b)`, `mat4.invert(m)`, `mat4.transformPoint(m, p)`.

```ts
const mat4: Matrix4Math
```

```rust
/// Matrix4's pure functions: `mat4.multiply(a, b)`, `mat4.invert(m)`, `mat4.transformPoint(m, p)`.
#[og::value]
pub const mat4: Matrix4Math = value;
```

<sub>Module `math` line 775</sub>

<a id="value-box3"></a>

### `box3`

Box3's pure functions: `box3.fromPoints(points)`, `box3.intersectsBox(a, b)`.

```ts
const box3: Box3Math
```

```rust
/// Box3's pure functions: `box3.fromPoints(points)`, `box3.intersectsBox(a, b)`.
#[og::value]
pub const box3: Box3Math = value;
```

<sub>Module `math` line 779</sub>

<a id="value-sphere"></a>

### `sphere`

Sphere's pure functions: `sphere.containsPoint(s, p)`.

```ts
const sphere: SphereMath
```

```rust
/// Sphere's pure functions: `sphere.containsPoint(s, p)`.
#[og::value]
pub const sphere: SphereMath = value;
```

<sub>Module `math` line 783</sub>

<a id="value-plane"></a>

### `plane`

Plane's pure functions: `plane.distanceToPoint(pl, p)`.

```ts
const plane: PlaneMath
```

```rust
/// Plane's pure functions: `plane.distanceToPoint(pl, p)`.
#[og::value]
pub const plane: PlaneMath = value;
```

<sub>Module `math` line 787</sub>

<a id="value-frustum"></a>

### `frustum`

Frustum's pure functions: `frustum.fromCamera(camera, aspect)`, `frustum.intersectsBox(f, box)`.

```ts
const frustum: FrustumMath
```

```rust
/// Frustum's pure functions: `frustum.fromCamera(camera, aspect)`, `frustum.intersectsBox(f, box)`.
#[og::value]
pub const frustum: FrustumMath = value;
```

<sub>Module `math` line 791</sub>

<a id="value-ray"></a>

### `ray`

Ray's pure functions: `ray.intersectBox(r, box)`, `ray.intersectTriangle(r, a, b, c)`.

```ts
const ray: RayMath
```

```rust
/// Ray's pure functions: `ray.intersectBox(r, box)`, `ray.intersectTriangle(r, a, b, c)`.
#[og::value]
pub const ray: RayMath = value;
```

<sub>Module `math` line 795</sub>

<a id="value-color"></a>

### `color`

Color's pure functions: `color.fromHex(0xff8800)`, `color.toHex(c)`, `color.fromHsl(h, s, l)`.

```ts
const color: ColorMath
```

```rust
/// Color's pure functions: `color.fromHex(0xff8800)`, `color.toHex(c)`, `color.fromHsl(h, s, l)`.
#[og::value]
pub const color: ColorMath = value;
```

<sub>Module `math` line 799</sub>

<a id="value-math"></a>

### `math`

Math's functions with the same bits on every host: `math.sin(a)`, `math.atan2(y, x)`, `math.pow(x, y)`, `math.sqrt(x)`.

```ts
const math: ScalarMath
```

```rust
/// Math's functions with the same bits on every host: `math.sin(a)`, `math.atan2(y, x)`, `math.pow(x, y)`, `math.sqrt(x)`.
#[og::value]
pub const math: ScalarMath = value;
```

<sub>Module `math` line 803</sub>
