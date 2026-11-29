<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-caves"></a>

### `og.procgen.caves`

A cave map by cellular automaton, with its open regions labelled so the game can keep, join or fill them.

Also known as: cellular automata caves, cave generator, organic cave map, 4-5 rule, roguelike caves

```ts
og.procgen.caves(desc?: CaveDesc): Result<CaveResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `CaveDesc` | yes | Where, how big, the fill, the steps and the rule. |

**Returns** `Result<CaveResult>`: Refused for more than 16,777,216 cells.

Binding symbol `og_procgen_caves` · publish builds: kept

```rust
/// A cave map by cellular automaton, with its open regions labelled so the game can keep, join or fill them.
#[og::aliases("cellular automata caves, cave generator, organic cave map, 4-5 rule, roguelike caves")]
#[og::returns("Refused for more than 16,777,216 cells.")]
pub fn caves(
    /// Where, how big, the fill, the steps and the rule.
    desc: CaveDesc,
) -> Result<CaveResult> {
}
```

<sub>Module `procgen` line 659</sub>
#### Example: `content/tiles/caves.ts`

A worked example `og api gen` cooks: `base/tiles/caves` (tilemap, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// Caves by cellular automaton: 47% of cells start as wall, then five steps
// of the 4-5 rule (an open cell with 5 wall neighbours walls up, a wall with
// 4 stays). Each cell depends on its index alone, so a chunk at another
// x, y continues this map seamlessly. The palette writes 0 open as room
// floor (tile 2) and 1 wall as wall (tile 1).
const caves = procgen.caves({ seed: 4, x: 0, y: 0, width: 64, height: 40, fill: 0.47, steps: 5, birth: 5, survive: 4 });
if (!caves.ok) throw new Error(caves.reason);

export default file.tilemap({
  width: 64, height: 40, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "rock", tileset: 0, cells: caves.value.cells, palette: [2, 1], collision: true }],
});
```

