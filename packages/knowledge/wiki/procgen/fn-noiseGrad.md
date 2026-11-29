<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-noiseGrad"></a>

### `og.procgen.noiseGrad`

Analytical value and gradient of Perlin FBM at one point (exact chain-rule derivatives, no finite-difference jitter).

```ts
og.procgen.noiseGrad(desc: FbmDesc, x: number, y: number, z: number): Result<NoiseGrad>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `FbmDesc` | no | The seed and fractal settings. |
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |
| `z` | `number` | no | z (3D only). |

**Returns** `Result<NoiseGrad>`: Refused for a desc outside its stated ranges.

Binding symbol `og_procgen_noise_grad` · publish builds: kept

```rust
/// Analytical value and gradient of Perlin FBM at one point (exact chain-rule derivatives, no finite-difference jitter).
#[og::returns("Refused for a desc outside its stated ranges.")]
pub fn noiseGrad(
    /// The seed and fractal settings.
    desc: FbmDesc,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
) -> Result<NoiseGrad> {
}
```

<sub>Module `procgen` line 115</sub>
