<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-splineRibbon"></a>

### `og.procgen.splineRibbon`

Sweep a cross-section along a spline into a mesh: a road's surface with kerbs and verges, a river's water ribbon, a wall's cap.

Also known as: road mesh, ribbon mesh, sweep along spline, extrude profile along path, loft, river ribbon, spline mesh

```ts
og.procgen.splineRibbon(desc?: SplineDesc, ribbon?: SplineRibbonDesc): Result<SplineMesh>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SplineDesc` | yes | The line and its ground. |
| `ribbon` | `SplineRibbonDesc` | yes | The section and its texture coordinates. |

**Returns** `Result<SplineMesh>`: Refused for a profile under two points, a u list of another length, a curve og.path.create refuses, or a value outside its range.

Binding symbol `og_procgen_spline_ribbon` · publish builds: kept

```rust
/// Sweep a cross-section along a spline into a mesh: a road's surface with kerbs and verges, a river's water ribbon, a wall's cap.
#[og::aliases(
    "road mesh, ribbon mesh, sweep along spline, extrude profile along path, loft, river ribbon, spline mesh"
)]
#[og::returns(
    "Refused for a profile under two points, a u list of another length, a curve og.path.create refuses, or a value outside its range."
)]
pub fn splineRibbon(
    /// The line and its ground.
    desc: SplineDesc,
    /// The section and its texture coordinates.
    ribbon: SplineRibbonDesc,
) -> Result<SplineMesh> {
}
```

<sub>Module `procgen` line 2521</sub>
