<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-wfcOverlap"></a>

### `og.procgen.wfcOverlap`

A grid that looks locally like a sample, by the overlapping wave function collapse model.

Also known as: overlapping WFC, overlapping model, texture synthesis, wave function collapse from sample, example-based tilemap

```ts
og.procgen.wfcOverlap(desc?: WfcOverlapDesc): Result<WfcOverlapResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `WfcOverlapDesc` | yes | The sample, the pattern size, the output and the seed. |

**Returns** `Result<WfcOverlapResult>`: Refused for an n outside 2 to 5, a sample smaller than n (unless periodic) or not sampleWidth × sampleHeight, more than 1,024 patterns, an output smaller than n, over 1,048,576 cells at once or 16,777,216 in chunks, a fixed cell outside it, or no output in `attempts` tries.

Binding symbol `og_procgen_wfc_overlap` · publish builds: kept

```rust
/// A grid that looks locally like a sample, by the overlapping wave function collapse model.
#[og::aliases(
    "overlapping WFC, overlapping model, texture synthesis, wave function collapse from sample, example-based tilemap"
)]
#[og::returns(
    "Refused for an n outside 2 to 5, a sample smaller than n (unless periodic) or not sampleWidth × sampleHeight, more than 1,024 patterns, an output smaller than n, over 1,048,576 cells at once or 16,777,216 in chunks, a fixed cell outside it, or no output in `attempts` tries."
)]
pub fn wfcOverlap(
    /// The sample, the pattern size, the output and the seed.
    desc: WfcOverlapDesc,
) -> Result<WfcOverlapResult> {
}
```

<sub>Module `procgen` line 877</sub>
#### Example: `content/tiles/overlap.ts`

A worked example `og api gen` cooks: `base/tiles/overlap` (tilemap, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// The overlapping wave function collapse model: a 64 × 48 map whose every
// 3 × 3 window appears in this 8 × 8 sample (or its mirror), so it looks
// locally like it: walled rooms with corridors. Solved in 16-cell chunks,
// each fitting the ones before it. Values are the tileset's tiles + 1.
const sample = new Uint32Array([
  1, 1, 1, 1, 1, 1, 1, 1,
  1, 2, 2, 2, 1, 1, 1, 1,
  1, 2, 2, 2, 3, 3, 3, 1,
  1, 2, 2, 2, 1, 1, 3, 1,
  1, 1, 1, 1, 1, 1, 3, 1,
  1, 1, 2, 2, 2, 2, 2, 1,
  1, 1, 2, 2, 2, 2, 2, 1,
  1, 1, 1, 1, 1, 1, 1, 1,
]);
const map = procgen.wfcOverlap({ seed: 7, sample, sampleWidth: 8, sampleHeight: 8, n: 3, symmetry: 2, periodicSample: true, width: 64, height: 48, chunk: 16 });
if (!map.ok) throw new Error(map.reason);

export default file.tilemap({
  width: 64, height: 48, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "ground", tileset: 0, cells: map.value.values, collision: true }],
});
```

