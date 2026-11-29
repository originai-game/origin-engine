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

**Returns** `Result<Float32Array>`: Refused for a side outside 1 to 4096, a non-finite origin or step, or a noise outside its stated ranges.

Binding symbol `og_procgen_noise_grid` · publish builds: kept

```rust
/// Noise over a grid in one call, row-major as a native Float32Array: `values[j * width + i]` is the sample at (x + i * step, y + j * step).
#[og::returns("Refused for a side outside 1 to 4096, a non-finite origin or step, or a noise outside its stated ranges.")]
pub fn noiseGrid(
    /// The grid and its noise.
    desc: NoiseGridDesc,
) -> Result<Float32Array> {
}
```

<sub>Module `procgen` line 162</sub>
#### Example: `content/fields/moisture.ts`

A worked example `og api gen` cooks: `base/fields/moisture` (field, 1 cooked output).

```ts
import { file, procgen } from "@origingame/engine/author";

// A 32 × 32 noise field (a moisture or density mask other content reads),
// sampled 4 m apart from seeded fractal noise.
const grid = procgen.noiseGrid({ seed: 4, width: 32, height: 32, step: 4, noise: { kind: "simplex", octaves: 4, frequency: 0.02 } });
if (!grid.ok) throw new Error(grid.reason);

export default file.field({ dimensions: [32, 32, 1], channels: 1, values: Array.from(grid.value) });
```

