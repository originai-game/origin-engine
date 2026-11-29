<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-terrain"></a>
### `file:terrain`

A terrain's source, processing and material declarations. Sample counts, ascending bands, channels, layer indices and projected edits remain domain validation; this does not run or replace the existing terrain cooker.

Also known as: generate terrain, river generation, drainage, procedural terrain, heightmap, mountains, valleys, hills, island, fluvial erosion, stream power, hydraulic erosion, thermal erosion, rivers, lakes, sea, shore, biomes, landscape, world generation, Unity Terrain, Gaea, World Machine

#### Example: `content/terrain/island.ts`

A worked example `og api gen` cooks: `base/terrain/island` (terrain, 1 cooked output).

```ts
import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, rivers carved where drainage gathers,
// and two layers placed by slope (grass on the flats, rock on the cliffs).
export default file.terrain({
  generate: {
    size: { x: 256, y: 256 }, columns: 129, rows: 129, seed: 11, sea: 0,
    noise: {
      minHeight: -12, maxHeight: 40, octaves: 5, frequency: 2, gain: 0.5, warp: 0.1,
      mask: { kind: "island", falloff: 0.6 },
    },
    stages: [
      { kind: "erosion", steps: 60 },
      { kind: "thermal", talus: 35, iterations: 8 },
      { kind: "shore", width: 6 },
      { kind: "flow" },
      { kind: "rivers", threshold: 400, depth: 1.5, width: 3 },
      { kind: "clamp", minHeight: -12, maxHeight: 40 },
      { kind: "biomes", rules: [{ layer: 0, slopeMax: 28 }, { layer: 1, slopeMin: 28 }] },
    ],
  },
  layers: [
    { color: [0.32, 0.45, 0.2], roughness: 0.95 },
    { color: [0.45, 0.43, 0.4], roughness: 0.9, triplanar: true },
  ],
});
```

Checked `file["terrain"](input)` declaration from `@origingame/engine/author`.

