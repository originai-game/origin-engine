<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `procgen` module

Procedural generation: deterministic noise and FBM, Poisson-disk sampling, BSP dungeons, cellular caves, room graphs with lock-and-key data, WFC (tiled and overlapping, chunked), eroded heightmaps, terrain caves and arches, plants and Voronoi fracture. Bulk buffers are TypedArrays; a file.tilemap layer takes 2D cells with a palette.

Weighted picks and shuffles are og.Rng's own; og.tilemap.fill writes Int32Array grids into tilemap layers, og.terrain.create turns Float32Array heightmaps into live terrains, and og.render.bufferGeometry turns procedural mesh TypedArrays into GPU/physics meshes.

- **TypeScript**: functions are the namespace `og.procgen`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Procedural generation: deterministic noise and FBM, Poisson-disk sampling, BSP dungeons, cellular caves, room graphs with lock-and-key data, WFC (tiled and overlapping, chunked), eroded heightmaps, terrain caves and arches, plants and Voronoi fracture. Bulk buffers are TypedArrays; a file.tilemap layer takes 2D cells with a palette.
//! Weighted picks and shuffles are og.Rng's own; og.tilemap.fill writes Int32Array grids into tilemap layers, og.terrain.create turns Float32Array heightmaps into live terrains, and og.render.bufferGeometry turns procedural mesh TypedArrays into GPU/physics meshes.
#![og::module(procgen, split(shape))]
  // declarations follow, each on its own page
