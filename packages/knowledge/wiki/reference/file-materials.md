<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-materials"></a>
### `file:materials`

A `materials` content declaration, checked against the input below.

#### Example: `content/materials/town.ts`

A worked example `og api gen` cooks: `base/materials/town` (materials, read by the cook of `base/districts/village`).

```ts
import { file } from "@origingame/engine/author";

// The surfaces the grammar's and district's labels resolve to.
export default file.materials({ materials: [
  { name: "plaster", labels: ["wall", "jamb"], surface: { color: [0.8, 0.76, 0.68], roughness: 0.9 } },
  { name: "glass", labels: ["glass"], surface: { color: [0.05, 0.07, 0.08], roughness: 0.1 } },
  { name: "tiles", labels: ["roof"], surface: { color: [0.45, 0.18, 0.12], roughness: 0.8 } },
  { name: "stone", labels: ["pavement", "kerb", "ground"], surface: { color: [0.5, 0.5, 0.48], roughness: 0.9 } },
  { name: "asphalt", labels: ["road"], surface: { color: [0.07, 0.07, 0.075], roughness: 0.95 } },
] });
```

Checked `file["materials"](input)` declaration from `@origingame/engine/author`.

```ts
export type Input = ({
/** Order is stable; duplicate names and generation requirements are checked
together by the material-library validator. */
readonly "materials": (ReadonlyArray<(InputDefinitions["LibraryMaterial"])> | (number extends ((InputDefinitions["LibraryMaterial"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
export interface InputDefinitions {
readonly "Generate": ({
/** Authored image used to prepare the explicitly named map destinations. */
readonly "source": (string);
});
readonly "LibraryMaterial": ({
readonly "brief"?: ((string) | (null));
readonly "facade"?: ((boolean) | (null));
/** Brightness trends wider than this many metres levelled in the made
map, finer detail kept: the ramp the periodic step spreads over a
tile when one edge differs from the other all along it (a board's
gap on one, its face on the other) and any falloff the image was
drawn with, so a surface spanning a tile's edge stays one tone. Not
on a facade. Absent, the periodic map is kept as made. */
readonly "flatten"?: ((number) | (null));
/** Explicit image-map preparation input, not a TS executor or runtime handle. */
readonly "generate"?: (((InputDefinitions["Generate"])) | ((null)));
/** Material labels produced by grammar surfaces. */
readonly "labels": (ReadonlyArray<(string)> | (number extends ((string)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "name": (string);
readonly "occlusion"?: (((InputDefinitions["Occlusion"])) | ((null)));
readonly "relief"?: ((number) | (null));
readonly "roughnessRange"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** glTF material fields shared with authored models and fracture surfaces. */
readonly "surface": (InputDefinitions["Material"]);
/** Physical tile dimensions. Both dimensions are strictly positive. */
readonly "tile"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "vary"?: (((InputDefinitions["Variation"])) | ((null)));
readonly "weight"?: ((number) | (null));
});
/** Omitted fields remain absent until the material domain normalizes them. */
readonly "Material": ({
/** Alpha-mask cutoff takes precedence over opacity blending. */
readonly "alphaTest"?: ((number) | (null));
/** Ambient occlusion in red. */
readonly "aoMap"?: ((string) | (null));
readonly "autumnColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "autumnColor2"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "clearcoat"?: ((number) | (null));
readonly "clearcoatRoughness"?: ((number) | (null));
/** Linear base RGB (glTF factor); not a runtime colour handle. */
readonly "color"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "domeNormals"?: ((number) | (null));
readonly "doubleSided"?: ((boolean) | (null));
/** Linear emitted RGB, multiplied by emissiveIntensity. */
readonly "emissive"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "emissiveIntensity"?: ((number) | (null));
readonly "grime"?: ((number) | (null));
readonly "grimeColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "grimeHeight"?: ((number) | (null));
readonly "ior"?: ((number) | (null));
/** Source image inputs; not cooked texture references. Resolution and path
containment are checked at the input boundary. */
readonly "map"?: ((string) | (null));
readonly "metalness"?: ((number) | (null));
/** Roughness in green, metalness in blue. */
readonly "metalnessMap"?: ((string) | (null));
readonly "normalMap"?: ((string) | (null));
readonly "normalScale"?: ((number) | (null));
readonly "opacity"?: ((number) | (null));
readonly "roughness"?: ((number) | (null));
/** Zero evergreen; one deciduous. */
readonly "season"?: ((number) | (null));
readonly "seasonShift"?: ((number) | (null));
readonly "stains"?: ((number) | (null));
readonly "stochastic"?: ((number) | (null));
readonly "thickness"?: ((number) | (null));
/** Diffuse transmission through thin leaves; enables both faces. */
readonly "translucency"?: ((number) | (null));
readonly "transmission"?: ((number) | (null));
});
readonly "Occlusion": ({
readonly "radius": (number);
readonly "strength": (number);
});
readonly "Variation": ({
readonly "value"?: ((number) | (null));
readonly "warmth"?: ((number) | (null));
});
}
```
