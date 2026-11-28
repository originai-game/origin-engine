<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-worley"></a>

### `og.procgen.worley`

Cellular Worley noise distances at a point: `x` is F1 (nearest feature distance) and `y` is F2 (second-nearest feature distance).

```ts
og.procgen.worley(seed: number, x: number, y: number, z: number, threeD: boolean, sites?: readonly Vector3[] | null): Vector2
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `seed` | `number` | no | Seed. |
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |
| `z` | `number` | no | z (3D only). |
| `threeD` | `boolean` | no | Sample 3D cellular lattice when true, 2D when false. |
| `sites` | `readonly Vector3[] \| null` | yes | Optional explicit feature sites, replacing the seeded lattice; at least two finite points. Distances are Euclidean in the supplied coordinates (2D ignores z), not normalized. Invalid input returns NaN distances. |

**Returns** `Vector2`.

Binding symbol `og_procgen_worley` · publish builds: kept

```rust
/// Cellular Worley noise distances at a point: `x` is F1 (nearest feature distance) and `y` is F2 (second-nearest feature distance).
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
    /// Optional explicit feature sites, replacing the seeded lattice; at least two finite points. Distances are Euclidean in the supplied coordinates (2D ignores z), not normalized. Invalid input returns NaN distances.
    #[og::optional]
    sites: Option<List<Vector3>>,
) -> Vector2 {
}
```

<sub>Module `procgen` line 140</sub>
