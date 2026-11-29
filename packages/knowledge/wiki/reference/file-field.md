<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-field"></a>
### `file:field`

A `field` content declaration, checked against the input below.

Also known as: noise field, mask, density map, data grid, 3D volume, moisture map, lattice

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

Checked `file["field"](input)` declaration from `@origingame/engine/author`.

```ts
export type Input = ({
/** Interleaved scalar channels per cell; their meaning belongs to the author. */
readonly "channels": (number);
/** Positive sample counts; x varies fastest, then y, then z. */
readonly "dimensions": (ReadonlyArray<(number)> & { readonly length: 3 });
/** First sample position in authored coordinate units. */
readonly "origin"?: (ReadonlyArray<(number)> & { readonly length: 3 });
/** Positive sample spacing in authored coordinate units. */
readonly "spacing"?: (ReadonlyArray<(number)> & { readonly length: 3 });
/** Finite f32 samples; dimensions product times channels, without normalization. */
readonly "values": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
```
