<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-worley"></a>

### `og.procgen.worley`

Cellular Worley noise distances at a point: `x` is F1 (nearest feature distance) and `y` is F2 (second-nearest feature distance).

```ts
og.procgen.worley(seed: number, x: number, y: number, z: number, threeD: boolean, sites?: readonly Vector3[] | null): Result<Vector2>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `seed` | `number` | no | Seed. |
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |
| `z` | `number` | no | z (3D only). |
| `threeD` | `boolean` | no | Sample 3D cellular lattice when true, 2D when false. |
| `sites` | `readonly Vector3[] \| null` | yes | Optional explicit feature sites, replacing the seeded lattice; at least two finite points. Distances are Euclidean in the supplied coordinates (2D ignores z), not normalized. Fewer than two points or a non-finite one is refused. |

**Returns** `Result<Vector2>`: Refused for sites with fewer than two points or a non-finite point.

Binding symbol `og_procgen_worley` · publish builds: kept

```rust
/// Cellular Worley noise distances at a point: `x` is F1 (nearest feature distance) and `y` is F2 (second-nearest feature distance).
#[og::returns("Refused for sites with fewer than two points or a non-finite point.")]
pub fn worley(
    /// Seed.
    seed: u32,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
    /// Sample 3D cellular lattice when true, 2D when false.
    threeD: bool,
    /// Optional explicit feature sites, replacing the seeded lattice; at least two finite points. Distances are Euclidean in the supplied coordinates (2D ignores z), not normalized. Fewer than two points or a non-finite one is refused.
    #[og::optional]
    sites: Option<List<Vector3>>,
) -> Result<Vector2> {
}
```

<sub>Module `procgen` line 143</sub>
