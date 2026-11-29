<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-wfc"></a>

### `og.procgen.wfc`

A grid of tiles whose edges all fit, by wave function collapse.

Also known as: wave function collapse, WFC, wavefunction collapse, tile constraint solver, socket tiles, procedural tilemap

```ts
og.procgen.wfc(desc?: WfcDesc): Result<WfcResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `WfcDesc` | yes | The grid, the tiles and the seed. |

**Returns** `Result<WfcResult>`: Refused for an empty tile list, a fixed cell outside the grid or naming no tile, or no tiling in `attempts` tries (naming the cell the last try ran out at).

Binding symbol `og_procgen_wfc` · publish builds: kept

```rust
/// A grid of tiles whose edges all fit, by wave function collapse.
#[og::aliases(
    "wave function collapse, WFC, wavefunction collapse, tile constraint solver, socket tiles, procedural tilemap"
)]
#[og::returns(
    "Refused for an empty tile list, a fixed cell outside the grid or naming no tile, or no tiling in `attempts` tries (naming the cell the last try ran out at)."
)]
pub fn wfc(
    /// The grid, the tiles and the seed.
    desc: WfcDesc,
) -> Result<WfcResult> {
}
```

<sub>Module `procgen` line 605</sub>
#### Example: `content/tiles/roads.ts`

A worked example `og api gen` cooks: `base/tiles/roads` (tilemap, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// A road network by wave function collapse: a grass tile and a straight
// road tile that also comes turned, so every road edge meets a road edge.
// Each cell's tile (0 grass, 1 road) and its turn pick one of three tiles.
const tiles = [
  { weight: 4, up: 0, right: 0, down: 0, left: 0, rotations: false },
  { weight: 1, up: 1, right: 0, down: 1, left: 0, rotations: true },
];
const roads = procgen.wfc({ seed: 6, width: 24, height: 16, tiles });
if (!roads.ok) throw new Error(roads.reason);
const { tiles: picked, rotations } = roads.value;

export default file.tilemap({
  width: 24, height: 16, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "ground", tileset: 0, cells: Array.from(picked, (tile, i) => tile === 0 ? 1 : rotations[i] % 2 === 0 ? 2 : 3) }],
});
```

