<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-splineConform"></a>

### `og.procgen.splineConform`

Conform the ground to a spline: the section stamped along it, the level zone on the line's nearest point and the ground past it between all its banks (spans left alone).

Also known as: conform terrain to spline, carve road, road cut and fill, embankment, river bed, flatten along path, terrain spline stamp

```ts
og.procgen.splineConform(desc?: SplineDesc, section?: SplineSection): Result<SplineConformResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SplineDesc` | yes | The line and its ground. |
| `section` | `SplineSection` | yes | The cross-section. |

**Returns** `Result<SplineConformResult>`: Refused without a ground, for heights that do not match columns × rows, a curve og.path.create refuses, or a section value outside its range.

Binding symbol `og_procgen_spline_conform` · publish builds: kept

```rust
/// Conform the ground to a spline: the section stamped along it, the level zone on the line's nearest point and the ground past it between all its banks (spans left alone).
#[og::aliases(
    "conform terrain to spline, carve road, road cut and fill, embankment, river bed, flatten along path, terrain spline stamp"
)]
#[og::returns(
    "Refused without a ground, for heights that do not match columns × rows, a curve og.path.create refuses, or a section value outside its range."
)]
pub fn splineConform(
    /// The line and its ground.
    desc: SplineDesc,
    /// The cross-section.
    section: SplineSection,
) -> Result<SplineConformResult> {
}
```

<sub>Module `procgen` line 1995</sub>
