<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-bsp"></a>

### `og.procgen.bsp`

A BSP dungeon: rooms that never overlap, every floor cell reachable from every other.

```ts
og.procgen.bsp(desc?: BspDesc): Result<BspResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `BspDesc` | yes | The area, the room sizes and the seed. |

**Returns** `Result<BspResult>`: Refused for an area that cannot hold one room of minRoom with its padding.

Binding symbol `og_procgen_bsp` · publish builds: kept

```rust
/// A BSP dungeon: rooms that never overlap, every floor cell reachable from every other.
#[og::returns("Refused for an area that cannot hold one room of minRoom with its padding.")]
pub fn bsp(
    /// The area, the room sizes and the seed.
    desc: BspDesc,
) -> Result<BspResult> {
}
```

<sub>Module `procgen` line 298</sub>
#### Example: `content/tiles/dungeon.ts`

A worked example `og api gen` cooks: `base/tiles/dungeon` (tilemap, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// A dungeon generated into a tilemap: og.procgen.bsp splits 48 × 32 cells
// into rooms joined by corridors (a quarter of nearby rooms get a loop),
// and the palette turns each cell (0 wall, 1 room, 2 corridor) into a
// tile: 1 wall, 2 room floor, 3 corridor floor.
const dungeon = procgen.bsp({ seed: 9, width: 48, height: 32, minRoom: 4, maxRoom: 10, loops: 0.25 });
if (!dungeon.ok) throw new Error(dungeon.reason);

export default file.tilemap({
  width: 48, height: 32, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "floor", tileset: 0, cells: dungeon.value.cells, palette: [1, 2, 3], collision: true }],
});
```

