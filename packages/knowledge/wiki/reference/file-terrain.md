<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-terrain"></a>
### `file:terrain`

A terrain's source, processing and material declarations. Sample counts, ascending bands, channels, layer indices and projected edits remain domain validation; this does not run or replace the existing terrain cooker.

Also known as: generate terrain, river generation, drainage, procedural terrain, heightmap, mountains, valleys, hills, island, fluvial erosion, stream power, hydraulic erosion, thermal erosion, rivers, lakes, sea, shore, biomes, materials, terrain texturing, landscape, world generation, Unity Terrain, Gaea, World Machine

#### Example: `content/terrain/island.ts`

A worked example `og api gen` cooks: `base/terrain/island` (terrain, 1 cooked output).

```ts
import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, lakes and rivers where the drainage
// gathers (channels carved with banks), and three layers placed by slope
// and the distance to water, the edges broken up by noise (grass on the
// flats, rock on the cliffs, wet earth along the banks).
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
      { kind: "clamp", minHeight: -12, maxHeight: 40 },
      { kind: "flow" },
      { kind: "water", source: 4000, width: 2, bank: 2 },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 28, fade: 4, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 28, max: 90, fade: 4, breakup: 4 }] },
        { layer: 2, bands: [{ input: "water", max: 2, fade: 2, breakup: 1 }, { input: "slope", max: 35, fade: 4 }] },
      ] },
    ],
  },
  layers: [
    { color: [0.08, 0.12, 0.045], roughness: 0.95 },
    { color: [0.2, 0.19, 0.17], roughness: 0.9, triplanar: true },
    { color: [0.07, 0.055, 0.04], roughness: 0.55 },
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
/** RGBA control images, one per four layers. Exclusive with a materials stage. */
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
readonly "BrushMode": ("raise" | "lower" | "flatten" | "smooth" | "paint" | "hole" | "fill") & (string);
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
/** Two closed geometries combined by a boolean operation, each placed first: a box with a hole bored through it, a dice, a window cut in a wall. The result is closed when both are (every edge shared by two triangles, wound opposite), every piece keeps its source's normals, uvs and colours (b's turned inside out where it is subtracted). Where a plane side or an edge crossing is decided, the decision is exact (Shewchuk's predicates), so every host makes the same cuts; faces that coincide keep one copy or none, as the operation says. */
readonly "CsgGeometry": ({
readonly "a": (InputDefinitions["PlacedGeometry"]);
readonly "b": (InputDefinitions["PlacedGeometry"]);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The operation. */
readonly "op"?: (InputDefinitions["og.CsgOp"]);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
readonly "Ellipse": ({
readonly "center": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "clockwise"?: (boolean);
readonly "end": (number);
readonly "radii": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "rotation"?: (number);
readonly "start": (number);
});
/** Shapes pushed along +Z, or along a path, as three.js ExtrudeGeometry(shapes, options) with its option names and defaults: a closed solid, its lids from earcut and its walls ring by ring, rounded by a bevel of bevelSegments rings at each face. Unindexed as three.js's (every triangle its own vertices, flat normals), three.js's vertex order and counts; uvs from three.js's WorldUVGenerator (v flipped to run down the image). */
readonly "ExtrudeGeometry": ({
/** Round the edges of both faces. */
readonly "bevelEnabled"?: (boolean);
/** How far the bevel starts out from the outline. */
readonly "bevelOffset"?: (number);
/** Rings in each bevel. */
readonly "bevelSegments"?: (number);
/** How far the bevel reaches out from the outline. Null or unset, bevelThickness - 0.1, as three.js derives it (0.1 at the default thickness, 0 at a thickness of 0.1). */
readonly "bevelSize"?: (((number)) | ((null)));
/** How far the bevel reaches beyond each face, along z. */
readonly "bevelThickness"?: (number);
/** Points per curve when an og.Shape's curves are flattened. */
readonly "curveSegments"?: (number);
/** How far the shape is pushed along +Z (without extrudePath). */
readonly "depth"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The curve to extrude along instead of +Z (og.path.create's desc). */
readonly "extrudePath"?: (((InputDefinitions["og.CurveDesc"])) | ((null)));
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** Unset uses the generator's default square. */
readonly "shapes"?: ((ReadonlyArray<(InputDefinitions["Shape"])> | (number extends ((InputDefinitions["Shape"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Rings along the depth or the path. */
readonly "steps"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** Exactly one geometry, named as the corresponding render mechanism. */
readonly "Geometry": ((({
readonly "desc": (InputDefinitions["ModelGeometry"]);
readonly "kind": ("modelGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.BufferGeometryDesc"]);
readonly "kind": ("bufferGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.BoxGeometryDesc"]);
readonly "kind": ("boxGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.PlaneGeometryDesc"]);
readonly "kind": ("planeGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.SphereGeometryDesc"]);
readonly "kind": ("sphereGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.CylinderGeometryDesc"]);
readonly "kind": ("cylinderGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.ConeGeometryDesc"]);
readonly "kind": ("coneGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.CapsuleGeometryDesc"]);
readonly "kind": ("capsuleGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.TorusGeometryDesc"]);
readonly "kind": ("torusGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.RingGeometryDesc"]);
readonly "kind": ("ringGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.CircleGeometryDesc"]);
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
readonly "desc": (InputDefinitions["og.LatheGeometryDesc"]);
readonly "kind": ("latheGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.PolyhedronGeometryDesc"]);
readonly "kind": ("polyhedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.SolidGeometryDesc"]);
readonly "kind": ("icosahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.SolidGeometryDesc"]);
readonly "kind": ("dodecahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.SolidGeometryDesc"]);
readonly "kind": ("octahedronGeometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["og.SolidGeometryDesc"]);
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
/** Geometries placed and merged into one, as three.js BufferGeometryUtils.mergeGeometries after applying each part's matrix: a prop of parts drawn in one draw, a mirrored half, an array (the same part at several placements). Normals follow each placement; a mirrored part turns its triangles so they still face out. Vertex colours are kept when any part has them. */
readonly "MergeGeometries": ({
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
readonly "parts": (ReadonlyArray<(InputDefinitions["PlacedGeometry"])> | (number extends ((InputDefinitions["PlacedGeometry"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A model cooked before this geometry, which no render call takes. */
readonly "ModelGeometry": ({
/** Select a mesh node, or merge the visible default scene at rest. */
readonly "node"?: ((string) | (null));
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
engine component, as a model part's placement; the geometry is given
as data, not og.render's geometry handle (og.render's GeometryPart). */
readonly "PlacedGeometry": ({
readonly "geometry": (InputDefinitions["Geometry"]);
readonly "mirror"?: (((InputDefinitions["og.MirrorAxis"])) | ((null)));
readonly "transform"?: (((InputDefinitions["Reflected_og_cook::cook::source_schemas::world::geometry::Transform"])) | ((null)));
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
readonly "Shape": ({
readonly "commands": (ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Hole contours cannot contain more holes. */
readonly "holes"?: (ReadonlyArray<(ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))> | (number extends ((ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** A flat shape with holes in the xy plane facing +Z, as three.js ShapeGeometry(shapes, curveSegments): triangulated by earcut (three.js's own port), the outline made clockwise and the holes counter-clockwise first, so its vertices and triangles are three.js's for the same shape. uvs are world x and y (v flipped to run down the image). */
readonly "ShapeGeometry": ({
/** Points per curve when an og.Shape's curves are flattened (three.js extractPoints(curveSegments); an ellipse takes twice as many, a spline as many per point). */
readonly "curveSegments"?: (number);
/** Whether og.render.updateGeometry may rewrite it later (BufferGeometryDesc.dynamic). */
readonly "dynamic"?: (boolean);
/** Register it as a physics mesh too (BufferGeometryDesc.physics). */
readonly "physics"?: (boolean);
/** Unset uses the generator's default triangle. */
readonly "shapes"?: ((ReadonlyArray<(InputDefinitions["Shape"])> | (number extends ((InputDefinitions["Shape"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
readonly "StampMode": ("carve" | "hole") & (string);
/** A section swept along a path, scaled and twisted over it: horns, tusks, handles, blades, tapered pipes, twisted columns (img2threejs's tapered sweep; three.js has no class for it). The section's x lies along the path's normal and y along its binormal (three.js's Frenet frames), rings evenly spaced along the path's length; u runs along the path, v round the section (flipped to run down the image), the sides smooth. An open path's ends are capped. */
readonly "SweepGeometry": ({
/** Close the ends of an open path. */
readonly "caps"?: (boolean);
/** Points per curve when an og.Shape section is flattened. */
readonly "curveSegments"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The curve swept along (og.path.create's desc). */
readonly "path": (InputDefinitions["og.CurveDesc"]);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** The section's scale over the path (none: 1 throughout). A horn: [{ t: 0, value: 1 }, { t: 1, value: 0.05 }]. */
readonly "scale"?: (ReadonlyArray<(InputDefinitions["og.SweepKey"])> | (number extends ((InputDefinitions["og.SweepKey"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Cross-section without holes. Curve flattening uses curveSegments. */
readonly "section": (ReadonlyArray<(InputDefinitions["Path2Command"])> | (number extends ((InputDefinitions["Path2Command"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Rings along the path, less one. */
readonly "steps"?: (number);
/** The section's turn round the path over its length, in radians (none: 0). */
readonly "twist"?: (ReadonlyArray<(InputDefinitions["og.SweepKey"])> | (number extends ((InputDefinitions["og.SweepKey"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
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
readonly "detail"?: ((number) | (null));
readonly "detailStrength"?: ((number) | (null));
readonly "displacement"?: ((number) | (null));
readonly "far"?: ((number) | (null));
readonly "farDistance"?: ((number) | (null));
readonly "heightContrast"?: ((number) | (null));
readonly "macroColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "macroVariation"?: ((number) | (null));
readonly "normal"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "normalLayer"?: ((number) | (null));
readonly "normalStrength"?: ((number) | (null));
readonly "projectSlope"?: ((number) | (null));
readonly "roughness"?: ((number) | (null));
readonly "slope"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "slopeFade"?: ((number) | (null));
readonly "surfaceOnly"?: ((boolean) | (null));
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
/** A tube along a curve, as three.js TubeGeometry(curve, tubularSegments, radius, radialSegments, closed): its rings are evenly spaced along the curve's length (three.js getPointAt), u runs along it, v around. The curve is `path` when set (an og.path, whatever its kind, followed exactly: a scene's or a timeline's path becomes a tube), otherwise new CatmullRomCurve3(points, closed, 'centripetal') through `points`, which may come from anywhere: a rope's points, a spline a tool made. */
readonly "TubeGeometry": ({
/** Join the last point back to the first. */
readonly "closed"?: (boolean);
/** The curve the tube follows instead of `points` (og.path.create's
desc; its `closed` is the tube's then). */
readonly "path"?: (((InputDefinitions["og.CurveDesc"])) | ((null)));
/** The points the curve passes through, in order (at least two), when `path` is 0. */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector3"])> | (number extends ((InputDefinitions["og.Vector3"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Segments around it. */
readonly "radialSegments"?: (number);
/** The tube's radius. */
readonly "radius"?: (number);
/** Segments along the tube. */
readonly "tubularSegments"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A box centred at the origin, as three.js BoxGeometry(width, height, depth). */
readonly "og.BoxGeometryDesc": ({
/** Its extent along z. */
readonly "depth"?: (number);
/** Its extent along y. */
readonly "height"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160. */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
/** Its extent along x. */
readonly "width"?: (number);
});
/** Geometry from attribute arrays, as three.js BufferGeometry with its attributes set: one item per vertex in each array, triangles three indices each (or, with no indices, every three vertices).
Missing normals are computed, as three.js computeVertexNormals (area-weighted: shared vertices shade smooth, an unindexed geometry flat); missing tangents are generated when a normal map needs them. An unindexed geometry whose vertex count is not a multiple of three has no triangles: it draws nothing as an og.Mesh and is a vertex set for og.Lines and og.Points. */
readonly "og.BufferGeometryDesc": ({
/** Linear vertex colours, r g b or r g b a per vertex, multiplied into the material's colour (three.js `color` with vertexColors); null is white. */
readonly "colors"?: (((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((null)));
/** Whether og.render.updateGeometry may rewrite it (a mesh made each tick: water, a deforming terrain, a trail of geometry). A static geometry is refused there. */
readonly "dynamic"?: (boolean);
/** Triangles, three vertex indices each, counter-clockwise seen from the front; null takes every three vertices as one. */
readonly "indices"?: (((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((null)));
/** Unit normals, x y z per vertex; null computes them. */
readonly "normals"?: (((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((null)));
/** Register it as a physics mesh too, so an og.Collider with it as `mesh` (shape trimesh or convex) collides with what is drawn; equivalent to og.physics.setMesh with its positions and indices. An update re-registers it. */
readonly "physics"?: (boolean);
/** The vertex positions, x y z per vertex (three.js `position`); at least one vertex. */
readonly "positions"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Tangents, x y z w per vertex (glTF's: w the bitangent's sign); null generates them. */
readonly "tangents"?: (((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((null)));
/** Texture coordinates, u v per vertex, v down the image (glTF's, as og-render's); null is 0 0. */
readonly "uvs"?: (((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((null)));
});
/** A capsule along +Y centred at the origin, as three.js CapsuleGeometry(radius, height, capSegments, radialSegments, heightSegments): a cylinder of `height` between two hemispheres, `height + 2 radius` long in all (an og.Collider capsule of halfHeight height / 2 and that radius matches it). */
readonly "og.CapsuleGeometryDesc": ({
/** Rows in each hemisphere. */
readonly "capSegments"?: (number);
/** The straight middle's length. */
readonly "height"?: (number);
/** Rows along the middle. */
readonly "heightSegments"?: (number);
/** Segments around. */
readonly "radialSegments"?: (number);
/** The radius. */
readonly "radius"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A disc (or a sector) in the xy plane facing +Z, as three.js CircleGeometry(radius, segments, thetaStart, thetaLength): a 2D polygon's simplest shape. */
readonly "og.CircleGeometryDesc": ({
/** The radius. */
readonly "radius"?: (number);
/** Segments around. */
readonly "segments"?: (number);
/** How far around it goes. */
readonly "thetaLength"?: (number);
/** Where it starts, from +X towards +Y. */
readonly "thetaStart"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A cone along +Y centred at the origin, its tip up, as three.js ConeGeometry(radius, height, radialSegments, heightSegments, openEnded). */
readonly "og.ConeGeometryDesc": ({
/** Its extent along y. */
readonly "height"?: (number);
/** Rows along the height. */
readonly "heightSegments"?: (number);
/** Leave the base open. */
readonly "openEnded"?: (boolean);
/** Segments around. */
readonly "radialSegments"?: (number);
/** The base's radius. */
readonly "radius"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** Two closed geometries combined by a boolean operation, each placed first: a box with a hole bored through it, a dice, a window cut in a wall. The result is closed when both are (every edge shared by two triangles, wound opposite), every piece keeps its source's normals, uvs and colours (b's turned inside out where it is subtracted). Where a plane side or an edge crossing is decided, the decision is exact (Shewchuk's predicates), so every host makes the same cuts; faces that coincide keep one copy or none, as the operation says. */
readonly "og.CsgGeometryDesc": ({
/** The first operand. */
readonly "a"?: (InputDefinitions["og.GeometryPart"]);
/** The second operand. */
readonly "b"?: (InputDefinitions["og.GeometryPart"]);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The operation. */
readonly "op"?: (InputDefinitions["og.CsgOp"]);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A boolean operation on two solids. */
readonly "og.CsgOp": ("union" | "subtract" | "intersect") & (string);
/** What makes a path (three.js's Curve; PathDesc is og.nav's path query). */
readonly "og.CurveDesc": ({
/** Join the last point to the first; t wraps. */
readonly "closed"?: (boolean);
/** How the points make the curve. */
readonly "kind"?: (InputDefinitions["og.PathKind"]);
/** The points, in order: at least 2 (catmullRom, linear), 3n + 1 open or 3n closed (bezier). */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector3"])> | (number extends ((InputDefinitions["og.Vector3"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** catmullRom's tangent scale, as three.js's tension. */
readonly "tension"?: (number);
});
/** A cylinder (or a truncated cone) along +Y centred at the origin, as three.js CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength). */
readonly "og.CylinderGeometryDesc": ({
/** Its extent along y. */
readonly "height"?: (number);
/** Rows along the height. */
readonly "heightSegments"?: (number);
/** Leave the ends open (no caps). */
readonly "openEnded"?: (boolean);
/** Segments around. */
readonly "radialSegments"?: (number);
/** The radius at the bottom. */
readonly "radiusBottom"?: (number);
/** The radius at the top. */
readonly "radiusTop"?: (number);
/** How far around the side goes; 2 pi is whole. */
readonly "thetaLength"?: (number);
/** Where the side starts around y, from +Z towards +X. */
readonly "thetaStart"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** Shapes pushed along +Z, or along a path, as three.js ExtrudeGeometry(shapes, options) with its option names and defaults: a closed solid, its lids from earcut and its walls ring by ring, rounded by a bevel of bevelSegments rings at each face. Unindexed as three.js's (every triangle its own vertices, flat normals), three.js's vertex order and counts; uvs from three.js's WorldUVGenerator (v flipped to run down the image). */
readonly "og.ExtrudeGeometryDesc": ({
/** Round the edges of both faces. */
readonly "bevelEnabled"?: (boolean);
/** How far the bevel starts out from the outline. */
readonly "bevelOffset"?: (number);
/** Rings in each bevel. */
readonly "bevelSegments"?: (number);
/** How far the bevel reaches out from the outline. Null or unset, bevelThickness - 0.1, as three.js derives it (0.1 at the default thickness, 0 at a thickness of 0.1). */
readonly "bevelSize"?: (((number)) | ((null)));
/** How far the bevel reaches beyond each face, along z. */
readonly "bevelThickness"?: (number);
/** Points per curve when an og.Shape's curves are flattened. */
readonly "curveSegments"?: (number);
/** How far the shape is pushed along +Z (without extrudePath). */
readonly "depth"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** A path (og.path.create or og.path.find) to extrude along instead of +Z: the shape's x along the path's normal and y along its binormal (three.js's Frenet frames), steps rings evenly spaced along it. A path turns the bevel off, as three.js. 0 extrudes along +Z. */
readonly "extrudePath"?: (InputDefinitions["og.Path"]);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** One og.Shape, a list of them, the outline's points, or a list of ShapePoints (og.Shape.extractPoints). Without it, three.js's default square of side 1. */
readonly "shapes"?: ((((unknown) | ((((ReadonlyArray<unknown> | (number extends (unknown) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((((ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((ReadonlyArray<(InputDefinitions["og.ShapePoints"])> | (number extends ((InputDefinitions["og.ShapePoints"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))))))))) | ((null)));
/** Rings along the depth or the path. */
readonly "steps"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** Vertex and index data, as three.js BufferGeometry. Comes from a loaded glTF. */
readonly "og.Geometry": (number);
/** A geometry placed as an Object3D is (scale, then rotate, then move), then mirrored: one part of og.render.mergeGeometries or an operand of og.render.csgGeometry. */
readonly "og.GeometryPart": ({
/** Any geometry: made, a primitive or a loaded glTF's. */
readonly "geometry"?: (InputDefinitions["og.Geometry"]);
/** Mirror it along a world axis after placing it: a symmetric prop is one half twice, the second mirrored. */
readonly "mirror"?: (InputDefinitions["og.MirrorAxis"]);
/** Where it goes. */
readonly "position"?: (InputDefinitions["og.Vector3"]);
/** How it turns. */
readonly "quaternion"?: (InputDefinitions["og.Quaternion"]);
/** Its scale (a negative component mirrors it as `mirror` does). */
readonly "scale"?: (InputDefinitions["og.Vector3"]);
});
/** A profile turned round +Y, as three.js LatheGeometry(points, segments, phiStart, phiLength): vases, bottles, columns, wheels. three.js's vertices, indices and smooth normals; u round the axis, v along the profile (flipped to run down the image). A whole turn's seam meets exactly. */
readonly "og.LatheGeometryDesc": ({
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** How far it turns; 2 pi is whole (clamped to it). */
readonly "phiLength"?: (number);
/** Where the turn starts, from +Z towards +X. */
readonly "phiStart"?: (number);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** The profile, x the distance from the axis and y the height, in order (at least two). Without it, three.js's default (0, -0.5), (0.5, 0), (0, 0.5). */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Segments round the axis. */
readonly "segments"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** One condition of a material rule: its input inside [min, max], fading to nothing over `fade` beyond each end. `breakup` (in the input's unit) adds that input's own world-space noise first, so the edge wanders instead of tracing the field's contour; every band on one input shares its noise, so two rules meeting there move together. */
readonly "og.MaterialBand": ({
/** Amplitude of the input's breakup noise added before the band reads it (0: none). */
readonly "breakup"?: (number);
/** How far past each end it fades out (smoothstep; 0 is a hard edge). */
readonly "fade"?: (number);
/** The field it reads. */
readonly "input"?: (InputDefinitions["og.MaterialInput"]);
/** The highest value inside. */
readonly "max"?: (number);
/** The lowest value inside. */
readonly "min"?: (number);
});
/** The breakup noise the bands add to their inputs: world-space fbm. */
readonly "og.MaterialBreakupDesc": ({
/** Its octaves. */
readonly "octaves"?: (number);
/** Metres across its largest features. */
readonly "wavelength"?: (number);
});
/** A field a material band reads, made from the heights as the materials stage finds them. */
readonly "og.MaterialInput": ("height" | "slope" | "convexity" | "wetness" | "moisture" | "flow" | "exposure" | "noise" | "water") & (string);
/** One material rule: layer `layer` painted with `weight` times every band. A sample's layers take each rule's share of all the rules that reach it. */
readonly "og.MaterialRuleDesc": ({
/** Its conditions; none paints everywhere. */
readonly "bands"?: (ReadonlyArray<(InputDefinitions["og.MaterialBand"])> | (number extends ((InputDefinitions["og.MaterialBand"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The terrain layer it paints (0 to 15). */
readonly "layer"?: (number);
/** Its weight against the other rules. */
readonly "weight"?: (number);
});
/** Geometries placed and merged into one, as three.js BufferGeometryUtils.mergeGeometries after applying each part's matrix: a prop of parts drawn in one draw, a mirrored half, an array (the same part at several placements). Normals follow each placement; a mirrored part turns its triangles so they still face out. Vertex colours are kept when any part has them. */
readonly "og.MergeGeometriesDesc": ({
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The parts, in order (at least one). */
readonly "parts"?: (ReadonlyArray<(InputDefinitions["og.GeometryPart"])> | (number extends ((InputDefinitions["og.GeometryPart"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** The world axis a part is mirrored along, after its placement. */
readonly "og.MirrorAxis": ("none" | "x" | "y" | "z") & (string);
/** Moisture for the materials: the drainage gathered through each sample mixed with fbm, 0 to 1. */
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
/** Which procedural noise basis or fractal shaping. */
readonly "og.NoiseKind": ("perlin" | "simplex" | "worley" | "worleyEdge" | "ridged" | "billow") & (string);
/** A path: its points, kind and arc-length table. */
readonly "og.Path": (number);
/** How the points make the curve. */
readonly "og.PathKind": ("catmullRom" | "bezier" | "linear") & (string);
/** A rectangle in the xy plane facing +z, centred at the origin, as three.js PlaneGeometry(width, height); turn it -pi/2 about x for a floor. */
readonly "og.PlaneGeometryDesc": ({
/** Its extent along y. */
readonly "height"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160. */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
/** Its extent along x. */
readonly "width"?: (number);
});
/** A polyhedron from vertices and faces, every face subdivided `detail` times and every vertex pushed onto the sphere of `radius`, as three.js PolyhedronGeometry(vertices, indices, radius, detail): unindexed, flat normals at detail 0 and the sphere's above, three.js's spherical uvs. */
readonly "og.PolyhedronGeometryDesc": ({
/** Subdivisions of each face: (detail + 1)² triangles a face. */
readonly "detail"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The faces, three corner indices each, counter-clockwise seen from outside. */
readonly "indices"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** The sphere the vertices are pushed onto. */
readonly "radius"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
/** The corners, x y z each (three.js's flat array). */
readonly "vertices"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** A unit quaternion rotation, as three.js Quaternion. The zero value is the identity. */
readonly "og.Quaternion": ({
/** The w (scalar) component. */
readonly "w": (number);
/** The x component. */
readonly "x": (number);
/** The y component. */
readonly "y": (number);
/** The z component. */
readonly "z": (number);
});
/** A flat ring in the xy plane facing +Z, as three.js RingGeometry(innerRadius, outerRadius, thetaSegments, phiSegments, thetaStart, thetaLength). */
readonly "og.RingGeometryDesc": ({
/** The hole's radius. */
readonly "innerRadius"?: (number);
/** The ring's radius. */
readonly "outerRadius"?: (number);
/** Rings from the inside out. */
readonly "phiSegments"?: (number);
/** How far around it goes. */
readonly "thetaLength"?: (number);
/** Segments around. */
readonly "thetaSegments"?: (number);
/** Where it starts, from +X towards +Y. */
readonly "thetaStart"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** What a road costs to route: a move steeper than `grade` is never taken, so a climb goes across the slope and up a narrow valley as switchbacks; fordable water costs more per metre; water too deep to ford is crossed only by a bridge. */
readonly "og.RoadCostDesc": ({
/** The longest bridge; 0 builds none. */
readonly "bridge"?: (number);
/** Cost factor per metre of bridge. */
readonly "bridgeCost"?: (number);
/** Extra cost per metre at the full grade, quadratic in the grade: higher keeps the road flatter than its limit. */
readonly "climbCost"?: (number);
/** Cost factor per metre of ford. */
readonly "fordCost"?: (number);
/** The greatest rise per metre of the road (0.08 is 8 %). */
readonly "grade"?: (number);
/** Metres of cost for a turn past 90° (a hairpin). */
readonly "hairpinCost"?: (number);
/** The farthest move in router nodes: 1 is the eight neighbours, 4 takes a slope at 14° to its contours. */
readonly "reach"?: (number);
/** Cost factor along a road already laid, so later roads join earlier ones as trunks. */
readonly "reuse"?: (number);
/** Lattice samples between two router nodes. */
readonly "step"?: (number);
/** Metres of cost per 90° of turn. */
readonly "turnCost"?: (number);
});
/** A flat shape with holes in the xy plane facing +Z, as three.js ShapeGeometry(shapes, curveSegments): triangulated by earcut (three.js's own port), the outline made clockwise and the holes counter-clockwise first, so its vertices and triangles are three.js's for the same shape. uvs are world x and y (v flipped to run down the image). */
readonly "og.ShapeGeometryDesc": ({
/** Points per curve when an og.Shape's curves are flattened (three.js extractPoints(curveSegments); an ellipse takes twice as many, a spline as many per point). */
readonly "curveSegments"?: (number);
/** Whether og.render.updateGeometry may rewrite it later (BufferGeometryDesc.dynamic). */
readonly "dynamic"?: (boolean);
/** Register it as a physics mesh too (BufferGeometryDesc.physics). */
readonly "physics"?: (boolean);
/** One og.Shape (an og.Path2 is a shape without holes), a list of them, the outline's points, or a list of ShapePoints (og.Shape.extractPoints; what an og.Shape crosses to the engine as). Without it, three.js's default triangle (0, 0.5), (-0.5, -0.5), (0.5, -0.5). */
readonly "shapes"?: ((((unknown) | ((((ReadonlyArray<unknown> | (number extends (unknown) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((((ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((ReadonlyArray<(InputDefinitions["og.ShapePoints"])> | (number extends ((InputDefinitions["og.ShapePoints"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))))))))) | ((null)));
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A shape as points, what og.Shape.extractPoints returns and what shapeGeometry, extrudeGeometry and sweepGeometry read: the outline, then each hole. A repeated closing point is dropped, as three.js drops it. */
readonly "og.ShapePoints": ({
/** Each hole's points, in order. */
readonly "holes": (ReadonlyArray<(ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))> | (number extends ((ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The outline's points, in order. */
readonly "shape": (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** A band of one terrain measure for site scoring: 1 from `min` to `max`, falling to 0 over `fade` past either end. */
readonly "og.SiteBand": ({
/** How far past either end it fades out; 0 is a hard edge. */
readonly "fade": (number);
/** Where it ends. */
readonly "max": (number);
/** Where the band starts. */
readonly "min": (number);
});
/** Settlement sites chosen from the terrain: every sample scored by the product of its bands, then the best picked no closer than `spacing` to each other, best first (the flatter ground among equal scores). The roads stage joins them with its points. */
readonly "og.SitesDesc": ({
/** The most sites. */
readonly "count"?: (number);
/** Metres the ground is averaged over before its slope is read (a settlement's breadth). */
readonly "flatness"?: (number);
/** The ground's height in metres. */
readonly "height"?: (InputDefinitions["og.SiteBand"]);
/** The least score a site may have (0 to 1). */
readonly "least"?: (number);
/** Degrees from level of the ground averaged over `flatness`. */
readonly "slope"?: (InputDefinitions["og.SiteBand"]);
/** The least distance between two sites. */
readonly "spacing"?: (number);
/** Metres to the nearest water: a river past the roads stage's `ford` flow, or the sea. With no water every sample is 1e9 m from it. */
readonly "water"?: (InputDefinitions["og.SiteBand"]);
});
/** A regular solid, as three.js IcosahedronGeometry, DodecahedronGeometry, OctahedronGeometry and TetrahedronGeometry(radius, detail): PolyhedronGeometryDesc with the solid's own vertices and faces. An icosahedron at detail 2 or more is a sphere with even triangles. */
readonly "og.SolidGeometryDesc": ({
/** Subdivisions of each face. */
readonly "detail"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** The radius. */
readonly "radius"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A UV sphere centred at the origin, as three.js SphereGeometry(radius, widthSegments, heightSegments). */
readonly "og.SphereGeometryDesc": ({
/** Rings from pole to pole. */
readonly "heightSegments"?: (number);
/** Its radius. */
readonly "radius"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs run 0 to uvRepeat instead of 0 to 1 (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). A ground grid every 10 m on a 1,600 m plane is uvRepeat 160 160. */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
/** Segments around the equator. */
readonly "widthSegments"?: (number);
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
/** A section swept along a path, scaled and twisted over it: horns, tusks, handles, blades, tapered pipes, twisted columns (img2threejs's tapered sweep; three.js has no class for it). The section's x lies along the path's normal and y along its binormal (three.js's Frenet frames), rings evenly spaced along the path's length; u runs along the path, v round the section (flipped to run down the image), the sides smooth. An open path's ends are capped. */
readonly "og.SweepGeometryDesc": ({
/** Close the ends of an open path. */
readonly "caps"?: (boolean);
/** Points per curve when an og.Shape section is flattened. */
readonly "curveSegments"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** The path (og.path.create or og.path.find). */
readonly "path"?: (InputDefinitions["og.Path"]);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** The section's scale over the path (none: 1 throughout). A horn: [{ t: 0, value: 1 }, { t: 1, value: 0.05 }]. */
readonly "scale"?: (ReadonlyArray<(InputDefinitions["og.SweepKey"])> | (number extends ((InputDefinitions["og.SweepKey"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The section's outline: an og.Shape or og.Path2 (flattened by curveSegments; holes are not swept), its points, at least three, either winding, or a ShapePoints (its holes are not swept). */
readonly "section"?: ((((unknown) | ((((ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((InputDefinitions["og.ShapePoints"])))))) | ((null)));
/** Rings along the path, less one. */
readonly "steps"?: (number);
/** The section's turn round the path over its length, in radians (none: 0). */
readonly "twist"?: (ReadonlyArray<(InputDefinitions["og.SweepKey"])> | (number extends ((InputDefinitions["og.SweepKey"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A value at a fraction of a sweep's path: linear between keys, held before the first and past the last. */
readonly "og.SweepKey": ({
/** The fraction of the path's length, 0 to 1. */
readonly "t": (number);
/** The value there. */
readonly "value": (number);
});
/** Walking-scale relief over a tiled terrain's detail: short-wavelength noise added after the detail stages that change the ground, before the materials, at full amplitude where the ground is steep or the stages scoured it (rock breaking through), `soil` of it where it is level and undisturbed, and less where the stages laid sediment down. Graded ground (water, road beds, pads) keeps its shape. */
readonly "og.TerrainBreakupDesc": ({
/** Metres the noise moves rock up and down at most. */
readonly "amplitude"?: (number);
/** Amplitude multiplier per octave. */
readonly "gain"?: (number);
/** Noise basis or fractal shaping (ridged: sharp rock; billow: rounded soil). */
readonly "kind"?: (InputDefinitions["og.NoiseKind"]);
/** Frequency multiplier per octave. */
readonly "lacunarity"?: (number);
/** Layers summed. */
readonly "octaves"?: (number);
/** Metres the detail stages lowered (scoured: rock) or raised (sediment: smooth) the ground by for the whole effect. */
readonly "scour"?: (number);
/** The slope from which it is all rock. */
readonly "slopeMax"?: (number);
/** The slope at which the ground starts to turn to rock. */
readonly "slopeMin"?: (number);
/** The share of the amplitude level, undisturbed ground keeps. */
readonly "soil"?: (number);
/** Metres between the first octave's features. */
readonly "wavelength"?: (number);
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
/** A tiled world: the source and stages above are its macro level over the whole size, and these its detail tiles. Absent, the terrain is one field of columns × rows. */
readonly "detail"?: (((InputDefinitions["og.TerrainDetailDesc"])) | ((null)));
/** The noise source; absent, the heights given beside the desc are the source. */
readonly "noise"?: (((InputDefinitions["og.TerrainNoiseDesc"])) | ((null)));
/** Samples along z. */
readonly "rows"?: (number);
/** The sea level: shore flattens around it, flow drains into it, rivers run into it. */
readonly "sea"?: (((number)) | ((null)));
/** Seeds the noise, the erosion's drops and the moisture noise. */
readonly "seed"?: (number);
/** World extent along x and z; the samples span it edge to edge. */
readonly "size"?: (InputDefinitions["og.Vector2"]);
/** The steps, in order. */
readonly "stages"?: (ReadonlyArray<(InputDefinitions["og.TerrainStage"])> | (number extends ((InputDefinitions["og.TerrainStage"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
/** A terrain larger than one field, as two levels. The TerrainDesc's columns × rows are then the macro map over the whole size: its source and stages run once over the world, so erosion, drainage and rivers organise the continent. The world is cut into tilesX × tilesZ tiles of samples × samples fine samples, neighbours sharing their edge samples; each tile reads the macro map under it (bicubic), adds the detail noise and runs the detail stages. The terrain then has tilesX × (samples - 1) + 1 columns (at most 16385), and neighbouring tiles agree at their edges bit for bit. */
readonly "og.TerrainDetailDesc": ({
/** Walking-scale relief after the stages; absent, none. */
readonly "breakup"?: (((InputDefinitions["og.TerrainBreakupDesc"])) | ((null)));
/** Noise added to the macro heights; absent, none. */
readonly "noise"?: (((InputDefinitions["og.TerrainDetailNoiseDesc"])) | ((null)));
/** Fine samples along each side of a tile, its edges shared with its neighbours. */
readonly "samples"?: (number);
/** The detail steps, in order. */
readonly "stages"?: (ReadonlyArray<(InputDefinitions["og.TerrainDetailStage"])> | (number extends ((InputDefinitions["og.TerrainDetailStage"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Tiles along x. */
readonly "tilesX"?: (number);
/** Tiles along z. */
readonly "tilesZ"?: (number);
});
/** The detail level's noise: fractal noise in the world frame added to the macro heights, its domain warped, faded in by the macro height from `floor` of it on low ground to all of it from fadeTop, so mountains are more rugged than plains and plains keep relief at walking scale. */
readonly "og.TerrainDetailNoiseDesc": ({
/** Metres the noise moves the ground up and down at most. */
readonly "amplitude"?: (number);
/** The macro height below which only `floor` of the noise shows; it fades in to all of it at fadeTop. Equal to fadeTop or above it: all of it everywhere. */
readonly "fadeBottom"?: (number);
/** The macro height from which the whole noise shows. */
readonly "fadeTop"?: (number);
/** The share of the noise kept below fadeBottom: lowlands' relief at walking scale (0: smooth plains). */
readonly "floor"?: (number);
/** Amplitude multiplier per octave. */
readonly "gain"?: (number);
/** Noise basis or fractal shaping (ridged: sharp crests). */
readonly "kind"?: (InputDefinitions["og.NoiseKind"]);
/** Frequency multiplier per octave. */
readonly "lacunarity"?: (number);
/** Layers summed. */
readonly "octaves"?: (number);
/** Metres two smooth noises of the first wavelength push its domain along x and z (0: none). Past about a tenth of the wavelength the domain folds and draws parallel ridges along the slopes. */
readonly "warp"?: (number);
/** Metres between the first octave's features. */
readonly "wavelength"?: (number);
});
/** One step of a terrain's detail level, run on every tile in the order the stages list them. Each reaches a bounded distance, so a tile computes its edge as its neighbour does. */
readonly "og.TerrainDetailStage": (((({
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
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "talus"?: never; readonly "width"?: never; }) | ((({
/** Relaxation passes. */
readonly "iterations"?: (number);
readonly "kind": ("thermal");
/** Fraction of excess height moved per pass. */
readonly "rate"?: (number);
/** Angle of repose above which rock/soil slumps. */
readonly "talus"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The height the steps count from (a noise source's minHeight keeps its lowest sample on a step). */
readonly "base"?: (number);
/** The rising share of each step. */
readonly "blend"?: (number);
readonly "kind": ("terraces");
/** Step height. */
readonly "step"?: (number);
})) & { readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("shore");
/** The band's half width in height. */
readonly "width"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("clamp");
/** The highest height kept. */
readonly "maxHeight"?: (number);
/** The lowest height kept. */
readonly "minHeight"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The breakup noise. */
readonly "breakup"?: (InputDefinitions["og.MaterialBreakupDesc"]);
/** Metres across the square the convexity input compares the ground with. */
readonly "convexity"?: (number);
/** The direction the exposure input measures against (y up), such as the sun's or the prevailing wind's. */
readonly "exposure"?: (InputDefinitions["og.Vector3"]);
readonly "kind": ("materials");
/** How the moisture input is made. */
readonly "moisture"?: (InputDefinitions["og.MoistureDesc"]);
/** The rules. */
readonly "rules"?: (ReadonlyArray<(InputDefinitions["og.MaterialRuleDesc"])> | (number extends ((InputDefinitions["og.MaterialRuleDesc"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "overlap"?: never; readonly "rate"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }));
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
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "depth"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "talus"?: never; readonly "width"?: never; }) | ((({
/** Relaxation passes. */
readonly "iterations"?: (number);
readonly "kind": ("thermal");
/** Fraction of excess height moved per pass. */
readonly "rate"?: (number);
/** Angle of repose above which rock/soil slumps. */
readonly "talus"?: (number);
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The height the steps count from (a noise source's minHeight keeps its lowest sample on a step). */
readonly "base"?: (number);
/** The rising share of each step. */
readonly "blend"?: (number);
readonly "kind": ("terraces");
/** Step height. */
readonly "step"?: (number);
})) & { readonly "bank"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("shore");
/** The band's half width in height. */
readonly "width"?: (number);
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("flow");
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The bank's run from the water's edge up to the ground at a river's source, growing with its width; a river cut deep gets a longer bank, never steeper than about 35 degrees. */
readonly "bank"?: (number);
/** A river's depth at its source; it deepens as the ground draining to it to the power 0.4. */
readonly "depth"?: (number);
/** How far the water stands below the lower ground across the river. */
readonly "freeboard"?: (number);
readonly "kind": ("water");
/** The smallest basin kept as a lake. */
readonly "lakeArea"?: (number);
/** The shallowest basin kept as a lake, at its deepest; shallower ones the rivers cut through. */
readonly "lakeDepth"?: (number);
/** The deepest a river grows (at least depth). */
readonly "maxDepth"?: (number);
/** The widest a river grows (at least width). */
readonly "maxWidth"?: (number);
/** Headwater streams shorter than this are left out. */
readonly "minLength"?: (number);
/** Manning's roughness of the channel (s/m^1/3; 0.03 a clean natural channel, 0.05 a weedy, stony one); steep reaches roughen by Jarrett's law. The current follows from it. */
readonly "roughness"?: (number);
/** The ground draining to a point before a river starts there. */
readonly "source"?: (number);
/** A river's width at its source; it widens as the square root of the ground draining to it (Leopold & Maddock 1953). */
readonly "width"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxHeight"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("clamp");
/** The highest height kept. */
readonly "maxHeight"?: (number);
/** The lowest height kept. */
readonly "minHeight"?: (number);
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("channels");
/** The lines; their river segments' lengths add to riverLength. */
readonly "lines"?: (ReadonlyArray<(InputDefinitions["og.TerrainChannelDesc"])> | (number extends ((InputDefinitions["og.TerrainChannelDesc"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** Width in samples of the edge band pinned to the source; it overrides the weights. */
readonly "border"?: (number);
readonly "kind": ("preserve");
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The breakup noise. */
readonly "breakup"?: (InputDefinitions["og.MaterialBreakupDesc"]);
/** Metres across the square the convexity input compares the ground with. */
readonly "convexity"?: (number);
/** The direction the exposure input measures against (y up), such as the sun's or the prevailing wind's. */
readonly "exposure"?: (InputDefinitions["og.Vector3"]);
readonly "kind": ("materials");
/** How the moisture input is made. */
readonly "moisture"?: (InputDefinitions["og.MoistureDesc"]);
/** The rules. */
readonly "rules"?: (ReadonlyArray<(InputDefinitions["og.MaterialRuleDesc"])> | (number extends ((InputDefinitions["og.MaterialRuleDesc"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** What routing costs. */
readonly "cost"?: (InputDefinitions["og.RoadCostDesc"]);
/** Samples of gathered flow past which a river must be bridged; 0: never. */
readonly "deep"?: (number);
/** Samples of gathered flow at which a river is water a road fords; 0: rivers are not water. */
readonly "ford"?: (number);
readonly "kind": ("roads");
/** The control-map layer the roads paint (1 on the road, fading across its shoulder), over what the materials painted; absent paints none. 0 to 15. */
readonly "layer"?: (((number)) | ((null)));
/** Further pairs joined beyond the spanning tree, as a share of its edges (0: a tree). */
readonly "loops"?: (number);
/** Roads given as the points their spline passes through, terrain-local x and z. */
readonly "paths"?: (ReadonlyArray<(ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))> | (number extends ((ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Places to join, terrain-local x and z metres (a Vector2's y is z). */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The road's cross-section conformed into the ground. */
readonly "section"?: (InputDefinitions["og.SplineSection"]);
/** Metres a routed road's points may stray before its spline drops them. */
readonly "simplify"?: (number);
/** Sites chosen from the terrain and joined with the points; absent chooses none. */
readonly "sites"?: (((InputDefinitions["og.SitesDesc"])) | ((null)));
/** Metres the road's height is smoothed over along it. */
readonly "smooth"?: (number);
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "slope"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** Metres a levelled plot blends back to the ground over. */
readonly "bank"?: (number);
/** Metres between two plots along a road. */
readonly "gap"?: (number);
readonly "kind": ("plots");
/** The control-map layer the plots paint, over what the materials painted (0 to 15); absent paints none. */
readonly "layer"?: (((number)) | ((null)));
/** Level each plot to its mean height. */
readonly "level"?: (boolean);
/** The deepest. */
readonly "maxDepth"?: (number);
/** The widest frontage. */
readonly "maxWidth"?: (number);
/** The shallowest depth away from the road. */
readonly "minDepth"?: (number);
/** The narrowest frontage along the road. */
readonly "minWidth"?: (number);
/** Metres from a site within which its roads take plots. */
readonly "radius"?: (number);
/** Seeds the drawn widths and depths. */
readonly "seed"?: (number);
/** Metres from the road's centre line to the frontage (more than its half width and shoulder). */
readonly "setback"?: (number);
/** The steepest a plot's ground may be. */
readonly "slope"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "moisture"?: never; readonly "overlap"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "rate"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "talus"?: never; readonly "tile"?: never; readonly "uplift"?: never; readonly "width"?: never; }));
/** A torus in the xy plane around +Z, as three.js TorusGeometry(radius, tube, radialSegments, tubularSegments, arc). */
readonly "og.TorusGeometryDesc": ({
/** How far around the ring goes. */
readonly "arc"?: (number);
/** Segments around the tube. */
readonly "radialSegments"?: (number);
/** From the centre to the tube's centre. */
readonly "radius"?: (number);
/** The tube's radius. */
readonly "tube"?: (number);
/** Segments around the ring. */
readonly "tubularSegments"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
/** A tube along a curve, as three.js TubeGeometry(curve, tubularSegments, radius, radialSegments, closed): its rings are evenly spaced along the curve's length (three.js getPointAt), u runs along it, v around. The curve is `path` when set (an og.path, whatever its kind, followed exactly: a scene's or a timeline's path becomes a tube), otherwise new CatmullRomCurve3(points, closed, 'centripetal') through `points`, which may come from anywhere: a rope's points, a spline a tool made. */
readonly "og.TubeGeometryDesc": ({
/** Join the last point back to the first. */
readonly "closed"?: (boolean);
/** A path (og.path.create, or a scene's `path` by og.path.find) the tube follows instead of the points: its own curve, kind and closed flag (`closed` is the path's then). 0 uses the points. */
readonly "path"?: (InputDefinitions["og.Path"]);
/** The points the curve passes through, in order (at least two), when `path` is 0. */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector3"])> | (number extends ((InputDefinitions["og.Vector3"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Segments around it. */
readonly "radialSegments"?: (number);
/** The tube's radius. */
readonly "radius"?: (number);
/** Segments along the tube. */
readonly "tubularSegments"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
});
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
