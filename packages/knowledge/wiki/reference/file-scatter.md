<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-scatter"></a>
### `file:scatter`

Copies of models and prefabs: at given points and placed by rules (density from the ground's fields, variable-radius Poisson, species by priority and footprint, clusters, exclusions, alignment; the kernel of og.procgen.place), optionally on a terrain. They cook to an instance set of 32 bytes a copy (`<id>#instances`), drawn, collided with or spawned per kind. Array counts, field names, terrain surface and holes are checked when the scatter is expanded.

Also known as: place trees, scatter objects, foliage placement, forest, rocks on terrain, instances on the ground, procedural placement, populate a world, Poisson scatter, rule-based placement, species, density by slope, exclusion zones, Unreal PCG, Houdini scatter

#### Example: `content/scatter/pines.ts`

A worked example `og api gen` cooks: `base/scatter/pines` (scatter, 3 cooked outputs).

```ts
import { file, ref } from "@origingame/engine/author";

// Pines on the island's gentle ground, 8 to 14 m apart, gathered into
// stands and kept off the shore, each with a trunk collider; rocks after
// them on the steeper slopes, clear of the trunks; and seedlings on the
// grass layer, placed near the camera on the GPU from a cooked density map.
export default file.scatter({
  kinds: [
    {
      target: { kind: "model", asset: ref("base/models/pine") },
      role: "collide",
      collider: { shape: "cylinder", radius: 0.4, height: 6, offset: [0, 3, 0] },
      distance: 600,
    },
    { target: { kind: "model", asset: ref("base/models/pine") }, distance: 150 },
  ],
  project: ref("base/terrain/island"),
  layers: [
    {
      kind: 0,
      seed: 5,
      radius: 8,
      maxRadius: 14,
      priority: 1,
      footprint: 3,
      density: [
        { field: "slope", min: 0, max: 25, fade: 8 },
        { field: "height", min: 6, max: 400, fade: 4 },
      ],
      clusterScale: 60,
      clusterThreshold: 0.4,
      align: 0.2,
      scale: [0.8, 1.3],
    },
    {
      kind: 1,
      seed: 6,
      radius: 5,
      density: [{ field: "slope", min: 20, max: 60, fade: 5 }],
      align: 1,
      scale: [0.3, 0.6],
    },
    {
      kind: 1,
      seed: 7,
      radius: 2,
      footprint: 1,
      density: [{ field: "layer0", min: 0.6, max: 1, fade: 0.2 }],
      scale: [0.08, 0.15],
      gpu: true,
    },
  ],
});
```

Checked `file["scatter"](input)` declaration from `@origingame/engine/author`.

```ts
/** Copies of models and prefabs: at given points and placed by rules
(density from the ground's fields, variable-radius Poisson, species
by priority and footprint, clusters, exclusions, alignment; the
kernel of og.procgen.place), optionally on a terrain. They cook to an
instance set of 32 bytes a copy (`<id>#instances`), drawn, collided
with or spawned per kind. Array counts, field names, terrain
surface and holes are checked when the scatter is expanded. */
export type Input = ({
/** Rotate points up to the projected normal before their
quaternion. */
readonly "align"?: ((boolean) | (null));
/** Without `project`, the ground layers place over: x and z from
-area / 2 to area / 2 at y 0. */
readonly "area"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** What the copies are, by index (a point's or layer's `kind`). */
readonly "kinds": (ReadonlyArray<(InputDefinitions["ScatterKind"])> | (number extends ((InputDefinitions["ScatterKind"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Copies placed by rules over the terrain (`project`) or `area`. */
readonly "layers"?: ((ReadonlyArray<(InputDefinitions["ScatterLayer"])> | (number extends ((InputDefinitions["ScatterLayer"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Copies at given places. */
readonly "points"?: ((ReadonlyArray<(InputDefinitions["ScatterPoints"])> | (number extends ((InputDefinitions["ScatterPoints"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "project"?: (((InputDefinitions["ContentRef"])) | ((null)));
/** Without `project`, metres between the flat ground's samples
(default 1). */
readonly "spacing"?: ((number) | (null));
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
/** A band of a ground field: height (m), slope (degrees) or a terrain
layer's control weight (layer0 to layer15, 0 to 1). 1 from `min` to
`max`, falling to 0 over `fade` past either end. */
readonly "ScatterBand": ({
readonly "fade"?: ((number) | (null));
readonly "field": (InputDefinitions["ScatterField"]);
readonly "max": (number);
readonly "min": (number);
});
/** A primitive at each copy, scaled with it (og.Collider's fields). */
readonly "ScatterCollider": ({
readonly "height"?: ((number) | (null));
readonly "offset"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "radius"?: ((number) | (null));
readonly "shape": (InputDefinitions["ScatterShape"]);
readonly "size"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
});
/** Where a layer places nothing: within `radius` of `centre`, inside
`polygon`, within `width` / 2 of `path` (xz metres), or where `mask`
is at least `threshold`. */
readonly "ScatterExclusion": ({
readonly "centre"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "mask"?: (((InputDefinitions["ScatterField"])) | ((null)));
readonly "path"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "polygon"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "radius"?: ((number) | (null));
readonly "threshold"?: ((number) | (null));
readonly "width"?: ((number) | (null));
});
readonly "ScatterField": ("height" | "slope" | "layer0" | "layer1" | "layer2" | "layer3" | "layer4" | "layer5" | "layer6" | "layer7" | "layer8" | "layer9" | "layer10" | "layer11" | "layer12" | "layer13" | "layer14" | "layer15") & (string);
/** One kind of copy: what it is and what it is at run time. */
readonly "ScatterKind": ({
/** Whether drawn copies cast shadows (default true). */
readonly "castShadows"?: ((boolean) | (null));
/** The shape a collide kind's copies stand, in the model's space. */
readonly "collider"?: (((InputDefinitions["ScatterCollider"])) | ((null)));
/** How far from the camera drawn copies show (default 200). */
readonly "distance"?: ((number) | (null));
/** draw (the default; a model): drawn only, by og.TerrainScatter.
collide (a model): drawn, and `collider` stands at each copy.
entity: each copy a scene entity of the target. */
readonly "role"?: (((InputDefinitions["ScatterRole"])) | ((null)));
readonly "target": (InputDefinitions["ScatterTarget"]);
});
/** One species placed by rules (og.procgen.place's PlaceLayer). */
readonly "ScatterLayer": ({
readonly "align"?: ((number) | (null));
readonly "clusterScale"?: ((number) | (null));
readonly "clusterThreshold"?: ((number) | (null));
/** Kept with the probability of the product of these bands. */
readonly "density"?: ((ReadonlyArray<(InputDefinitions["ScatterBand"])> | (number extends ((InputDefinitions["ScatterBand"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "exclude"?: ((ReadonlyArray<(InputDefinitions["ScatterExclusion"])> | (number extends ((InputDefinitions["ScatterExclusion"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "footprint"?: ((number) | (null));
/** Place near the camera on the GPU instead of cooking instances
(grass, flowers, pebbles): a draw kind over `project`. The cook
writes a density map (`<id>#density-<n>`, the layer's n) that
gives this layer's copies per square metre, calibrated to the
CPU placement, clear of the instance layers' footprints. The
copies stand on og.TerrainScatter's jittered grid, so they keep
no radius apart and are not these Poisson points. */
readonly "gpu"?: ((boolean) | (null));
readonly "kind": (number);
readonly "maxRadius"?: ((number) | (null));
readonly "priority"?: ((number) | (null));
readonly "radius": (number);
/** The field (0 to 1) that moves the least distance from radius to
maxRadius. */
readonly "radiusField"?: (((InputDefinitions["ScatterField"])) | ((null)));
readonly "rounds"?: ((number) | (null));
readonly "scale"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "seed"?: ((number) | (null));
readonly "tags"?: ((number) | (null));
});
/** Copies of one kind at given places. */
readonly "ScatterPoints": ({
readonly "kind": (number);
readonly "positions": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** One xyzw quaternion per position; normalized by domain expansion. */
readonly "quaternions"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "scales"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
});
readonly "ScatterRole": ("draw" | "collide" | "entity") & (string);
readonly "ScatterShape": ("box" | "sphere" | "capsule" | "cylinder" | "cone") & (string);
readonly "ScatterTarget": ((({
readonly "asset": (InputDefinitions["ContentRef"]);
readonly "kind": ("model") & (string);
})) | (({
readonly "asset": (InputDefinitions["ContentRef"]);
readonly "kind": ("prefab") & (string);
})));
}
```
