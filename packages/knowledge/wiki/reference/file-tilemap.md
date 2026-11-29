<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-tilemap"></a>
### `file:tilemap`

A `tilemap` content declaration, checked against the input below.

Also known as: tile map, level grid, procedural tilemap, generated dungeon, dungeon map, cave map, roguelike level, rooms and corridors, BSP dungeon tiles, wave function collapse tiles, Tiled map, 2D level

#### Example: `content/tiles/dungeon.ts`

A worked example `og api gen` cooks: `base/tiles/dungeon` (tilemap, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// A dungeon generated into a tilemap: og.procgen.bsp splits 48 × 32 cells
// into rooms joined by corridors (a quarter of nearby rooms get a loop),
// and each cell becomes a tile: 1 wall, 2 room floor, 3 corridor floor.
const dungeon = procgen.bsp({ seed: 9, width: 48, height: 32, minRoom: 4, maxRoom: 10, loops: 0.25 });
if (!dungeon.ok) throw new Error(dungeon.reason);

export default file.tilemap({
  width: 48, height: 32, tileWidth: 16, tileHeight: 16, unit: 1,
  tilesets: [ref("base/tiles/dungeon-set")],
  layers: [{ name: "floor", tileset: 0, cells: Array.from(dungeon.value.cells, cell => cell + 1), collision: true }],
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
/** Row-major, top row first: 0 empty; otherwise tile+1 with flip bits. */
readonly "cells": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "colliderLayers"?: ((number) | (null));
readonly "colliderMask"?: ((number) | (null));
readonly "collision"?: ((boolean) | (null));
readonly "lit"?: ((boolean) | (null));
readonly "name": (string);
readonly "offset"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "opacity"?: ((number) | (null));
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