```ts
/** A terrain's source, processing and material declarations. Sample counts,
ascending bands, channels, layer indices and projected edits remain domain
validation; this does not run or replace the existing terrain cooker. */
export type Input = ({
readonly "albedoArray"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "castShadows"?: ((boolean) | (null));
readonly "collision"?: ((boolean) | (null));
/** RGBA control images, one per four layers. Exclusive with biome rules. */
readonly "control"?: ((ReadonlyArray<(string)> | (number extends ((string)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Brushes and stamps in their written order, after generation/processing. */
readonly "edits"?: ((ReadonlyArray<(InputDefinitions["TerrainEdit"])> | (number extends ((InputDefinitions["TerrainEdit"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** The heightfield og.procgen.heightmap makes: samples, size, seed, sea,
an optional noise source and the stages, in order. Absent, `source`'s
samples are the terrain as they are. */
readonly "generate"?: (((InputDefinitions["og.TerrainDesc"])) | ((null)));
readonly "heightBlend"?: ((number) | (null));
/** Raw hole image relative to the owning module: black/transparent cuts cells. */
readonly "holes"?: ((string) | (null));
readonly "layers"?: ((ReadonlyArray<(InputDefinitions["TerrainLayerInput"])> | (number extends ((InputDefinitions["TerrainLayerInput"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "lod"?: (((InputDefinitions["TerrainLod"])) | ((null)));
readonly "normalArray"?: (((InputDefinitions["ContentRef"])) | ((null)));
/** The preserve stage's weights: a field of `generate`'s columns × rows, one channel, in 0..1. */
readonly "preserve"?: (((InputDefinitions["ContentRef"])) | ((null)));
/** Positive world extents along X and Z, in metres, for a terrain that
is not generated (a metre per sample when absent); `generate.size` otherwise. */
readonly "size"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** An image or an evaluated TS heightfield: `generate`'s source when it
has no noise (its columns and rows then equal `generate`'s). */
readonly "source"?: (((InputDefinitions["TerrainSource"])) | ((null)));
readonly "tile"?: ((number) | (null));
});
export interface InputDefinitions {
readonly "Arc": ({
readonly "center": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "clockwise"?: (boolean);
readonly "end": (number);
readonly "radius": (number);
readonly "start": (number);
});
readonly "BoxGeometry": ({
/** Z extent, metres; unset 1. */
readonly "depth"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Y extent, metres; unset 1. */
readonly "height"?: ((number) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** X extent, metres; unset 1. */
readonly "width"?: ((number) | (null));
});
readonly "BrushMode": ("raise" | "lower" | "flatten" | "smooth" | "paint" | "hole" | "fill") & (string);
readonly "BufferGeometry": ({
/** One linear RGB or RGBA colour per vertex. */
readonly "colors"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Counter-clockwise triangle indices; absent uses consecutive vertices. */
readonly "indices"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** One xyz normal per vertex; absent computes normals. */
readonly "normals"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Finite x/y/z vertex positions in metres. Triangle count, attribute
counts and index bounds are checked together by the domain validator. */
readonly "positions": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** One xyzw tangent frame per vertex; w is handedness. */
readonly "tangents"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** One uv pair per vertex; v down the image. */
readonly "uvs"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
});
readonly "CapsuleGeometry": ({
readonly "capSegments"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Straight middle length, not total capsule length. */
readonly "height"?: ((number) | (null));
readonly "heightSegments"?: ((number) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radialSegments"?: ((number) | (null));
readonly "radius"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "CircleGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radius"?: ((number) | (null));
readonly "segments"?: ((number) | (null));
readonly "thetaLength"?: ((number) | (null));
readonly "thetaStart"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "ConeGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "height"?: ((number) | (null));
readonly "heightSegments"?: ((number) | (null));
readonly "openEnded"?: ((boolean) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radialSegments"?: ((number) | (null));
readonly "radius"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
readonly "CsgGeometry": ({
readonly "a": (InputDefinitions["PlacedGeometry"]);
readonly "b": (InputDefinitions["PlacedGeometry"]);
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "op"?: (((InputDefinitions["CsgOp"])) | ((null)));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "CsgOp": ("union" | "subtract" | "intersect") & (string);
readonly "Curve": ({
readonly "closed"?: ((boolean) | (null));
readonly "kind"?: (((InputDefinitions["CurveKind"])) | ((null)));
readonly "points": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 3 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 3 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Catmull-Rom tangent scale; unset 0.5. */
readonly "tension"?: ((number) | (null));
});
readonly "CurveKind": ("catmullRom" | "bezier" | "linear") & (string);
readonly "CylinderGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "height"?: ((number) | (null));
readonly "heightSegments"?: ((number) | (null));
readonly "openEnded"?: ((boolean) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radialSegments"?: ((number) | (null));
readonly "radiusBottom"?: ((number) | (null));
readonly "radiusTop"?: ((number) | (null));
readonly "thetaLength"?: ((number) | (null));
readonly "thetaStart"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "Ellipse": ({
readonly "center": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "clockwise"?: (boolean);
readonly "end": (number);
readonly "radii": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "rotation"?: (number);
readonly "start": (number);
});
readonly "ExtrudeGeometry": ({
readonly "bevelEnabled"?: ((boolean) | (null));
readonly "bevelOffset"?: ((number) | (null));
readonly "bevelSegments"?: ((number) | (null));
/** Unset is bevelThickness - 0.1, not a second fixed default. */
readonly "bevelSize"?: ((number) | (null));
readonly "bevelThickness"?: ((number) | (null));
readonly "curveSegments"?: ((number) | (null));
readonly "depth"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "extrudePath"?: (((InputDefinitions["Curve"])) | ((null)));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Unset uses the generator's default square. */
readonly "shapes"?: ((ReadonlyArray<(InputDefinitions["Shape"])> | (number extends ((InputDefinitions["Shape"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "steps"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
/** Exactly one geometry, named as the corresponding render mechanism. */
readonly "Geometry": ((({
readonly "desc": (InputDefinitions["ModelGeometry"]);
readonly "kind": ("modelGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["BufferGeometry"]);
readonly "kind": ("bufferGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["BoxGeometry"]);
readonly "kind": ("boxGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["PlaneGeometry"]);
readonly "kind": ("planeGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["SphereGeometry"]);
readonly "kind": ("sphereGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["CylinderGeometry"]);
readonly "kind": ("cylinderGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["ConeGeometry"]);
readonly "kind": ("coneGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["CapsuleGeometry"]);
readonly "kind": ("capsuleGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["TorusGeometry"]);
readonly "kind": ("torusGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["RingGeometry"]);
readonly "kind": ("ringGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["CircleGeometry"]);
readonly "kind": ("circleGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["TubeGeometry"]);
readonly "kind": ("tubeGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["ShapeGeometry"]);
readonly "kind": ("shapeGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["ExtrudeGeometry"]);
readonly "kind": ("extrudeGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["LatheGeometry"]);
readonly "kind": ("latheGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["PolyhedronGeometry"]);
readonly "kind": ("polyhedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["SolidGeometry"]);
readonly "kind": ("icosahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["SolidGeometry"]);
readonly "kind": ("dodecahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["SolidGeometry"]);
readonly "kind": ("octahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["SolidGeometry"]);
readonly "kind": ("tetrahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["SweepGeometry"]);
readonly "kind": ("sweepGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["CsgGeometry"]);
readonly "kind": ("csgGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["MergeGeometries"]);
readonly "kind": ("mergeGeometries") & (string);
})));
/** A heightfield uses metres, not a normalised 0..1 image. Range mapping is
exclusively the terrain file's explicit `height` setting. */
readonly "Heightfield": ({
/** Sample columns; 2..4097. Together with rows, fixes the height count. */
readonly "columns": (number);
/** Finite row-major heights in metres; never normalised or clipped. */
readonly "heights": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Sample rows; 2..4097, ordered from -z to +z. */
readonly "rows": (number);
});
readonly "LatheGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "phiLength"?: ((number) | (null));
readonly "phiStart"?: ((number) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Radial x and height y, metres; unset uses the generator's profile. */
readonly "points"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "segments"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "MergeGeometries": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "parts": (ReadonlyArray<(InputDefinitions["PlacedGeometry"])> | (number extends ((InputDefinitions["PlacedGeometry"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "Mirror": ("none" | "x" | "y" | "z") & (string);
readonly "ModelGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Select a mesh node, or merge the visible default scene at rest. */
readonly "node"?: ((string) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** A model cooked before this geometry; dependency cycles are domain errors. */
readonly "source": (InputDefinitions["ContentRef"]);
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
/** Ordered Path2 operations. */
readonly "Path2Command": ((({
readonly "args": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "op": ("moveTo") & (string);
})) | (({
readonly "args": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "op": ("lineTo") & (string);
})) | (({
readonly "args": (ReadonlyArray<(number)> & { readonly length: 4 });
readonly "op": ("quadraticCurveTo") & (string);
})) | (({
readonly "args": (ReadonlyArray<(number)> & { readonly length: 6 });
readonly "op": ("bezierCurveTo") & (string);
})) | (({
readonly "args": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "op": ("splineThru") & (string);
})) | (({
readonly "args": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "op": ("points") & (string);
})) | (({
readonly "args": (InputDefinitions["Arc"]);
readonly "op": ("arc") & (string);
})) | (({
readonly "args": (InputDefinitions["Arc"]);
readonly "op": ("absarc") & (string);
})) | (({
readonly "args": (InputDefinitions["Ellipse"]);
readonly "op": ("ellipse") & (string);
})) | (({
readonly "args": (InputDefinitions["Ellipse"]);
readonly "op": ("absellipse") & (string);
})) | ((({
readonly "op": ("closePath") & (string);
})) & { readonly "args"?: never; }));
/** One CSG operand or merged part. The transform is the actual reflected
engine component, not a copied table of position/quaternion/scale fields. */
readonly "PlacedGeometry": ({
readonly "geometry": (InputDefinitions["Geometry"]);
readonly "mirror"?: (((InputDefinitions["Mirror"])) | ((null)));
readonly "transform"?: (((InputDefinitions["Reflected_og_cook::cook::source_schemas::world::geometry::Transform"])) | ((null)));
});
readonly "PlaneGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Y extent, metres; unset 1. */
readonly "height"?: ((number) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** X extent, metres; unset 1. The plane faces +Z. */
readonly "width"?: ((number) | (null));
});
readonly "PolyhedronGeometry": ({
readonly "detail"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** At least one triangle, indexing the corner triples. */
readonly "indices": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radius"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
/** Flat xyz corner coordinates, metres. */
readonly "vertices": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "Reflected_og_cook::cook::source_schemas::procedural::terrain::Transform": ({
/** The position, as three.js Object3D.position. */
readonly "position"?: (ReadonlyArray<(number)> & { readonly length: 3 });
/** The rotation, as three.js Object3D.quaternion. */
readonly "quaternion"?: (ReadonlyArray<(number)> & { readonly length: 4 });
/** The scale, as three.js Object3D.scale. */
readonly "scale"?: (ReadonlyArray<(number)> & { readonly length: 3 });
});
readonly "Reflected_og_cook::cook::source_schemas::world::geometry::Transform": ({
/** The position, as three.js Object3D.position. */
readonly "position"?: (ReadonlyArray<(number)> & { readonly length: 3 });
/** The rotation, as three.js Object3D.quaternion. */
readonly "quaternion"?: (ReadonlyArray<(number)> & { readonly length: 4 });
/** The scale, as three.js Object3D.scale. */
readonly "scale"?: (ReadonlyArray<(number)> & { readonly length: 3 });
});
readonly "RingGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "innerRadius"?: ((number) | (null));
readonly "outerRadius"?: ((number) | (null));
readonly "phiSegments"?: ((number) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "thetaLength"?: ((number) | (null));
readonly "thetaSegments"?: ((number) | (null));
readonly "thetaStart"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "Shape": ({
readonly "commands": (ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Hole contours cannot contain more holes. */
readonly "holes"?: (ReadonlyArray<(ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))> | (number extends ((ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "ShapeGeometry": ({
readonly "curveSegments"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Unset uses the generator's default triangle. */
readonly "shapes"?: ((ReadonlyArray<(InputDefinitions["Shape"])> | (number extends ((InputDefinitions["Shape"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "SolidGeometry": ({
readonly "detail"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radius"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "SphereGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "heightSegments"?: ((number) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radius"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "widthSegments"?: ((number) | (null));
});
readonly "StampMode": ("carve" | "hole") & (string);
readonly "SweepGeometry": ({
readonly "caps"?: ((boolean) | (null));
readonly "curveSegments"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
readonly "path": (InputDefinitions["Curve"]);
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
/** Ordered interpolation keys along the path (t, scale). */
readonly "scale"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Cross-section without holes. Curve flattening uses curveSegments. */
readonly "section": (ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "steps"?: ((number) | (null));
/** Ordered interpolation keys (t, radians). */
readonly "twist"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "TerrainEdit": (((({
readonly "center": (ReadonlyArray<(number)> & { readonly length: 3 });
readonly "falloff"?: ((number) | (null));
readonly "kind": ("brush") & (string);
readonly "layer"?: ((number) | (null));
readonly "mode": (InputDefinitions["BrushMode"]);
readonly "radius": (number);
/** Raise/lower use metres; other brush modes clamp strength to one. */
readonly "strength"?: ((number) | (null));
})) & { readonly "depth"?: never; readonly "geometry"?: never; readonly "transform"?: never; }) | ((({
readonly "depth"?: ((number) | (null));
readonly "geometry": (InputDefinitions["Geometry"]);
readonly "kind": ("stamp") & (string);
readonly "mode"?: (((InputDefinitions["StampMode"])) | ((null)));
/** Existing Transform reflection supplies placement, never a copied field table. */
readonly "transform"?: (((InputDefinitions["Reflected_og_cook::cook::source_schemas::procedural::terrain::Transform"])) | ((null)));
})) & { readonly "center"?: never; readonly "falloff"?: never; readonly "layer"?: never; readonly "radius"?: never; readonly "strength"?: never; }));
readonly "TerrainLayerInput": ({
readonly "albedo"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "albedoLayer"?: ((number) | (null));
readonly "altitude"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "altitudeFade"?: ((number) | (null));
readonly "antiTiling"?: ((number) | (null));
readonly "cellVariation"?: ((number) | (null));
readonly "color"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "displacement"?: ((number) | (null));
readonly "heightContrast"?: ((number) | (null));
readonly "macroVariation"?: ((number) | (null));
readonly "normal"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "normalLayer"?: ((number) | (null));
readonly "normalStrength"?: ((number) | (null));
readonly "projectSlope"?: ((number) | (null));
readonly "roughness"?: ((number) | (null));
readonly "slope"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "slopeFade"?: ((number) | (null));
readonly "tile"?: ((number) | (null));
readonly "triplanar"?: ((boolean) | (null));
});
readonly "TerrainLod": ({
readonly "ring"?: ((number) | (null));
/** Zero uses the source sample spacing. */
readonly "spacing"?: ((number) | (null));
});
readonly "TerrainSource": (((({
/** Metres corresponding to image intensities zero and one. */
readonly "height"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "kind": ("image") & (string);
/** PNG/EXR source relative to the owning module; first channel is height. */
readonly "source": (string);
})) & { readonly "field"?: never; readonly "holes"?: never; }) | ((({
/** The shared heightfield's domain validator checks rows × columns and finiteness. */
readonly "field": (InputDefinitions["Heightfield"]);
/** One byte per cell, `(columns - 1) × (rows - 1)` row-major; non-zero cuts the
cell out (og.procgen.terrainVolume's holes). Exclusive with the `holes` image. */
readonly "holes"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "kind": ("heightfield") & (string);
})) & { readonly "height"?: never; readonly "source"?: never; }));
readonly "TorusGeometry": ({
readonly "arc"?: ((number) | (null));
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radialSegments"?: ((number) | (null));
readonly "radius"?: ((number) | (null));
readonly "tube"?: ((number) | (null));
readonly "tubularSegments"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "TubeGeometry": ({
/** Runtime descriptor flag; a cooked model is static source data. */
readonly "dynamic"?: ((boolean) | (null));
/** A sampled path or a Catmull-Rom point list, never a runtime Path handle. */
readonly "path": (InputDefinitions["TubePath"]);
/** Runtime descriptor flag; model import settings own cooked collision. */
readonly "physics"?: ((boolean) | (null));
readonly "radialSegments"?: ((number) | (null));
readonly "radius"?: ((number) | (null));
readonly "tubularSegments"?: ((number) | (null));
/** Scale the imported UVs. Unset means [1, 1]. */
readonly "uvRepeat"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
});
readonly "TubePath": (((({
readonly "closed"?: ((boolean) | (null));
readonly "kind": ("points") & (string);
readonly "points": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 3 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 3 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "curve"?: never; }) | ((({
readonly "curve": (InputDefinitions["Curve"]);
readonly "kind": ("curve") & (string);
})) & { readonly "closed"?: never; readonly "points"?: never; }));
/** One biome painting rule mapping altitude, slope and moisture bands onto a terrain layer index. */
readonly "og.BiomeRuleDesc": ({
/** Fade band outside altitude range. */
readonly "altitudeFade"?: (number);
/** Maximum altitude. */
readonly "altitudeMax"?: (number);
/** Minimum altitude. */
readonly "altitudeMin"?: (number);
/** Target terrain layer index (0 to 15). */
readonly "layer"?: (number);
/** Fade band outside moisture range. */
readonly "moistureFade"?: (number);
/** Maximum moisture (0 to 1). */
readonly "moistureMax"?: (number);
/** Minimum moisture (0 to 1). */
readonly "moistureMin"?: (number);
/** Fade band outside slope range. */
readonly "slopeFade"?: (number);
/** Maximum slope. */
readonly "slopeMax"?: (number);
/** Minimum slope. */
readonly "slopeMin"?: (number);
/** Relative rule weight. */
readonly "weight"?: (number);
});
/** Moisture for the biomes: the drainage gathered through each sample mixed with fbm, 0 to 1. */
readonly "og.MoistureDesc": ({
/** Weight of drainage flow accumulation. */
readonly "flow"?: (number);
/** Moisture noise features across the terrain's longer extent. */
readonly "frequency"?: (number);
/** The moisture noise's amplitude multiplier per octave. */
readonly "gain"?: (number);
/** The moisture noise's frequency multiplier per octave. */
readonly "lacunarity"?: (number);
/** Weight of procedural moisture noise. */
readonly "noise"?: (number);
/** Flow count at which moisture reaches saturation. */
readonly "scale"?: (number);
});
/** An authored valley or river centre line in terrain-local xyz metres. The river carver's parabolic section lowers toward the line's y minus depth, never raises ground. Repeated river lines form a network by sharing endpoints; the game specifies every branch. */
readonly "og.TerrainChannelDesc": ({
/** Distance below the line's y to carve the bed; zero places a valley floor at the line. */
readonly "depth"?: (number);
/** At least two finite xyz points with distinct consecutive xz positions. */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector3"])> | (number extends ((InputDefinitions["og.Vector3"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Mark as a river: y must not rise downstream; its declared segment lengths contribute to riverLength. */
readonly "river"?: (boolean);
/** Required full width in metres, 0.001..1000000; zero is refused. */
readonly "width"?: (number);
});
/** A terrain's heightfield: its samples, its source and its stages, the one shape `file.terrain` cooks and og.procgen.heightmap runs (bit for bit the same on both). Each stage is cached by its parameters and its inputs, so editing a late stage re-runs only the stages from it on. */
readonly "og.TerrainDesc": ({
/** Samples along x. */
readonly "columns"?: (number);
/** The noise source; absent, the heights given beside the desc are the source. */
readonly "noise"?: (((InputDefinitions["og.TerrainNoiseDesc"])) | ((null)));
/** Samples along z. */
readonly "rows"?: (number);
/** The sea level: shore flattens around it, flow drains into it, rivers stop at it. */
readonly "sea"?: (((number)) | ((null)));
/** Seeds the noise, the erosion's drops and the moisture noise. */
readonly "seed"?: (number);
/** World extent along x and z; the samples span it edge to edge. */
readonly "size"?: (InputDefinitions["og.Vector2"]);
/** The steps, in order. */
readonly "stages"?: (ReadonlyArray<(InputDefinitions["og.TerrainStage"])> | (number extends ((InputDefinitions["og.TerrainStage"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** The noise source's macro shape. */
readonly "og.TerrainMask": (((({
/** The share of the half size over which the land fades to the lowest height; zero is refused. */
readonly "falloff"?: (number);
readonly "kind": ("island");
})) & { readonly "strength"?: never; }) | ((({
readonly "kind": ("ridge");
/** How much of the noise is ridged (0: none, 1: all). */
readonly "strength"?: (number);
})) & { readonly "falloff"?: never; }));
/** The noise source: fbm with its domain warp over the terrain's own extent and the mask, normalised so its lowest and highest samples stand at minHeight and maxHeight. Terrain-relative: two terrains do not join at a shared edge. */
readonly "og.TerrainNoiseDesc": ({
/** Noise features across the terrain's longer extent. */
readonly "frequency"?: (number);
/** Amplitude multiplier per octave. */
readonly "gain"?: (number);
/** Frequency multiplier per octave. */
readonly "lacunarity"?: (number);
/** The macro shape; absent is the fbm alone. */
readonly "mask"?: (((InputDefinitions["og.TerrainMask"])) | ((null)));
/** Height of the highest sample. */
readonly "maxHeight"?: (number);
/** Height of the lowest sample. */
readonly "minHeight"?: (number);
/** Fractal noise octaves. */
readonly "octaves"?: (number);
/** Domain warp strength (0: none). */
readonly "warp"?: (number);
});
/** One step of a terrain, run in the order the stages list them; each reads the heights the step before it wrote. */
readonly "og.TerrainStage": (((({
/** Deposition coefficient G: a sample keeps G·Qs / A metres of the sediment Qs (m³) arriving from upstream (0: none). */
readonly "deposition"?: (number);
/** Hillslope diffusion Kd·Δt per step (linear creep, as FastScape): smooths slope breaks a sample or two wide, such as where eroded land meets the sea. 0: none. */
readonly "diffusion"?: (number);
/** Erodibility K·Δt of one step, per √m: a sample with drainage area A (m²) a distance L (m) above its receiver closes F / (1 + F) of the height between them, F = erosion·√A / L. */
readonly "erosion"?: (number);
readonly "kind": ("erosion");
/** Samples each block reaches past its tile on every side, blending with its neighbour (at most half the tile). */
readonly "overlap"?: (number);
/** Time steps. */
readonly "steps"?: (number);
/** Samples between the blocks the drainage is solved on (in parallel); drainage organises within about a block. */
readonly "tile"?: (number);
/** Uplift per step on every sample that is not an outlet. */
readonly "uplift"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "width"?: never; }) | ((({
/** Relaxation passes. */
readonly "iterations"?: (number);
readonly "kind": ("thermal");
/** Fraction of excess height moved per pass. */
readonly "rate"?: (number);
/** Angle of repose above which rock/soil slumps. */
readonly "talus"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The height the steps count from (a noise source's minHeight keeps its lowest sample on a step). */
readonly "base"?: (number);
/** The rising share of each step. */
readonly "blend"?: (number);
readonly "kind": ("terraces");
/** Step height. */
readonly "step"?: (number);
})) & { readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("shore");
/** The band's half width in height. */
readonly "width"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("flow");
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** Maximum carved channel depth. */
readonly "depth"?: (number);
readonly "kind": ("rivers");
/** Upstream sample count required before carving a channel. */
readonly "threshold"?: (number);
/** Half-width of carved river channels. */
readonly "width"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("clamp");
/** The highest height kept. */
readonly "maxHeight"?: (number);
/** The lowest height kept. */
readonly "minHeight"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("channels");
/** The lines; their river segments' lengths add to riverLength. */
readonly "lines"?: (ReadonlyArray<(InputDefinitions["og.TerrainChannelDesc"])> | (number extends ((InputDefinitions["og.TerrainChannelDesc"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** Width in samples of the edge band pinned to the source; it overrides the weights. */
readonly "border"?: (number);
readonly "kind": ("preserve");
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("biomes");
/** How moisture is made. */
readonly "moisture"?: (InputDefinitions["og.MoistureDesc"]);
/** The rules. */
readonly "rules"?: (ReadonlyArray<(InputDefinitions["og.BiomeRuleDesc"])> | (number extends ((InputDefinitions["og.BiomeRuleDesc"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "lines"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "threshold"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }));
/** A 2D vector, as three.js Vector2. */
readonly "og.Vector2": ({
/** The x component. */
readonly "x": (number);
/** The y component. */
readonly "y": (number);
});
/** A 3D vector, as three.js Vector3. The engine is right-handed with +Y up, as three.js. */
readonly "og.Vector3": ({
/** The x component. */
readonly "x": (number);
/** The y component. */
readonly "y": (number);
/** The z component. */
readonly "z": (number);
});
}
```
