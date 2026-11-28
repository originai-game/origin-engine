<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-noiseGrid"></a>

### `og.procgen.noiseGrid`

Noise over a grid in one call, row-major as a native Float32Array: `values[j * width + i]` is the sample at (x + i * step, y + j * step).

```ts
og.procgen.noiseGrid(desc?: NoiseGridDesc): Result<Float32Array>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `NoiseGridDesc` | yes | The grid and its noise. |

**Returns** `Result<Float32Array>`: Refused for more than 16,777,216 samples.

Binding symbol `og_procgen_noise_grid` · publish builds: kept

```rust
/// Noise over a grid in one call, row-major as a native Float32Array: `values[j * width + i]` is the sample at (x + i * step, y + j * step).
#[og::returns("Refused for more than 16,777,216 samples.")]
pub fn noiseGrid(
    /// The grid and its noise.
    desc: NoiseGridDesc,
) -> Result<Float32Array> {
}
```

<sub>Module `procgen` line 158</sub>
