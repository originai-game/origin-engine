<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`math`](../math.md) · [index](../index.md)

<a id="type-ScalarMath"></a>

### `ScalarMath` (interface)

JavaScript's Math functions whose results differ between JavaScript engines (Math.sin, Math.pow and the rest are only approximations, and V8, JavaScriptCore and SpiderMonkey round them differently), written with + - * / and sqrt only: the same bits on every host and every browser. The value `math`: `math.sin(a)`. A system whose result reaches the world (lockstep, replays, saves) uses these; `og check` names each Math call that should be one in a game with og.Lockstep.

Math.sqrt, Math.abs, Math.floor, Math.round, Math.min and Math.max are exact everywhere; math.sqrt is Math.sqrt.

```rust
/// JavaScript's Math functions whose results differ between JavaScript engines (Math.sin, Math.pow and the rest are only approximations, and V8, JavaScriptCore and SpiderMonkey round them differently), written with + - * / and sqrt only: the same bits on every host and every browser. The value `math`: `math.sin(a)`. A system whose result reaches the world (lockstep, replays, saves) uses these; `og check` names each Math call that should be one in a game with og.Lockstep.
/// Math.sqrt, Math.abs, Math.floor, Math.round, Math.min and Math.max are exact everywhere; math.sqrt is Math.sqrt.
pub trait ScalarMath {
  // members follow, each quoted below
```

<sub>Module `math` line 688</sub>

<a id="member-ScalarMath-sin"></a>

#### `ScalarMath.sin`

The sine of x radians, as Math.sin.

```ts
ScalarMath.sin(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The angle, in radians. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The sine of x radians, as Math.sin.
#[og::host(false)]
fn sin(
    /// The angle, in radians.
    x: f64,
) -> f64;
```

<sub>Module `math` line 691</sub>

<a id="member-ScalarMath-cos"></a>

#### `ScalarMath.cos`

The cosine of x radians, as Math.cos.

```ts
ScalarMath.cos(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The angle, in radians. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The cosine of x radians, as Math.cos.
#[og::host(false)]
fn cos(
    /// The angle, in radians.
    x: f64,
) -> f64;
```

<sub>Module `math` line 697</sub>

<a id="member-ScalarMath-tan"></a>

#### `ScalarMath.tan`

The tangent of x radians, as Math.tan.

```ts
ScalarMath.tan(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The angle, in radians. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The tangent of x radians, as Math.tan.
#[og::host(false)]
fn tan(
    /// The angle, in radians.
    x: f64,
) -> f64;
```

<sub>Module `math` line 703</sub>

<a id="member-ScalarMath-asin"></a>

#### `ScalarMath.asin`

The arcsine, as Math.asin: -pi/2 to pi/2, NaN outside -1 to 1.

```ts
ScalarMath.asin(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The sine. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The arcsine, as Math.asin: -pi/2 to pi/2, NaN outside -1 to 1.
#[og::host(false)]
fn asin(
    /// The sine.
    x: f64,
) -> f64;
```

<sub>Module `math` line 709</sub>

<a id="member-ScalarMath-acos"></a>

#### `ScalarMath.acos`

The arccosine, as Math.acos: 0 to pi, NaN outside -1 to 1.

```ts
ScalarMath.acos(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The cosine. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The arccosine, as Math.acos: 0 to pi, NaN outside -1 to 1.
#[og::host(false)]
fn acos(
    /// The cosine.
    x: f64,
) -> f64;
```

<sub>Module `math` line 715</sub>

<a id="member-ScalarMath-atan"></a>

#### `ScalarMath.atan`

The arctangent, as Math.atan: -pi/2 to pi/2.

```ts
ScalarMath.atan(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The tangent. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The arctangent, as Math.atan: -pi/2 to pi/2.
#[og::host(false)]
fn atan(
    /// The tangent.
    x: f64,
) -> f64;
```

<sub>Module `math` line 721</sub>

<a id="member-ScalarMath-atan2"></a>

#### `ScalarMath.atan2`

The angle of the point (x, y) from +x, as Math.atan2: -pi to pi, 0 at the origin.

```ts
ScalarMath.atan2(y: number, x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `y` | `number` | no | The y coordinate. |
| `x` | `number` | no | The x coordinate. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The angle of the point (x, y) from +x, as Math.atan2: -pi to pi, 0 at the origin.
#[og::host(false)]
fn atan2(
    /// The y coordinate.
    y: f64,
    /// The x coordinate.
    x: f64,
) -> f64;
```

<sub>Module `math` line 727</sub>

<a id="member-ScalarMath-exp"></a>

#### `ScalarMath.exp`

e to the x, as Math.exp.

```ts
ScalarMath.exp(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The exponent. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// e to the x, as Math.exp.
#[og::host(false)]
fn exp(
    /// The exponent.
    x: f64,
) -> f64;
```

<sub>Module `math` line 735</sub>

<a id="member-ScalarMath-log"></a>

#### `ScalarMath.log`

The natural logarithm, as Math.log: -Infinity at 0, NaN below.

```ts
ScalarMath.log(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The value. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The natural logarithm, as Math.log: -Infinity at 0, NaN below.
#[og::host(false)]
fn log(
    /// The value.
    x: f64,
) -> f64;
```

<sub>Module `math` line 741</sub>

<a id="member-ScalarMath-sqrt"></a>

#### `ScalarMath.sqrt`

The square root, as Math.sqrt (correctly rounded on every host, so the same bits): NaN below 0. Here so that every Math function a system uses has its `math` name.

```ts
ScalarMath.sqrt(x: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The value. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// The square root, as Math.sqrt (correctly rounded on every host, so the same bits): NaN below 0. Here so that every Math function a system uses has its `math` name.
#[og::host(false)]
fn sqrt(
    /// The value.
    x: f64,
) -> f64;
```

<sub>Module `math` line 747</sub>

<a id="member-ScalarMath-pow"></a>

#### `ScalarMath.pow`

x to the y, as Math.pow and `**`: an integer y is multiplication by squaring (x * x for 2), any other y exp(y log x), NaN for a negative x.

```ts
ScalarMath.pow(x: number, y: number): number
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `x` | `number` | no | The base. |
| `y` | `number` | no | The exponent. |

**Returns** `number`.

Implemented by the TypeScript runtime over the members of this module: no binding symbol.

```rust
/// x to the y, as Math.pow and `**`: an integer y is multiplication by squaring (x * x for 2), any other y exp(y log x), NaN for a negative x.
#[og::host(false)]
fn pow(
    /// The base.
    x: f64,
    /// The exponent.
    y: f64,
) -> f64;
```

<sub>Module `math` line 753</sub>
