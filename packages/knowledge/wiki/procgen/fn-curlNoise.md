<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-curlNoise"></a>

### `og.procgen.curlNoise`

Divergence-free curl vector field from analytical noise gradients: 2D returns `(dN/dy, -dN/dx, 0)`, 3D returns the full 3D curl of three independent potentials.

```ts
og.procgen.curlNoise(desc: FbmDesc, x: number, y: number, z: number): Result<Vector3>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `FbmDesc` | no | The seed, frequency and fractal settings. |
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |
| `z` | `number` | no | z (3D only). |

**Returns** `Result<Vector3>`: Refused for a desc outside its stated ranges.

Binding symbol `og_procgen_curl_noise` · publish builds: kept

```rust
/// Divergence-free curl vector field from analytical noise gradients: 2D returns `(dN/dy, -dN/dx, 0)`, 3D returns the full 3D curl of three independent potentials.
#[og::returns("Refused for a desc outside its stated ranges.")]
pub fn curlNoise(
    /// The seed, frequency and fractal settings.
    desc: FbmDesc,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
) -> Result<Vector3> {
}
```

<sub>Module `procgen` line 129</sub>
