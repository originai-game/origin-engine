<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-splineAlong"></a>

### `og.procgen.splineAlong`

Lay instances along a spline, in PlaceResult's 32-byte layout about (startX · spacingX, 0, startZ · spacingZ) of the ground (the world origin without one), ready for an instance set or og.procgen.place's exclusions.

Also known as: place along spline, fence posts, street lamps along road, scatter along path, railing, wall along curve, kerb stones, rocks along river

```ts
og.procgen.splineAlong(desc?: SplineDesc, along?: SplineAlongDesc): Result<PlaceResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SplineDesc` | yes | The line and its ground. |
| `along` | `SplineAlongDesc` | yes | What is laid and how. |

**Returns** `Result<PlaceResult>`: Refused for a curve og.path.create refuses, heights that do not match the ground, or a value outside its range.

Binding symbol `og_procgen_spline_along` · publish builds: kept

```rust
/// Lay instances along a spline, in PlaceResult's 32-byte layout about (startX · spacingX, 0, startZ · spacingZ) of the ground (the world origin without one), ready for an instance set or og.procgen.place's exclusions.
#[og::aliases(
    "place along spline, fence posts, street lamps along road, scatter along path, railing, wall along curve, kerb stones, rocks along river"
)]
#[og::returns(
    "Refused for a curve og.path.create refuses, heights that do not match the ground, or a value outside its range."
)]
pub fn splineAlong(
    /// The line and its ground.
    desc: SplineDesc,
    /// What is laid and how.
    along: SplineAlongDesc,
) -> Result<PlaceResult> {
}
```

<sub>Module `procgen` line 2452</sub>
