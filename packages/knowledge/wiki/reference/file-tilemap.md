<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-tilemap"></a>
### `file:tilemap`

A `tilemap` content declaration, checked against the input below.

Also known as: tile map, level grid, procedural tilemap, generated dungeon, dungeon map, cave map, roguelike level, rooms and corridors, BSP dungeon tiles, wave function collapse tiles, Tiled map, 2D level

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

#### Example: `content/tiles/rooms.ts`

A worked example `og api gen` cooks: `base/tiles/rooms` (tilemap, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// A small keyed dungeon from a room graph: the hall (0) opens on a side room
// (1) holding key 1, which opens the vault (2). Rooms are this file's
// prefabs (1 floor, 2 a door where a corridor may start); each edge is a
// corridor that touches no other room, and locked edges get a door cell.
// `solvable` and `order` report whether the keys let a player through.
const hall = { width: 7, height: 5, weight: 1, cells: new Uint8Array([
  1, 1, 1, 2, 1, 1, 1,
  1, 1, 1, 1, 1, 1, 1,
  2, 1, 1, 1, 1, 1, 2,
  1, 1, 1, 1, 1, 1, 1,
  1, 1, 1, 2, 1, 1, 1,
]) };
const closet = { width: 4, height: 4, weight: 1, cells: new Uint8Array(16).fill(1) };
const level = procgen.roomGraph({
  seed: 3, width: 40, height: 30, start: 0, gapMin: 2, gapMax: 5,
  prefabs: [hall, closet],
  nodes: [{ prefabs: [0] }, { prefabs: [1] }, { prefabs: [0] }],
  edges: [{ a: 0, b: 1, lock: 0 }, { a: 0, b: 2, lock: 1 }],
  keys: [{ key: 1, room: 1 }],
});
if (!level.ok) throw new Error(level.reason);
if (!level.value.solvable) throw new Error("the vault's key is behind its own door");

// Cells: 0 wall, 1 room floor, 2 corridor, 3 a locked door (drawn as wall
// here; the game spawns the door at level.value.doors).
export default file.tilemap({
  width: 40, height: 30, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "floor", tileset: 0, cells: level.value.cells, palette: [1, 2, 3, 1], collision: true }],
});
```

Checked `file["tilemap"](input)` declaration from `@origingame/engine/author`.

```ts
export type Input = ({
readonly "height": (number);
readonly "layers": (ReadonlyArray<(InputDefinitions["Layer"])> | (number extends ((InputDefinitions["Layer"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "objects"?: (ReadonlyArray<(InputDefinitions["Object"])> | (number extends ((InputDefinitions["Object"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "orientation"?: (((InputDefinitions["Orientation"])) | ((null)));
readonly "tileHeight": (number);
readonly "tileWidth": (number);
readonly "tilesets": (ReadonlyArray<(InputDefinitions["ContentRef"])> | (number extends ((InputDefinitions["ContentRef"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** World units per tile width; height retains the authored pixel aspect ratio. */
readonly "unit"?: ((number) | (null));
readonly "width": (number);
});
export interface InputDefinitions {
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
readonly "Layer": ({
readonly "cellColliders"?: ((boolean) | (null));
/** Row-major, top row first: 0 empty; otherwise tile+1 with flip bits.
With a palette, each cell is a generator's value (og.procgen's BSP,
cave, room graph or WFC cells) naming its palette entry. */
readonly "cells": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "colliderLayers"?: ((number) | (null));
readonly "colliderMask"?: ((number) | (null));
readonly "collision"?: ((boolean) | (null));
readonly "lit"?: ((boolean) | (null));
readonly "name": (string);
readonly "offset"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "opacity"?: ((number) | (null));
/** The packed cell (as `cells` without a palette) each generator value
becomes: value `v` is `palette[v]`. */
readonly "palette"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "parallax"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "repeatX"?: ((boolean) | (null));
readonly "repeatY"?: ((boolean) | (null));
readonly "terrain"?: ((string) | (null));
/** Index into the map's declared tilesets, checked by the domain. */
readonly "tileset": (number);
readonly "visible"?: ((boolean) | (null));
readonly "z"?: ((number) | (null));
});
readonly "Object": ({
readonly "height"?: ((number) | (null));
readonly "kind": (string);
readonly "name": (string);
readonly "properties"?: (Readonly<Record<string, (string)>>);
readonly "width"?: ((number) | (null));
/** Map-local world units, y up from the map's top-left. */
readonly "x": (number);
readonly "y": (number);
});
readonly "Orientation": ("orthogonal" | "isometric" | "staggered" | "hex" | "hexFlat") & (string);
}
```
