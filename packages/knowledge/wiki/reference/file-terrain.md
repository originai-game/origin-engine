<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-terrain"></a>
### `file:terrain`

A terrain's source, generation (with its edit layers) and material declarations. Sample counts, ascending bands, channels and layer indices remain domain validation; this does not run the terrain cooker.

Also known as: generate terrain, river generation, drainage, procedural terrain, heightmap, mountains, valleys, hills, island, fluvial erosion, stream power, hydraulic erosion, thermal erosion, rivers, lakes, sea, shore, biomes, materials, terrain texturing, landscape, world generation, Unity Terrain, Gaea, World Machine, terrain edit layer, sculpt, flatten a building pad, paint terrain, hand edits that survive regeneration

#### Example: `content/terrain/island.ts`

A worked example `og api gen` cooks: `base/terrain/island` (terrain, 1 cooked output).

```ts
import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, lakes and rivers where the drainage
// gathers (channels carved with banks), and three layers placed by slope
// and the distance to water, the edges broken up by noise (grass on the
// flats, rock on the cliffs, wet earth along the banks), with two edit
// layers of hand edits laid over it.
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
      // Hand edits in metres about the island's centre, so they hold when
      // the seed or the stages above change: a level camp at the ground's
      // own height with its edge smoothed, before the water drains over it.
      {
        kind: "edit",
        mask: { minHeight: 1 },
        edits: [
          { kind: "flatten", area: { kind: "circle", centre: { x: -20, y: 10 }, radius: 9 }, falloff: 8 },
          { kind: "smooth", area: { kind: "circle", centre: { x: -20, y: 10 }, radius: 17 }, radius: 3, strength: 0.6 },
        ],
      },
      { kind: "water", source: 4000, width: 2, bank: 2 },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 28, fade: 4, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 28, max: 90, fade: 4, breakup: 4 }] },
        { layer: 2, bands: [{ input: "water", max: 2, fade: 2, breakup: 1 }, { input: "slope", max: 35, fade: 4 }] },
      ] },
      // A rock trail painted from the camp down to the shore, over the
      // materials' layers.
      {
        kind: "edit",
        edits: [
          {
            kind: "paint", layer: 1, falloff: 1.5,
            area: { kind: "path", points: [{ x: -20, y: 10 }, { x: -45, y: 40 }, { x: -70, y: 85 }], width: 2.5 },
          },
        ],
      },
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
/** A terrain's source, generation (with its edit layers) and material
declarations. Sample counts, ascending bands, channels and layer indices
remain domain validation; this does not run the terrain cooker. */
export type Input = ({
readonly "castShadows"?: ((boolean) | (null));
readonly "collision"?: ((boolean) | (null));
/** RGBA control images, one per four layers. Exclusive with a materials stage. */
readonly "control"?: ((ReadonlyArray<(string)> | (number extends ((string)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
/** The heightfield og.procgen.heightmap makes: samples, size, seed, sea,
an optional noise source and the stages, in order, among them edit
layers (`{ kind: "edit", edits: [...] }`: raise, flatten, smooth,
stamp, paint, hole and fill in metres about the terrain's centre,
kept when the seed or an earlier stage changes). Absent, `source`'s
samples are the terrain as they are. */
readonly "generate"?: (((InputDefinitions["og.TerrainDesc"])) | ((null)));
readonly "heightBlend"?: ((number) | (null));
/** Raw hole image relative to the owning module: black/transparent cuts cells. */
readonly "holes"?: ((string) | (null));
/** Up to sixteen material layers, each naming its own textures. */
readonly "layers"?: ((ReadonlyArray<(InputDefinitions["TerrainLayerInput"])> | (number extends ((InputDefinitions["TerrainLayerInput"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never)) | (null));
readonly "lod"?: (((InputDefinitions["TerrainLod"])) | ((null)));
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
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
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
readonly "TerrainLayerInput": ({
readonly "albedo"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "altitude"?: ((ReadonlyArray<(number)> & { readonly length: 2 }) | (null));
readonly "altitudeFade"?: ((number) | (null));
readonly "antiTiling"?: ((number) | (null));
readonly "cellVariation"?: ((number) | (null));
readonly "color"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "cover"?: ((number) | (null));
readonly "detail"?: ((number) | (null));
readonly "detailStrength"?: ((number) | (null));
readonly "displacement"?: ((number) | (null));
readonly "far"?: ((number) | (null));
readonly "farDistance"?: ((number) | (null));
readonly "heightContrast"?: ((number) | (null));
readonly "macroColor"?: ((ReadonlyArray<(number)> & { readonly length: 3 }) | (null));
readonly "macroVariation"?: ((number) | (null));
readonly "normal"?: (((InputDefinitions["ContentRef"])) | ((null)));
readonly "normalStrength"?: ((number) | (null));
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
/** Which way a flatten moves the ground. */
readonly "og.EditFlattenSide": ("both" | "up" | "down") & (string);
/** Where an edit layer acts: inside any of its areas (everywhere with none), or outside them all when inverted, times bands of the height and slope of the ground the layer receives. */
readonly "og.EditMaskDesc": ({
/** The areas; empty, everywhere. */
readonly "areas"?: (ReadonlyArray<(InputDefinitions["og.EditShape"])> | (number extends ((InputDefinitions["og.EditShape"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Metres beyond each area's outline over which it eases out. */
readonly "falloff"?: (number);
/** Metres past either height over which it fades out. */
readonly "heightFade"?: (number);
/** Acts outside the areas instead. */
readonly "invert"?: (boolean);
/** The highest height it acts on. */
readonly "maxHeight"?: (number);
/** The steepest slope it acts on. */
readonly "maxSlope"?: (number);
/** The lowest height it acts on. */
readonly "minHeight"?: (number);
/** The gentlest slope it acts on. */
readonly "minSlope"?: (number);
/** Degrees past either slope over which it fades out. */
readonly "slopeFade"?: (number);
});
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
/** How a stamp's heights meet the ground. */
readonly "og.EditStampBlend": ("add" | "raise" | "lower" | "replace") & (string);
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
readonly "og.MaterialInput": ("height" | "slope" | "convexity" | "wetness" | "moisture" | "flow" | "exposure" | "noise" | "water" | "talus") & (string);
/** One material rule: layer `layer` painted with `weight` times every band. A sample's layers take each rule's share of all the rules that reach it. */
readonly "og.MaterialRuleDesc": ({
/** Its conditions; none paints everywhere. */
readonly "bands"?: (ReadonlyArray<(InputDefinitions["og.MaterialBand"])> | (number extends ((InputDefinitions["og.MaterialBand"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** The terrain layer it paints (0 to 15). */
readonly "layer"?: (number);
/** Its weight against the other rules. */
readonly "weight"?: (number);
});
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
/** The greatest rise per metre of a routed road (0.08 is 8 %); a road given in `paths` follows the ground's. */
readonly "grade"?: (number);
/** Metres of cost for a turn past 90° (a hairpin). */
readonly "hairpinCost"?: (number);
/** The farthest move in router nodes: 1 is the eight neighbours, 4 takes a slope at 14° to its contours. */
readonly "reach"?: (number);
/** Cost factor along a road already laid, its bridges included, so later roads join earlier ones as trunks and cross water on a bridge already there. */
readonly "reuse"?: (number);
/** Lattice samples between two router nodes. */
readonly "step"?: (number);
/** Metres of cost per 90° of turn. */
readonly "turnCost"?: (number);
});
/** A band of a road a roads stage paints: from the previous part's `to` (the road's line, for the first) out to its own, either side. */
readonly "og.RoadPart": ({
/** The terrain layer it paints, 0 to 15. */
readonly "layer"?: (number);
/** Metres from the road's line the band reaches. */
readonly "to"?: (number);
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
/** Bedrock in beds for thermal erosion: every `thickness` metres a bed whose upper `hard` share is hard rock (sandstone, limestone) over soft (shale), the beds tilted `dip` degrees down towards `azimuth`. Ground whose surface lies in a hard bed stands at `cliff` instead of the talus angle, so scarps, ledges and the lips rivers fall over survive the slumping and the soft rock under them weathers back into stepped cliffs. Half a metre of scree lying on rock buries it: the rock under a talus apron slumps like loose ground. Thickness 0: no bedrock. */
readonly "og.StrataDesc": ({
/** The direction the beds dip down, from +x towards +z. */
readonly "azimuth"?: (number);
/** The angle a hard bed's face stands at (the talus angle to 89). */
readonly "cliff"?: (number);
/** How far the beds tilt from level. */
readonly "dip"?: (number);
/** The share of each bed that is hard rock. */
readonly "hard"?: (number);
/** Metres from one bed to the next (0: no bedrock). */
readonly "thickness"?: (number);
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
/** The steps, in order, in phases: relief (erosion, thermal, terraces, shore, clamp, channels, preserve), then water, then roads and plots, then materials; edit layers stand anywhere before the materials (after them, only paint). */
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
/** Time steps. */
readonly "steps"?: (number);
/** Uplift per step on every sample that is not an outlet. */
readonly "uplift"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "step"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "width"?: never; }) | ((({
/** Relaxation passes. */
readonly "iterations"?: (number);
readonly "kind": ("thermal");
/** Fraction of excess height moved per pass. */
readonly "rate"?: (number);
/** The bedrock the ground is cut from (none by default: all of it loose). */
readonly "strata"?: (InputDefinitions["og.StrataDesc"]);
/** Angle of repose above which rock/soil slumps. */
readonly "talus"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The height the steps count from (a noise source's minHeight keeps its lowest sample on a step). */
readonly "base"?: (number);
/** The rising share of each step. */
readonly "blend"?: (number);
readonly "kind": ("terraces");
/** The least width of a riser across the ground: where the slope would squeeze a riser narrower it takes more of its step, at most half, so steep ground keeps a steep riser and a flat tread. Two samples' spacing or more draws without a sawtooth lip; 0 keeps blend alone. */
readonly "run"?: (number);
/** Step height. */
readonly "step"?: (number);
})) & { readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("shore");
/** The band's half width in height. */
readonly "width"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "moisture"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("clamp");
/** The highest height kept. */
readonly "maxHeight"?: (number);
/** The lowest height kept. */
readonly "minHeight"?: (number);
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "iterations"?: never; readonly "moisture"?: never; readonly "rate"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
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
})) & { readonly "base"?: never; readonly "blend"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "iterations"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "rate"?: never; readonly "run"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }));
/** One hand edit of a terrain edit layer, run in the layer's order. */
readonly "og.TerrainEditOp": (((({
/** How far the ground moves up; negative moves it down. */
readonly "amount"?: (number);
/** Where. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
/** Metres beyond the outline over which it eases out (0: a hard edge). */
readonly "falloff"?: (number);
readonly "kind": ("raise");
})) & { readonly "blend"?: never; readonly "centre"?: never; readonly "columns"?: never; readonly "height"?: never; readonly "heights"?: never; readonly "layer"?: never; readonly "radius"?: never; readonly "rotation"?: never; readonly "rows"?: never; readonly "scale"?: never; readonly "side"?: never; readonly "size"?: never; readonly "strength"?: never; }) | ((({
/** Where. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
/** Metres beyond the outline over which it eases out (0: a hard edge). */
readonly "falloff"?: (number);
/** The height it flattens to; absent, the mean of the ground inside the outline as it stands, so the pad follows the land when the stages before it change. */
readonly "height"?: (((number)) | ((null)));
readonly "kind": ("flatten");
/** Which way it moves the ground. */
readonly "side"?: (InputDefinitions["og.EditFlattenSide"]);
/** How far toward the height (1: all the way). */
readonly "strength"?: (number);
})) & { readonly "amount"?: never; readonly "blend"?: never; readonly "centre"?: never; readonly "columns"?: never; readonly "heights"?: never; readonly "layer"?: never; readonly "radius"?: never; readonly "rotation"?: never; readonly "rows"?: never; readonly "scale"?: never; readonly "size"?: never; }) | ((({
/** Where. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
/** Metres beyond the outline over which it eases out (0: a hard edge). */
readonly "falloff"?: (number);
readonly "kind": ("smooth");
/** How far each sample's average reaches. */
readonly "radius"?: (number);
/** How far toward the average (1: all the way). */
readonly "strength"?: (number);
})) & { readonly "amount"?: never; readonly "blend"?: never; readonly "centre"?: never; readonly "columns"?: never; readonly "height"?: never; readonly "heights"?: never; readonly "layer"?: never; readonly "rotation"?: never; readonly "rows"?: never; readonly "scale"?: never; readonly "side"?: never; readonly "size"?: never; }) | ((({
/** How it meets the ground. */
readonly "blend"?: (InputDefinitions["og.EditStampBlend"]);
/** Its centre. */
readonly "centre"?: (InputDefinitions["og.Vector2"]);
/** Samples along its x. */
readonly "columns"?: (number);
/** Metres inside its edge over which it eases in (0: a hard edge). */
readonly "falloff"?: (number);
/** The height its zero stands at (raise, lower, replace); absent, the mean of the ground under it as it stands. */
readonly "height"?: (((number)) | ((null)));
/** Its heights in metres, columns × rows, rows from -z, each from -x. */
readonly "heights"?: (ReadonlyArray<(number)> | (number extends ((number)) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "kind": ("stamp");
/** Its turn about +y (π/2 takes its +x to the terrain's -z). */
readonly "rotation"?: (number);
/** Samples along its z. */
readonly "rows"?: (number);
/** Multiplies its heights. */
readonly "scale"?: (number);
/** Its extent along its own x and z. */
readonly "size"?: (InputDefinitions["og.Vector2"]);
/** How far toward its result (1: all the way). */
readonly "strength"?: (number);
})) & { readonly "amount"?: never; readonly "area"?: never; readonly "layer"?: never; readonly "radius"?: never; readonly "side"?: never; }) | ((({
/** Where. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
/** Metres beyond the outline over which it eases out (0: a hard edge). */
readonly "falloff"?: (number);
readonly "kind": ("paint");
/** The terrain layer (0 to 15). */
readonly "layer"?: (number);
/** How far toward that layer alone (1: all the way). */
readonly "strength"?: (number);
})) & { readonly "amount"?: never; readonly "blend"?: never; readonly "centre"?: never; readonly "columns"?: never; readonly "height"?: never; readonly "heights"?: never; readonly "radius"?: never; readonly "rotation"?: never; readonly "rows"?: never; readonly "scale"?: never; readonly "side"?: never; readonly "size"?: never; }) | ((({
/** Where. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
/** Metres beyond the outline over which its weight eases out; cells past half of it are untouched. */
readonly "falloff"?: (number);
readonly "kind": ("hole");
})) & { readonly "amount"?: never; readonly "blend"?: never; readonly "centre"?: never; readonly "columns"?: never; readonly "height"?: never; readonly "heights"?: never; readonly "layer"?: never; readonly "radius"?: never; readonly "rotation"?: never; readonly "rows"?: never; readonly "scale"?: never; readonly "side"?: never; readonly "size"?: never; readonly "strength"?: never; }) | ((({
/** Where. */
readonly "area"?: (InputDefinitions["og.EditShape"]);
/** Metres beyond the outline over which its weight eases out; cells past half of it are untouched. */
readonly "falloff"?: (number);
readonly "kind": ("fill");
})) & { readonly "amount"?: never; readonly "blend"?: never; readonly "centre"?: never; readonly "columns"?: never; readonly "height"?: never; readonly "heights"?: never; readonly "layer"?: never; readonly "radius"?: never; readonly "rotation"?: never; readonly "rows"?: never; readonly "scale"?: never; readonly "side"?: never; readonly "size"?: never; readonly "strength"?: never; }));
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
/** Time steps. */
readonly "steps"?: (number);
/** Uplift per step on every sample that is not an outlet. */
readonly "uplift"?: (number);
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "depth"?: never; readonly "edits"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "width"?: never; }) | ((({
/** Relaxation passes. */
readonly "iterations"?: (number);
readonly "kind": ("thermal");
/** Fraction of excess height moved per pass. */
readonly "rate"?: (number);
/** The bedrock the ground is cut from (none by default: all of it loose). */
readonly "strata"?: (InputDefinitions["og.StrataDesc"]);
/** Angle of repose above which rock/soil slumps. */
readonly "talus"?: (number);
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The height the steps count from (a noise source's minHeight keeps its lowest sample on a step). */
readonly "base"?: (number);
/** The rising share of each step. */
readonly "blend"?: (number);
readonly "kind": ("terraces");
/** The least width of a riser across the ground: where the slope would squeeze a riser narrower it takes more of its step, at most half, so steep ground keeps a steep riser and a flat tread. Two samples' spacing or more draws without a sawtooth lip; 0 keeps blend alone. */
readonly "run"?: (number);
/** Step height. */
readonly "step"?: (number);
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("shore");
/** The band's half width in height. */
readonly "width"?: (number);
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; }) | ((({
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
/** The terrain layer (0 to 15) of the bedrock under its rivers' steps and falls: a line of fractured keystones across each step-pool's riser, some breaking the surface, and a ledge under each fall's lip that the jet leaves, drawn as cliff faces are. Absent: none. */
readonly "rock"?: (((number)) | ((null)));
/** Manning's roughness of the channel (s/m^1/3; 0.03 a clean natural channel, 0.05 a weedy, stony one); steep reaches roughen by Jarrett's law. The current follows from it. */
readonly "roughness"?: (number);
/** The ground draining to a point before a river starts there. */
readonly "source"?: (number);
/** A river's width at its source; it widens as the square root of the ground draining to it (Leopold & Maddock 1953). */
readonly "width"?: (number);
})) & { readonly "apron"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxHeight"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; }) | ((({
readonly "kind": ("clamp");
/** The highest height kept. */
readonly "maxHeight"?: (number);
/** The lowest height kept. */
readonly "minHeight"?: (number);
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
readonly "kind": ("channels");
/** The lines; their river segments' lengths add to riverLength. */
readonly "lines"?: (ReadonlyArray<(InputDefinitions["og.TerrainChannelDesc"])> | (number extends ((InputDefinitions["og.TerrainChannelDesc"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** Width in samples of the edge band pinned to the source; it overrides the weights. */
readonly "border"?: (number);
readonly "kind": ("preserve");
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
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
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** What routing costs. */
readonly "cost"?: (InputDefinitions["og.RoadCostDesc"]);
/** Samples of gathered flow past which a river must be bridged; 0: never. */
readonly "deep"?: (number);
/** Samples of gathered flow at which a river is water a road fords; 0: rivers are not water. */
readonly "ford"?: (number);
readonly "kind": ("roads");
/** Further pairs joined beyond the spanning tree, as a share of its edges (0: a tree). */
readonly "loops"?: (number);
/** The bands it paints into the paint overlay, outward from its line (a carriageway, then its verge), over earlier stages' paint; none paints nothing. At most 8, the last within the shoulder. Cut and fill banks keep the ground's materials. */
readonly "parts"?: (ReadonlyArray<(InputDefinitions["og.RoadPart"])> | (number extends ((InputDefinitions["og.RoadPart"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
/** Roads given as the points their spline passes through, terrain-local x and z. They follow the ground's grade, smoothed; `cost.grade` holds only the routed roads. */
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
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "slope"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** Metres a levelled plot blends back to the ground over. */
readonly "bank"?: (number);
/** Metres between two plots along a road. */
readonly "gap"?: (number);
readonly "kind": ("plots");
/** The layer the plots paint into the terrain's paint overlay, laid over the materials, over earlier stages' paint and under later ones' (0 to 15); absent paints none. */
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
})) & { readonly "apron"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxHeight"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The edits, in order, each over what the one before it left. */
readonly "edits"?: (ReadonlyArray<(InputDefinitions["og.TerrainEditOp"])> | (number extends ((InputDefinitions["og.TerrainEditOp"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "kind": ("edit");
/** Where the layer acts; absent, everywhere. */
readonly "mask"?: (((InputDefinitions["og.EditMaskDesc"])) | ((null)));
})) & { readonly "apron"?: never; readonly "bank"?: never; readonly "base"?: never; readonly "batter"?: never; readonly "bed"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "hard"?: never; readonly "height"?: never; readonly "iterations"?: never; readonly "joint"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "layer"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "relief"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "slope"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "step"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "talus"?: never; readonly "uplift"?: never; readonly "width"?: never; }) | ((({
/** The layer painted over the talus aprons at the faces' feet (0 to 15), over the materials, thinning out to their toes; absent paints none. */
readonly "apron"?: (((number)) | ((null)));
/** How far the face leans back from vertical (0: a sheer wall). */
readonly "batter"?: (number);
/** Metres from one bed to the next. */
readonly "bed"?: (number);
/** The share of each bed that is hard rock. */
readonly "hard"?: (number);
/** The least drop of a band to be a cliff. */
readonly "height"?: (number);
/** The mean length of a bed's blocks between joints. */
readonly "joint"?: (number);
readonly "kind": ("cliffs");
/** The terrain layer the faces are drawn with (0 to 15), whatever the layers' slope rules lay there; their foot and lip take the ground's; absent: the rules decide on the face too. */
readonly "layer"?: (((number)) | ((null)));
/** How far a hard bed juts out of the soft rock under it. */
readonly "relief"?: (number);
/** The least slope a cliff's ground stands at. */
readonly "slope"?: (number);
/** Metres between stations along a face. */
readonly "step"?: (number);
/** How high the talus apron at the foot stands against the face, as a share of its drop; it runs out at 35 degrees (0: none). */
readonly "talus"?: (number);
})) & { readonly "bank"?: never; readonly "base"?: never; readonly "blend"?: never; readonly "border"?: never; readonly "breakup"?: never; readonly "convexity"?: never; readonly "cost"?: never; readonly "deep"?: never; readonly "deposition"?: never; readonly "depth"?: never; readonly "diffusion"?: never; readonly "edits"?: never; readonly "erosion"?: never; readonly "exposure"?: never; readonly "ford"?: never; readonly "freeboard"?: never; readonly "gap"?: never; readonly "iterations"?: never; readonly "lakeArea"?: never; readonly "lakeDepth"?: never; readonly "level"?: never; readonly "lines"?: never; readonly "loops"?: never; readonly "mask"?: never; readonly "maxDepth"?: never; readonly "maxHeight"?: never; readonly "maxWidth"?: never; readonly "minDepth"?: never; readonly "minHeight"?: never; readonly "minLength"?: never; readonly "minWidth"?: never; readonly "moisture"?: never; readonly "parts"?: never; readonly "paths"?: never; readonly "points"?: never; readonly "radius"?: never; readonly "rate"?: never; readonly "rock"?: never; readonly "roughness"?: never; readonly "rules"?: never; readonly "run"?: never; readonly "section"?: never; readonly "seed"?: never; readonly "setback"?: never; readonly "simplify"?: never; readonly "sites"?: never; readonly "smooth"?: never; readonly "source"?: never; readonly "steps"?: never; readonly "strata"?: never; readonly "uplift"?: never; readonly "width"?: never; }));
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
