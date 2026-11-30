<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-district"></a>
### `file:district`

A `district` content declaration, checked against the input below.

Also known as: procedural city, town generation, village, street grid, city blocks, lots, buildings, settlement, urban layout, CityEngine

#### Example: `content/districts/village.ts`

A worked example `og api gen` cooks: `base/districts/village` (scene, 5 cooked outputs).

```ts
import { file, ref } from "@origingame/engine/author";

// A generated village block: a street grid over a 60 × 40 m area, lots
// along the streets and a house grown on most lots by the house grammar.
export default file.district({
  seed: 2,
  region: { kind: "area", points: [[0, 0], [60, 0], [60, 40], [0, 40]] },
  streets: { grid: { size: [30, 40], width: 8, sidewalk: 2 }, kerb: 0.15 },
  lots: { width: [8, 12], depth: [10, 14] },
  buildings: { density: 0.8, height: [6, 9], rules: [{ grammar: ref("base/grammars/house") }] },
  materials: ref("base/materials/town"),
});
```

Checked `file["district"](input)` declaration from `@origingame/engine/author`.

```ts
export type Input = ({
readonly "buildings"?: (((InputDefinitions["Buildings"])) | ((null)));
readonly "cells"?: (((InputDefinitions["Cells"])) | ((null)));
readonly "hlod"?: (((InputDefinitions["HlodInput"])) | ((null)));
readonly "lots": (InputDefinitions["Lots"]);
readonly "materials": (InputDefinitions["ContentRef"]);
/** Omitted: merge generated static geometry. */
readonly "merge"?: ((boolean) | (null));
readonly "props"?: (ReadonlyArray<(InputDefinitions["Prop"])> | (number extends ((InputDefinitions["Prop"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "region": (InputDefinitions["Region"]);
readonly "seed"?: ((number) | (null));
readonly "streets"?: (((InputDefinitions["Streets"])) | ((null)));
readonly "terrain"?: (((InputDefinitions["Terrain"])) | ((null)));
});
export interface InputDefinitions {
readonly "Buildings": ({
readonly "density"?: ((number) | (null));
readonly "height"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "heightNoise"?: (((InputDefinitions["HeightNoise"])) | ((null)));
readonly "rules"?: (ReadonlyArray<(InputDefinitions["RuleUse"])> | (number extends ((InputDefinitions["RuleUse"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "Cells": ({
readonly "load"?: ((number) | (null));
readonly "size": (number);
});
readonly "Collider": (((({
readonly "kind": ("box") & (string);
readonly "size": (ReadonlyArray<(number)> & { readonly length: 3 });
})) & { readonly "height"?: never; readonly "radius"?: never; }) | ((({
readonly "height": (number);
readonly "kind": ("capsule") & (string);
readonly "radius": (number);
})) & { readonly "size"?: never; }));
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
readonly "Grid": ({
readonly "jitter"?: ((number) | (null));
readonly "sidewalk"?: ((number) | (null));
readonly "size": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "turn"?: ((number) | (null));
readonly "width"?: ((number) | (null));
});
readonly "HeightNoise": ({
readonly "frequency": (number);
readonly "share": (number);
});
readonly "HlodInput": ({
/** Maximum proxy displacement in metres. Omitted/zero: size / 256;
a supplied positive value must be at most size / 4 (domain check). */
readonly "error"?: ((number) | (null));
/** Leaf cell side in metres; omitted: 64. */
readonly "size"?: ((number) | (null));
/** Longest proxy texture side in pixels; omitted: 1024. */
readonly "texels"?: ((number) | (null));
});
readonly "Lots": ({
readonly "depth": (ReadonlyArray<(number)> & { readonly length: 2 });
/** Least/greatest dimensions in metres; ordering checked by layout domain. */
readonly "width": (ReadonlyArray<(number)> & { readonly length: 2 });
});
readonly "Prop": ({
readonly "collider"?: (((InputDefinitions["Collider"])) | ((null)));
readonly "corners"?: ((boolean) | (null));
readonly "every"?: ((number) | (null));
readonly "jitter"?: ((number) | (null));
readonly "kerb"?: ((number) | (null));
readonly "model": (InputDefinitions["ContentRef"]);
readonly "name": (string);
readonly "street"?: ((string) | (null));
});
readonly "Region": (((({
readonly "kind": ("area") & (string);
readonly "points": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "depth"?: never; readonly "street"?: never; }) | ((({
readonly "depth"?: ((number) | (null));
readonly "kind": ("along") & (string);
readonly "street": (InputDefinitions["Street"]);
})) & { readonly "points"?: never; }));
readonly "RuleUse": ({
readonly "grammar": (InputDefinitions["ContentRef"]);
readonly "street"?: ((string) | (null));
readonly "weight"?: ((number) | (null));
});
readonly "Street": ({
readonly "name"?: ((string) | (null));
readonly "points": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "sidewalk"?: ((number) | (null));
readonly "width"?: ((number) | (null));
});
readonly "Streets": ({
/** Grid street settings are explicit, never inferred from authored streets. */
readonly "grid"?: (((InputDefinitions["Grid"])) | ((null)));
readonly "kerb"?: ((number) | (null));
readonly "streets"?: (ReadonlyArray<(InputDefinitions["Street"])> | (number extends ((InputDefinitions["Street"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** The terrain the district is laid on, in the terrain's own metres about
its centre. Its streets are corridors of the terrain, as a roads
stage's roads are: each street's line follows the ground, smoothed
over `smooth` metres, and `section` is conformed along it, as wide as
its roadway and pavements; `parts` paint its bands. Its lots are
levelled as plots are, each to its ground's mean, blending back over
`bank`. Its streets, pavements, lots and props lie on the ground that
leaves. */
readonly "Terrain": ({
/** Metres a levelled lot blends back to the ground over (default 6). */
readonly "bank"?: ((number) | (null));
/** The bands the streets paint into the terrain's paint overlay,
outward from their lines, as a roads stage's parts; none paints
nothing. At most 8, the last within the widest street's shoulder. */
readonly "parts"?: (ReadonlyArray<(InputDefinitions["og.RoadPart"])> | (number extends ((InputDefinitions["og.RoadPart"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The streets' cross-section: og.procgen's SplineSection, its width
each street's roadway and pavements (`width` unused), its depth
the ground under the roadway's surface. */
readonly "section"?: (((InputDefinitions["og.SplineSection"])) | ((null)));
/** Metres a street's height is smoothed over along it (default 40). */
readonly "smooth"?: ((number) | (null));
readonly "terrain": (InputDefinitions["ContentRef"]);
});
/** A band of a road a roads stage paints: from the previous part's `to` (the road's line, for the first) out to its own, either side. */
readonly "og.RoadPart": ({
/** The terrain layer it paints, 0 to 15. */
readonly "layer"?: (number);
/** Metres from the road's line the band reaches. */
readonly "to"?: (number);
});
/** A cross-section stamped into the ground along a spline: a bed, a level shoulder, then banks that cut down into ground above the line and fill up from ground below it. */
readonly "og.SplineSection": ({
/** The bed is a bowl: depth at its centre, 0 at its edges (a river); otherwise flat (a road). */
readonly "bowl"?: (boolean);
/** The cut bank's rise per metre where the ground stands above the line (1 is 45°, 0.5 is 2:1). */
readonly "cutSlope"?: (number);
/** Metres the bed lies below the line (a river's bed, a road's box). */
readonly "depth"?: (number);
/** The fill bank's fall per metre where the ground lies below the line. */
readonly "fillSlope"?: (number);
/** It may lower the ground (cuts, a bed below the ground). */
readonly "lower"?: (boolean);
/** It may raise the ground (fills, embankments). */
readonly "raise"?: (boolean);
/** The widest a bank reaches past the shoulder; past it the ground is left, a bank that has not met the ground fading out over `round`. */
readonly "reach"?: (number);
/** Metres the bank's top and toe are rounded over. */
readonly "round"?: (number);
/** Metres either side of the bed kept level with the line; the level ground reaches one sample diagonal further, so the ground drawn between samples never rises into it. */
readonly "shoulder"?: (number);
/** The bed's full width. */
readonly "width"?: (number);
});
}
```
