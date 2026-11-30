<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-scatter"></a>
### `file:scatter`

Copies of models and prefabs: at given points and placed by rules (density from the ground's fields, variable-radius Poisson, species by priority and footprint, clusters, exclusions, alignment; the kernel of og.procgen.place) with hand edits over them, optionally on a terrain. They cook to an instance set of 32 bytes a copy (`<id>#instances`), drawn, collided with or spawned per kind. Array counts, field names, terrain surface and holes are checked when the scatter is expanded.

Also known as: place trees, scatter objects, foliage placement, forest, rocks on terrain, instances on the ground, procedural placement, populate a world, Poisson scatter, rule-based placement, species, density by slope, exclusion zones, Unreal PCG, Houdini scatter, erase trees in an area, pin an instance, hand-placed props

#### Example: `content/scatter/pines.ts`

A worked example `og api gen` cooks: `base/scatter/pines` (scatter, 3 cooked outputs).

```ts
import { file, ref } from "@origingame/engine/author";

// Pines on the island's gentle ground, 8 to 14 m apart, gathered into
// stands and kept off the shore, each with a trunk collider, mostly young
// and each its own shade of green; young pines
// after them in sparser stands on the steeper slopes above the sea, clear
// of the trunks; and seedlings on the grass layer, placed near the camera on the GPU from a cooked density map;
// the camp the terrain levels is kept clear and one pine is pinned by hand.
export default file.scatter({
  kinds: [
    {
      target: { kind: "model", asset: ref("base/models/pine") },
      role: "collide",
      collider: { shape: "cylinder", radius: 0.4, height: 6, offset: [0, 3, 0] },
      distance: 600,
      colorVariation: 0.2,
      hueVariation: 0.3,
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
      minScale: 0.6, maxScale: 1.4, scaleSkew: 0.8,
    },
    {
      kind: 1,
      seed: 6,
      radius: 5,
      density: [
        { field: "slope", min: 20, max: 60, fade: 5 },
        { field: "height", min: 3, max: 400, fade: 2 },
      ],
      clusterScale: 30,
      clusterThreshold: 0.55,
      align: 0.2,
      minScale: 0.3, maxScale: 0.6,
    },
    {
      kind: 1,
      seed: 7,
      radius: 2,
      footprint: 1,
      density: [{ field: "layer0", min: 0.6, max: 1, fade: 0.2 }],
      minScale: 0.08, maxScale: 0.15,
      gpu: true,
    },
  ],
  // Hand edits over the placed copies, in metres about the island's
  // centre: the camp kept clear, and one pine pinned beside it.
  edits: [
    { kind: "exclude", area: { kind: "circle", centre: { x: -20, y: 10 }, radius: 14 } },
    {
      kind: "pin", clear: 6,
      pins: [{ position: { x: -6, y: 0, z: 18 }, quaternion: { x: 0, y: 0.38, z: 0, w: 0.92 }, scale: 1.2, kind: 0 }],
    },
  ],
});
```

Checked `file["scatter"](input)` declaration from `@origingame/engine/author`.

```ts
/** Copies of models and prefabs: at given points and placed by rules
(density from the ground's fields, variable-radius Poisson, species
by priority and footprint, clusters, exclusions, alignment; the
kernel of og.procgen.place) with hand edits over them, optionally
on a terrain. They cook to an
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
/** Hand edits over the copies the layers placed, in order
(og.procgen.place's PlaceEdit): erase the copies inside
(`exclude`) or outside (`include`) an area, or `pin` copies
placed by hand, clearing placed ones around them. x and z are
metres about the terrain's (or the area's) centre, so the edits
hold when the seed, the layers or the terrain change. */
readonly "edits"?: ((ReadonlyArray<(InputDefinitions["og.PlaceEdit"])> | (number extends ((InputDefinitions["og.PlaceEdit"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** What the copies are, by index (a point's or layer's `kind`). */
readonly "kinds": (ReadonlyArray<(InputDefinitions["ScatterKind"])> | (number extends ((InputDefinitions["ScatterKind"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Copies placed by rules over the terrain (`project`) or `area`. */
readonly "layers"?: ((ReadonlyArray<(InputDefinitions["ScatterLayer"])> | (number extends ((InputDefinitions["ScatterLayer"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Copies at given places. */
readonly "points"?: ((ReadonlyArray<(InputDefinitions["ScatterPoints"])> | (number extends ((InputDefinitions["ScatterPoints"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "project"?: (((InputDefinitions["ContentRef"])) | ((null)));
/** Surfaces swept along the projected terrain's roads and copies
laid along them. */
readonly "roads"?: (((InputDefinitions["ScatterRoads"])) | ((null)));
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
/** Instances laid along a spline: posts, lamps, rocks, kerb stones; with `stretch`, a panel between each two stations (a fence's rails, a wall's run). */
readonly "ScatterAlong": ({
/** The chance each is kept. */
readonly "chance"?: (number);
/** Which way they face. */
readonly "facing"?: (InputDefinitions["og.SplineFacing"]);
/** Distance along the line the first stands at. */
readonly "from"?: (number);
/** How far each moves along the line at random (half of it either way). */
readonly "jitter"?: (number);
/** Their kind, 0 to 65535. */
readonly "kind"?: (number);
/** How far each moves across the line at random (half of it either way). */
readonly "lateralJitter"?: (number);
/** How far they lean with the ground: 0 upright, 1 along its normal. */
readonly "lean"?: (number);
/** The largest uniform scale. */
readonly "maxScale"?: (number);
/** The smallest uniform scale. */
readonly "minScale"?: (number);
/** Lateral offsets, right positive: each station lays one at each (none: one on the line). */
readonly "offsets"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** all (the default), ground (off bridges) or bridge (only on
bridges, at the road's height). */
readonly "on"?: (((InputDefinitions["ScatterRoadOn"])) | ((null)));
/** Stand on the ground; otherwise at the line's heights (a bridge's railing). */
readonly "onGround"?: (boolean);
/** The stream's seed: `world.resource(og.Rng)`'s value `.fork("lamps").seed`. */
readonly "seed"?: (number);
/** Distance ranges along the line [from, to] laid nothing in. */
readonly "skip"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Metres between two along the line. */
readonly "spacing"?: (number);
/** A panel's length along its own +Z: each is laid at the middle of two stations, stretched and pitched along their chord. 0: posts. */
readonly "stretch"?: (number);
/** Bits every one carries. */
readonly "tags"?: (number);
/** Distance along the line they stop at; 0 its end. */
readonly "to"?: (number);
});
/** A band of one of PlaceDesc.fields: 1 from `min` to `max`, falling linearly to 0 over `fade` past either end. */
readonly "ScatterBand": ({
/** How far past either end it fades out; 0 is a hard edge. */
readonly "fade"?: (number);
readonly "field": (InputDefinitions["ScatterField"]);
/** Where it ends. */
readonly "max"?: (number);
/** Where the band starts. */
readonly "min"?: (number);
});
/** A primitive at each copy, scaled with it (og.Collider's fields). */
readonly "ScatterCollider": ({
readonly "height"?: ((number) | (null));
readonly "offset"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "radius"?: ((number) | (null));
readonly "shape": (InputDefinitions["ScatterShape"]);
readonly "size"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
});
/** Where a PlaceLayer places nothing. Points are world x and z (a Vector2's y is z), in metres. */
readonly "ScatterExclusion": ({
readonly "field"?: (((InputDefinitions["ScatterField"])) | ((null)));
/** What it keeps clear. */
readonly "kind"?: (InputDefinitions["og.PlaceExclusionKind"]);
/** circle: its centre; polygon: its corners; path: its points. */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** circle: its radius; path: its width. */
readonly "size"?: (number);
/** mask: clear where the field is at least this. */
readonly "threshold"?: (number);
});
readonly "ScatterField": ("height" | "slope" | "convexity" | "water" | "scree" | "apron" | "plots" | "layer0" | "layer1" | "layer2" | "layer3" | "layer4" | "layer5" | "layer6" | "layer7" | "layer8" | "layer9" | "layer10" | "layer11" | "layer12" | "layer13" | "layer14" | "layer15") & (string);
/** One kind of copy: what it is and what it is at run time. */
readonly "ScatterKind": ({
/** Whether drawn copies cast shadows (default true). */
readonly "castShadows"?: ((boolean) | (null));
/** The shape a collide kind's copies stand, in the model's space. */
readonly "collider"?: (((InputDefinitions["ScatterCollider"])) | ((null)));
/** How much each drawn copy's brightness varies, as
og.TerrainScatter.colorVariation (default 0). */
readonly "colorVariation"?: ((number) | (null));
/** How far from the camera drawn copies show (default 200). */
readonly "distance"?: ((number) | (null));
/** How far each drawn copy's colour turns warmer or cooler, as
og.TerrainScatter.hueVariation (default 0). */
readonly "hueVariation"?: ((number) | (null));
/** draw (the default; a model): drawn only, by og.TerrainScatter.
collide (a model): drawn, and `collider` stands at each copy.
entity: each copy a scene entity of the target. */
readonly "role"?: (((InputDefinitions["ScatterRole"])) | ((null)));
/** How much og.Wind sways drawn copies, as og.TerrainScatter.sway:
0 still (the default: rocks, lamps, furniture), 1 as it blows
(grass, leaves). */
readonly "sway"?: ((number) | (null));
readonly "target": (InputDefinitions["ScatterTarget"]);
});
/** One species for og.procgen.place: what it places and by which rules. Every number is the game's; a zero leaves its rule off. */
readonly "ScatterLayer": ({
/** How far its instances lean with the ground: 0 upright, 1 along its normal. */
readonly "align"?: (number);
/** The size of the patches clusterThreshold gathers instances into. */
readonly "clusterScale"?: (number);
/** Gathers its instances into patches, as og.TerrainScatter.noiseThreshold does: kept only where a smooth noise of clusterScale patches (0 to 1, about half of it past 0.5) rises past this, thinning over a short band at the edge. 0: everywhere. */
readonly "clusterThreshold"?: (number);
/** Kept with the probability of the product of these bands. */
readonly "density"?: ((ReadonlyArray<(InputDefinitions["ScatterBand"])> | (number extends ((InputDefinitions["ScatterBand"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "exclude"?: ((ReadonlyArray<(InputDefinitions["ScatterExclusion"])> | (number extends ((InputDefinitions["ScatterExclusion"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** How far its instances keep from those of every layer placed before it: the larger of the two footprints (trees placed first keep rocks from their trunks). */
readonly "footprint"?: (number);
/** Place near the camera on the GPU instead of cooking instances
(grass, flowers, pebbles): a draw kind over `project`. The cook
writes a density map (`<id>#density-<n>`, the layer's n) that
gives this layer's copies per square metre, calibrated to the
CPU placement, clear of the instance layers' copies by the
larger footprint; an instance layer placed after it keeps as
clear of every sample where its map is above 0. The copies
stand on og.TerrainScatter's jittered grid, so they keep no
radius apart and are not these Poisson points. */
readonly "gpu"?: ((boolean) | (null));
/** Its instances' kind, 0 to 65535: what the game draws, collides with or spawns for them. */
readonly "kind"?: (number);
/** The least distance where radiusField is 1, radius where it is 0; 0: radius everywhere. At least radius. */
readonly "maxRadius"?: (number);
/** The largest instance's uniform scale. */
readonly "maxScale"?: (number);
/** The smallest instance's uniform scale. */
readonly "minScale"?: (number);
/** Layers of a higher priority are placed first; equal priorities in list order. */
readonly "priority"?: (number);
/** The least distance between two of its instances (two keep apart by the larger of theirs). */
readonly "radius"?: (number);
/** The field (0 to 1) that moves the least distance from radius to
maxRadius. */
readonly "radiusField"?: (((InputDefinitions["ScatterField"])) | ((null)));
/** Poisson rounds: each fills the gaps the last left. 8 fills about as tight as og.procgen.poissonDisk. */
readonly "rounds"?: (number);
/** The field (0 to 1) that grades the instances' sizes from
minScale (0) to maxScale (1). */
readonly "scaleField"?: (((InputDefinitions["ScatterField"])) | ((null)));
/** How far each axis's scale strays from the uniform one, as a share either way (0: uniform): flatter, longer and squatter stones. */
readonly "scaleJitter"?: (number);
/** How their scales lean between minScale and maxScale: 0 evenly; above 0 most stand small and a few large, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large. */
readonly "scaleSkew"?: (number);
/** The stream's seed: `world.resource(og.Rng)`'s value `.fork("pines").seed`. */
readonly "seed"?: (number);
/** How deep each instance is set into the ground, as a share of its height scale times one plus the ground's gradient: a stone bedded in a slope shows no gap under its downhill side. */
readonly "sink"?: (number);
/** Bits every one of its instances carries. */
readonly "tags"?: (number);
/** The most each instance leans from the up it is aligned to, at a random bearing: a stone on its side, a tree's lean. */
readonly "tilt"?: (number);
});
/** Copies of one kind at given places. */
readonly "ScatterPoints": ({
readonly "kind": (number);
readonly "positions": (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** One xyzw quaternion per position; normalized by domain expansion. */
readonly "quaternions"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "scales"?: ((ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
});
readonly "ScatterRoadOn": ("all" | "ground" | "bridge") & (string);
/** What a scatter lays on the roads its projected terrain's roads
stages laid: each road's surface as strips of a cross-section, one
material each, swept along it at the road's own heights and closed
by sides and an underside 1 m down into the ground (one model,
`<id>#roads`, an entity `roads` places, and the same solid as a
trimesh og.Collider, `<id>#roads-collision`, which bridges' decks
share), and copies along each road (lamps, posts, kerb stones):
draw and collide kinds into the scatter's instances, entity kinds
as scene entities. The terrain's roads section levels the ground
under the road to one base `depth` under it across its `width`
and `shoulder`; the strips stand on that base, so keep them within
width / 2 + shoulder of the centre line, end the outermost at
`-depth` (the levelled ground) so no edge stands over it, and make
the carriageway as wide as the section's `width`. Two roads cross
at a junction, so give the carriageway a higher `y` than the
verges: it stays on top. */
readonly "ScatterRoads": ({
/** og.procgen.splineAlong's desc for each road: `kind` is the
scatter's kind (a draw or collide kind's copies join the
instances; an entity kind's are scene entities, such as a lamp
prefab carrying its og.PointLight), `seed` forks per road. */
readonly "along"?: ((ReadonlyArray<(InputDefinitions["ScatterAlong"])> | (number extends ((InputDefinitions["ScatterAlong"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** Whether the surface casts shadows (default false). */
readonly "castShadows"?: ((boolean) | (null));
/** The material library (`file.materials`) the strips name their
materials from: a material's `tile` is the metres one texture
covers across and along the road. */
readonly "materials": (InputDefinitions["ContentRef"]);
readonly "strips": (ReadonlyArray<(InputDefinitions["ScatterStrip"])> | (number extends ((InputDefinitions["ScatterStrip"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "ScatterRole": ("draw" | "collide" | "entity") & (string);
readonly "ScatterShape": ("box" | "sphere" | "capsule" | "cylinder" | "cone") & (string);
/** One strip of a road's cross-section and its material. */
readonly "ScatterStrip": ({
/** Metres every point stands above its profile's, against
z-fighting with the levelled ground (default 0.03). */
readonly "lift"?: ((number) | (null));
/** A material of the library, by name. */
readonly "material": (string);
/** Lay it again mirrored across the centre line (a verge either
side). */
readonly "mirror"?: ((boolean) | (null));
/** Where along the road it is laid (default all). */
readonly "on"?: (((InputDefinitions["ScatterRoadOn"])) | ((null)));
/** Its points, left to right seen along the road: metres right of
the centre line and up from the road's line (a point given
twice is a hard edge, a kerb's face). It is closed down to a
metre under the road's line into a solid; a profile whose last
point is its first is a solid already and is swept as drawn,
clockwise seen along the road (a coping, a deck's boards). */
readonly "profile": (ReadonlyArray<(ReadonlyArray<(number)> & { readonly length: 2 })> | (number extends ((ReadonlyArray<(number)> & { readonly length: 2 })) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
});
readonly "ScatterTarget": ((({
readonly "asset": (InputDefinitions["ContentRef"]);
readonly "kind": ("model") & (string);
})) | (({
readonly "asset": (InputDefinitions["ContentRef"]);
readonly "kind": ("prefab") & (string);
})));
/** An outline in metres along x and z (a Vector2's y is z): about a terrain's centre in a terrain edit, in the world frame in a placement edit. */
readonly "og.EditShape": ({
/** circle: its centre. */
readonly "centre"?: (InputDefinitions["og.Vector2"]);
/** What it outlines. */
readonly "kind"?: (InputDefinitions["og.EditShapeKind"]);
/** polygon: its corners; path: its points. */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** circle: its radius. */
readonly "radius"?: (number);
/** path: its full width. */
readonly "width"?: (number);
});
/** What an EditShape outlines. */
readonly "og.EditShapeKind": ("circle" | "polygon" | "path") & (string);
/** A band of one of PlaceDesc.fields: 1 from `min` to `max`, falling linearly to 0 over `fade` past either end. */
readonly "og.PlaceBand": ({
/** How far past either end it fades out; 0 is a hard edge. */
readonly "fade"?: (number);
/** The field: its index in PlaceDesc.fields. */
readonly "field"?: (number);
/** Where it ends. */
readonly "max"?: (number);
/** Where the band starts. */
readonly "min"?: (number);
});
/** A hand edit over placed copies, run after every layer is placed and in order, each over what the edits before it left. Edits never move the copies they keep, and each reads only a copy's own position, so tiles agree. */
readonly "og.PlaceEdit": (((({
/** The area, in the world frame. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
readonly "kind": ("exclude");
/** The kinds it erases; empty, every kind. */
readonly "kinds"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "clear"?: never; readonly "pins"?: never; }) | ((({
/** The area, in the world frame. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
readonly "kind": ("include");
/** The kinds it erases; empty, every kind. */
readonly "kinds"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "clear"?: never; readonly "pins"?: never; }) | (({
/** An area whose placed copies it replaces with the pins (a hand-dressed clearing); absent, none. */
readonly "area"?: (((InputDefinitions["og.EditShape"])) | ((null)));
/** Metres around each pin kept clear of placed copies. */
readonly "clear"?: (number);
readonly "kind": ("pin");
/** The kinds it erases; empty, every kind. */
readonly "kinds"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The copies. */
readonly "pins"?: (ReadonlyArray<(InputDefinitions["og.PlacePin"])> | (number extends ((InputDefinitions["og.PlacePin"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})));
/** Where a PlaceLayer places nothing. Points are world x and z (a Vector2's y is z), in metres. */
readonly "og.PlaceExclusion": ({
/** mask: the field, its index in PlaceDesc.fields. */
readonly "field"?: (number);
/** What it keeps clear. */
readonly "kind"?: (InputDefinitions["og.PlaceExclusionKind"]);
/** circle: its centre; polygon: its corners; path: its points. */
readonly "points"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** circle: its radius; path: its width. */
readonly "size"?: (number);
/** mask: clear where the field is at least this. */
readonly "threshold"?: (number);
});
/** What a PlaceExclusion keeps clear. */
readonly "og.PlaceExclusionKind": ("mask" | "circle" | "polygon" | "path") & (string);
/** One species for og.procgen.place: what it places and by which rules. Every number is the game's; a zero leaves its rule off. */
readonly "og.PlaceLayer": ({
/** How far its instances lean with the ground: 0 upright, 1 along its normal. */
readonly "align"?: (number);
/** The size of the patches clusterThreshold gathers instances into. */
readonly "clusterScale"?: (number);
/** Gathers its instances into patches, as og.TerrainScatter.noiseThreshold does: kept only where a smooth noise of clusterScale patches (0 to 1, about half of it past 0.5) rises past this, thinning over a short band at the edge. 0: everywhere. */
readonly "clusterThreshold"?: (number);
/** Its density, the product of these bands (none: 1 everywhere): a candidate is kept with that probability, so 1 fills as tight as the radius allows. */
readonly "density"?: (ReadonlyArray<(InputDefinitions["og.PlaceBand"])> | (number extends ((InputDefinitions["og.PlaceBand"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Where it places nothing. */
readonly "exclude"?: (ReadonlyArray<(InputDefinitions["og.PlaceExclusion"])> | (number extends ((InputDefinitions["og.PlaceExclusion"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** How far its instances keep from those of every layer placed before it: the larger of the two footprints (trees placed first keep rocks from their trunks). */
readonly "footprint"?: (number);
/** Its instances' kind, 0 to 65535: what the game draws, collides with or spawns for them. */
readonly "kind"?: (number);
/** The least distance where radiusField is 1, radius where it is 0; 0: radius everywhere. At least radius. */
readonly "maxRadius"?: (number);
/** The largest instance's uniform scale. */
readonly "maxScale"?: (number);
/** The smallest instance's uniform scale. */
readonly "minScale"?: (number);
/** Layers of a higher priority are placed first; equal priorities in list order. */
readonly "priority"?: (number);
/** The least distance between two of its instances (two keep apart by the larger of theirs). */
readonly "radius"?: (number);
/** The field (its index in PlaceDesc.fields, 0 to 1) that moves the least distance from radius to maxRadius. */
readonly "radiusField"?: (((number)) | ((null)));
/** Poisson rounds: each fills the gaps the last left. 8 fills about as tight as og.procgen.poissonDisk. */
readonly "rounds"?: (number);
/** The field (its index in PlaceDesc.fields, 0 to 1) grading their sizes from minScale (0) to maxScale (1): three quarters the field, a quarter each one's own draw. A minScale above maxScale grades the other way (scree's largest blocks at an apron's toe). None: the draw alone. */
readonly "scaleField"?: (((number)) | ((null)));
/** How far each axis's scale strays from the uniform one, as a share either way (0: uniform): flatter, longer and squatter stones. */
readonly "scaleJitter"?: (number);
/** How their scales lean between minScale and maxScale: 0 evenly; above 0 most stand small and a few large, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large. */
readonly "scaleSkew"?: (number);
/** The stream's seed: `world.resource(og.Rng)`'s value `.fork("pines").seed`. */
readonly "seed"?: (number);
/** How deep each instance is set into the ground, as a share of its height scale times one plus the ground's gradient: a stone bedded in a slope shows no gap under its downhill side. */
readonly "sink"?: (number);
/** Bits every one of its instances carries. */
readonly "tags"?: (number);
/** The most each instance leans from the up it is aligned to, at a random bearing: a stone on its side, a tree's lean. */
readonly "tilt"?: (number);
});
/** A copy placed by hand: it stands at x and z on the ground, keeps its turn and scale, and holds when the seed or the layers change. */
readonly "og.PlacePin": ({
/** Its kind, 0 to 65535. */
readonly "kind"?: (number);
/** World x and z; y is metres above the ground there (0 stands on it). */
readonly "position"?: (InputDefinitions["og.Vector3"]);
/** Its rotation, as is (not leant with the ground). */
readonly "quaternion"?: (InputDefinitions["og.Quaternion"]);
/** Its uniform scale. */
readonly "scale"?: (number);
/** Its bits. */
readonly "tags"?: (number);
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
/** Instances laid along a spline: posts, lamps, rocks, kerb stones; with `stretch`, a panel between each two stations (a fence's rails, a wall's run). */
readonly "og.SplineAlongDesc": ({
/** The chance each is kept. */
readonly "chance"?: (number);
/** Which way they face. */
readonly "facing"?: (InputDefinitions["og.SplineFacing"]);
/** Distance along the line the first stands at. */
readonly "from"?: (number);
/** How far each moves along the line at random (half of it either way). */
readonly "jitter"?: (number);
/** Their kind, 0 to 65535. */
readonly "kind"?: (number);
/** How far each moves across the line at random (half of it either way). */
readonly "lateralJitter"?: (number);
/** How far they lean with the ground: 0 upright, 1 along its normal. */
readonly "lean"?: (number);
/** The largest uniform scale. */
readonly "maxScale"?: (number);
/** The smallest uniform scale. */
readonly "minScale"?: (number);
/** Lateral offsets, right positive: each station lays one at each (none: one on the line). */
readonly "offsets"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Stand on the ground; otherwise at the line's heights (a bridge's railing). */
readonly "onGround"?: (boolean);
/** The stream's seed: `world.resource(og.Rng)`'s value `.fork("lamps").seed`. */
readonly "seed"?: (number);
/** Distance ranges along the line [from, to] laid nothing in. */
readonly "skip"?: (ReadonlyArray<(InputDefinitions["og.Vector2"])> | (number extends ((InputDefinitions["og.Vector2"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Metres between two along the line. */
readonly "spacing"?: (number);
/** A panel's length along its own +Z: each is laid at the middle of two stations, stretched and pitched along their chord. 0: posts. */
readonly "stretch"?: (number);
/** Bits every one carries. */
readonly "tags"?: (number);
/** Distance along the line they stop at; 0 its end. */
readonly "to"?: (number);
});
/** Which way an instance laid along a spline faces (its +Z). */
readonly "og.SplineFacing": ("along" | "outward" | "inward" | "random") & (string);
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
