<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`shapes`](../shapes.md) · [index](../index.md)

<a id="type-Path2"></a>

### `Path2` (interface)

An outline of curves, as three.js Path: each call adds a curve from the current point (moveTo only moves it). Every method but getPoints returns the path, so calls chain.

```rust
/// An outline of curves, as three.js Path: each call adds a curve from the current point (moveTo only moves it). Every method but getPoints returns the path, so calls chain.
pub trait Path2 {
  // members follow, each quoted below
```

<sub>Module `shapes` line 19</sub>

<a id="member-Path2-moveTo"></a>

#### `Path2.moveTo`

Move the current point without drawing, as three.js Path.moveTo.

```ts
Path2.moveTo(x: number, y: number): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Move the current point without drawing, as three.js Path.moveTo.
#[og::host(false)]
fn moveTo(
    /// x.
    x: f32,
    /// y.
    y: f32,
) -> This;
```

<sub>Module `shapes` line 21</sub>

<a id="member-Path2-lineTo"></a>

#### `Path2.lineTo`

A straight line to (x, y), as three.js Path.lineTo.

```ts
Path2.lineTo(x: number, y: number): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A straight line to (x, y), as three.js Path.lineTo.
#[og::host(false)]
fn lineTo(
    /// x.
    x: f32,
    /// y.
    y: f32,
) -> This;
```

<sub>Module `shapes` line 29</sub>

<a id="member-Path2-quadraticCurveTo"></a>

#### `Path2.quadraticCurveTo`

A quadratic Bézier curve through one control point to (x, y), as three.js Path.quadraticCurveTo.

```ts
Path2.quadraticCurveTo(cpX: number, cpY: number, x: number, y: number): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `cpX` | `number` | no | The control point's x. |
| `cpY` | `number` | no | The control point's y. |
| `x` | `number` | no | The end's x. |
| `y` | `number` | no | The end's y. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A quadratic Bézier curve through one control point to (x, y), as three.js Path.quadraticCurveTo.
#[og::host(false)]
fn quadraticCurveTo(
    /// The control point's x.
    cpX: f32,
    /// The control point's y.
    cpY: f32,
    /// The end's x.
    x: f32,
    /// The end's y.
    y: f32,
) -> This;
```

<sub>Module `shapes` line 37</sub>

<a id="member-Path2-bezierCurveTo"></a>

#### `Path2.bezierCurveTo`

A cubic Bézier curve through two control points to (x, y), as three.js Path.bezierCurveTo.

```ts
Path2.bezierCurveTo(cp1X: number, cp1Y: number, cp2X: number, cp2Y: number, x: number, y: number): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `cp1X` | `number` | no | The first control point's x. |
| `cp1Y` | `number` | no | The first control point's y. |
| `cp2X` | `number` | no | The second control point's x. |
| `cp2Y` | `number` | no | The second control point's y. |
| `x` | `number` | no | The end's x. |
| `y` | `number` | no | The end's y. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A cubic Bézier curve through two control points to (x, y), as three.js Path.bezierCurveTo.
#[og::host(false)]
fn bezierCurveTo(
    /// The first control point's x.
    cp1X: f32,
    /// The first control point's y.
    cp1Y: f32,
    /// The second control point's x.
    cp2X: f32,
    /// The second control point's y.
    cp2Y: f32,
    /// The end's x.
    x: f32,
    /// The end's y.
    y: f32,
) -> This;
```

<sub>Module `shapes` line 49</sub>

<a id="member-Path2-splineThru"></a>

#### `Path2.splineThru`

A Catmull-Rom spline from the current point through the points, as three.js Path.splineThru (a SplineCurve).

```ts
Path2.splineThru(points: readonly Vector2[]): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `points` | `readonly Vector2[]` | no | The points it passes through, in order. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A Catmull-Rom spline from the current point through the points, as three.js Path.splineThru (a SplineCurve).
#[og::host(false)]
fn splineThru(
    /// The points it passes through, in order.
    points: List<Vector2>,
) -> This;
```

<sub>Module `shapes` line 65</sub>

<a id="member-Path2-arc"></a>

#### `Path2.arc`

A circular arc centred at (x, y) from the current point, as three.js Path.arc.

```ts
Path2.arc(x: number, y: number, radius: number, startAngle: number, endAngle: number, clockwise?: boolean): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The centre's x, from the current point. |
| `y` | `number` | no | The centre's y, from the current point. |
| `radius` | `number` | no | The radius. |
| `startAngle` | `number` | no | Where it starts, from +x towards +y. |
| `endAngle` | `number` | no | Where it ends. |
| `clockwise` | `boolean` | yes | Go clockwise. Default `false`. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A circular arc centred at (x, y) from the current point, as three.js Path.arc.
#[og::host(false)]
fn arc(
    /// The centre's x, from the current point.
    x: f32,
    /// The centre's y, from the current point.
    y: f32,
    /// The radius.
    radius: f32,
    /// Where it starts, from +x towards +y.
    startAngle: f32,
    /// Where it ends.
    endAngle: f32,
    /// Go clockwise.
    #[og::default(false)]
    clockwise: bool,
) -> This;
```

<sub>Module `shapes` line 71</sub>

<a id="member-Path2-absarc"></a>

#### `Path2.absarc`

A circular arc centred at (x, y), as three.js Path.absarc: a line joins it to the current point when they differ.

