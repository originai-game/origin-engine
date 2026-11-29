<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-model"></a>
### `file:model`

A `model` content declaration, checked against the input below.

Also known as: procedural tree, plant, foliage, vegetation, generated model, mesh asset

#### Example: `content/models/pine.ts`

A worked example `og api gen` cooks: `base/models/pine` (model, 5 cooked outputs).

```ts
import { file } from "@origingame/engine/author";

// A procedural tree grown from a seed: trunk, branches and needles.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "pine", input: { kind: "plant", desc: {
    kind: "pine", seed: 3,
    trunk: { length: 6, radius: 0.25 },
    leaves: { size: 0.4, color: [0.15, 0.3, 0.12] },
  } } },
] } });
```

Checked `file["model"](input)` declaration from `@origingame/engine/author`.

```ts
export type Input = ((({
readonly "desc": (InputDefinitions["GeometryModel"]);
readonly "kind": ("geometry") & (string);
})) | (({
readonly "desc": (InputDefinitions["ProgramModel"]);
readonly "kind": ("program") & (string);
})));
export interface InputDefinitions {
readonly "Anchor": (((({
readonly "kind": ("none") & (string);
})) & { readonly "bottom"?: never; readonly "distance"?: never; readonly "ends"?: never; readonly "normal"?: never; }) | ((({
readonly "bottom": (boolean);
readonly "ends": (boolean);
readonly "kind": ("supports") & (string);
})) & { readonly "distance"?: never; readonly "normal"?: never; }) | ((({
readonly "distance": (number);
readonly "kind": ("plane") & (string);
readonly "normal": (ReadonlyArray<(number)> & { readonly length: 3 });
})) & { readonly "bottom"?: never; readonly "ends"?: never; }));
readonly "Animation": ({
readonly "clips"?: (ReadonlyArray<(InputDefinitions["Clip"])> | (number extends ((InputDefinitions["Clip"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "compress"?: ((boolean) | (null));
readonly "events"?: (ReadonlyArray<(InputDefinitions["Event"])> | (number extends ((InputDefinitions["Event"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "footIk"?: ((boolean) | (null));
readonly "libraries"?: (ReadonlyArray<(InputDefinitions["ContentRef"])> | (number extends ((InputDefinitions["ContentRef"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "mirrors"?: (ReadonlyArray<(InputDefinitions["Mirror"])> | (number extends ((InputDefinitions["Mirror"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "rate"?: ((number) | (null));
readonly "rig"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "tolerance"?: ((number) | (null));
});
readonly "Arc": ({
readonly "center": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "clockwise"?: (boolean);
readonly "end": (number);
readonly "radius": (number);
readonly "start": (number);
});
readonly "Axis": ("x" | "y" | "z") & (string);
readonly "Bake": ({
/** Zero fills all uncovered texels. */
readonly "dilate"?: ((number) | (null));
readonly "distance"?: ((number) | (null));
readonly "normals"?: ((boolean) | (null));
readonly "padding"?: ((number) | (null));
readonly "size"?: ((number) | (null));
});
readonly "Branch": ({
/** -1 is the trunk; otherwise an earlier branch index. */
readonly "parent"?: ((number) | (null));
readonly "path": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 3 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 3 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "radii": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "segments"?: ((number) | (null));
});
readonly "Channel": ({
readonly "interpolation"?: (((InputDefinitions["Interpolation"])) | ((null)));
readonly "keys": (ReadonlyArray<(InputDefinitions["Key"])> | (number extends ((InputDefinitions["Key"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "node": (string);
readonly "path": (InputDefinitions["ChannelPath"]);
});
readonly "ChannelPath": ("translation" | "rotation" | "scale" | "weights" | "visibility") & (string);
readonly "Clip": ({
readonly "channels": (ReadonlyArray<(InputDefinitions["Channel"])> | (number extends ((InputDefinitions["Channel"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "name": (string);
});
readonly "Collider": (((boolean)) | ((InputDefinitions["ColliderMethod"])));
readonly "ColliderMethod": ("convex" | "vhacd") & (string);
readonly "Conform": ("off" | "character" | "effect") & (string);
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
readonly "Decimate": ({
readonly "crossColorBorders"?: ((boolean) | (null));
readonly "lockBorder"?: ((boolean) | (null));
readonly "maxError"?: ((number) | (null));
readonly "mergeCharts"?: ((number) | (null));
readonly "ratio"?: ((number) | (null));
/** Zero leaves the triangle-count budget unset. */
readonly "target"?: ((number) | (null));
});
readonly "Ellipse": ({
readonly "center": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "clockwise"?: (boolean);
readonly "end": (number);
readonly "radii": (ReadonlyArray<(number)> & { readonly length: 2 });
readonly "rotation"?: (number);
readonly "start": (number);
});
readonly "Event": ({
readonly "clip": (string);
readonly "marker": (string);
readonly "time": (number);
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
readonly "Flowers": ({
readonly "centerColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "color"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "color2"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "count"?: ((number) | (null));
readonly "cup"?: ((number) | (null));
readonly "petals"?: ((number) | (null));
readonly "share"?: ((number) | (null));
readonly "size"?: ((number) | (null));
readonly "width"?: ((number) | (null));
});
readonly "Fracture": ({
readonly "anchor"?: (((InputDefinitions["Anchor"])) | ((null)));
readonly "brick"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "children"?: ((number) | (null));
readonly "chunks"?: ((number) | (null));
readonly "grain"?: (((InputDefinitions["Axis"])) | ((null)));
readonly "impact"?: (((InputDefinitions["Impact"])) | ((null)));
readonly "interior"?: (((InputDefinitions["Material"])) | ((null)));
readonly "interiorScale"?: ((number) | (null));
readonly "mortar"?: (((InputDefinitions["Material"])) | ((null)));
readonly "pattern"?: (((InputDefinitions["Pattern"])) | ((null)));
readonly "rings"?: ((number) | (null));
readonly "seed"?: ((number) | (null));
/** Explicit centres replace sampling; count 2..128, distinct, volume
Voronoi only, exclusive with chunks/impact (domain validation). */
readonly "sites"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 3 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 3 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "style"?: (((InputDefinitions["Style"])) | ((null)));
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
readonly "desc": (InputDefinitions["og.RockGeometryDesc"]);
readonly "kind": ("rockGeometry") & (string);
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
readonly "GeometryModel": ({
readonly "conform"?: (((InputDefinitions["Conform"])) | ((null)));
readonly "fracture"?: (((InputDefinitions["Fracture"])) | ((null)));
/** Ordered declarations: a named dependency must precede its consumer. */
readonly "items": (ReadonlyArray<(InputDefinitions["Item"])> | (number extends ((InputDefinitions["Item"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "options"?: (((InputDefinitions["ModelOptions"])) | ((null)));
readonly "process"?: (((InputDefinitions["Process"])) | ((null)));
});
readonly "Growth": ("deciduous" | "evergreen") & (string);
readonly "Impact": ({
readonly "position": (ReadonlyArray<(number)> & { readonly length: 3 });
readonly "radius": (number);
});
readonly "Interpolation": ("step" | "linear" | "cubicSpline") & (string);
readonly "Item": ({
readonly "input": (InputDefinitions["ItemInput"]);
readonly "name": (string);
});
readonly "ItemInput": ((({
readonly "desc": (InputDefinitions["Material"]);
readonly "kind": ("material") & (string);
})) | (({
readonly "desc": (InputDefinitions["Pivot"]);
readonly "kind": ("pivot") & (string);
})) | (({
readonly "desc": (InputDefinitions["Part"]);
readonly "kind": ("part") & (string);
})) | (({
readonly "desc": (InputDefinitions["Plant"]);
readonly "kind": ("plant") & (string);
})));
readonly "Joint": ({
readonly "name": (string);
/** Empty string denotes root; all other parents must precede the child. */
readonly "parent": (string);
readonly "position": (ReadonlyArray<(number)> & { readonly length: 3 });
});
readonly "Key": ({
readonly "time": (number);
/** Metres, xyzw unit quaternion, scale factors, morph weights or 0/1.
Cubic spline keys contain in-tangent, value, out-tangent (per second). */
readonly "values": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "LeafShape": ("blade" | "card" | "cross" | "needles" | "tuft") & (string);
readonly "Leaves": ({
readonly "angle"?: ((number) | (null));
readonly "autumnColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "autumnColor2"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "color"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "color2"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "colorVariation"?: ((number) | (null));
readonly "count"?: ((number) | (null));
readonly "domeNormals"?: ((number) | (null));
readonly "end"?: ((number) | (null));
readonly "facing"?: ((number) | (null));
readonly "material"?: ((string) | (null));
readonly "rows"?: ((number) | (null));
readonly "season"?: ((number) | (null));
readonly "seasonShift"?: ((number) | (null));
readonly "shape"?: (((InputDefinitions["LeafShape"])) | ((null)));
readonly "size"?: ((number) | (null));
readonly "sizeVariance"?: ((number) | (null));
readonly "start"?: ((number) | (null));
readonly "translucency"?: ((number) | (null));
/** Width as a share of leaf length. */
readonly "width"?: ((number) | (null));
});
readonly "Level": ({
readonly "angle"?: ((number) | (null));
readonly "children"?: ((number) | (null));
readonly "gnarliness"?: ((number) | (null));
readonly "length"?: ((number) | (null));
/** Trunk radius in metres; branch radius as a share of the parent's. */
readonly "radius"?: ((number) | (null));
readonly "sections"?: ((number) | (null));
readonly "segments"?: ((number) | (null));
readonly "start"?: ((number) | (null));
readonly "taper"?: ((number) | (null));
readonly "twist"?: ((number) | (null));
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
readonly "Mirror": ({
readonly "clip": (string);
readonly "name"?: ((string) | (null));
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
readonly "ModelOptions": ({
readonly "animation"?: (((InputDefinitions["Animation"])) | ((null)));
readonly "collider"?: (((InputDefinitions["Collider"])) | ((null)));
readonly "impostor"?: ((boolean) | (null));
readonly "impostorBelow"?: ((boolean) | (null));
readonly "impostorGrid"?: ((number) | (null));
/** Atlas width (grid × frame size) must not exceed 4096 pixels. */
readonly "impostorSize"?: ((number) | (null));
readonly "lodError"?: ((number) | (null));
/** At most eight strictly decreasing fractions beginning at one. */
readonly "lods"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "raycast"?: ((boolean) | (null));
/** Opt-in probe-region skin relaxation (12 passes); absent means off. */
readonly "relaxSkin"?: ((boolean) | (null));
readonly "streamTextures"?: ((boolean) | (null));
});
readonly "Part": ({
readonly "geometry": (InputDefinitions["Geometry"]);
readonly "material"?: ((string) | (null));
readonly "pivot"?: ((string) | (null));
/** Omitted: identity placement. Explicit placements must be nonempty; a
single placement also represents the old part's own TRS, with no XOR. */
readonly "placements"?: ((ReadonlyArray<(InputDefinitions["Placement"])> | (number extends ((InputDefinitions["Placement"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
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
readonly "Pattern": ("auto" | "volume" | "slab") & (string);
readonly "Pivot": ({
/** Previously declared pivot. Positive scale and nonsingular rotation are
model-domain constraints; reflected Transform is not duplicated here. */
readonly "parent"?: ((string) | (null));
readonly "transform"?: (((InputDefinitions["Reflected_og_cook::cook::source_schemas::world::geometry::Transform"])) | ((null)));
});
/** One CSG operand or merged part. The transform is the actual reflected
engine component, as a model part's placement; the geometry is given
as data, not og.render's geometry handle (og.render's GeometryPart). */
readonly "PlacedGeometry": ({
readonly "geometry": (InputDefinitions["Geometry"]);
readonly "mirror"?: (((InputDefinitions["og.MirrorAxis"])) | ((null)));
readonly "transform"?: (((InputDefinitions["Reflected_og_cook::cook::source_schemas::world::geometry::Transform"])) | ((null)));
});
readonly "Placement": ({
/** Reflections bake into geometry with corrected triangle winding. */
readonly "mirror"?: (((InputDefinitions["og.MirrorAxis"])) | ((null)));
readonly "transform"?: (((InputDefinitions["Reflected_og_cook::cook::source_schemas::world::geometry::Transform"])) | ((null)));
});
readonly "Plant": ({
readonly "barkColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
/** Model-space minimum/maximum, metres; ordering is a domain check. */
readonly "bounds"?: ((ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 3 })> & { readonly length: 2 }) | (null));
readonly "branch1"?: (((InputDefinitions["Level"])) | ((null)));
readonly "branch2"?: (((InputDefinitions["Level"])) | ((null)));
readonly "branch3"?: (((InputDefinitions["Level"])) | ((null)));
readonly "branches"?: (ReadonlyArray<(InputDefinitions["Branch"])> | (number extends ((InputDefinitions["Branch"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "flowerGeometry"?: (((InputDefinitions["Geometry"])) | ((null)));
readonly "flowers"?: (((InputDefinitions["Flowers"])) | ((null)));
/** Direction xyz and bending strength. */
readonly "force"?: ((ReadonlyArray<(number)> & { readonly length: 4 }) | (null));
readonly "growth"?: (((InputDefinitions["Growth"])) | ((null)));
readonly "kind"?: (((InputDefinitions["PlantKind"])) | ((null)));
readonly "leafGeometry"?: (((InputDefinitions["Geometry"])) | ((null)));
readonly "leaves"?: (((InputDefinitions["Leaves"])) | ((null)));
readonly "levels"?: ((number) | (null));
readonly "material"?: ((string) | (null));
readonly "path"?: (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 3 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 3 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "seed"?: ((number) | (null));
readonly "trunk"?: (((InputDefinitions["Level"])) | ((null)));
});
readonly "PlantKind": ("oak" | "birch" | "willow" | "pine" | "palm" | "bamboo" | "cactus" | "shrub" | "fern" | "reed" | "daisy" | "tulip") & (string);
readonly "Process": ({
readonly "bake"?: (((InputDefinitions["Bake"])) | ((null)));
readonly "decimate"?: (((InputDefinitions["Decimate"])) | ((null)));
readonly "project"?: (((InputDefinitions["Project"])) | ((null)));
readonly "repair"?: (((InputDefinitions["Repair"])) | ((null)));
readonly "rig"?: (((InputDefinitions["Rig"])) | ((null)));
readonly "transfer"?: (((InputDefinitions["Transfer"])) | ((null)));
readonly "unwrap"?: (((InputDefinitions["Unwrap"])) | ((null)));
});
/** Program material overrides have their own source semantics (sheen and
roughness/emissive maps); they are not the procedural material's field set. */
readonly "ProgramMaterial": ({
readonly "alphaTest"?: ((number) | (null));
readonly "aoMap"?: ((string) | (null));
readonly "aoMapIntensity"?: ((number) | (null));
readonly "clearcoat"?: ((number) | (null));
readonly "clearcoatRoughness"?: ((number) | (null));
readonly "color"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "doubleSided"?: ((boolean) | (null));
readonly "emissive"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "emissiveIntensity"?: ((number) | (null));
readonly "emissiveMap"?: ((string) | (null));
readonly "iridescence"?: ((number) | (null));
readonly "map"?: ((string) | (null));
readonly "metalness"?: ((number) | (null));
readonly "name": (string);
readonly "normalMap"?: ((string) | (null));
readonly "normalScale"?: ((number) | (null));
readonly "opacity"?: ((number) | (null));
readonly "roughness"?: ((number) | (null));
readonly "roughnessMap"?: ((string) | (null));
readonly "sheen"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "sheenRoughness"?: ((number) | (null));
readonly "transmission"?: ((number) | (null));
readonly "transparent"?: ((boolean) | (null));
});
readonly "ProgramModel": ({
readonly "atlas"?: ((number) | (null));
readonly "conform"?: (((InputDefinitions["Conform"])) | ((null)));
readonly "materials"?: (ReadonlyArray<(InputDefinitions["ProgramMaterial"])> | (number extends ((InputDefinitions["ProgramMaterial"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "options"?: (((InputDefinitions["ModelOptions"])) | ((null)));
readonly "params"?: (Readonly<Record<string, (number)>>);
readonly "process"?: (((InputDefinitions["Process"])) | ((null)));
readonly "program": (InputDefinitions["ContentRef"]);
});
readonly "Project": ({
readonly "padding"?: ((number) | (null));
readonly "size"?: ((number) | (null));
readonly "views": (ReadonlyArray<(InputDefinitions["View"])> | (number extends ((InputDefinitions["View"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "Projection": (((({
readonly "fov": (number);
readonly "kind": ("perspective") & (string);
})) & { readonly "ortho"?: never; }) | ((({
readonly "kind": ("orthographic") & (string);
readonly "ortho": (number);
})) & { readonly "fov"?: never; }));
readonly "Reflected_og_cook::cook::source_schemas::world::geometry::Transform": ({
/** The position, as three.js Object3D.position. */
readonly "position"?: (ReadonlyArray<(number)> & { readonly length: 3 });
/** The rotation, as three.js Object3D.quaternion. */
readonly "quaternion"?: (ReadonlyArray<(number)> & { readonly length: 4 });
/** The scale, as three.js Object3D.scale. */
readonly "scale"?: (ReadonlyArray<(number)> & { readonly length: 3 });
});
readonly "Repair": ({
readonly "floaterFraction"?: ((number) | (null));
readonly "floaters"?: ((number) | (null));
readonly "fuse"?: ((boolean) | (null));
readonly "holeEdges"?: ((number) | (null));
readonly "holesThrough"?: ((boolean) | (null));
readonly "minEdge"?: ((number) | (null));
readonly "nonManifold"?: ((boolean) | (null));
readonly "thicken"?: ((number) | (null));
readonly "weld"?: ((number) | (null));
readonly "weldAll"?: ((boolean) | (null));
});
readonly "Rig": (((({
readonly "kind": ("auto") & (string);
})) & { readonly "joints"?: never; }) | (({
readonly "joints": (ReadonlyArray<(InputDefinitions["Joint"])> | (number extends ((InputDefinitions["Joint"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "kind": ("joints") & (string);
})));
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
readonly "Style": ("voronoi" | "concrete" | "brick" | "wood" | "glass") & (string);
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
readonly "Transfer": ({
readonly "padding"?: ((number) | (null));
readonly "size"?: ((number) | (null));
readonly "source": (InputDefinitions["ContentRef"]);
});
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
readonly "Unwrap": ({
readonly "angle"?: ((number) | (null));
readonly "conformal"?: ((boolean) | (null));
readonly "padding"?: ((number) | (null));
readonly "resolution"?: ((number) | (null));
readonly "seams"?: ((boolean) | (null));
readonly "shared"?: ((boolean) | (null));
});
readonly "View": ({
/** Square RGBA source; actual dimensions/decoding are input-domain checks. */
readonly "image": (string);
readonly "position": (ReadonlyArray<(number)> & { readonly length: 3 });
readonly "projection": (InputDefinitions["Projection"]);
readonly "target": (ReadonlyArray<(number)> & { readonly length: 3 });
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
Missing normals are computed, as three.js computeVertexNormals (area-weighted: shared vertices shade smooth, an unindexed geometry flat), split at creases sharper than `crease`; missing tangents are generated when a normal map needs them. An unindexed geometry whose vertex count is not a multiple of three has no triangles: it draws nothing as an og.Mesh and is a vertex set for og.Lines and og.Points. */
readonly "og.BufferGeometryDesc": ({
/** Linear vertex colours, r g b or r g b a per vertex, multiplied into the material's colour (three.js `color` with vertexColors); null is white. */
readonly "colors"?: (((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))) | ((null)));
/** With normals null, the angle past which faces sharing a vertex shade apart (three.js toCreasedNormals): the vertex is copied once per side, so facets and cut edges read sharp. 0 smooths every shared vertex (computeVertexNormals). Creasing changes the vertex count and order. */
readonly "crease"?: (number);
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
/** A rock as stone breaks, built by exact plane cuts (the fracture kernel's): a faceted ellipsoid blank cut to the anisotropic Voronoi cell of its centre (joints long across the bedding, short through it), flat beds top and bottom, stepped ledges notched out of its upper layers, chips of varied size off its edges, then tessellated linearly and roughened by noise squeezed across the bedding. Its facets shade sharp (normals split at `crease`). It rests at y 0 on its bottom bed, centred in x and z; uvs are a box projection in metres. The same desc gives the same bytes on every host. */
readonly "og.RockGeometryDesc": ({
/** How much shorter the Voronoi cells are through the bedding than across it: 0 isotropic, 0.8 slabby. */
readonly "anisotropy"?: (number);
/** The largest chip, as a share of its least size. */
readonly "chipSize"?: (number);
/** Chips taken off its edges and corners, their sizes over a power law. */
readonly "chips"?: (number);
/** Faces meeting at more than this shade apart. */
readonly "crease"?: (number);
/** Linear tessellation levels under the noise, four times the triangles each. */
readonly "detail"?: (number);
/** How far the bedding tilts against the blank's own axes: the rock rests on its bottom bed, so this leans its shape, joints and ledges against the level layers. */
readonly "dip"?: (number);
/** Whether og.render.updateGeometry may rewrite it later. */
readonly "dynamic"?: (boolean);
/** Voronoi neighbours round its centre: the joint faces it may have. */
readonly "facets"?: (number);
/** How far the deepest ledge cuts in, as a share of its width. */
readonly "ledgeDepth"?: (number);
/** Stepped ledges notched out of its upper layers. */
readonly "ledges"?: (number);
/** Register it as a physics mesh too. */
readonly "physics"?: (boolean);
/** The bedding noise's height, as a share of its least size. */
readonly "relief"?: (number);
/** Picks another rock of the same desc. */
readonly "seed"?: (number);
/** The ellipsoid it is cut from: width, height and depth. */
readonly "size"?: (InputDefinitions["og.Vector3"]);
/** The azimuth the bedding dips toward. */
readonly "strike"?: (number);
/** How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping). */
readonly "uvRepeat"?: (InputDefinitions["og.Vector2"]);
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