```

<sub>Module `procgen` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`NoiseKind`](procgen/type-NoiseKind.md) | enum |  | Which procedural noise basis or fractal shaping. |
| [`FbmDesc`](procgen/type-FbmDesc.md) | desc struct |  | Fractal noise (FBM): `octaves` layers, each `lacunarity` times the frequency and `gain` times the amplitude of the last, divided by the amplitudes' sum, so the value stays about -1 to 1. |
| [`NoiseGridDesc`](procgen/type-NoiseGridDesc.md) | desc struct |  | A grid of noise samples, row-major from (x, y), `step` apart: a height field, a biome map, a cave mask. |
| [`NoiseGrad`](procgen/type-NoiseGrad.md) | struct |  | Noise value together with its analytical partial derivatives `(dx, dy, dz)` (dz is 0 in 2D). |
| [`og.procgen.noise`](procgen/fn-noise.md) | function | `(desc: FbmDesc, x: number, y: number, z: number): Result<number>` | Noise at one point, about -1 to 1: a pure function of the desc and the point. |
| [`og.procgen.noiseGrad`](procgen/fn-noiseGrad.md) | function | `(desc: FbmDesc, x: number, y: number, z: number): Result<NoiseGrad>` | Analytical value and gradient of Perlin FBM at one point (exact chain-rule derivatives, no finite-difference jitter). |
| [`og.procgen.curlNoise`](procgen/fn-curlNoise.md) | function | `(desc: FbmDesc, x: number, y: number, z: number): Result<Vector3>` | Divergence-free curl vector field from analytical noise gradients: 2D returns `(dN/dy, -dN/dx, 0)`, 3D returns the full 3D curl of three independent potentials. |
| [`og.procgen.worley`](procgen/fn-worley.md) | function | `(seed: number, x: number, y: number, z: number, threeD: boolean, sites?: readonly Vector3[] \| null): Result<Vector2>` | Cellular Worley noise distances at a point: `x` is F1 (nearest feature distance) and `y` is F2 (second-nearest feature distance). |
| [`og.procgen.noiseGrid`](procgen/fn-noiseGrid.md) | function | `(desc?: NoiseGridDesc): Result<Float32Array>` | Noise over a grid in one call, row-major as a native Float32Array: `values[j * width + i]` is the sample at (x + i * step, y + j * step). |
| [`PoissonDesc`](procgen/type-PoissonDesc.md) | desc struct |  | Points no closer than `radius` to each other, filling an area evenly with no grid look (Bridson 2007): trees in a forest, loot in a field. |
| [`og.procgen.poissonDisk`](procgen/fn-poissonDisk.md) | function | `(desc?: PoissonDesc): Result<readonly Vector2[]>` | Poisson-disk points in [0, width) × [0, height), in the order they were placed. |
| [`PlaceBand`](procgen/type-PlaceBand.md) | desc struct |  | A band of one of PlaceDesc.fields: 1 from `min` to `max`, falling linearly to 0 over `fade` past either end. |
| [`PlaceExclusionKind`](procgen/type-PlaceExclusionKind.md) | enum |  | What a PlaceExclusion keeps clear. |
| [`PlaceExclusion`](procgen/type-PlaceExclusion.md) | desc struct |  | Where a PlaceLayer places nothing. |
| [`PlaceLayer`](procgen/type-PlaceLayer.md) | desc struct |  | One species for og.procgen.place: what it places and by which rules. |
| [`PlacePin`](procgen/type-PlacePin.md) | desc struct |  | A copy placed by hand: it stands at x and z on the ground, keeps its turn and scale, and holds when the seed or the layers change. |
| [`PlaceAreaEdit`](procgen/type-PlaceAreaEdit.md) | desc struct |  | Erases placed copies inside (exclude) or outside (include) an area. |
| [`PlacePinEdit`](procgen/type-PlacePinEdit.md) | desc struct |  | Adds copies placed by hand, after erasing the placed copies inside `area` and within `clear` of a pin. |
| [`PlaceEdit`](procgen/type-PlaceEdit.md) | union |  | A hand edit over placed copies, run after every layer is placed and in order, each over what the edits before it left. |
| [`PlaceDesc`](procgen/type-PlaceDesc.md) | desc struct |  | Instances placed by rules over a rectangle of the world's sample lattice: trees on gentle grass, rocks off the road. |
| [`PlaceResult`](procgen/type-PlaceResult.md) | struct |  | What og.procgen.place placed. |
| [`og.procgen.place`](procgen/fn-place.md) | function | `(desc?: PlaceDesc): Result<PlaceResult>` | Instances placed by rules (density from fields, variable-radius Poisson, species by priority and footprint, clusters, exclusions, alignment to the ground), seamless across tiles with a halo. |
| [`CellRect`](procgen/type-CellRect.md) | struct |  | A rectangle of grid cells: column x, row y (from the top), width and height in cells. |
| [`BspDesc`](procgen/type-BspDesc.md) | desc struct |  | A dungeon by binary space partition: the area is split in two along its longer side, again and again, each leaf gets a room and every split's halves are joined by an L-shaped corridor (plus optional … |
| [`BspResult`](procgen/type-BspResult.md) | struct |  | What og.procgen.bsp made. |
| [`og.procgen.bsp`](procgen/fn-bsp.md) | function | `(desc?: BspDesc): Result<BspResult>` | A BSP dungeon: rooms that never overlap, every floor cell reachable from every other. |
| [`WfcTile`](procgen/type-WfcTile.md) | struct |  | A tile for og.procgen.wfc: its weight and the socket on each edge. |
| [`WfcCell`](procgen/type-WfcCell.md) | struct |  | A cell fixed before generation starts (an entrance, a river's source). |
| [`WfcDesc`](procgen/type-WfcDesc.md) | desc struct |  | Wave function collapse, the simple tiled model with AC-4 constraint propagation and Shannon entropy cell selection: a grid filled with tiles whose edges all fit; a dead end restarts on a fork of the … |
| [`WfcResult`](procgen/type-WfcResult.md) | struct |  | What og.procgen.wfc made, row-major from the top, returned as native TypedArrays over binary wire. |
| [`og.procgen.wfc`](procgen/fn-wfc.md) | function | `(desc?: WfcDesc): Result<WfcResult>` | A grid of tiles whose edges all fit, by wave function collapse. |
| [`CaveDesc`](procgen/type-CaveDesc.md) | desc struct |  | Caves by cellular automaton: each cell starts as wall by a draw on its own cell index, then every step a cell is wall when at least `birth` (open cells) or `survive` (wall cells) of its eight neighbo… |
| [`CaveResult`](procgen/type-CaveResult.md) | struct |  | What og.procgen.caves made, row-major from the top. |
| [`og.procgen.caves`](procgen/fn-caves.md) | function | `(desc?: CaveDesc): Result<CaveResult>` | A cave map by cellular automaton, with its open regions labelled so the game can keep, join or fill them. |
| [`RoomPrefab`](procgen/type-RoomPrefab.md) | struct |  | A room the room graph may place: `width` × `height` cells, row-major from the top: 0 outside the room (wall), 1 floor, 2 a door (floor where a corridor may start; any floor cell when it has none). |
| [`RoomNode`](procgen/type-RoomNode.md) | struct |  | One room of the graph. |
| [`RoomEdge`](procgen/type-RoomEdge.md) | struct |  | A connection between two rooms, a corridor in the level. |
| [`RoomKey`](procgen/type-RoomKey.md) | struct |  | Where a key lies. |
| [`RoomGraphDesc`](procgen/type-RoomGraphDesc.md) | desc struct |  | A level from a room graph the game writes: prefab rooms for nodes, a corridor for each edge, doors on locked edges. |
| [`PlacedRoom`](procgen/type-PlacedRoom.md) | struct |  | A placed room. |
| [`RoomDoor`](procgen/type-RoomDoor.md) | struct |  | A locked edge's door: the middle cell of its corridor. |
| [`RoomGraphResult`](procgen/type-RoomGraphResult.md) | struct |  | What og.procgen.roomGraph made. |
| [`og.procgen.roomGraph`](procgen/fn-roomGraph.md) | function | `(desc?: RoomGraphDesc): Result<RoomGraphResult>` | A level from the game's room graph: rooms are placed breadth first from the start, each beside the room that reached it at a drawn side, gap and offset; each edge becomes the shortest corridor that t… |
| [`WfcOverlapCell`](procgen/type-WfcOverlapCell.md) | struct |  | An output cell of og.procgen.wfcOverlap fixed before generation starts (an entrance, a neighbour chunk's border). |
| [`WfcOverlapDesc`](procgen/type-WfcOverlapDesc.md) | desc struct |  | Wave function collapse, the overlapping model (Gumin 2016): the patterns are the sample's `n` × `n` windows weighted by how often they occur, and two patterns sit side by side when they agree where t… |
| [`WfcOverlapResult`](procgen/type-WfcOverlapResult.md) | struct |  | What og.procgen.wfcOverlap made. |
| [`og.procgen.wfcOverlap`](procgen/fn-wfcOverlap.md) | function | `(desc?: WfcOverlapDesc): Result<WfcOverlapResult>` | A grid that looks locally like a sample, by the overlapping wave function collapse model. |
| [`TerrainMask`](procgen/type-TerrainMask.md) | union |  | The noise source's macro shape. |
| [`IslandMaskDesc`](procgen/type-IslandMaskDesc.md) | desc struct |  | The island mask's coast. |
| [`RidgeMaskDesc`](procgen/type-RidgeMaskDesc.md) | desc struct |  | The ridge mask's blend. |
| [`FluvialErosionDesc`](procgen/type-FluvialErosionDesc.md) | desc struct |  | Fluvial erosion by stream power (implicit, Braun & Willett 2013) on the drainage the flow and water stages route on (a priority flood, D-infinity directions, lakes draining through their outlet), sed… |
| [`StrataDesc`](procgen/type-StrataDesc.md) | desc struct |  | Bedrock in beds for thermal erosion: every `thickness` metres a bed whose upper `hard` share is hard rock (sandstone, limestone) over soft (shale), the beds tilted `dip` degrees down towards `azimuth… |
| [`ThermalErosionDesc`](procgen/type-ThermalErosionDesc.md) | desc struct |  | CFL-stable mass-conserving talus thermal erosion pass. |
| [`TerrainWaterDesc`](procgen/type-TerrainWaterDesc.md) | desc struct |  | The terrain's water on the heights as they stand, routed on the drainage erosion and flow use: lakes where the ground holds water (each draining through its outlet), rivers down the drainage from whe… |
| [`MoistureDesc`](procgen/type-MoistureDesc.md) | desc struct |  | Moisture for the materials: the drainage gathered through each sample mixed with fbm, 0 to 1. |
| [`MaterialInput`](procgen/type-MaterialInput.md) | enum |  | A field a material band reads, made from the heights as the materials stage finds them. |
| [`MaterialBand`](procgen/type-MaterialBand.md) | desc struct |  | One condition of a material rule: its input inside [min, max], fading to nothing over `fade` beyond each end. |
| [`MaterialRuleDesc`](procgen/type-MaterialRuleDesc.md) | desc struct |  | One material rule: layer `layer` painted with `weight` times every band. |
| [`MaterialBreakupDesc`](procgen/type-MaterialBreakupDesc.md) | desc struct |  | The breakup noise the bands add to their inputs: world-space fbm. |
| [`TerrainChannelDesc`](procgen/type-TerrainChannelDesc.md) | desc struct |  | An authored valley or river centre line in terrain-local xyz metres. |
| [`TerrainNoiseDesc`](procgen/type-TerrainNoiseDesc.md) | desc struct |  | The noise source: fbm with its domain warp over the terrain's own extent and the mask, normalised so its lowest and highest samples stand at minHeight and maxHeight. |
| [`TerracesDesc`](procgen/type-TerracesDesc.md) | desc struct |  | Steps of `step` metres counted from `base`, each rising over the last `blend` of its step and over at least `run` metres across the ground. |
| [`ShoreDesc`](procgen/type-ShoreDesc.md) | desc struct |  | Flattens the band either side of the terrain's sea level (which it needs): flat at the level, the land's own slope again at the band's edge. |
| [`ClampDesc`](procgen/type-ClampDesc.md) | desc struct |  | Limits every height to a range. |
| [`ChannelsDesc`](procgen/type-ChannelsDesc.md) | desc struct |  | Authored valley and river centre lines, carved after the steps before them. |
| [`PreserveDesc`](procgen/type-PreserveDesc.md) | desc struct |  | Blends the heights back toward the source's: by the preserve weights given beside the desc (columns × rows in 0..1: 0 free, 1 the source's exact bits) and fully within `border` samples of the edge. |
| [`MaterialsDesc`](procgen/type-MaterialsDesc.md) | desc struct |  | The material control map: each rule's weight over the fields its bands read, normalised over the rules, written on its layer's channel. |
| [`RoadCostDesc`](procgen/type-RoadCostDesc.md) | desc struct |  | What a road costs to route: a move steeper than `grade` is never taken, so a climb goes across the slope and up a narrow valley as switchbacks; fordable water costs more per metre; water too deep to … |
| [`SiteBand`](procgen/type-SiteBand.md) | struct |  | A band of one terrain measure for site scoring: 1 from `min` to `max`, falling to 0 over `fade` past either end. |
| [`SitesDesc`](procgen/type-SitesDesc.md) | desc struct |  | Settlement sites chosen from the terrain: every sample scored by the product of its bands, then the best picked no closer than `spacing` to each other, best first (the flatter ground among equal scor… |
| [`PlotsDesc`](procgen/type-PlotsDesc.md) | desc struct |  | Plots laid along the latest roads stage's roads within `radius` of its sites: rectangles against the road, a drawn frontage set back from its centre line and a drawn depth away from it. |
| [`RoadsDesc`](procgen/type-RoadsDesc.md) | desc struct |  | A road network routed over the heights as they stand and conformed into them: the places in `points` joined by a spanning tree of roads (plus `loops`), and the roads in `paths` laid where they are gi… |
| [`RoadPart`](procgen/type-RoadPart.md) | desc struct |  | A band of a road a roads stage paints: from the previous part's `to` (the road's line, for the first) out to its own, either side. |
| [`EditShapeKind`](procgen/type-EditShapeKind.md) | enum |  | What an EditShape outlines. |
| [`EditShape`](procgen/type-EditShape.md) | desc struct |  | An outline in metres along x and z (a Vector2's y is z): about a terrain's centre in a terrain edit, in the world frame in a placement edit. |
| [`EditRaiseDesc`](procgen/type-EditRaiseDesc.md) | desc struct |  | Raises the ground inside an area (lowers it with a negative amount), easing to nothing over `falloff` beyond its outline. |
| [`EditFlattenSide`](procgen/type-EditFlattenSide.md) | enum |  | Which way a flatten moves the ground. |
| [`EditFlattenDesc`](procgen/type-EditFlattenDesc.md) | desc struct |  | Flattens the ground inside an area toward one height, easing out over `falloff`: a building pad, a camp, a plaza. |
| [`EditSmoothDesc`](procgen/type-EditSmoothDesc.md) | desc struct |  | Smooths the ground inside an area toward its local average (three box passes, about a Gaussian), easing out over `falloff`. |
| [`EditStampBlend`](procgen/type-EditStampBlend.md) | enum |  | How a stamp's heights meet the ground. |
| [`EditStampDesc`](procgen/type-EditStampDesc.md) | desc struct |  | A heightfield laid on the ground: `columns` × `rows` metres over a `size` rectangle centred on `centre` and turned `rotation` radians about +y, eased in over `falloff` inside its edge. |
| [`EditPaintDesc`](procgen/type-EditPaintDesc.md) | desc struct |  | Paints one material layer into the terrain's paint overlay inside an area, easing out over `falloff`: laid over the materials, as the roads' and plots' paint is. |
| [`EditCutDesc`](procgen/type-EditCutDesc.md) | desc struct |  | Cuts or fills the cells whose centre weighs at least a half. |
| [`TerrainEditOp`](procgen/type-TerrainEditOp.md) | union |  | One hand edit of a terrain edit layer, run in the layer's order. |
| [`EditMaskDesc`](procgen/type-EditMaskDesc.md) | desc struct |  | Where an edit layer acts: inside any of its areas (everywhere with none), or outside them all when inverted, times bands of the height and slope of the ground the layer receives. |
| [`TerrainEditDesc`](procgen/type-TerrainEditDesc.md) | desc struct |  | An edit layer: hand edits laid over the heights, the paint overlay and the holes as the stages before it left them, in metres about the terrain's centre. |
| [`TerrainStage`](procgen/type-TerrainStage.md) | union |  | One step of a terrain, run in the order the stages list them; each reads the heights the step before it wrote. |
| [`CliffsDesc`](procgen/type-CliffsDesc.md) | desc struct |  | Cliffs on the ground as it stands: each band steeper than `slope` dropping `height` or more becomes a scarp. |
| [`TerrainDetailNoiseDesc`](procgen/type-TerrainDetailNoiseDesc.md) | desc struct |  | The detail level's noise: fractal noise in the world frame added to the macro heights, its domain warped, faded in by the macro height from `floor` of it on low ground to all of it from fadeTop, so m… |
| [`TerrainDetailStage`](procgen/type-TerrainDetailStage.md) | union |  | One step of a terrain's detail level, run on every tile in the order the stages list them. |
| [`TerrainDetailDesc`](procgen/type-TerrainDetailDesc.md) | desc struct |  | A terrain larger than one field, as two levels. |
| [`TerrainBreakupDesc`](procgen/type-TerrainBreakupDesc.md) | desc struct |  | Walking-scale relief over a tiled terrain's detail: short-wavelength noise added after the detail stages that change the ground, before the materials, at full amplitude where the ground is steep or t… |
| [`TerrainDesc`](procgen/type-TerrainDesc.md) | desc struct |  | A terrain's heightfield: its samples, its source and its stages, the one shape `file.terrain` cooks and og.procgen.heightmap runs (bit for bit the same on both). |
| [`HeightmapResult`](procgen/type-HeightmapResult.md) | struct |  | Generated procedural heightfield and optional material control map, ready for og.terrain.create. |
| [`TerrainSettlement`](procgen/type-TerrainSettlement.md) | struct |  | What a terrain's roads and plots stages laid, as a cooked `file.terrain` keeps it beside its heights: the shape a building or scatter asset that names the terrain by content ref reads. |
| [`TerrainSite`](procgen/type-TerrainSite.md) | struct |  | A settlement site a roads stage chose. |
| [`TerrainPlot`](procgen/type-TerrainPlot.md) | struct |  | A plot a plots stage laid: the ground a building, a yard or placement fills. |
| [`TerrainRoad`](procgen/type-TerrainRoad.md) | struct |  | A road a roads stage laid, in terrain-local metres. |
| [`og.procgen.heightmap`](procgen/fn-heightmap.md) | function | `(desc?: TerrainDesc, heights?: Float32Array \| null, preserve?: Float32Array \| null): Result<HeightmapResult>` | Run a terrain's stages (the same TerrainDesc as `file.terrain`) and answer its heightmap and material control map as native TypedArrays (hand directly to og.terrain.create). |
| [`og.procgen.terrainTile`](procgen/fn-terrainTile.md) | function | `(desc: TerrainDesc, x: number, z: number, heights?: Float32Array \| null, preserve?: Float32Array \| null): Result<HeightmapResult>` | Make one tile of a tiled terrain (a TerrainDesc with `detail`) at run time, as `file.terrain` cooks it: the macro level over the whole world, then tile (x, z)'s detail. |
| [`TerrainVolumeKind`](procgen/type-TerrainVolumeKind.md) | enum |  | What a terrain volume does to the ground. |
| [`TerrainVolume`](procgen/type-TerrainVolume.md) | desc struct |  | One volume carved into a terrain or added onto it, in terrain-local metres (the terrain centred on its entity, as og.terrain.create's heights). |
| [`TerrainVolumeDesc`](procgen/type-TerrainVolumeDesc.md) | desc struct |  | A terrain's heights and the volumes carved into or added onto them, in order. |
| [`TerrainVolumeResult`](procgen/type-TerrainVolumeResult.md) | struct |  | The surface the volumes make, and the terrain cells it replaces. |
| [`og.procgen.terrainVolume`](procgen/fn-terrainVolume.md) | function | `(desc?: TerrainVolumeDesc): Result<TerrainVolumeResult>` | Caves, arches and overhangs on a heightfield: the volumes become signed distances in a voxel band around the ground they reach, and their surface is extracted by marching tetrahedra. |
| [`SplineHeight`](procgen/type-SplineHeight.md) | enum |  | Where a spline's heights come from. |
| [`SplineProfile`](procgen/type-SplineProfile.md) | struct |  | A spline's height profile: where its heights come from, then smoothed and held to a greatest grade. |
| [`SplineGround`](procgen/type-SplineGround.md) | struct |  | The ground a spline lies on: heights over a rectangle of the world's sample lattice, as og.procgen.place's (sample [i, j] at (i · spacingX, j · spacingZ) metres; rows from -z, each from -x). |
| [`SplineDesc`](procgen/type-SplineDesc.md) | desc struct |  | A spline over the ground: the curve (an og.path's CurveDesc, in world metres of the ground's lattice), its stations and its height profile. |
| [`SplineSection`](procgen/type-SplineSection.md) | desc struct |  | A cross-section stamped into the ground along a spline: a bed, a level shoulder, then banks that cut down into ground above the line and fill up from ground below it. |
| [`SplineConformResult`](procgen/type-SplineConformResult.md) | struct |  | The ground after a conform, and where it lies under the line. |
| [`og.procgen.splineConform`](procgen/fn-splineConform.md) | function | `(desc?: SplineDesc, section?: SplineSection): Result<SplineConformResult>` | Conform the ground to a spline: the section stamped along it, the level zone on the line's nearest point and the ground past it between all its banks (spans left alone). |
| [`SplineFacing`](procgen/type-SplineFacing.md) | enum |  | Which way an instance laid along a spline faces (its +Z). |
| [`SplineAlongDesc`](procgen/type-SplineAlongDesc.md) | desc struct |  | Instances laid along a spline: posts, lamps, rocks, kerb stones; with `stretch`, a panel between each two stations (a fence's rails, a wall's run). |
| [`og.procgen.splineAlong`](procgen/fn-splineAlong.md) | function | `(desc?: SplineDesc, along?: SplineAlongDesc): Result<PlaceResult>` | Lay instances along a spline, in PlaceResult's 32-byte layout about (startX · spacingX, 0, startZ · spacingZ) of the ground (the world origin without one), ready for an instance set or og.procgen.pla… |
| [`SplineRibbonDesc`](procgen/type-SplineRibbonDesc.md) | desc struct |  | A cross-section swept along a spline. |
| [`SplineMesh`](procgen/type-SplineMesh.md) | struct |  | A swept mesh, as og.render.bufferGeometry takes it (world metres of the ground's lattice). |
| [`og.procgen.splineRibbon`](procgen/fn-splineRibbon.md) | function | `(desc?: SplineDesc, ribbon?: SplineRibbonDesc): Result<SplineMesh>` | Sweep a cross-section along a spline into a mesh: a road's surface with kerbs and verges, a river's water ribbon, a wall's cap. |
| [`BuildingLevel`](procgen/type-BuildingLevel.md) | enum |  | Which height of the ground under a building its ground floor stands at. |
| [`BuildingFoundation`](procgen/type-BuildingFoundation.md) | struct |  | The ground under a building and what it stands on. |
| [`BuildingStorey`](procgen/type-BuildingStorey.md) | struct |  | One storey of a building's massing. |
| [`BuildingTrim`](procgen/type-BuildingTrim.md) | struct |  | A block standing out of a wall over or under an opening: a sill, a lintel, a canopy. |
| [`BuildingFill`](procgen/type-BuildingFill.md) | enum |  | What fills an opening inside its frame. |
| [`BuildingDressing`](procgen/type-BuildingDressing.md) | struct |  | An opening's dressing, built as parts: `frame` (its frame and glazing bars), `glass` or `leaf`, `sill`, `lintel`, `canopy`. |
| [`BuildingOpening`](procgen/type-BuildingOpening.md) | struct |  | An opening cut through a wall, with its reveals, and the piece placed in it. |
| [`BuildingCourse`](procgen/type-BuildingCourse.md) | struct |  | A band round a storey's outer walls, cut where an opening crosses it: a plinth, a string course, a cornice. |
| [`BuildingQuoins`](procgen/type-BuildingQuoins.md) | struct |  | Blocks (`quoin`) stacked up every storey's convex corners, alternately long and short along each side. |
| [`BuildingSize`](procgen/type-BuildingSize.md) | enum |  | How a facade part takes its length along a wall. |
| [`BuildingFacadePart`](procgen/type-BuildingFacadePart.md) | struct |  | One part of a facade's split along a wall. |
| [`BuildingFacade`](procgen/type-BuildingFacade.md) | struct |  | A facade: its parts along a wall, left to right seen from outside. |
| [`BuildingSides`](procgen/type-BuildingSides.md) | enum |  | Which walls of a storey a facade goes on. |
| [`BuildingFacadeUse`](procgen/type-BuildingFacadeUse.md) | struct |  | Where a facade goes. |
| [`BuildingRoofKind`](procgen/type-BuildingRoofKind.md) | enum |  | A roof kind. Every one but flat and shed is built over the footprint's straight skeleton, so any simple footprint (an L, T or U) takes it. |
| [`BuildingRoof`](procgen/type-BuildingRoof.md) | struct |  | A building's roof over its top storey. |
| [`BuildingStairs`](procgen/type-BuildingStairs.md) | struct |  | A straight flight of stairs from each storey up to the next, with a landing 1.1 m deep before its first step and past its last, clear of 0.85 m before every door and of the flight below and its landi… |
| [`BuildingInterior`](procgen/type-BuildingInterior.md) | struct |  | Each storey's floor planned into rooms by recursive cuts square to the front, each cut a partition wall with a door, so every room is reached. |
| [`BuildingRole`](procgen/type-BuildingRole.md) | enum |  | What a room is for, read from its storey's plan: the room the ground floor's first outer door opens into is the `hall` (even when the stair well is in it); the room holding a storey's stair well is `… |
| [`BuildingFurnishAt`](procgen/type-BuildingFurnishAt.md) | enum |  | Where a furnishing group's main piece stands in a room. |
| [`BuildingFurniture`](procgen/type-BuildingFurniture.md) | struct |  | One piece of a furnishing group: its kinds by weight and its `width` × `depth` footprint on the floor (`depth` along the way it faces). |
| [`BuildingGroupSide`](procgen/type-BuildingGroupSide.md) | enum |  | Which side of a group's main piece a satellite stands at. |
| [`BuildingGroupFacing`](procgen/type-BuildingGroupFacing.md) | enum |  | Which way a satellite faces. |
| [`BuildingSatellite`](procgen/type-BuildingSatellite.md) | struct |  | A piece standing at a side of a group's main piece, its footprint `gap` metres off the main piece's. |
| [`BuildingFurnish`](procgen/type-BuildingFurnish.md) | struct |  | A group of pieces a room takes, placed whole or not at all: a main piece `at` a wall, a corner or the middle, with its satellites round it (a table and its chairs, a bed and its side tables). |
| [`BuildingSteps`](procgen/type-BuildingSteps.md) | struct |  | Steps down from each ground-floor door to the ground where they end (riser 0: none), inside BuildingDesc.plot: straight out, else from a 1.1 m landing along the facade; every open side standing over … |
| [`BuildingDesc`](procgen/type-BuildingDesc.md) | desc struct |  | A building from a footprint (a plot): foundation on the ground, storeys, facades split into parts with openings, a roof, rooms, doors and stairs. |
| [`BuildingPart`](procgen/type-BuildingPart.md) | struct |  | One label's triangles: wall, interior, reveal, floor, ceiling, terrace, foundation, roof, gable, eave, fascia, coping, stairs, rail, steps, frame, glass, sill, lintel, canopy, quoin, or a course's ow… |
| [`BuildingShape`](procgen/type-BuildingShape.md) | struct |  | A triangle mesh with positions only (a collider's or a navmesh bake's input). |
| [`BuildingPiece`](procgen/type-BuildingPiece.md) | struct |  | A piece placed in an opening, at a corner or in a room. |
| [`BuildingRoom`](procgen/type-BuildingRoom.md) | struct |  | A room of a storey. |
| [`BuildingDoor`](procgen/type-BuildingDoor.md) | struct |  | A door: the rooms it joins (4294967295 the outside), its threshold's middle and width. |
| [`BuildingLeaf`](procgen/type-BuildingLeaf.md) | struct |  | A door leaf, its mesh in its own frame: the hinge's foot at the origin, +x across the doorway, +y up, +z out of its wall (out of the building, or toward room `b`). |
| [`BuildingResult`](procgen/type-BuildingResult.md) | struct |  | What og.procgen.building made. |
| [`og.procgen.building`](procgen/fn-building.md) | function | `(desc?: BuildingDesc): Result<BuildingResult>` | Build a whole building on a plot: foundation conformed to the ground, storeys with setbacks, facades split into parts with openings, a roof of six kinds over any simple footprint, rooms with doors an… |
| [`ModularAt`](procgen/type-ModularAt.md) | enum |  | Where a modular rule places its piece. |
| [`ModularPick`](procgen/type-ModularPick.md) | struct |  | One piece a modular rule may draw. |
| [`ModularRule`](procgen/type-ModularRule.md) | struct |  | Which piece goes where: the first rule at a place whose `inside` holds the space cell's value and `outside` the other cell's (each empty: any; cells beyond the grid match only an empty `outside`) dra… |
| [`ModularShell`](procgen/type-ModularShell.md) | struct |  | The grid's surfaces built as meshes: `floor`, `ceiling` (and a stair hole's rim), `wall`, `cap` (the top level's solid cells beside space) and `stairs`. |
| [`ModularDesc`](procgen/type-ModularDesc.md) | desc struct |  | A modular kit over a 3D grid: levels of cells stacked from the bottom, each cell the game's value (stack og.procgen.bsp's, roomGraph's or caves' cells, or wfc tiles mapped to values, one level after … |
| [`ModularPiece`](procgen/type-ModularPiece.md) | struct |  | A piece placed by og.procgen.modular. |
| [`ModularResult`](procgen/type-ModularResult.md) | struct |  | What og.procgen.modular made. |
| [`og.procgen.modular`](procgen/fn-modular.md) | function | `(desc?: ModularDesc): Result<ModularResult>` | Lay a modular kit over a 3D grid of cells: every floor, ceiling, wall face, inner and outer corner, doorway between two kinds of space and flight of stairs gets the piece the game's rules draw, turne… |
| [`PlantGrowth`](procgen/type-PlantGrowth.md) | enum |  | Branching architecture of a procedural plant. |
| [`PlantLeafShape`](procgen/type-PlantLeafShape.md) | enum |  | Geometry built for each leaf. |
| [`PlantLevelDesc`](procgen/type-PlantLevelDesc.md) | desc struct |  | Growth parameters for one branch level (level 0 is the trunk). |
| [`PlantLeavesDesc`](procgen/type-PlantLeavesDesc.md) | desc struct |  | Leaf foliage configuration on terminal branches. |
| [`PlantFlowersDesc`](procgen/type-PlantFlowersDesc.md) | desc struct |  | Blossom/flower configuration on terminal branches. |
| [`PlantBranchDesc`](procgen/type-PlantBranchDesc.md) | desc struct |  | One limb of an explicit parent-first plant skeleton. |
| [`PlantBoundsDesc`](procgen/type-PlantBoundsDesc.md) | desc struct |  | Optional centreline growth box in local metres, min < max on every axis. |
| [`PlantDesc`](procgen/type-PlantDesc.md) | desc struct |  | Deterministic procedural tree, shrub or flower mesh specification (og-shape's growth engine). |
| [`PlantMeshPart`](procgen/type-PlantMeshPart.md) | struct |  | One mesh part of a procedural plant (wood or foliage) with vertex and foliage-wind TypedArrays ready for og.render.bufferGeometry. |
| [`PlantMeshLevel`](procgen/type-PlantMeshLevel.md) | struct |  | One coarser level of a generated plant: fewer limbs and fewer, larger leaves. |
| [`PlantMeshResult`](procgen/type-PlantMeshResult.md) | struct |  | Generated procedural plant meshes and statistics. |
| [`og.procgen.plant`](procgen/fn-plant.md) | function | `(desc?: PlantDesc): Result<PlantMeshResult>` | Grow a deterministic procedural tree, shrub or flower into GPU-ready TypedArray mesh buffers (pass directly to og.render.bufferGeometry). |
| [`FractureDesc`](procgen/type-FractureDesc.md) | desc struct |  | Deterministic 3D Voronoi fracture of a closed triangle mesh into solid pieces and Blast-style contact bonds. |
| [`FracturePiece`](procgen/type-FracturePiece.md) | struct |  | One solid fractured shard mesh in the input mesh's coordinate space. |
| [`FractureBond`](procgen/type-FractureBond.md) | struct |  | A shared contact face between two touching fracture pieces. |
| [`FractureResult`](procgen/type-FractureResult.md) | struct |  | Solid pieces and structural contact bonds produced by og.procgen.fracture. |
| [`og.procgen.fracture`](procgen/fn-fracture.md) | function | `(desc?: FractureDesc): Result<FractureResult>` | Fracture a closed mesh deterministically into solid Voronoi shards and contact bonds, returned as TypedArrays. |