```ts
Path2.absarc(x: number, y: number, radius: number, startAngle: number, endAngle: number, clockwise?: boolean): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The centre's x. |
| `y` | `number` | no | The centre's y. |
| `radius` | `number` | no | The radius. |
| `startAngle` | `number` | no | Where it starts, from +x towards +y. |
| `endAngle` | `number` | no | Where it ends. |
| `clockwise` | `boolean` | yes | Go clockwise. Default `false`. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A circular arc centred at (x, y), as three.js Path.absarc: a line joins it to the current point when they differ.
#[og::host(false)]
fn absarc(
    /// The centre's x.
    x: f32,
    /// The centre's y.
    y: f32,
    /// The radius.
    radius: f32,
    /// Where it starts, from +x towards +y.
    startAngle: f32,
    /// Where it ends.
    endAngle: f32,
    /// Go clockwise.
    #[og::default(false)]
    clockwise: bool,
) -> This;
```

<sub>Module `shapes` line 88</sub>

<a id="member-Path2-ellipse"></a>

#### `Path2.ellipse`

An elliptic arc centred at (x, y) from the current point, as three.js Path.ellipse.

```ts
Path2.ellipse(x: number, y: number, xRadius: number, yRadius: number, startAngle: number, endAngle: number, clockwise?: boolean, rotation?: number): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The centre's x, from the current point. |
| `y` | `number` | no | The centre's y, from the current point. |
| `xRadius` | `number` | no | The radius along x. |
| `yRadius` | `number` | no | The radius along y. |
| `startAngle` | `number` | no | Where it starts. |
| `endAngle` | `number` | no | Where it ends. |
| `clockwise` | `boolean` | yes | Go clockwise. Default `false`. |
| `rotation` | `number` | yes | The ellipse's turn round its centre. Default `0`. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// An elliptic arc centred at (x, y) from the current point, as three.js Path.ellipse.
#[og::host(false)]
fn ellipse(
    /// The centre's x, from the current point.
    x: f32,
    /// The centre's y, from the current point.
    y: f32,
    /// The radius along x.
    xRadius: f32,
    /// The radius along y.
    yRadius: f32,
    /// Where it starts.
    startAngle: f32,
    /// Where it ends.
    endAngle: f32,
    /// Go clockwise.
    #[og::default(false)]
    clockwise: bool,
    /// The ellipse's turn round its centre.
    #[og::default(0)]
    rotation: f32,
) -> This;
```

<sub>Module `shapes` line 105</sub>

<a id="member-Path2-absellipse"></a>

#### `Path2.absellipse`

An elliptic arc centred at (x, y), as three.js Path.absellipse.

```ts
Path2.absellipse(x: number, y: number, xRadius: number, yRadius: number, startAngle: number, endAngle: number, clockwise?: boolean, rotation?: number): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The centre's x. |
| `y` | `number` | no | The centre's y. |
| `xRadius` | `number` | no | The radius along x. |
| `yRadius` | `number` | no | The radius along y. |
| `startAngle` | `number` | no | Where it starts. |
| `endAngle` | `number` | no | Where it ends. |
| `clockwise` | `boolean` | yes | Go clockwise. Default `false`. |
| `rotation` | `number` | yes | The ellipse's turn round its centre. Default `0`. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// An elliptic arc centred at (x, y), as three.js Path.absellipse.
#[og::host(false)]
fn absellipse(
    /// The centre's x.
    x: f32,
    /// The centre's y.
    y: f32,
    /// The radius along x.
    xRadius: f32,
    /// The radius along y.
    yRadius: f32,
    /// Where it starts.
    startAngle: f32,
    /// Where it ends.
    endAngle: f32,
    /// Go clockwise.
    #[og::default(false)]
    clockwise: bool,
    /// The ellipse's turn round its centre.
    #[og::default(0)]
    rotation: f32,
) -> This;
```

<sub>Module `shapes` line 127</sub>

<a id="member-Path2-setFromPoints"></a>

#### `Path2.setFromPoints`

Start at the first point and draw lines through the rest, as three.js Path.setFromPoints.

```ts
Path2.setFromPoints(points: readonly Vector2[]): this
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `points` | `readonly Vector2[]` | no | The points. |

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// Start at the first point and draw lines through the rest, as three.js Path.setFromPoints.
#[og::host(false)]
fn setFromPoints(
    /// The points.
    points: List<Vector2>,
) -> This;
```

<sub>Module `shapes` line 149</sub>

<a id="member-Path2-closePath"></a>

#### `Path2.closePath`

A line back to the first point when the outline does not end there, as three.js CurvePath.closePath.

```ts
Path2.closePath(): this
```

**Returns** `this`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// A line back to the first point when the outline does not end there, as three.js CurvePath.closePath.
#[og::host(false)]
fn closePath() -> This;
```

<sub>Module `shapes` line 155</sub>

<a id="member-Path2-getPoints"></a>

#### `Path2.getPoints`

The outline as points, as three.js CurvePath.getPoints: each curve divided into `divisions` (an ellipse twice as many, a spline as many per point, a line one), repeated points dropped.

```ts
Path2.getPoints(divisions?: number): readonly Vector2[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `divisions` | `number` | yes | Divisions per curve. Default `12`. |

**Returns** `readonly Vector2[]`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The outline as points, as three.js CurvePath.getPoints: each curve divided into `divisions` (an ellipse twice as many, a spline as many per point, a line one), repeated points dropped.
#[og::host(false)]
fn getPoints(
    /// Divisions per curve.
    #[og::default(12)]
    divisions: u32,
) -> List<Vector2>;
```

<sub>Module `shapes` line 158</sub>
