//! Procedural generation: deterministic noise and FBM, Poisson-disk sampling, BSP dungeons, cellular caves, room graphs with lock-and-key data, WFC (tiled and overlapping, chunked), eroded heightmaps, terrain caves and arches, plants and Voronoi fracture. Bulk buffers are TypedArrays; a file.tilemap layer takes 2D cells with a palette.
//! Weighted picks and shuffles are og.Rng's own; og.tilemap.fill writes Int32Array grids into tilemap layers, og.terrain.create turns Float32Array heightmaps into live terrains, and og.render.bufferGeometry turns procedural mesh TypedArrays into GPU/physics meshes.
#![og::module(
    procgen,
    split(shape),
    core(NoiseKind, noise, noiseGrad, worley, noiseGrid)
)]

/// Which procedural noise basis or fractal shaping.
pub enum NoiseKind {
    /// C2 quintic gradient noise (Perlin 2002): 0 on lattice points, smooth between.
    perlin,
    /// Simplex noise (Perlin 2001, Gustavson's construction): fewer directional artefacts, cheaper in 3D.
    simplex,
    /// Cellular Worley F1 distance noise, remapped to [-1, 1].
    worley,
    /// Cellular Worley F2 - F1 edge/ridge distance, remapped to [-1, 1].
    worleyEdge,
    /// Ridged multifractal gradient noise (sharp mountain ridges and cracks).
    ridged,
    /// Billowy turbulence gradient noise (puffy cumulus/rolling hills).
    billow,
}

/// Fractal noise (FBM): `octaves` layers, each `lacunarity` times the frequency and `gain` times the amplitude of the last, divided by the amplitudes' sum, so the value stays about -1 to 1. Optional domain warping displaces coordinates before sampling.
#[og::desc]
pub struct FbmDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("terrain").seed`. Each octave hashes independently from it.
    pub seed: u32,
    /// Noise basis or fractal shaping.
    pub kind: NoiseKind,
    /// Layers summed.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    pub octaves: u32,
    /// The first octave's frequency: features about 1 / frequency apart.
    #[og::default(1)]
    #[og::min(0)]
    pub frequency: f32,
    /// Each octave's frequency over the last's.
    #[og::default(2)]
    #[og::min(1)]
    pub lacunarity: f32,
    /// Each octave's amplitude over the last's (persistence).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Ping-pong: folds each octave back and forth this many times over its range, into parallel crests and terraces (0: no fold; 2 is a good start). Works on every `kind`.
    #[og::min(0)]
    pub pingPong: f32,
    /// How far each octave's height scales the finer octaves over it: at 1 they fade out where it is lowest, so hollows stay smooth and crests carry the detail (0: every octave counts the same everywhere).
    #[og::min(0)]
    #[og::max(1)]
    pub heightWeight: f32,
    /// Sample 3D noise at z (a slice that changes smoothly with z: animate it by moving z); 2D ignores z.
    pub threeD: bool,
    /// Domain warp displacement amplitude (0: no warp).
    #[og::min(0)]
    pub warp: f32,
    /// Domain warp frequency multiplier.
    #[og::default(1)]
    #[og::min(0)]
    pub warpFrequency: f32,
    /// Octaves in the domain warp field.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub warpOctaves: u32,
}

/// A grid of noise samples, row-major from (x, y), `step` apart: a height field, a biome map, a cave mask.
#[og::desc]
pub struct NoiseGridDesc {
    /// The noise.
    pub noise: FbmDesc,
    /// Samples across.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Samples down.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The first sample's x.
    pub x: f32,
    /// The first sample's y.
    pub y: f32,
    /// The slice (3D noise only).
    pub z: f32,
    /// The distance between samples.
    #[og::default(1)]
    #[og::min(0)]
    pub step: f32,
}

/// Noise value together with its analytical partial derivatives `(dx, dy, dz)` (dz is 0 in 2D).
pub struct NoiseGrad {
    /// Noise sample at the point, about -1 to 1.
    pub value: f32,
    /// Partial derivative along x.
    pub dx: f32,
    /// Partial derivative along y.
    pub dy: f32,
    /// Partial derivative along z (0 for 2D noise).
    pub dz: f32,
}

/// Noise at one point, about -1 to 1: a pure function of the desc and the point.
#[og::returns("Refused for a desc outside its stated ranges.")]
pub fn noise(
    /// The seed, kind and fractal settings.
    desc: FbmDesc,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
) -> Result<f32> {
}

/// Analytical value and gradient of Perlin FBM at one point (exact chain-rule derivatives, no finite-difference jitter).
#[og::returns("Refused for a desc outside its stated ranges.")]
pub fn noiseGrad(
    /// The seed and fractal settings.
    desc: FbmDesc,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
) -> Result<NoiseGrad> {
}

/// Divergence-free curl vector field from analytical noise gradients: 2D returns `(dN/dy, -dN/dx, 0)`, 3D returns the full 3D curl of three independent potentials.
#[og::returns("Refused for a desc outside its stated ranges.")]
pub fn curlNoise(
    /// The seed, frequency and fractal settings.
    desc: FbmDesc,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
) -> Result<Vector3> {
}

/// Cellular Worley noise distances at a point: `x` is F1 (nearest feature distance) and `y` is F2 (second-nearest feature distance).
#[og::returns("Refused for sites with fewer than two points or a non-finite point.")]
pub fn worley(
    /// Seed.
    seed: u32,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
    /// Sample 3D cellular lattice when true, 2D when false.
    threeD: bool,
    /// Optional explicit feature sites, replacing the seeded lattice; at least two finite points. Distances are Euclidean in the supplied coordinates (2D ignores z), not normalized. Fewer than two points or a non-finite one is refused.
    #[og::optional]
    sites: Option<List<Vector3>>,
) -> Result<Vector2> {
}

/// Noise over a grid in one call, row-major as a native Float32Array: `values[j * width + i]` is the sample at (x + i * step, y + j * step).
#[og::returns(
    "Refused for a side outside 1 to 4096, a non-finite origin or step, or a noise outside its stated ranges."
)]
pub fn noiseGrid(
    /// The grid and its noise.
    desc: NoiseGridDesc,
) -> Result<Float32Array> {
}

/// Points no closer than `radius` to each other, filling an area evenly with no grid look (Bridson 2007): trees in a forest, loot in a field.
#[og::desc]
pub struct PoissonDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("trees").seed`.
    pub seed: u32,
    /// The area's width, from x 0.
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// The area's height, from y 0.
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// The least distance between two points.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Optional polygon in rectangular-domain metres; at least three finite points. Points outside it are excluded.
    pub region: List<Vector2>,
    /// Exclusion polygons in the same coordinates; each at least three points.
    pub holes: List<List<Vector2>>,
    /// Existing points retained first in this order. Must lie in the allowed region and satisfy pairwise separation; count includes them in maxPoints. Supply one in each disconnected region to seed every region.
    pub points: List<Vector2>,
    /// Density/radii grid columns; required when a grid is supplied.
    pub columns: u32,
    /// Density/radii grid rows; required when a grid is supplied.
    pub rows: u32,
    /// Optional columns × rows probability field in 0..1, nearest-cell sampled across width × height. Zero excludes, one keeps all candidates; does not promise an exact population.
    pub density: Float32Array,
    /// Optional columns × rows minimum separations in metres, each finite and at least radius. Pairwise distance must meet the larger endpoint radius. Nearest-cell lookup, no implicit normalization.
    pub radii: Float32Array,
    /// Candidates tried around a point before it is done (more fills tighter).
    #[og::default(30)]
    #[og::min(1)]
    #[og::max(256)]
    pub attempts: u32,
    /// The most points made.
    #[og::default(4096)]
    #[og::min(0)]
    #[og::max(1048576)]
    pub maxPoints: u32,
    /// Wrap distances toroidally across opposite edges for seamless tileable scatter.
    pub wrap: bool,
}

/// Poisson-disk points in [0, width) × [0, height), in the order they were placed.
#[og::aliases(
    "blue noise, scatter points, even distribution, object placement, minimum distance sampling"
)]
#[og::returns(
    "Refused for a size or radius that is not finite and above 0, or a radius so small the area needs more than 16,777,216 grid cells."
)]
pub fn poissonDisk(
    /// The area, the radius and the seed.
    desc: PoissonDesc,
) -> Result<List<Vector2>> {
}

/// A band of one of PlaceDesc.fields: 1 from `min` to `max`, falling to 0 over `fade` past either end along a smoothstep (the curve every placement edge, in worldgen and in the renderer's ground cover, follows).
#[og::desc]
pub struct PlaceBand {
    /// The field: its index in PlaceDesc.fields.
    pub field: u32,
    /// Where the band starts.
    pub min: f32,
    /// Where it ends.
    pub max: f32,
    /// How far past either end it fades out; 0 is a hard edge.
    #[og::min(0)]
    pub fade: f32,
}

/// What a PlaceExclusion keeps clear.
pub enum PlaceExclusionKind {
    /// Where the field `field` is at least `threshold` (a mask the game painted or computed).
    mask,
    /// Within `size` metres of points[0].
    circle,
    /// Inside the polygon `points` (even-odd; at least three).
    polygon,
    /// Within size / 2 of the polyline `points` (a road, a river; at least two).
    path,
}

/// Where a PlaceLayer places nothing. Points are world x and z (a Vector2's y is z), in metres.
#[og::desc]
pub struct PlaceExclusion {
    /// What it keeps clear.
    pub kind: PlaceExclusionKind,
    /// mask: the field, its index in PlaceDesc.fields.
    pub field: u32,
    /// mask: clear where the field is at least this.
    #[og::default(0.5)]
    pub threshold: f32,
    /// circle: its centre; polygon: its corners; path: its points.
    pub points: List<Vector2>,
    /// circle: its radius; path: its width.
    #[og::min(0)]
    #[og::unit(m)]
    pub size: f32,
}

/// One species for og.procgen.place: what it places and by which rules. Every number is the game's; a zero leaves its rule off.
#[og::desc]
pub struct PlaceLayer {
    /// Its instances' kind, 0 to 65535: what the game draws, collides with or spawns for them.
    #[og::max(65535)]
    pub kind: u32,
    /// Bits every one of its instances carries.
    pub tags: u32,
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("pines").seed`.
    pub seed: u32,
    /// Its density, the product of these bands (none: 1 everywhere): a candidate is kept with that probability, so 1 fills as tight as the radius allows.
    pub density: List<PlaceBand>,
    /// The least distance between two of its instances (two keep apart by the larger of theirs).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    pub radius: f32,
    /// The least distance where radiusField is 1, radius where it is 0; 0: radius everywhere. At least radius.
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    pub maxRadius: f32,
    /// The field (its index in PlaceDesc.fields, 0 to 1) that moves the least distance from radius to maxRadius.
    pub radiusField: Option<u32>,
    /// Poisson rounds: each fills the gaps the last left. 8 fills about as tight as og.procgen.poissonDisk.
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(64)]
    pub rounds: u32,
    /// Layers of a higher priority are placed first; equal priorities in list order.
    pub priority: u32,
    /// How far its instances keep from those of every layer placed before it: the larger of the two footprints (trees placed first keep rocks from their trunks).
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    pub footprint: f32,
    /// The size of the patches clusterThreshold gathers instances into.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::unit(m)]
    pub clusterScale: f32,
    /// Gathers its instances into patches: kept only where a smooth noise of clusterScale patches (0 to 1, about half of it past 0.5) rises past this, thinning over a band of 0.1 either side of it, where the instances also stand nearer minScale. 0: everywhere.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clusterThreshold: f32,
    /// Where it places nothing.
    pub exclude: List<PlaceExclusion>,
    /// How far its instances lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub align: f32,
    /// The smallest instance's uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub minScale: f32,
    /// The largest instance's uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub maxScale: f32,
    /// How their scales lean between minScale and maxScale: 0 evenly; above 0 most stand small and a few large, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large.
    #[og::min(-4)]
    #[og::max(4)]
    pub scaleSkew: f32,
    /// The field (its index in PlaceDesc.fields, 0 to 1) grading their sizes from minScale (0) to maxScale (1): three quarters the field, a quarter each one's own draw. A minScale above maxScale grades the other way (scree's largest blocks at an apron's toe). None: the draw alone.
    pub scaleField: Option<u32>,
    /// How far each axis's scale strays from the uniform one, as a share either way (0: uniform): flatter, longer and squatter stones.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub scaleJitter: f32,
    /// The most each instance leans from the up it is aligned to, at a random bearing: a stone on its side, a tree's lean.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub tilt: f32,
    /// How deep each instance is set into the ground at scale 1 (it grows with its height scale, and with the ground's gradient). A boulder narrows towards its foot, so on the ground it shows a gap all round: og.render.geometryInfo(world, geometry).bed is the depth that hides it.
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    pub sink: f32,
    /// How far out its foot reaches at scale 1 (og.render.geometryInfo's girth): on a slope each instance is set in as much deeper as the ground falls away under that, less what align already leans it. 0: only sink.
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    pub girth: f32,
}

/// A copy placed by hand: it stands at x and z on the ground, keeps its turn and scale, and holds when the seed or the layers change.
#[og::desc]
pub struct PlacePin {
    /// World x and z; y is metres above the ground there (0 stands on it).
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation, as is (not leant with the ground).
    pub quaternion: Quaternion,
    /// Its uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Its kind, 0 to 65535.
    #[og::max(65535)]
    pub kind: u32,
    /// Its bits.
    pub tags: u32,
}

/// Erases placed copies inside (exclude) or outside (include) an area.
#[og::desc]
pub struct PlaceAreaEdit {
    /// The area, in the world frame.
    pub area: EditShape,
    /// The kinds it erases; empty, every kind.
    pub kinds: List<u32>,
}

/// Adds copies placed by hand, after erasing the placed copies inside `area` and within `clear` of a pin.
#[og::desc]
pub struct PlacePinEdit {
    /// The copies.
    pub pins: List<PlacePin>,
    /// An area whose placed copies it replaces with the pins (a hand-dressed clearing); absent, none.
    pub area: Option<EditShape>,
    /// Metres around each pin kept clear of placed copies.
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f32,
    /// The kinds it erases; empty, every kind.
    pub kinds: List<u32>,
}

/// A hand edit over placed copies, run after every layer is placed and in order, each over what the edits before it left. Edits never move the copies they keep, and each reads only a copy's own position, so tiles agree.
#[og::union(tag = "kind")]
pub enum PlaceEdit {
    /// Erase the copies inside an area.
    exclude(PlaceAreaEdit),
    /// Erase the copies outside an area.
    include(PlaceAreaEdit),
    /// Pin copies placed by hand.
    pin(PlacePinEdit),
}

/// Instances placed by rules over a rectangle of the world's sample lattice: trees on gentle grass, rocks off the road. Sample [i, j] stands at (i · spacingX, j · spacingZ) metres; fields hold one value per sample of the rectangle and its halo. Candidates come from a grid fixed to the world, so a tile whose halo · spacing reaches at least the sum over its layers of 2 · rounds · (the larger radius + footprint) (PlaceResult.reach) places what its neighbours and any larger rectangle place, exactly. The same kernel places `file.scatter` layers in the cook.
#[og::desc]
pub struct PlaceDesc {
    /// Metres between samples along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingX: f64,
    /// Metres between samples along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingZ: f64,
    /// The lattice column of the rectangle's first sample.
    pub startX: f64,
    /// The lattice row of the rectangle's first sample.
    pub startZ: f64,
    /// Samples along x, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub columns: u32,
    /// Samples along z, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub rows: u32,
    /// Samples beyond the rectangle on every side, which a neighbour owns.
    #[og::max(4096)]
    pub halo: u32,
    /// The ground's height at each sample, (columns + 2 · halo) × (rows + 2 · halo), rows from -z, each from -x; instances stand on it, on the triangles a terrain of these heights draws and collides with, and lean with its normal. Empty: y = 0, upright.
    pub heights: Float32Array,
    /// The fields bands, radiusField and masks read, each as many samples as heights, one after another.
    pub fields: Float32Array,
    /// The species, placed by priority.
    pub layers: List<PlaceLayer>,
    /// Hand edits over what the layers placed, in order.
    pub edits: List<PlaceEdit>,
}

/// What og.procgen.place placed. Each instance is 32 bytes, little-endian: position as three f32, metres from (startX · spacingX, 0, startZ · spacingZ); rotation as a unit quaternion x, y, z, w in four i16, each round(q · 32767); scale x, y, z as three IEEE half floats; kind as a u16; tags as a u32. `file.scatter` cooks its instances in the same layout.
pub struct PlaceResult {
    /// The instances the rectangle owns (from its first sample up to, not including, its last along each axis), layer by layer in placement order.
    pub instances: Uint8Array,
    /// How many.
    pub count: u32,
    /// How far from an instance its decision reads, in metres: a halo at least this wide is seamless.
    pub reach: f64,
}

/// Instances placed by rules (density from fields, variable-radius Poisson, species by priority and footprint, clusters, exclusions, alignment to the ground), seamless across tiles with a halo. The placement kernel the renderer's ground cover grows by: integer arithmetic, the same instances on every host. Layers know the ground and each other's footprints alone: a wood whose young stand in its gaps and whose dead lie among it is og.procgen.succession's.
#[og::aliases(
    "place trees, scatter by rules, procedural placement, foliage placement, species, biome scatter, PCG, Houdini scatter, density map, exclusion zones, forest, erase trees, pin instance, hand placed, clearing"
)]
#[og::returns(
    "Refused for a field or height array of the wrong size, a band, radius, scale or mask field naming none, a radius not above 0, past 64 m or a maxRadius below it, a footprint past 64 m, a polygon under three points or a path under two, a pin not finite or with a zero quaternion, a region farther than 8,000 km (or 8 million samples) from the world's origin, or a radius needing over 16,777,216 candidate cells."
)]
pub fn place(
    /// The rectangle, its fields and the layers.
    desc: PlaceDesc,
) -> Result<PlaceResult> {
}

/// A rectangle of grid cells: column x, row y (from the top), width and height in cells.
pub struct CellRect {
    /// The left column.
    pub x: u32,
    /// The top row.
    pub y: u32,
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
}

/// A dungeon by binary space partition: the area is split in two along its longer side, again and again, each leaf gets a room and every split's halves are joined by an L-shaped corridor (plus optional extra loop corridors).
#[og::desc]
pub struct BspDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("dungeon").seed`.
    pub seed: u32,
    /// Columns.
    #[og::default(48)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A room's least side, in cells.
    #[og::default(4)]
    #[og::min(1)]
    pub minRoom: u32,
    /// A room's greatest side; an area larger than it with its padding is always split.
    #[og::default(12)]
    #[og::min(1)]
    pub maxRoom: u32,
    /// The most splits, down any branch (up to 2^depth rooms).
    #[og::default(5)]
    #[og::max(16)]
    pub depth: u32,
    /// Wall cells kept between a room and its leaf's edge.
    #[og::default(1)]
    pub padding: u32,
    /// Corridor width, in cells.
    #[og::default(1)]
    #[og::min(1)]
    pub corridor: u32,
    /// Share of nearby non-tree room pairs also connected by loop corridors (0: pure spanning tree, 0.25: rich dungeon loops).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub loops: f32,
    /// Optional width × height writable cells; zero excludes both rooms and corridors. Corridors route through writable squares at the declared width. Refuses disconnected output rather than clipping rooms or cutting through exclusions.
    pub mask: Uint8Array,
    /// Optional non-overlapping authored rooms, retained first in this order; must fit writable cells. Generated rooms avoid them, and the same corridor mechanism connects them.
    pub rooms: List<CellRect>,
}

/// What og.procgen.bsp made.
pub struct BspResult {
    /// One room per leaf, left before right down the tree.
    pub rooms: List<CellRect>,
    /// Corridor segments, two per split plus loop corridors.
    pub corridors: List<CellRect>,
    /// Room adjacency graph edges `[roomA, roomB]` connecting rooms joined by corridors.
    pub edges: List<Array<u32, 2>>,
    /// width × height, row-major from the top: 0 wall, 1 room, 2 corridor (native Uint8Array over binary wire).
    pub cells: Uint8Array,
}

/// A BSP dungeon: rooms that never overlap, every floor cell reachable from every other.
#[og::returns("Refused for an area that cannot hold one room of minRoom with its padding.")]
pub fn bsp(
    /// The area, the room sizes and the seed.
    desc: BspDesc,
) -> Result<BspResult> {
}

/// A tile for og.procgen.wfc: its weight and the socket on each edge. Two tiles may sit side by side when the sockets on their shared edge are equal (a road edge meets a road edge).
pub struct WfcTile {
    /// How often it is drawn against the others that fit.
    #[og::default(1)]
    #[og::min(0)]
    pub weight: f32,
    /// The socket on its top edge.
    pub up: u32,
    /// The socket on its right edge.
    pub right: u32,
    /// The socket on its bottom edge.
    pub down: u32,
    /// The socket on its left edge.
    pub left: u32,
    /// It also comes turned 90°, 180° and 270° clockwise (its sockets with it; turns that look the same count once).
    pub rotations: bool,
}

/// A cell fixed before generation starts (an entrance, a river's source).
pub struct WfcCell {
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// The tile's index in WfcDesc.tiles.
    pub tile: u32,
    /// Quarter turns clockwise, 0 to 3.
    pub quarterTurns: u32,
}

/// Wave function collapse, the simple tiled model with AC-4 constraint propagation and Shannon entropy cell selection: a grid filled with tiles whose edges all fit; a dead end restarts on a fork of the seed.
#[og::desc]
pub struct WfcDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("village").seed`.
    pub seed: u32,
    /// Columns (at most 1,048,576 cells solved at once, 16,777,216 in chunks).
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The tiles (with rotations, at most 1,024 variants).
    pub tiles: List<WfcTile>,
    /// Cells decided before the first draw.
    pub fixed: List<WfcCell>,
    /// Optional width × height row-major domains of allowed tile indices. Every supplied domain must be nonempty; rotations remain available. Use an authored empty tile to constrain excluded regions, not an implicit wall preset. Fixed cells must also satisfy their domain.
    pub allowed: List<List<u32>>,
    /// The edges wrap round (a tiling texture).
    pub wrap: bool,
    /// Tries before refusing (per chunk).
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(1000)]
    pub attempts: u32,
    /// Solve in square chunks of this many cells a side, row by row from the top left, each on the seed's fork `chunk-<cx>-<cy>` with the cells of chunks already solved fixed, so every chunk border fits (0: the whole grid at once; a wrapped grid needs 0).
    #[og::max(1024)]
    pub chunk: u32,
}

/// What og.procgen.wfc made, row-major from the top, returned as native TypedArrays over binary wire.
pub struct WfcResult {
    /// Each cell's tile index.
    pub tiles: Uint32Array,
    /// Each cell's quarter turns clockwise (0 to 3).
    pub rotations: Uint8Array,
    /// The try that succeeded, from 1.
    pub attempt: u32,
}

/// A grid of tiles whose edges all fit, by wave function collapse.
#[og::aliases(
    "wave function collapse, WFC, wavefunction collapse, tile constraint solver, socket tiles, procedural tilemap"
)]
#[og::returns(
    "Refused for an empty tile list, a fixed cell outside the grid or naming no tile, or no tiling in `attempts` tries (naming the cell the last try ran out at)."
)]
pub fn wfc(
    /// The grid, the tiles and the seed.
    desc: WfcDesc,
) -> Result<WfcResult> {
}

/// Caves by cellular automaton: each cell starts as wall by a draw on its own cell index, then every step a cell is wall when at least `birth` (open cells) or `survive` (wall cells) of its eight neighbours are. A cell depends on its index alone, so chunks at any x, y meet seamlessly.
#[og::desc]
pub struct CaveDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("caves").seed`.
    pub seed: u32,
    /// The first column's cell index (a chunk's place in an endless map).
    pub x: i32,
    /// The first row's cell index.
    pub y: i32,
    /// Columns.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The share of cells that start as wall (0 to 1; 0.45 is the classic).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fill: f32,
    /// Automaton steps.
    #[og::max(64)]
    pub steps: u32,
    /// An open cell turns wall with at least this many wall neighbours (5 is the classic).
    #[og::max(9)]
    pub birth: u32,
    /// A wall cell stays wall with at least this many wall neighbours (4 is the classic).
    #[og::max(9)]
    pub survive: u32,
}

/// What og.procgen.caves made, row-major from the top.
pub struct CaveResult {
    /// 1 wall, 0 open.
    pub cells: Uint8Array,
    /// Each open cell's 4-connected region within this grid, from 1 in the order a row-major scan meets them; 0 for walls.
    pub regions: Uint32Array,
    /// Each region's cell count (region k at index k - 1).
    pub sizes: Uint32Array,
}

/// A cave map by cellular automaton, with its open regions labelled so the game can keep, join or fill them.
#[og::aliases(
    "cellular automata caves, cave generator, organic cave map, 4-5 rule, roguelike caves"
)]
#[og::returns("Refused for more than 16,777,216 cells.")]
pub fn caves(
    /// Where, how big, the fill, the steps and the rule.
    desc: CaveDesc,
) -> Result<CaveResult> {
}

/// A room the room graph may place: `width` × `height` cells, row-major from the top: 0 outside the room (wall), 1 floor, 2 a door (floor where a corridor may start; any floor cell when it has none).
pub struct RoomPrefab {
    /// Columns.
    #[og::min(1)]
    pub width: u32,
    /// Rows.
    #[og::min(1)]
    pub height: u32,
    /// The cells.
    pub cells: Uint8Array,
    /// How often it is drawn among a node's prefabs.
    #[og::default(1)]
    #[og::min(0)]
    pub weight: f32,
}

/// One room of the graph.
pub struct RoomNode {
    /// The prefabs it may take, by index (empty: any).
    pub prefabs: List<u32>,
}

/// A connection between two rooms, a corridor in the level.
pub struct RoomEdge {
    /// One room's index.
    pub a: u32,
    /// The other's.
    pub b: u32,
    /// 0 open; otherwise the number of the key that opens its door.
    pub lock: u32,
}

/// Where a key lies.
pub struct RoomKey {
    /// The key's number (an edge's lock).
    pub key: u32,
    /// The room holding it.
    pub room: u32,
}

/// A level from a room graph the game writes: prefab rooms for nodes, a corridor for each edge, doors on locked edges.
#[og::desc]
pub struct RoomGraphDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("level").seed`.
    pub seed: u32,
    /// Columns.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Rows.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// The rooms nodes may take.
    pub prefabs: List<RoomPrefab>,
    /// The graph's rooms.
    pub nodes: List<RoomNode>,
    /// Its connections, in the order corridors are dug.
    pub edges: List<RoomEdge>,
    /// The keys and the rooms holding them.
    pub keys: List<RoomKey>,
    /// The room the player starts in, placed at the centre.
    pub start: u32,
    /// The least wall cells between a room and the room it is placed beside.
    #[og::default(2)]
    #[og::min(1)]
    pub gapMin: u32,
    /// The most.
    #[og::default(6)]
    #[og::min(1)]
    pub gapMax: u32,
    /// Wall cells kept between any two rooms and between a room and the edge.
    #[og::default(1)]
    pub padding: u32,
    /// Tries before refusing.
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(1000)]
    pub attempts: u32,
}

/// A placed room.
pub struct PlacedRoom {
    /// Its prefab's index.
    pub prefab: u32,
    /// Its rectangle's left column.
    pub x: u32,
    /// Its top row.
    pub y: u32,
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
}

/// A locked edge's door: the middle cell of its corridor.
pub struct RoomDoor {
    /// The edge's index.
    pub edge: u32,
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// The key that opens it.
    pub lock: u32,
}

/// What og.procgen.roomGraph made.
pub struct RoomGraphResult {
    /// One per node, in node order.
    pub rooms: List<PlacedRoom>,
    /// width × height, row-major from the top: 0 wall, 1 room floor, 2 corridor, 3 a locked door.
    pub cells: Uint8Array,
    /// One per locked edge.
    pub doors: List<RoomDoor>,
    /// The rooms a player reaches from the start, collecting every key on the way, in the order reached.
    pub order: Uint32Array,
    /// Every room is reachable (the order holds them all).
    pub solvable: bool,
    /// The try that succeeded, from 1.
    pub attempt: u32,
}

/// A level from the game's room graph: rooms are placed breadth first from the start, each beside the room that reached it at a drawn side, gap and offset; each edge becomes the shortest corridor that touches no other room or corridor, so the graph's edges are the level's only ways between rooms. Reports which rooms the lock-and-key data lets a player reach, and in what order; it never changes the graph.
#[og::aliases(
    "room graph, prefab rooms, lock and key, dungeon graph, metroidvania layout, Zelda dungeon, mission graph, keys and doors"
)]
#[og::returns(
    "Refused for a grid over 1,048,576 cells, a prefab whose cells are not width × height of 0 to 2 with a floor, an edge, key or start naming no room, a gap whose least is 0 or above its most, or no layout in `attempts` tries (naming the room or edge the last try failed at)."
)]
pub fn roomGraph(
    /// The grid, the prefabs, the graph and the seed.
    desc: RoomGraphDesc,
) -> Result<RoomGraphResult> {
}

/// An output cell of og.procgen.wfcOverlap fixed before generation starts (an entrance, a neighbour chunk's border).
pub struct WfcOverlapCell {
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// Its value, one the sample holds.
    pub value: u32,
}

/// Wave function collapse, the overlapping model (Gumin 2016): the patterns are the sample's `n` × `n` windows weighted by how often they occur, and two patterns sit side by side when they agree where they overlap, so the output looks locally like the sample.
#[og::desc]
pub struct WfcOverlapDesc {
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("texture").seed`.
    pub seed: u32,
    /// The sample's values (tile ids, colours, anything), row-major from the top.
    pub sample: Uint32Array,
    /// The sample's columns.
    pub sampleWidth: u32,
    /// The sample's rows.
    pub sampleHeight: u32,
    /// The pattern side.
    #[og::default(3)]
    #[og::min(2)]
    #[og::max(5)]
    pub n: u32,
    /// How many of each window's eight turns and mirrors count: 1 as is, 2 with its mirror, 8 all.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(8)]
    pub symmetry: u32,
    /// The sample's windows wrap round its edges.
    pub periodicSample: bool,
    /// Output columns.
    #[og::default(48)]
    #[og::min(2)]
    #[og::max(4096)]
    pub width: u32,
    /// Output rows.
    #[og::default(48)]
    #[og::min(2)]
    #[og::max(4096)]
    pub height: u32,
    /// The output wraps round its edges.
    pub wrap: bool,
    /// Output cells decided before the first draw.
    pub fixed: List<WfcOverlapCell>,
    /// Tries before refusing (per chunk).
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(1000)]
    pub attempts: u32,
    /// Solve in chunks of this many patterns a side as og.procgen.wfc's chunk (0: at once; a wrapped output needs 0).
    #[og::max(1024)]
    pub chunk: u32,
}

/// What og.procgen.wfcOverlap made.
pub struct WfcOverlapResult {
    /// width × height values, row-major from the top.
    pub values: Uint32Array,
    /// Distinct patterns found in the sample.
    pub patterns: u32,
    /// The most tries a solve took, from 1.
    pub attempt: u32,
}

/// A grid that looks locally like a sample, by the overlapping wave function collapse model.
#[og::aliases(
    "overlapping WFC, overlapping model, texture synthesis, wave function collapse from sample, example-based tilemap"
)]
#[og::returns(
    "Refused for an n outside 2 to 5, a sample smaller than n (unless periodic) or not sampleWidth × sampleHeight, more than 1,024 patterns, an output smaller than n, over 1,048,576 cells at once or 16,777,216 in chunks, a fixed cell outside it, or no output in `attempts` tries."
)]
pub fn wfcOverlap(
    /// The sample, the pattern size, the output and the seed.
    desc: WfcOverlapDesc,
) -> Result<WfcOverlapResult> {
}

/// The noise source's macro shape.
#[og::union(tag = "kind")]
pub enum TerrainMask {
    /// A radial coast: the land fades to the lowest height toward the terrain's edge.
    island(IslandMaskDesc),
    /// Ridged crests blended into the fbm.
    ridge(RidgeMaskDesc),
}

/// The island mask's coast.
#[og::desc]
pub struct IslandMaskDesc {
    /// The share of the half size over which the land fades to the lowest height; zero is refused.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub falloff: f32,
}

/// The ridge mask's blend.
#[og::desc]
pub struct RidgeMaskDesc {
    /// How much of the noise is ridged (0: none, 1: all).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub strength: f32,
}

/// Fluvial erosion by stream power (implicit, Braun & Willett 2013) on the drainage the flow and water stages route on (a priority flood, D-infinity directions, lakes draining through their outlet), sediment deposited downstream (Davy & Lague 2009) and in lakes. The terrain's edge and the sea are outlets; heights never fall below the receivers a sample drains to.
#[og::desc]
pub struct FluvialErosionDesc {
    /// Time steps.
    #[og::default(60)]
    #[og::min(0)]
    #[og::max(10000)]
    pub steps: u32,
    /// Erodibility K·Δt of one step, per √m: a sample with drainage area A (m²) a distance L (m) above its receiver closes F / (1 + F) of the height between them, F = erosion·√A / L.
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::max(1)]
    pub erosion: f32,
    /// Deposition coefficient G: a sample keeps G·Qs / A metres of the sediment Qs (m³) arriving from upstream (0: none).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub deposition: f32,
    /// Uplift per step on every sample that is not an outlet.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub uplift: f32,
    /// Hillslope diffusion Kd·Δt per step (linear creep, as FastScape): smooths slope breaks a sample or two wide, such as where eroded land meets the sea. 0: none.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(1000)]
    pub diffusion: f32,
}

/// How a terrain's bedrock lies, for every stage that cuts into it: thermal erosion's scarps, the beds of cliffs and what they are made of all come from this one pile, on every tile. Beds dip, fold and break at faults. Every `thickness` metres lies a bed whose upper `hard` share is hard rock (sandstone, limestone) over soft (shale). Ground whose surface lies in a hard bed stands at `cliff` in thermal erosion instead of the talus angle, so scarps, ledges and the lips rivers fall over survive the slumping and the soft rock under them weathers back into stepped cliffs; half a metre of scree lying on rock buries it. In a cliffs stage no bed stands out where the pile is soft. Thickness 0: no hard beds, but cliffs still dip, fold and break.
#[og::desc]
pub struct StrataDesc {
    /// Metres from one hard bed to the next (0: none). A cliffs stage's `bed` says how thinly the rock between parts.
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub thickness: f32,
    /// The share of each that is hard rock.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub hard: f32,
    /// How far the beds tilt from level. A cliff along the dip shows all of it, one across it none.
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(deg)]
    pub dip: f32,
    /// The direction the beds dip down, from +x towards +z.
    #[og::unit(deg)]
    pub azimuth: f32,
    /// The angle a hard bed's face stands at in thermal erosion (the talus angle to 89).
    #[og::default(80)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub cliff: f32,
    /// How far folds lift and lower the beds from there (0: none).
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub fold: f32,
    /// From one fold's crest to the next, along the dip. A fold much over a tenth of this is steep.
    #[og::default(200)]
    #[og::min(1)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub foldLength: f32,
    /// Between two faults, unevenly (0: none). They run aslant of the beds' strike.
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub faults: f32,
    /// The most the beds step at a fault.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub throw: f32,
}

/// Rune Skovbo Johansen's slope-aligned erosion filter. Adds branching gullies to the current heights before water and grading, without simulating runoff. Material bands can read `ridge` and `drainage` from the latest gullies stage at this level.
#[og::desc]
pub struct GulliesDesc {
    /// Spacing of the largest gullies. Each octave halves it; allow at least four samples across the smallest wavelength.
    #[og::default(32)]
    #[og::min(0.001)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// First octave's amplitude as a fraction of wavelength. Zero leaves heights unchanged.
    #[og::default(0.08)]
    #[og::min(0)]
    #[og::max(1)]
    pub strength: f32,
    /// Number of branching scales.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// Protect ground up to this height, fading in to fadeTop. Equal endpoints apply the filter everywhere.
    #[og::unit(m)]
    pub fadeBottom: f32,
    /// Height at which the full filter and its material masks take effect.
    #[og::unit(m)]
    pub fadeTop: f32,
}

/// How ground steeper than loose earth lies weathers: water cuts gullies down it, deeper where more ground drains through them, and the rock between shows its beds (TerrainDesc.strata) as ledges. Gentler ground keeps its height, as do the cliffs, the water and the roads of the stages before. A smooth hillside takes it with the defaults. Material bands read `rock`, where rock shows, and `rubble`, how coarse the scree below it lies. A tiled world takes it at its macro level.
#[og::desc]
pub struct SlopesDesc {
    /// The steepest loose earth lies. Rock shows from here on, all of it 9 degrees steeper.
    #[og::default(36)]
    #[og::min(20)]
    #[og::max(60)]
    #[og::unit(deg)]
    pub repose: f32,
    /// From one gully to the next. Smaller ones branch between them, down to four samples across.
    #[og::default(28)]
    #[og::min(1)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub gully: f32,
    /// How deep the gullies are cut: at 1, two fifths of the way from one to the next. 0: none.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cut: f32,
    /// From one ledge up to the next. Where the ground is too steep for its samples to show them, two or more stand as one.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub bed: f32,
    /// How far the ledges stand out. 0: none.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ledge: f32,
}

/// CFL-stable mass-conserving talus thermal erosion pass. The ground slumps as loose earth but where TerrainDesc.strata has a hard bed. The scree it lays (what slumps onto a sample and stays) is the materials' `talus` input.
#[og::desc]
pub struct ThermalErosionDesc {
    /// Angle of repose above which rock/soil slumps.
    #[og::default(35)]
    #[og::min(0)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub talus: f32,
    /// Relaxation passes.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(10000)]
    pub iterations: u32,
    /// Fraction of excess height moved per pass.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub rate: f32,
}

/// A waterfall asked of a water stage.
#[og::desc]
pub struct TerrainFall {
    /// The lip of the ledge it falls over, x and z from the terrain's centre: within two of its widths of where the ground drops 3 m or more, steeper than 45 degrees.
    #[og::unit(m)]
    pub at: Vector2,
    /// How wide the water is at the lip, between the stage's `width` and `maxWidth`.
    #[og::default(6)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub width: f32,
}

/// The terrain's water on the heights as they stand, routed on the drainage erosion and flow use: lakes where the ground holds water (each draining through its outlet), rivers down the drainage from where enough ground drains to them, falls where the water leaves a ledge, their channels carved with banks and a low levee beside the water, and each sample's distance to water for the biome rules. The cooked terrain carries the rivers and lakes; an og.Water with an og.TerrainWater whose `terrain` is the og.Terrain's entity draws them and floats bodies on them.
#[og::desc]
pub struct TerrainWaterDesc {
    /// The ground draining to a point before a river starts there.
    #[og::default(20000)]
    #[og::min(0.001)]
    #[og::max(1000000000000)]
    #[og::unit(m2)]
    pub source: f32,
    /// A river's width at its source; it widens as the square root of the ground draining to it (Leopold & Maddock 1953).
    #[og::default(2.5)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub width: f32,
    /// The widest a river grows (at least width).
    #[og::default(40)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub maxWidth: f32,
    /// A river's depth at its source; it deepens as the ground draining to it to the power 0.4.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub depth: f32,
    /// The deepest a river grows (at least depth).
    #[og::default(4)]
    #[og::min(0.001)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub maxDepth: f32,
    /// The bank's run from the water's edge up to the ground at a river's source, growing with its width; a river cut deep has its banks cut back until they meet the ground, about 35 degrees steep through gentle ground and up to about 62 through ground that stands steep itself, and is worn into scallops and slumps the longer it is. The wall a fall comes down stays behind it.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub bank: f32,
    /// How far the water stands below the lower ground across the river.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub freeboard: f32,
    /// Manning's roughness of the channel (s/m^1/3; 0.03 a clean natural channel, 0.05 a weedy, stony one); steep reaches roughen by Jarrett's law. The current follows from it.
    #[og::default(0.035)]
    #[og::min(0.001)]
    #[og::max(1)]
    pub roughness: f32,
    /// Headwater streams shorter than this are left out.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(10000000)]
    #[og::unit(m)]
    pub minLength: f32,
    /// The shallowest basin kept as a lake, at its deepest; shallower ones the rivers cut through.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub lakeDepth: f32,
    /// The smallest basin kept as a lake.
    #[og::default(600)]
    #[og::min(0)]
    #[og::max(1000000000000)]
    #[og::unit(m2)]
    pub lakeArea: f32,
    /// Waterfalls to have, wherever the ground has the ledge, however little drains to it. Each lies on one river that comes down the ground's own watercourse above the ledge (or, where that is shorter than `minLength`, in a groove from the nearest ground with room for one), and what water the river lacks to be `width` wide at the lip rises at its head: a river from beyond the terrain where the course begins at its edge, else a spring. `og preview terrain` prints how much. The cook fails where the ground has no ledge there, and where two falls of one river ask for unlike widths. Absent: water falls only where the ground gathers enough.
    pub falls: List<TerrainFall>,
    /// The terrain layer (0 to 15) of the bedrock under its rivers' steps and falls: a line of fractured keystones across each step-pool's riser, some breaking the surface, and a ledge under each fall's lip that the jet leaves, drawn as cliff faces are and of the rock the first cliffs stage whose `mask` holds the lip describes (`etch` and `swell` a little over half as deep, for its smaller blocks). Absent: none.
    pub rock: Option<u32>,
}

/// Moisture for the materials: the drainage gathered through each sample mixed with fbm, 0 to 1.
#[og::desc]
pub struct MoistureDesc {
    /// Weight of drainage flow accumulation.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000000)]
    pub flow: f32,
    /// Flow count at which moisture reaches saturation.
    #[og::default(64)]
    #[og::min(0.001)]
    #[og::max(1000000000)]
    pub scale: f32,
    /// Weight of procedural moisture noise.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1000000)]
    pub noise: f32,
    /// Moisture noise features across the terrain's longer extent.
    #[og::default(6)]
    #[og::min(0.001)]
    #[og::max(10000)]
    pub frequency: f32,
    /// The moisture noise's frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// The moisture noise's amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
}

/// A field a material band reads, made from the heights as the materials stage finds them.
pub enum MaterialInput {
    /// Metres above the terrain's origin.
    height,
    /// Degrees from level, 0 to 90.
    slope,
    /// Metres the ground stands above the mean height of the square `convexity` metres wide around it: positive on crests and ridges, negative in hollows, gullies and at a cliff's foot.
    convexity,
    /// The topographic wetness index ln(a / tan slope) over the final ground's drainage: about 0 to 4 on crests, 8 to 15 in wet hollows and valley floors.
    wetness,
    /// The moisture field (the stage's `moisture`), 0 to 1, from the final ground's drainage.
    moisture,
    /// The upslope area draining through the sample over the final ground, in m².
    flow,
    /// The cosine between the ground's normal and the stage's `exposure` direction: 1 facing it, -1 facing away.
    exposure,
    /// World-space fractal noise in -1..1 (the stage's `breakup` wavelength and octaves).
    noise,
    /// Metres to the nearest river, lake or sea of the water stage before the materials (1000000 everywhere without one): 0 to a few metres for wet banks and shores.
    water,
    /// Metres of scree the latest thermal stage laid on the sample (what slumped onto it and stayed): the talus aprons at the feet of cliffs and steep slopes, where a scree layer and its scattered stones belong. Needs a thermal stage before.
    talus,
    /// Crest weight (0 to 1) from the preceding gullies filter at this level.
    ridge,
    /// Gully floor weight (0 to 1) from that filter, a visual drainage line, not upstream area (`flow`).
    drainage,
    /// How much of the sample is bare rock (0 to 1), from the slopes stage before: none where loose earth lies, less on a gully's floor than on its spurs.
    rock,
    /// How coarse the scree under that rock lies (0 to 1): fine near the rock it fell from, blocks at its toe, 0 where none lies. Paint fine and coarse layers on it, and strew stones on the coarse one.
    rubble,
}

/// One condition of a material rule: its input inside [min, max], fading to nothing over `fade` beyond each end. `breakup` (in the input's unit) adds that input's own world-space noise first, so the edge wanders instead of tracing the field's contour; every band on one input shares its noise, so two rules meeting there move together.
#[og::desc]
pub struct MaterialBand {
    /// The field it reads.
    pub input: MaterialInput,
    /// The lowest value inside.
    #[og::default(-1000000)]
    pub min: f32,
    /// The highest value inside.
    #[og::default(1000000)]
    pub max: f32,
    /// How far past each end it fades out (smoothstep; 0 is a hard edge).
    #[og::min(0)]
    pub fade: f32,
    /// Amplitude of the input's breakup noise added before the band reads it (0: none).
    pub breakup: f32,
}

/// One material rule: layer `layer` painted with `weight` times every band. A sample's layers take each rule's share of all the rules that reach it.
#[og::desc]
pub struct MaterialRuleDesc {
    /// The terrain layer it paints (0 to 15).
    #[og::max(15)]
    pub layer: u32,
    /// Its weight against the other rules.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000000)]
    pub weight: f32,
    /// Its conditions; none paints everywhere.
    pub bands: List<MaterialBand>,
}

/// The breakup noise the bands add to their inputs: world-space fbm.
#[og::desc]
pub struct MaterialBreakupDesc {
    /// Metres across its largest features.
    #[og::default(48)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// Its octaves.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
}

/// An authored valley or river centre line in terrain-local xyz metres. The river carver's parabolic section lowers toward the line's y minus depth, never raises ground. Repeated river lines form a network by sharing endpoints; the game specifies every branch.
#[og::desc]
pub struct TerrainChannelDesc {
    /// At least two finite xyz points with distinct consecutive xz positions.
    pub points: List<Vector3>,
    /// Required full width in metres, 0.001..1000000; zero is refused.
    #[og::min(0)]
    #[og::max(1000000)]
    pub width: f32,
    /// Distance below the line's y to carve the bed; zero places a valley floor at the line.
    #[og::min(0)]
    #[og::max(1000000)]
    pub depth: f32,
    /// Mark as a river: y must not rise downstream; its declared segment lengths contribute to riverLength.
    pub river: bool,
}

/// The noise source: fbm with its domain warp over the terrain's own extent and the mask, normalised so its lowest and highest samples stand at minHeight and maxHeight. Terrain-relative: two terrains do not join at a shared edge.
#[og::desc]
pub struct TerrainNoiseDesc {
    /// Height of the lowest sample.
    #[og::unit(m)]
    pub minHeight: f32,
    /// Height of the highest sample.
    #[og::default(48)]
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Fractal noise octaves.
    #[og::default(6)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// Noise features across the terrain's longer extent.
    #[og::default(3)]
    #[og::min(0.001)]
    #[og::max(10000)]
    pub frequency: f32,
    /// Frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// Amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Domain warp strength (0: none).
    #[og::min(0)]
    #[og::max(100)]
    pub warp: f32,
    /// The macro shape; absent is the fbm alone.
    pub mask: Option<TerrainMask>,
}

/// Steps of `step` metres counted from `base`, each rising over the last `blend` of its step and over at least `run` metres across the ground.
#[og::desc]
pub struct TerracesDesc {
    /// The height the steps count from (a noise source's minHeight keeps its lowest sample on a step).
    #[og::unit(m)]
    pub base: f32,
    /// Step height.
    #[og::default(10)]
    #[og::min(0.001)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub step: f32,
    /// The rising share of each step.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub blend: f32,
    /// The least width of a riser across the ground: where the slope would squeeze a riser narrower it takes more of its step, at most half, so steep ground keeps a steep riser and a flat tread. Two samples' spacing or more draws without a sawtooth lip; 0 keeps blend alone.
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub run: f32,
}

/// Sand the wind has heaped on the ground: crests across the wind, each with a long convex back and a slip face as steep as loose sand lies, bowed, running ahead at their low ends, and apart as single crescents where there is little sand. The ground between them stays bare.
#[og::desc]
pub struct DunesDesc {
    /// How high the usual crest stands; single ones stand up to a fifth higher.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    pub height: f32,
    /// From one crest to the next: nine to twelve times the height is common.
    #[og::default(90)]
    #[og::min(1)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// The bearing the wind blows to, clockwise from -z (90: along x), where the slip faces look.
    #[og::default(90)]
    #[og::min(-360)]
    #[og::max(360)]
    #[og::unit(deg)]
    pub azimuth: f32,
    /// How much sand there is: 0 a few crescents on bare ground, 0.5 crests with ground between them, 1 a sea of sand.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sand: f32,
    /// Other dunes on the same ground.
    pub seed: u32,
    /// Where sand lies, on the ground as it is before them; absent, everywhere. Its `maxSlope` keeps them off rock.
    pub mask: Option<EditMaskDesc>,
    /// The layer the sand is painted with, over the materials; absent, they paint nothing.
    #[og::max(15)]
    pub layer: Option<u32>,
}

/// A sandy beach round a land, and the sea's floor off it, as waves leave them: a slope they run up, the berm they heap at its top, and the water deepening fast at first and ever more slowly (Dean's profile, a depth that grows with the distance to the power of two thirds) over low banks. It needs the terrain's sea level. All the ground past the waterline becomes its floor; raise a headland, a reef or a channel with an edit after it. An og.Sea over it breaks on it, runs up it and wets it.
#[og::desc]
pub struct BeachDesc {
    /// The waterline, closed, the land inside it: three or more corners, metres from the terrain's centre. Small cusps are added along it.
    #[og::unit(m)]
    pub outline: List<Vector2>,
    /// How steep the sand the waves run up is (rise over run): 0.03 fine sand and a wide flat beach, 0.1 coarse, 0.2 gravel.
    #[og::default(0.08)]
    #[og::min(0.01)]
    #[og::max(0.6)]
    pub slope: f32,
    /// How high over the sea the waves have heaped it.
    #[og::default(1.6)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    pub berm: f32,
    /// How far in from the waterline the sand goes over into the ground as it was, its edge wandering.
    #[og::default(35)]
    #[og::min(1)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub width: f32,
    /// How deep the water is 100 m out.
    #[og::default(4)]
    #[og::min(0.1)]
    #[og::max(100)]
    #[og::unit(m)]
    pub depth: f32,
    /// Other cusps and banks along the same waterline.
    pub seed: u32,
    /// The layer the sand is painted with, over the materials; absent, it paints nothing.
    #[og::max(15)]
    pub layer: Option<u32>,
}

/// Flattens the band either side of the terrain's sea level (which it needs): flat at the level, the land's own slope again at the band's edge.
#[og::desc]
pub struct ShoreDesc {
    /// The band's half width in height.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub width: f32,
}

/// Limits every height to a range.
#[og::desc]
pub struct ClampDesc {
    /// The lowest height kept.
    #[og::unit(m)]
    pub minHeight: f32,
    /// The highest height kept.
    #[og::unit(m)]
    pub maxHeight: f32,
}

/// Where the ground ends, whatever the seed made there: over `width` metres inside an outline it eases to one height, and past the outline it stands at it. A height under the sea leaves an island; a high one with `keep` 1 rings it with mountains. The ground farther in keeps its bits. List it after the macro erosion. Water inside a closed ring has nowhere to run, and erosion cuts it one straight way out: leave the ring open where the rivers leave, by an outline that runs past the terrain there. A tiled terrain's detail keeps off the levelled share of it, so no noise breaks the sea it falls to.
/// The outline is og.WorldBounds': the same shape, min, max and corners bound the ground and what moves over it.
#[og::desc]
pub struct TerrainEdgeDesc {
    /// The outline.
    pub shape: BoundsShape,
    /// The outline's lowest x and z about the terrain's centre; absent, the terrain's own.
    #[og::unit(m)]
    pub min: Option<Vector2>,
    /// Its highest x and z; absent, the terrain's own.
    #[og::unit(m)]
    pub max: Option<Vector2>,
    /// polygon: three or more corners in metres from the middle of min and max, in order around it.
    #[og::unit(m)]
    pub corners: List<Vector2>,
    /// The height at the outline and past it.
    #[og::default(-20)]
    #[og::min(-100000)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub height: f32,
    /// How much of the ground stays on top of `height`: 0 levels it, 1 lifts or sinks it by `height` with every ridge it had.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub keep: f32,
    /// How far inside the outline the ground begins to leave.
    #[og::default(80)]
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub width: f32,
    /// How far in from the outline the edge wanders at most, in bays and headlands; it begins that much farther in. 0: as straight as the outline.
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub wander: f32,
    /// How long the largest bay is.
    #[og::default(200)]
    #[og::min(1)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub wavelength: f32,
}

/// Authored valley and river centre lines, carved after the steps before them.
#[og::desc]
pub struct ChannelsDesc {
    /// The lines; their river segments' lengths add to riverLength.
    pub lines: List<TerrainChannelDesc>,
}

/// Blends the heights back toward the source's: by the preserve weights given beside the desc (columns × rows in 0..1: 0 free, 1 the source's exact bits) and fully within `border` samples of the edge.
#[og::desc]
pub struct PreserveDesc {
    /// Width in samples of the edge band pinned to the source; it overrides the weights.
    #[og::max(4097)]
    pub border: u32,
}

/// The material control map: each rule's weight over the fields its bands read, normalised over the rules, written on its layer's channel. Its pages cover the highest layer a rule names.
#[og::desc]
pub struct MaterialsDesc {
    /// How the moisture input is made.
    pub moisture: MoistureDesc,
    /// Metres across the square the convexity input compares the ground with.
    #[og::default(24)]
    #[og::min(0)]
    #[og::unit(m)]
    pub convexity: f32,
    /// The direction the exposure input measures against (y up), such as the sun's or the prevailing wind's.
    #[og::default(0, 1, 0)]
    pub exposure: Vector3,
    /// The breakup noise.
    pub breakup: MaterialBreakupDesc,
    /// The rules.
    pub rules: List<MaterialRuleDesc>,
}

/// What a road costs to route: a move steeper than `grade` is never taken, so a climb goes across the slope and up a narrow valley as switchbacks; fordable water costs more per metre; water too deep to ford is crossed only by a bridge.
#[og::desc]
pub struct RoadCostDesc {
    /// Lattice samples between two router nodes.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(64)]
    pub step: u32,
    /// The farthest move in router nodes: 1 is the eight neighbours, 4 takes a slope at 14° to its contours.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(8)]
    pub reach: u32,
    /// The greatest rise per metre of a routed road (0.08 is 8 %); a road given in `paths` follows the ground's.
    #[og::default(0.08)]
    #[og::min(0.001)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub grade: f32,
    /// Extra cost per metre at the full grade, quadratic in the grade: higher keeps the road flatter than its limit.
    #[og::default(4)]
    #[og::min(0)]
    pub climbCost: f32,
    /// Metres of cost per 90° of turn.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub turnCost: f32,
    /// Metres of cost for a turn past 90° or too tight for the road's section. Raise it to favour wider bends on hillsides.
    #[og::default(30)]
    #[og::min(0)]
    #[og::unit(m)]
    pub hairpinCost: f32,
    /// Cost factor along a road already laid, its bridges included, so later roads join earlier ones as trunks and cross water on a bridge already there.
    #[og::default(0.3)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub reuse: f32,
    /// Cost factor per metre of ford.
    #[og::default(3)]
    #[og::min(1)]
    pub fordCost: f32,
    /// The longest bridge; 0 builds none.
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(m)]
    pub bridge: f32,
    /// Cost factor per metre of bridge.
    #[og::default(8)]
    #[og::min(1)]
    pub bridgeCost: f32,
    /// The tightest bend, by its line's radius, of a routed road along its whole length and through the places it joins; half the section's width where that is more. The router's tighter bends are laid again by arcs and a straight, under `grade` on the whole, on dry ground and off the landmarks; crossings, places and where roads join stay. A bend with no room for it keeps the widest that fits, and the cook warns where and how wide. Where more than two roads meet, two run on and the others join them. Whether a hairpin is chosen at all is `hairpinCost`'s, and roads in `paths` run as given.
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub radius: f32,
}

/// A band of one terrain measure for site scoring: 1 from `min` to `max`, falling to 0 over `fade` past either end along a smoothstep.
pub struct SiteBand {
    /// Where the band starts.
    pub min: f32,
    /// Where it ends.
    pub max: f32,
    /// How far past either end it fades out; 0 is a hard edge.
    #[og::min(0)]
    pub fade: f32,
}

/// Settlement sites chosen from the terrain: every sample scored by the product of its bands, then the best picked no closer than `spacing` to each other, best first (the flatter ground among equal scores). The roads stage joins them with its points.
#[og::desc]
pub struct SitesDesc {
    /// The most sites.
    #[og::default(4)]
    pub count: u32,
    /// The least distance between two sites.
    #[og::default(300)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub spacing: f32,
    /// The least score a site may have (0 to 1).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub least: f32,
    /// Degrees from level of the ground averaged over `flatness`.
    #[og::unit(deg)]
    pub slope: SiteBand,
    /// Metres the ground is averaged over before its slope is read (a settlement's breadth).
    #[og::default(60)]
    #[og::min(0)]
    #[og::unit(m)]
    pub flatness: f32,
    /// The ground's height in metres.
    pub height: SiteBand,
    /// Metres to the nearest water: a river past the roads stage's `ford` flow, or the sea. With no water every sample is 1e9 m from it.
    pub water: SiteBand,
}

/// Plots laid along the latest roads stage's roads within `radius` of its sites: rectangles against the road, a drawn frontage set back from its centre line and a drawn depth away from it. A plot is kept when its ground is dry, off every road and earlier plot, and no steeper than `slope`; `level` levels it to its mean height, blending back to the ground over `bank`.
#[og::desc]
pub struct PlotsDesc {
    /// Seeds the drawn widths and depths.
    pub seed: u32,
    /// Metres from a site within which its roads take plots.
    #[og::default(120)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The narrowest frontage along the road.
    #[og::default(9)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub minWidth: f32,
    /// The widest frontage.
    #[og::default(16)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub maxWidth: f32,
    /// The shallowest depth away from the road.
    #[og::default(14)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub minDepth: f32,
    /// The deepest.
    #[og::default(24)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub maxDepth: f32,
    /// Metres from the road's centre line to the frontage (more than its half width and shoulder).
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub setback: f32,
    /// Metres between two plots along a road.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub gap: f32,
    /// The steepest a plot's ground may be.
    #[og::default(18)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slope: f32,
    /// Level each plot to its mean height. Off, a plot keeps its slope for a foundation and only the ground above its mean is cut down to it, so a building's plinth shows only below the mean downhill.
    #[og::default(true)]
    pub level: bool,
    /// Metres a levelled plot blends back to the ground over.
    #[og::default(6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub bank: f32,
    /// The layer the plots paint into the terrain's paint overlay, laid over the materials, over earlier stages' paint and under later ones' (0 to 15); absent paints none.
    pub layer: Option<u32>,
    /// With `level` off, the layer each plot's foundation is drawn with (0 to 15): a plinth over its footprint standing in its terrain cut, its top a little over the cut and its sides down past the plot's lowest ground, drawn as a stamp of the terrain (taking the ground's look where it meets it, the layer's on its faces) and collided as part of its height field, so a building on the slope stands on a terrace. Absent: none.
    pub foundation: Option<u32>,
}

/// Where roads reach a landmark: a gate, a door, a pier's head.
#[og::desc]
pub struct LandmarkEntranceDesc {
    /// On its footprint's outline, terrain-local x and z: a road ends here, at the ground's height.
    #[og::unit(m)]
    pub position: Vector2,
    /// Out of the landmark, x and z, of any length but 0: the road's last stretch runs straight against it until its section has cleared the footprint.
    pub facing: Vector2,
}

/// Ground a game keeps for what it builds itself, a castle or a temple: routed roads go round it with their whole section, bridges included, and come in at its entrances; sites and plots stand off it; and the roads stage leaves the ground inside it as it found it. The landmark stays the game's own entities, so generating the terrain again never touches it.
#[og::desc]
pub struct LandmarkDesc {
    /// Its outline, terrain-local x and z, three or more points either way round; it may be concave.
    #[og::unit(m)]
    pub footprint: List<Vector2>,
    /// Metres round the outline kept clear of roads' sections, sites and plots; the ground eases into a road's banks across it.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub clearance: f32,
    /// Where roads reach it, each joined with the stage's points; none leaves it only gone round.
    pub entrances: List<LandmarkEntranceDesc>,
}

/// Stone bridges laid under a road's decks: arches between piers from bank to bank, end walls run on into the banks, and a parapet along either side, all in one masonry. As many arches as keep each no wider than `span`, all as wide; a crossing too short for one is a wall under the deck. They climb and bow with the deck.
#[og::desc]
pub struct StoneBridgeDesc {
    /// The widest an arch spans.
    #[og::default(6)]
    #[og::min(0.5)]
    #[og::unit(m)]
    pub span: f64,
    /// An arch's rise as a share of its span: 0.5 is half a circle.
    #[og::default(0.35)]
    #[og::min(0.02)]
    #[og::max(0.5)]
    #[og::unit(ratio)]
    pub rise: f64,
    /// A pier's thickness along the bridge, and how far each end wall stands out from its bank.
    #[og::default(1.2)]
    #[og::min(0.2)]
    #[og::unit(m)]
    pub pier: f64,
    /// How deep an arch's wedges are, up the wall.
    #[og::default(0.45)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub ring: f64,
    /// How deep the wall over an arch's wedges is, up to the deck.
    #[og::default(0.3)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub cover: f64,
    /// How far its walls and parapets run on into the banks.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub abutment: f64,
    /// How deep it stands under the lowest ground beneath it.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    pub footing: f64,
    /// A parapet's height over the deck; 0: none.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::unit(m)]
    pub parapet: f64,
    /// A parapet's thickness, outside the deck.
    #[og::default(0.35)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub parapetWidth: f64,
    /// How the stones are cut and laid. Its `relief` is 0 unless given, because a bridge has thousands of stones: weathering them takes ten times or more the triangles, and the time a tile with the bridge takes to make.
    #[og::default(relief = 0)]
    pub masonry: MasonryDesc,
}

/// A road network routed over the heights as they stand and conformed into them: the places in `points` joined by a spanning tree of roads (plus `loops`), and the roads in `paths` laid where they are given. A road laid onto an earlier road's bed (a junction) takes that road's height there and eases back to its own grade over `smooth`, so roads meet at one level on the ground they graded. Rivers come from the drainage of the ground the roads are laid on, the sea from the terrain's sea level.
#[og::desc]
pub struct RoadsDesc {
    /// Places to join, terrain-local x and z metres (a Vector2's y is z).
    #[og::unit(m)]
    pub points: List<Vector2>,
    /// Sites chosen from the terrain and joined with the points; absent chooses none.
    pub sites: Option<SitesDesc>,
    /// Roads given as the points their spline passes through, terrain-local x and z. They follow the ground's grade, smoothed; `cost.grade` holds only the routed roads. They ford and bridge the water they meet as routed roads do; a bridge's ends lie up its banks where those ease under `cost.grade`, and deep water wider than `cost.bridge` is refused.
    #[og::unit(m)]
    pub paths: List<List<Vector2>>,
    /// Ground kept for the game's own buildings. A road in `paths` runs where it is given, over one too.
    pub landmarks: List<LandmarkDesc>,
    /// What routing costs.
    pub cost: RoadCostDesc,
    /// Further pairs joined beyond the spanning tree, as a share of its edges (0: a tree).
    #[og::min(0)]
    #[og::max(8)]
    #[og::unit(ratio)]
    pub loops: f32,
    /// Metres a routed road's points may stray before its spline drops them.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub simplify: f32,
    /// How much ground drains to a river a road fords, in samples (m² over one sample's; 0: none, but after a `water` stage its rivers are forded and its lakes bridged).
    #[og::min(0)]
    pub ford: f32,
    /// How much ground drains to a river a road bridges, in samples as `ford` (0: none); for a `water` stage's rivers from W metres wide, source × (W / width)² over one sample's m². W is under its maxWidth: 28000 bridges from 3 m where source is 4500, width 1.2 and a sample 1 m².
    #[og::min(0)]
    pub deep: f32,
    /// The road's cross-section: its parts grade the ground under them and paint their layers into the paint overlay, over earlier stages' paint; cut and fill banks keep the ground's materials. A scatter's roads sweep it into the road's mesh.
    pub section: CorridorSection,
    /// How the section changes along each road. On by default; every amount 0 keeps one section from end to end.
    pub vary: CorridorVaryDesc,
    /// Other surfaces along each road, painted over its parts' layers, a later one over an earlier, and under `vary`'s mud and rock; at most 8.
    pub surfaces: List<RoadSurfaceDesc>,
    /// Metres the road's height is smoothed over along it.
    #[og::default(40)]
    #[og::min(0)]
    #[og::unit(m)]
    pub smooth: f32,
    /// Metres a bridge's deck rises at its middle over the straight line between its abutments (0: a straight deck).
    #[og::min(0)]
    #[og::unit(m)]
    pub camber: f32,
    /// Lays its bridges in stone; absent, a bridge is its section's deck alone, a metre thick.
    pub stoneBridge: Option<StoneBridgeDesc>,
}

/// What an EditShape outlines.
pub enum EditShapeKind {
    /// Within `radius` of `centre`.
    circle,
    /// Inside the polygon `points` (even-odd; at least three).
    polygon,
    /// Within `width` / 2 of the polyline `points` (a road, a riverbank; at least two).
    path,
}

/// An outline in metres along x and z (a Vector2's y is z): about a terrain's centre in a terrain edit, in the world frame in a placement edit.
#[og::desc]
pub struct EditShape {
    /// What it outlines.
    pub kind: EditShapeKind,
    /// circle: its centre.
    #[og::unit(m)]
    pub centre: Vector2,
    /// circle: its radius.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// polygon: its corners; path: its points.
    #[og::unit(m)]
    pub points: List<Vector2>,
    /// path: its full width.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
}

/// Raises the ground inside an area (lowers it with a negative amount), easing to nothing over `falloff` beyond its outline.
#[og::desc]
pub struct EditRaiseDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// How far the ground moves up; negative moves it down.
    #[og::default(1)]
    #[og::unit(m)]
    pub amount: f32,
}

/// Which way a flatten moves the ground.
pub enum EditFlattenSide {
    /// Up and down.
    both,
    /// Only up: fills ground below the height.
    up,
    /// Only down: cuts ground above it.
    down,
}

/// Flattens the ground inside an area toward one height, easing out over `falloff`: a building pad, a camp, a plaza.
#[og::desc]
pub struct EditFlattenDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// The height it flattens to; absent, the mean of the ground inside the outline as it stands, so the pad follows the land when the stages before it change.
    #[og::unit(m)]
    pub height: Option<f32>,
    /// How far toward the height (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
    /// Which way it moves the ground.
    pub side: EditFlattenSide,
}

/// Smooths the ground inside an area toward its local average (three box passes, about a Gaussian), easing out over `falloff`.
#[og::desc]
pub struct EditSmoothDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// How far each sample's average reaches.
    #[og::default(4)]
    #[og::min(0.001)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub radius: f32,
    /// How far toward the average (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
}

/// How a stamp's heights meet the ground.
pub enum EditStampBlend {
    /// The ground plus the stamp's heights (a mound, a crater).
    add,
    /// The higher of the ground and the stamp's surface.
    raise,
    /// The lower of the two.
    lower,
    /// The stamp's surface.
    replace,
}

/// A heightfield laid on the ground: `columns` × `rows` metres over a `size` rectangle centred on `centre` and turned `rotation` radians about +y, eased in over `falloff` inside its edge.
#[og::desc]
pub struct EditStampDesc {
    /// Its centre.
    #[og::unit(m)]
    pub centre: Vector2,
    /// Its extent along its own x and z.
    #[og::default(16, 16)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Its turn about +y (π/2 takes its +x to the terrain's -z).
    #[og::unit(rad)]
    pub rotation: f32,
    /// Samples along its x.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(1025)]
    pub columns: u32,
    /// Samples along its z.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(1025)]
    pub rows: u32,
    /// Its heights in metres, columns × rows, rows from -z, each from -x.
    #[og::unit(m)]
    pub heights: List<f32>,
    /// The height its zero stands at (raise, lower, replace); absent, the mean of the ground under it as it stands.
    #[og::unit(m)]
    pub height: Option<f32>,
    /// Multiplies its heights.
    #[og::default(1)]
    pub scale: f32,
    /// How it meets the ground.
    pub blend: EditStampBlend,
    /// Metres inside its edge over which it eases in (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// How far toward its result (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
}

/// Paints one material layer into the terrain's paint overlay inside an area, easing out over `falloff`: laid over the materials, as the roads' and plots' paint is.
#[og::desc]
pub struct EditPaintDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which it eases out (0: a hard edge).
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// The terrain layer (0 to 15).
    #[og::max(15)]
    pub layer: u32,
    /// How far toward that layer alone (1: all the way).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub strength: f32,
}

/// Cuts or fills the cells whose centre weighs at least a half.
#[og::desc]
pub struct EditCutDesc {
    /// Where.
    pub area: EditShape,
    /// Metres beyond the outline over which its weight eases out; cells past half of it are untouched.
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
}

/// One hand edit of a terrain edit layer, run in the layer's order.
#[og::union(tag = "kind")]
pub enum TerrainEditOp {
    /// Raise or lower.
    raise(EditRaiseDesc),
    /// Flatten toward a height.
    flatten(EditFlattenDesc),
    /// Smooth.
    smooth(EditSmoothDesc),
    /// Lay a heightfield.
    stamp(EditStampDesc),
    /// Paint a material layer.
    paint(EditPaintDesc),
    /// Cut holes.
    hole(EditCutDesc),
    /// Fill holes.
    fill(EditCutDesc),
}

/// What breaks up the outline of a mask's areas: a world-space noise moves it in and out by up to `reach`, so what is painted there ends in tongues, with islands of it left outside and gaps showing the ground under it inside, as snow, moss or a flood's gravel does.
#[og::desc]
pub struct EditBreakupDesc {
    /// The most metres the noise moves the outline either way (0: none); half of it is common.
    #[og::min(0)]
    #[og::max(10000)]
    #[og::unit(m)]
    pub reach: f32,
    /// Metres across the noise's largest features.
    #[og::default(24)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// Its octaves.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// How many times longer its features are along `azimuth` than across it (1: as long as wide): drifts the wind drew out.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(100)]
    pub stretch: f32,
    /// The bearing they are drawn out along, clockwise from -z (90: along x).
    #[og::unit(deg)]
    pub azimuth: f32,
    /// Masks that break up alike share a seed, a wavelength and a stretch; another seed gives another pattern.
    pub seed: u32,
}

/// Where an edit layer acts: inside any of its areas (everywhere with none), or outside them all when inverted, times bands of the height and slope of the ground the layer receives.
#[og::desc]
pub struct EditMaskDesc {
    /// The areas; empty, everywhere.
    pub areas: List<EditShape>,
    /// Metres beyond each area's outline over which it eases out.
    #[og::min(0)]
    #[og::unit(m)]
    pub falloff: f32,
    /// What breaks up the areas' outlines; absent, nothing.
    pub breakup: Option<EditBreakupDesc>,
    /// Acts outside the areas instead.
    pub invert: bool,
    /// The lowest height it acts on.
    #[og::default(-1000000)]
    #[og::unit(m)]
    pub minHeight: f32,
    /// The highest height it acts on.
    #[og::default(1000000)]
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Metres past either height over which it fades out.
    #[og::min(0)]
    #[og::unit(m)]
    pub heightFade: f32,
    /// The gentlest slope it acts on.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub minSlope: f32,
    /// The steepest slope it acts on.
    #[og::default(90)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub maxSlope: f32,
    /// Degrees past either slope over which it fades out.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeFade: f32,
}

/// An edit layer: hand edits laid over the heights, the paint overlay and the holes as the stages before it left them, in metres about the terrain's centre. Positions are metres, never samples, and heights it does not state come from the ground it receives, so the edits hold when the seed, the samples or an earlier stage change; editing one re-runs this stage and the stages after it.
#[og::desc]
pub struct TerrainEditDesc {
    /// Where the layer acts; absent, everywhere.
    pub mask: Option<EditMaskDesc>,
    /// The edits, in order, each over what the one before it left.
    pub edits: List<TerrainEditOp>,
}

/// One step of a terrain, run in the order the stages list them; each reads the heights the step before it wrote.
#[og::union(tag = "kind")]
pub enum TerrainStage {
    /// Branching ridges and gullies aligned to the current slope.
    gullies(GulliesDesc),
    /// Fluvial erosion by stream power over the whole terrain.
    erosion(FluvialErosionDesc),
    /// Thermal erosion down the talus slope.
    thermal(ThermalErosionDesc),
    /// Terraces.
    terraces(TerracesDesc),
    /// Dunes of sand.
    dunes(DunesDesc),
    /// A sandy beach along a waterline.
    beach(BeachDesc),
    /// The shore around the sea level.
    shore(ShoreDesc),
    /// Lakes and rivers on the heights as they stand, their channels carved. At most one, after every stage that changes the ground but roads and plots, which may follow it: roads bridge or ford its rivers and treat its lakes as deep water, and plots keep clear of it.
    water(TerrainWaterDesc),
    /// The heights limited to a range.
    clamp(ClampDesc),
    /// Authored channels.
    channels(ChannelsDesc),
    /// Blends back toward the source.
    preserve(PreserveDesc),
    /// The ground eased to one height at the edge of the world: into the sea, or up into mountains.
    edge(TerrainEdgeDesc),
    /// The material control map over the final heights: listed after every stage that moves the ground (roads, plots and edits that move it included), so its slopes, heights and cuts are the ones drawn; what roads, plots and edits paint lies over it.
    materials(MaterialsDesc),
    /// Roads routed over the heights and conformed into them; a later stage that moves the ground carries their stations with it, except on bridges.
    roads(RoadsDesc),
    /// Plots along the latest roads stage's roads, near its sites; their heights and slope are read from the final ground.
    plots(PlotsDesc),
    /// An edit layer over everything before it; one that moves the ground is listed before the water stage, while paint, holes and fills may follow it.
    edit(TerrainEditDesc),
    /// Cliffs: each steep band of the ground as it stands cut into a scarp, the ground stepped and a bedded rock face standing over the step, drawn with the terrain. After the corridors, before the materials.
    cliffs(CliffsDesc),
    /// Natural caves one can walk into, each from a mouth in a hillside through passages to its deepest room. After the cliffs, before the materials.
    caves(TerrainCavesDesc),
    /// Hillsides too steep for loose earth cut by gullies, their beds standing out as ledges. After the cliffs, before the materials.
    slopes(SlopesDesc),
}

/// How a cliff has aged: og.procgen.weathering's sun, rain and running water over its faces, and water that seeps out between its beds. Streaks and patches are cut finer than its triangles. A cliff takes a few tenths of a second longer to generate, by its area rather than its triangles, and a little longer to draw.
#[og::desc]
pub struct CliffWeatheringDesc {
    /// How long it has stood.
    #[og::default(50)]
    #[og::min(0)]
    #[og::max(10000)]
    pub years: f32,
    /// Degrees north of the equator, as og.Season.latitude: which sides the sun reaches.
    #[og::default(45)]
    #[og::min(-90)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub latitude: f32,
    /// The heading the sun rises at, as og.DayNight.azimuth: about +Y from +Z towards +X.
    #[og::default(90)]
    #[og::unit(deg)]
    pub azimuth: f32,
    /// How wet the climate is: 0 a desert, 1 a rainforest. Stains go at its pace, and moss gets as far as it lets it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub rain: f32,
    /// How far the prevailing wind carries rain along x and z (a Vector2's y is z) for each metre it falls.
    pub slant: Vector2,
    /// How much water comes out between its beds: from few of them, in stretches, whether it rains or not. It runs down dark and glossy and stains what it runs over. 0: none; 1: a face that drips.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub seep: f32,
    /// Years for the sun to half bleach what faces it all day; 0: it never fades.
    #[og::default(40)]
    #[og::min(0)]
    pub fadeYears: f32,
    /// Years for the strongest runs of water to half stain what they run down; 0: it never stains.
    #[og::default(25)]
    #[og::min(0)]
    pub stainYears: f32,
    /// Years for moss to come half way to as far as it gets, which damp and light decide place by place (`mossCover`); 0: none grows.
    #[og::default(30)]
    #[og::min(0)]
    pub mossYears: f32,
    /// How much moss covers in the end, however long it stands, of what is dampest, lit and out of the sun. Drier, sunnier and steeper places stay barer in proportion.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub mossCover: f32,
    /// The size of the patches each change takes hold in; streaks are a third as wide.
    #[og::default(0.8)]
    #[og::min(0.01)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub patch: f32,
    /// How far it goes by patches: 0 evenly, 1 bare here and done there.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub patchiness: f32,
    /// What the rock's colour is multiplied by where the sun has bleached it, linear.
    #[og::default(1.25, 1.2, 1.1)]
    pub fade: Color,
    /// The same where water has stained it.
    #[og::default(0.42, 0.4, 0.37)]
    pub stain: Color,
    /// The same where moss and algae have covered it.
    #[og::default(0.45, 0.62, 0.2)]
    pub moss: Color,
}

/// One of the rocks a cliff's beds are of.
#[og::desc]
pub struct CliffRockDesc {
    /// What the layer's colour is multiplied by, linear, 0 to 1.99 each. Sandstone stained by iron over a grey layer: 1.36, 1.03, 0.76; dark shale: 0.5, 0.5, 0.52.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How many of the beds are of it, beside the other rocks' shares.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000)]
    pub share: f32,
}

/// The hillside between and above the cliffs as bedded rock. The beds that stand in the cliffs run on along the slope, a few at a time in a low riser with the next one stepped back on it, broken at joints, so a layer can be followed along the hill. The ground is laid under the treads. Blocks that have come off lie in the gullies and at the foot, where the basin's `apron` says so: strew them there in very different sizes, and grow what roots on the treads with og.procgen.dress on the cliffs. Bed, joint, relief, fracture, disorder, batter, rocks and weathering are the stage's.
#[og::desc]
pub struct CliffLedgesDesc {
    /// The slope from which the rock shows; gentler ground keeps its soil.
    #[og::default(38)]
    #[og::min(5)]
    #[og::max(80)]
    #[og::unit(deg)]
    pub slope: f32,
    /// The mean height of a riser: under one `bed` every bed is a step of its own, at several the hill climbs in low walls.
    #[og::default(1.2)]
    #[og::min(0.1)]
    #[og::max(20)]
    #[og::unit(m)]
    pub rise: f32,
    /// How much of the risers has broken off: at 0 each runs whole along the hill; the more, the more blocks are gone from the upper beds, and the oftener a riser breaks down along its bed until, where the ground is gentle enough for soil, it is lost under it for a stretch.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fallen: f32,
    /// How far down from the rock the fallen blocks lie, on `apron` (0: none do).
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(m)]
    pub reach: f32,
    /// How full of them the gullies are: at 1 no rock shows in one, at 0 the beds cross it.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fill: f32,
}

/// Natural caves in the terrain's hills. Each opens in a step cut into the foot of a slope, a wall of the hill's own beds that run out along the slope to either side, and winds through passages into rooms, its floor level enough to walk from the mouth to the deepest room and back. It needs no lamp: where the hill over a room is under 26 m thick its roof has fallen in, and the day comes down the shaft. The ground's cells it opens in are holes, its rock is drawn and collided as the cliffs are, and a file.navmesh of the terrain goes in. The terrain's `#spots` table (og.Spot, `og.table.load`) names its places. For rooms built by people use file.place.
#[og::desc]
#[og::aliases("cavern, grotto, tunnel, underground, dungeon entrance, mine")]
pub struct TerrainCavesDesc {
    /// The caves. Empty: one, where it suits the ground best.
    pub caves: List<TerrainCave>,
}

/// What a cave is worn into.
pub enum CaveRock {
    /// Uneven grey beds, and dripstone as far as it is `damp`.
    limestone,
    /// Thicker, warmer beds, their edges rounded, without dripstone.
    sandstone,
}

/// One natural cave. The terrain's seed and its place in the list give it its shape.
#[og::desc]
pub struct TerrainCave {
    /// Where its mouth is, x and z from the terrain's centre: at the foot of a slope that rises 1.25 times `height` and 1.8 m more within 16 m. Absent: the place that suits one best.
    #[og::unit(m)]
    pub mouth: Option<Vector2>,
    /// The way in from the mouth, about +y turning +z towards +x. Absent: up the slope.
    #[og::unit(rad)]
    pub heading: Option<f32>,
    /// How wide its passages are in the middle of their range; they narrow and widen along the way, and always let a person through.
    #[og::default(4.6)]
    #[og::min(2.4)]
    #[og::max(20)]
    #[og::unit(m)]
    pub width: f32,
    /// How high its passages are, likewise.
    #[og::default(3.6)]
    #[og::min(2.4)]
    #[og::max(20)]
    #[og::unit(m)]
    pub height: f32,
    /// How many rooms, one after another.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(12)]
    pub rooms: u32,
    /// The rooms' mean radius; none is of another's size.
    #[og::default(6.5)]
    #[og::min(3)]
    #[og::max(30)]
    #[og::unit(m)]
    pub room: f32,
    /// Metres it goes down for each metre in.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::max(0.3)]
    pub fall: f32,
    /// What it is worn into.
    pub rock: CaveRock,
    /// How much dripstone hangs and stands in limestone.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub damp: f32,
    /// Whether the roofs of its rooms have fallen in where the hill over them is thin enough. Off, it is dark past the mouth: hang lamps at its `light` spots.
    #[og::default(true)]
    pub shafts: bool,
    /// The terrain layer its rock is drawn with (0 to 15); absent, the one the materials stage paints the steepest ground with.
    pub layer: Option<u32>,
    /// The layer its floor is drawn with; absent, its rock's, which lies loose where it is level.
    pub floor: Option<u32>,
}

/// Cliffs on the ground as it stands: each band steeper than `slope` dropping `height` or more becomes a scarp. The ground is cut to the band's foot in front of it (under a talus apron) and filled to its top behind it, so the collision surface steps where the rock does, and a near-vertical bedded rock face stands over the step: hard beds jutting over recessed soft rock every `bed` metres, cut by joints about `joint` metres apart, drawn with `layer`. The wall a fall comes down is of the same rock, its beds at the same heights. For thin beds that run on across a whole face, as in flagstone, take a `bed` of 0.2 to 0.35, a `joint` of 4 or more, a low `disorder`, and a low `fracture`; thin beds cost triangles, 0.25 about a quarter more than 0.35.
#[og::desc]
pub struct CliffsDesc {
    /// The least slope a cliff's ground stands at.
    #[og::default(50)]
    #[og::min(10)]
    #[og::max(89)]
    #[og::unit(deg)]
    pub slope: f32,
    /// The least drop of a band to be a cliff.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Metres between stations along a face.
    #[og::default(1)]
    #[og::min(0.25)]
    #[og::max(8)]
    #[og::unit(m)]
    pub step: f32,
    /// How far a hard bed juts out of the soft rock under it.
    #[og::default(1.2)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    pub relief: f32,
    /// Metres from one bed to the next.
    #[og::default(1.2)]
    #[og::min(0.1)]
    #[og::max(50)]
    #[og::unit(m)]
    pub bed: f32,
    /// The share of each bed that is hard rock.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub hard: f32,
    /// The mean length of a bed's blocks between joints.
    #[og::default(3)]
    #[og::min(0.2)]
    #[og::max(100)]
    #[og::unit(m)]
    pub joint: f32,
    /// How far the face leans back from vertical (0: a sheer wall).
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(40)]
    #[og::unit(deg)]
    pub batter: f32,
    /// How high the talus apron at the foot stands against the face, as a share of its drop; it runs out at 35 degrees, and in a long one ribs of the hill's rock stand out of the scree (0: none).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(0.6)]
    #[og::unit(ratio)]
    pub talus: f32,
    /// How far the rock is broken within its joints: 0 stands in whole blocks without a crack through any, 1 in pieces down to a tenth of a block, the larger of them cracked too. Which way the cracks run is disorder's.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fracture: f32,
    /// How far its breaks stray from its beds and joints: at 0 they run level and upright, a bed keeps its height along the whole face and faces lie parallel; from 0.5 the beds slip by up to a third of `bed` between stretches of the face; at 1 they bend and two in three of the cracks fracture makes run aslant, neighbours the same way. Low, up to 0.3, hardly a crack is aslant; it adds none of its own.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub disorder: f32,
    /// The largest radius its edges have worn round to, broadly here and hardly there, as a share of `bed` or `joint`, whichever is less: thick rock wears as round as thin. At 0 the blocks are as they broke, flat faces that meet in sharp edges; at 0.1 the edges are just dulled; at 0.5, the most, every edge that stands out is round and the rock looks soft. A radius over 0.1 m adds triangles along every edge.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(ratio)]
    pub wear: f32,
    /// How thick the leaves within a bed are, unevenly; each has weathered back to a depth of its own.
    #[og::default(0.42)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::unit(m)]
    pub lamina: f32,
    /// The most one leaf steps out of the next (0: the faces are plain).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(m)]
    pub etch: f32,
    /// How far a face swells and sinks, in waves as long as its blocks (0: flat).
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(m)]
    pub swell: f32,
    /// How far its beds part into massive ones and runs of thin ones between them, up a face and on the `ledges` beside it alike. At 0 they are mixed, 0.2 to 2.2 times `bed`; at 1 one in seven is 2 to 4.4 times as thick, now and then another 1.2 to 2.2 times, and the rest a quarter to three quarters. Joints follow: far apart in a massive bed, close in a thin one, and no two beds part at the same places, so ledges do not look like laid masonry. The mean stays `bed`; the thin runs cost triangles.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub contrast: f32,
    /// The terrain layer the faces are drawn with (0 to 15), whatever the layers' slope rules lay there; their foot and lip take the ground's; absent: the layers' slope rules decide by the face's slope, and a layer without one shows where the materials stage, which reads that slope too, or paint lays it.
    pub layer: Option<u32>,
    /// The layer painted over the talus aprons at the faces' feet (0 to 15), over the materials, thinning out to their toes; absent paints none. Name `layer` with it: a face without one takes what is painted beside it, so this too.
    pub apron: Option<u32>,
    /// The rocks its beds are of, up to 16: each bed, or a few that follow one another, is one of them by its share, along the whole face and in the wall a fall comes down. Absent: all of one rock, a little lighter here than there.
    pub rocks: Option<List<CliffRockDesc>>,
    /// Where the ground's cliffs become this rock, found on the ground as it was before any cliffs stage: from half its weight on; absent, everywhere. Stages listed one after another so give one terrain several rocks: a cliff that runs on past the edge into another's `mask`, and is a cliff by that stage's `slope` and `height` too, goes on there in its rock, the two meeting at full height on one line, a joint or two into each other. Where none goes on with it, it ends at the edge, its rock coming down into the slope over up to a third of its length. What an earlier stage has built on stays its own. A stage that makes no cliff is warned of at cook.
    pub mask: Option<EditMaskDesc>,
    /// How its faces have aged in sun and rain, and what water comes out of them; absent, they are as fresh as their layer.
    pub weathering: Option<CliffWeatheringDesc>,
    /// Steps the slopes that are no cliff by the same beds; absent, they keep their ground.
    pub ledges: Option<CliffLedgesDesc>,
}

/// The detail level's noise: fractal noise in the world frame added to the macro heights, its domain warped, faded in by the macro height from `floor` of it on low ground to all of it from fadeTop, so mountains are more rugged than plains and plains keep relief at walking scale.
#[og::desc]
pub struct TerrainDetailNoiseDesc {
    /// Noise basis or fractal shaping (ridged: sharp crests).
    pub kind: NoiseKind,
    /// Layers summed.
    #[og::default(5)]
    #[og::min(1)]
    #[og::max(12)]
    pub octaves: u32,
    /// Metres between the first octave's features.
    #[og::default(200)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// Frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// Amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Metres the noise moves the ground up and down at most.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    pub amplitude: f32,
    /// Metres two smooth noises of the first wavelength push its domain along x and z (0: none). Past about a tenth of the wavelength the domain folds and draws parallel ridges along the slopes.
    #[og::min(0)]
    #[og::max(1000000)]
    #[og::unit(m)]
    pub warp: f32,
    /// The macro height below which only `floor` of the noise shows; it fades in to all of it at fadeTop. Equal to fadeTop or above it: all of it everywhere.
    #[og::unit(m)]
    pub fadeBottom: f32,
    /// The macro height from which the whole noise shows.
    #[og::unit(m)]
    pub fadeTop: f32,
    /// The share of the noise kept below fadeBottom: lowlands' relief at walking scale (0: smooth plains).
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub floor: f32,
}

/// One step of a terrain's detail level, run on every tile in the order the stages list them. Each reaches a bounded distance, so a tile computes its edge as its neighbour does.
#[og::union(tag = "kind")]
pub enum TerrainDetailStage {
    /// Branching ridges and gullies aligned to the current tile's slope.
    gullies(GulliesDesc),
    /// Fluvial erosion over the macro drainage: each fine sample's drainage area is the macro flow's under it (the macro level lists a flow step), its fall routed on blocks of the lattice, so channels deepen where the macro rivers run and no block edge gathers water.
    erosion(FluvialErosionDesc),
    /// Thermal erosion down the talus slope.
    thermal(ThermalErosionDesc),
    /// Terraces.
    terraces(TerracesDesc),
    /// The shore around the sea level.
    shore(ShoreDesc),
    /// The heights limited to a range.
    clamp(ClampDesc),
    /// The materials' control map over the tile's heights; flow, wetness and moisture read the macro flow (moisture's `scale` in macro samples) and water the distance to the macro water.
    materials(MaterialsDesc),
}

/// A terrain larger than one field, as two levels. The TerrainDesc's columns × rows are then the macro map over the whole size: its source and stages run once over the world, so erosion, drainage and rivers organise the continent. The world is cut into tilesX × tilesZ tiles of samples × samples fine samples, neighbours sharing their edge samples; each tile reads the macro map under it (bicubic), adds the detail noise and runs the detail stages. The terrain then has tilesX × (samples - 1) + 1 columns (at most 16385 as one field, from a file.terrain or og.procgen.heightmap; a world whose tiles are made one by one, by og.terrain.stream or og.procgen.terrainTile, may have more, up to 4,000,000 samples and metres from its zero), and neighbouring tiles agree at their edges bit for bit.
#[og::desc]
pub struct TerrainDetailDesc {
    /// Tiles along x.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(4096)]
    pub tilesX: u32,
    /// Tiles along z.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(4096)]
    pub tilesZ: u32,
    /// Fine samples along each side of a tile, its edges shared with its neighbours.
    #[og::default(513)]
    #[og::min(17)]
    #[og::max(4097)]
    pub samples: u32,
    /// The column of the world's -x tile; the world is the tiles firstX to firstX + tilesX - 1, and may lie on both sides of zero (-tilesX / 2: about its middle). A tile's address is its place: tile x's first sample stands at column x × (samples - 1), x × (samples - 1) × spacing metres from the world's zero, the corner of tile 0. The detail noise, the breakups, the strata and detail erosion's blocks stand from that zero, so a world grown on its -x side by a lower firstX keeps them on the ground they were on. The source, moisture's noise and the macro stages stay relative to the whole world's extent.
    pub firstX: i32,
    /// The row of the world's -z tile, as firstX along z.
    pub firstZ: i32,
    /// Noise added to the macro heights; absent, none.
    pub noise: Option<TerrainDetailNoiseDesc>,
    /// The detail steps, in order.
    pub stages: List<TerrainDetailStage>,
    /// Walking-scale relief after the stages; absent, none.
    pub breakup: Option<TerrainBreakupDesc>,
}

/// Walking-scale relief over a tiled terrain's detail: short-wavelength noise added after the detail stages that change the ground, before the materials, at full amplitude where the ground is steep or the stages scoured it (rock breaking through), `soil` of it where it is level and undisturbed, and less where the stages laid sediment down. Graded ground (water, road beds, pads) keeps its shape.
#[og::desc]
pub struct TerrainBreakupDesc {
    /// Noise basis or fractal shaping (ridged: sharp rock; billow: rounded soil).
    #[og::default(ridged)]
    pub kind: NoiseKind,
    /// Layers summed.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(8)]
    pub octaves: u32,
    /// Metres between the first octave's features.
    #[og::default(12)]
    #[og::min(0.5)]
    #[og::max(30)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// Frequency multiplier per octave.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub lacunarity: f32,
    /// Amplitude multiplier per octave.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub gain: f32,
    /// Metres the noise moves rock up and down at most.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    pub amplitude: f32,
    /// The share of the amplitude level, undisturbed ground keeps.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub soil: f32,
    /// The slope at which the ground starts to turn to rock.
    #[og::default(15)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMin: f32,
    /// The slope from which it is all rock.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMax: f32,
    /// Metres the detail stages lowered (scoured: rock) or raised (sediment: smooth) the ground by for the whole effect.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub scour: f32,
}

/// A terrain's heightfield: its samples, its source and its stages, the one shape `file.terrain` cooks and og.procgen.heightmap runs (bit for bit the same on both). Each stage is cached by its parameters and its inputs, so editing a late stage re-runs only the stages from it on.
#[og::desc]
pub struct TerrainDesc {
    /// World extent along x and z; the samples span it edge to edge.
    #[og::default(256, 256)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Samples along x.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// Seeds the noise, the erosion's drops and the moisture noise.
    #[og::default(1)]
    pub seed: u32,
    /// The sea level: shore flattens around it, flow drains into it, rivers run into it.
    #[og::unit(m)]
    pub sea: Option<f32>,
    /// The noise source; absent, the heights given beside the desc are the source.
    pub noise: Option<TerrainNoiseDesc>,
    /// The bedrock its thermal and cliffs stages cut, at both levels of a tiled world (by default level beds and none of them hard).
    pub strata: StrataDesc,
    /// The steps, in order, in phases: relief (gullies, erosion, thermal, terraces, dunes, beach, shore, clamp, channels, preserve), then water, then roads and plots, then cliffs, then slopes, then materials; edit layers stand anywhere before the materials (after them, only paint).
    pub stages: List<TerrainStage>,
    /// A tiled world: the source and stages above are its macro level over the whole size, and these its detail tiles. Absent, the terrain is one field of columns × rows.
    pub detail: Option<TerrainDetailDesc>,
}

/// Generated procedural heightfield and optional material control map, ready for og.terrain.create.
pub struct HeightmapResult {
    /// Samples along x, its halo not included.
    pub columns: u32,
    /// Samples along z, its halo not included.
    pub rows: u32,
    /// Samples beyond them on every side, its neighbours' own: og.procgen.terrainTile's halo, else 0. heights and control hold them too, laid out as og.terrain.create and og.procgen.place take them.
    pub halo: u32,
    /// Lowest generated height, its halo's not counted.
    #[og::unit(m)]
    pub minHeight: f32,
    /// Highest generated height, its halo's not counted.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Total length of carved river channels.
    #[og::unit(m)]
    pub riverLength: f32,
    /// Row-major heights in metres (`(columns + 2 * halo) * (rows + 2 * halo)`).
    pub heights: Float32Array,
    /// RGBA8 material control-map pages (four bytes a sample of `heights`, page after page) from the materials stage with the roads', plots' and edits' paint over it, or null when no stage wrote one.
    pub control: Option<Uint8Array>,
    /// Where wheels run on its roads (RGBA8 a sample of `heights`): og.terrain.create's tracks, which draws ruts finer than its samples. Null without a control map or a road whose section has a rut, a part lying lower than the parts either side of it.
    pub tracks: Option<Uint8Array>,
    /// What its roads and plots stages laid; empty lists without them.
    pub settlement: TerrainSettlement,
    /// One byte per cell (`(columns - 1) * (rows - 1)`, 1 cut out) from hole and fill edits, or null when no edit cut one: og.terrain.create's holes.
    pub holes: Option<Uint8Array>,
    /// The lengths of road that stand with the tile, made (og.procgen.terrainTile; else empty: og.procgen.splineRibbon sweeps settlement.roads, and a scatter asset's `roads` cooks them).
    pub roads: List<RoadStretch>,
}

/// A length of a road, swept from its section and ready to mount: an entity at `position` (plus the terrain entity's own) for each part, and one with a trimesh og.Collider of `collision`. Mount it once, by `road` and `from`, while any of `tiles` is mounted. Where two stretches of a road meet, their edges are the same points, normals and uvs. It lies on the ground as it was generated: a game that digs under a road moves or removes the stretch itself.
pub struct RoadStretch {
    /// The road: an index into settlement.roads, the same in every tile.
    pub road: u32,
    /// Distance along the road it starts at.
    #[og::unit(m)]
    pub from: f32,
    /// Distance along the road it ends at, at most a tile's side on (a bridge: where its piers allow).
    #[og::unit(m)]
    pub to: f32,
    /// Whether it is a bridge: whole, however many tiles it crosses, but a stone one longer than a tile's side, cut at piers.
    pub bridge: bool,
    /// The tiles it stands with: the one it lies in, or every tile a bridge touches (each answers the same bridge, so none is missing while its neighbours are not loaded).
    pub tiles: List<TileAddress>,
    /// Where its meshes stand: a tile's -x, -z corner, from the world's zero.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its section's parts, inside out, then a stone bridge's: stone, break (the fresh stone a chip lays bare) and mortar.
    pub parts: List<RoadPart>,
    /// The solid of all of them, about its position: a trimesh collider's and a navmesh bake's input.
    pub collision: BuildingShape,
}

/// One part of a road stretch: give it a material by its name.
pub struct RoadPart {
    /// The CorridorPart's name, or the stonework's.
    pub name: String,
    /// Its closed solid, about the stretch's position. Its uvs are metres: u across the part, v from the road's start (a material's mapRepeat is textures per metre).
    pub mesh: SplineMesh,
    /// Linear r g b a per vertex, each stone a little darker or lighter, for og.render.bufferGeometry's colors; null: white.
    pub colors: Option<Float32Array>,
}

/// What a terrain's roads and plots stages laid, as a cooked `file.terrain` keeps it beside its heights: the shape a building or scatter asset that names the terrain by content ref reads. Terrain-local metres: x and z about the terrain's centre (its entity's origin, the og.Terrain's frame), y the height as the terrain draws it; the terrain's entity's og.Transform places them in the world.
pub struct TerrainSettlement {
    /// The terrain's extent along x and z, centred on its entity (og.procgen.terrainTile: the whole world's, and its positions metres from the world's zero).
    #[og::unit(m)]
    pub size: Vector2,
    /// The terrain's sea level, when it has one.
    #[og::unit(m)]
    pub sea: Option<f32>,
    /// The sites its roads stages chose, in stage order.
    pub sites: List<TerrainSite>,
    /// The plots its plots stages laid.
    pub plots: List<TerrainPlot>,
    /// The roads its roads stages laid, in stage order.
    pub roads: List<TerrainRoad>,
}

/// A settlement site a roads stage chose.
pub struct TerrainSite {
    /// Terrain-local x and z (a Vector2's y is z).
    #[og::unit(m)]
    pub position: Vector2,
    /// Its score, 0 to 1.
    pub score: f32,
}

/// A plot a plots stage laid: the ground a building, a yard or placement fills. Terrain-local metres.
pub struct TerrainPlot {
    /// Four corners, x and z (a Vector2's y is z), counter-clockwise seen from above; footprint[0] → footprint[1] is the frontage on the road.
    #[og::unit(m)]
    pub footprint: List<Vector2>,
    /// The ground's mean height inside it (its pad's height when levelled).
    #[og::unit(m)]
    pub height: f32,
    /// The ground's lowest height inside it.
    #[og::unit(m)]
    pub minHeight: f32,
    /// The ground's highest height inside it.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// The ground's slope inside it (a least-squares plane).
    #[og::unit(deg)]
    pub slope: f32,
    /// The site it belongs to: an index into HeightmapResult.sites.
    pub site: u32,
    /// The road it fronts: an index into HeightmapResult.roads.
    pub road: u32,
}

/// A road a roads stage laid, in terrain-local metres. A linear og.path through its stations is the road as conformed: hand it to og.procgen.splineRibbon for its surface and splineAlong for its posts and lamps.
pub struct TerrainRoad {
    /// Its stations: x, the road's height, z.
    #[og::unit(m)]
    pub stations: List<Vector3>,
    /// Each station's distance along it.
    #[og::unit(m)]
    pub distances: List<f32>,
    /// Distance ranges [from, to] it bridges (spans for its spline and ribbon).
    #[og::unit(m)]
    pub bridges: List<Vector2>,
    /// Distance ranges [from, to] it fords.
    #[og::unit(m)]
    pub fords: List<Vector2>,
    /// Its cross-section, as its roads stage gave it.
    pub section: CorridorSection,
    /// How the section changes along it, `seed` this road's own.
    pub vary: CorridorVaryDesc,
    /// How the ground lay at each station before the road: how low and wet (x) and how much rock (y), 0 to 1. Empty where the section does not change.
    pub lies: List<Vector2>,
    /// The metres the ground stood over the road at each station before it, 3 m past its section, left (x) and right (y). Empty as `lies`.
    #[og::unit(m)]
    pub beside: List<Vector2>,
    /// How its bridges are laid in stone, as its roads stage gave it.
    pub stoneBridge: Option<StoneBridgeDesc>,
}

/// Run a terrain's stages (the same TerrainDesc as `file.terrain`) and answer its heightmap and material control map as native TypedArrays (hand directly to og.terrain.create).
#[og::aliases(
    "runtime heightmap, terrain generation at run time, hydraulic erosion, thermal erosion, biome map, material map, terrain texturing rules, terrain edit layer, sculpt, flatten, brush, stamp, paint terrain, non-destructive edit"
)]
#[og::returns(
    "Refused for invalid dimensions, a parameter outside its range, a source missing or given twice, preserve weights without a preserve stage, rivers, materials or shore without the flow or sea they read, a stage out of the order the stages state (one that moves the ground after the materials, a relief stage after the water, a corridor after the cliffs), or an edit's shape or stamp that is not finite or whole."
)]
pub fn heightmap(
    /// Size, source and stages.
    desc: TerrainDesc,
    /// The source when desc.noise is absent: row-major metres (columns × rows), used as they are.
    #[og::optional]
    heights: Option<Float32Array>,
    /// The preserve stage's weights, columns × rows in 0..1.
    #[og::optional]
    preserve: Option<Float32Array>,
) -> Result<HeightmapResult> {
}

/// Make one tile of a tiled terrain (a TerrainDesc with `detail`) at run time, as `file.terrain` cooks it: the macro level over the whole world, then tile (x, z)'s detail. Its heights and control map are samples × samples, its -x, -z corner at x × (samples - 1) × spacing and z × (samples - 1) × spacing metres from the world's zero; neighbouring tiles share their edge samples bit for bit. Give og.terrain.create startX and startZ `x * (samples - 1)` and `z * (samples - 1)`, so what grows on the tiles is one world's. Its settlement's roads are the whole world's; `roads` holds the stretches of them that stand with this tile, as meshes; its sites and plots are those whose point (a plot's centre) lies in the tile, so each belongs to one tile. Positions are metres from the world's zero, as the tiles' are.
///
/// A world's tiles agree only within one desc: the macro level is normalised and eroded over the whole extent, so adding tiles to it later moves the ground already made (detail.firstX and firstZ keep the noises in place, not the macro level). Fix the world's bounds before anyone builds in it, or make every tile again after growing it.
#[og::aliases(
    "terrain tile, tiled terrain, large world, world tiles, chunked terrain, generate terrain chunk, terrain streaming"
)]
#[og::returns(
    "Refused for a desc without detail, a tile outside its tiles, or anything og.procgen.heightmap refuses."
)]
pub fn terrainTile(
    /// Size, source, stages and the detail level.
    desc: TerrainDesc,
    /// The tile's column, detail.firstX to detail.firstX + tilesX - 1.
    x: i32,
    /// The tile's row, detail.firstZ to detail.firstZ + tilesZ - 1.
    z: i32,
    /// The macro source when desc.noise is absent: row-major metres (columns × rows), used as they are.
    #[og::optional]
    heights: Option<Float32Array>,
    /// The preserve stage's weights, columns × rows in 0..1.
    #[og::optional]
    preserve: Option<Float32Array>,
    /// Samples more on every side (at most 4096), which the neighbours own, bit for bit as they make them. Hand the result to og.terrain.create whole and an edge shades as its neighbour's does, with 1 for a tile up to 128 cells across, 3 up to 256 and 7 up to 512 (a far tile is drawn from every second, fourth, … sample, each filtered; cells across a power of two keep those in step); hand it to og.procgen.place and plants keep their spacing across the edge, with PlaceResult.reach / spacing rounded up. og.GroundCover grows across the edge as on one ground with a wider one: a warning names it. 0: none, and nothing extra is made.
    #[og::optional]
    halo: u32,
) -> Result<HeightmapResult> {
}

/// One material part of a generated prototype. All levels share its root and axes.
pub struct PrototypePart {
    /// Finest geometry, shared by every placement of this kind.
    pub geometry: Geometry,
    /// Material of this part.
    pub material: Material,
    /// Optional first reduction, as for CoverMesh.
    #[og::optional]
    pub coarse: Geometry,
    /// Maximum deviation in metres of the first reduction.
    #[og::optional]
    pub coarseError: f32,
    /// Optional second reduction.
    #[og::optional]
    pub far: Geometry,
    /// Maximum deviation in metres of the second reduction.
    #[og::optional]
    pub farError: f32,
}

/// Build a shared prototype once, never per instance. Return one part per material.
#[og::callback]
pub fn PrototypeGenerator(
    /// World that owns the geometry and materials.
    world: World,
    /// Placement kind assigned to the entry.
    kind: u32,
) -> List<PrototypePart> {
}

/// One entry in an instance palette. Swap only source to change its appearance without moving its sites.
pub struct PrototypeEntry {
    /// Unique kind from the placement stream (0 to 65535).
    pub kind: u32,
    /// Cooked model ID as for og.load.gltf ("base/models/rock" for content/models/rock.ts), or a generator with the same local scale and pivot.
    pub source: OneOf<String, PrototypeGenerator>,
    /// Wind response shared by model and generated parts. Default zero.
    #[og::optional]
    pub sway: f32,
    /// Per-copy colour variation, as for GroundCover.
    #[og::optional]
    pub colorVariation: f32,
}

/// Mount an instance palette as GroundCover. Each generated part uses CoverMesh, each asset uses CoverModel. Returns the entities in entry then part order. Collision stays with the original InstanceSet.
#[og::host(false)]
pub fn mountPalette(
    /// World owning the instances.
    world: World,
    /// Placement from og.terrain.createInstances or a cooked scatter.
    instances: InstanceSet,
    /// One source per kind to draw.
    entries: List<PrototypeEntry>,
    /// Shared transform. A supplied name is suffixed by kind and part index.
    #[og::optional]
    transform: SpawnDesc,
) -> Result<List<Entity>> {
}

/// Jointed blocks where a heightfield cuts through successive beds of rock.
#[og::desc]
pub struct OutcropDesc {
    /// Final ground in metres, row major from the negative corner.
    pub heights: Float32Array,
    /// Samples along x.
    pub columns: u32,
    /// Sample spacing along x and z in metres.
    #[og::default(1, 1)]
    pub spacing: Vector2,
    /// Bed thickness in metres.
    #[og::default(0.7)]
    pub bed: f32,
    /// Horizontal distance between joints in metres.
    #[og::default(1.6)]
    pub joint: f32,
    /// The least slope that shows rock.
    #[og::default(42)]
    #[og::unit(deg)]
    pub slope: f32,
    /// Number of distinct rockGeometry prototypes, each as large as OutcropBlocks.sizes says, with the bottom at y zero.
    #[og::default(6)]
    pub variants: u32,
    /// Joint and prototype variation.
    pub seed: u32,
    /// Long-term seepage habitat per sample, 0..1, not current weather. Above 0.5 selects the moss-line kinds offset by variants.
    pub seepage: Option<Float32Array>,
    /// How far loose ground buries the rock at each sample, 0 bare to 1, such as og.procgen.basin's apron: the fewer blocks stand there, and none at 1.
    pub buried: Option<Float32Array>,
    /// Channels from basin.water, in the same frame as the heights: no block reaches into one, however wide it is, so none dams a stream or stands in a fall. The others stay where they were.
    pub rivers: List<BasinRiver>,
}

/// What og.procgen.outcrop laid.
pub struct OutcropBlocks {
    /// The blocks: kind is the variant, or the variant plus variants on the moss line, and scale is about 1.
    pub placement: PlaceResult,
    /// Each variant's width, height and depth in metres, one after another: its rockGeometry's size, whose `jointed` near 0.8 gives the blocks level tops and upright sides. A block takes the variant nearest its own size, so a texture in metres keeps its grain.
    pub sizes: Float32Array,
    /// How much of each sample of the ground lies under a block, 1 under it to 0 a sample's spacing out. As a mask in a PlaceLayer's exclude it keeps grass and ferns from growing inside the blocks.
    pub covered: Float32Array,
}

/// Trace exposed strata along the final relief, with a common bedding height and staggered joints. Draw placement with GroundCover.instances in the frame of landscape placements.
#[og::returns(
    "Refused for invalid fields, more than 4194304 samples, more than 65536 blocks or excessive contour crossings."
)]
pub fn outcrop(
    /// Surface and joint spacing.
    desc: OutcropDesc,
) -> Result<OutcropBlocks> {
}

/// How a rock face has aged, as CliffWeatheringDesc says.
pub struct CliffAging {
    /// Four per vertex, 0 to 255: how wet with what seeps out of the rock, how stained, bleached and overgrown.
    pub amounts: Uint8Array,
    /// The size of their patches in metres.
    pub patch: f32,
    /// How far they go by patches, 0 to 1.
    pub patchiness: f32,
    /// What the rock's colour is multiplied by where it is bleached, linear.
    pub fade: Color,
    /// The same where it is stained.
    pub stain: Color,
    /// The same where it is overgrown.
    pub moss: Color,
}

/// One bedded rock face, in metres from the terrain's negative x,z corner, or the hill's own ground laid over the step behind its crest.
pub struct BasinCliff {
    /// The terrain layer its rock is drawn with; null: the layers' rules decide.
    pub layer: Option<u32>,
    /// Mean bed spacing in metres. 0 without a layer: it is the hill's ground, drawn as the terrain is, with what grows there.
    pub bed: f32,
    /// How high each face stands in metres where the mesh holds many, one above another up a hill, as a cliffs stage's `ledges` do. Over a quarter of it, 0.6 m at most, a face's foot takes the look of the ground. Absent: the mesh is one face, as high as it is.
    #[og::optional]
    pub rise: f32,
    /// Indexed rock face, with its generated normals and UVs.
    pub mesh: SplineMesh,
    /// What the rock of each vertex's bed multiplies the layer's colour by: red, green and blue, 128 for one. Absent: nothing.
    #[og::optional]
    pub tint: Uint8Array,
    /// How it has aged; absent: not at all.
    #[og::optional]
    pub aging: CliffAging,
}

/// A connected channel in downstream order, from the terrain's negative x,z corner.
pub struct BasinRiver {
    /// Repeated x, water elevation, z, width, depth, speed, whitewater fraction, bank run and flow (metres, seconds). The flow is the water carried, in cubic metres per second: at `source` what fills the channel's `width` and `depth` at 1 m/s, and in proportion to the ground draining to it from there on. The last station's is the outflow at the mouth.
    pub stations: Float32Array,
    /// Station indices of waterfall lips on unscaled terrain. The next station is the landing. Nonuniform scaling can change which drops qualify.
    pub falls: Uint32Array,
    /// Index of the source lake, if any.
    pub lake: Option<u32>,
}

/// A lake surface in the same corner-relative frame as river stations.
pub struct BasinLake {
    /// Water elevation in metres.
    pub level: f32,
    /// Surface area in square metres.
    pub area: f32,
    /// Maximum depth in metres.
    pub depth: f32,
    /// Surface vertices as x, elevation, z triples.
    pub positions: Float32Array,
    /// Triangle indices into positions.
    pub indices: Uint32Array,
}

/// Pass to terrain.create with the basin's size and heights for og.TerrainWater.
pub struct BasinWater {
    /// Extent along x and z. Must match the receiving terrain.
    pub size: Vector2,
    /// Sea elevation from the terrain recipe, null for an inland basin.
    pub sea: Option<f32>,
    /// One reach per river.
    pub rivers: List<BasinRiver>,
    /// Surfaces in lakeMap order.
    pub lakes: List<BasinLake>,
}

/// Terrain and its co-generated bedrock and drainage. Use the water and cliffs stages of TerrainDesc.
pub struct BasinResult {
    /// Final carved heightfield, roads and material pages as in heightmap.
    pub terrain: HeightmapResult,
    /// Separate faces for spatial culling.
    pub cliffs: List<BasinCliff>,
    /// Thickness of thermal debris at each sample in metres, if generated.
    pub scree: Option<Float32Array>,
    /// How much of each sample is a cliff's talus apron, 1 at its face to 0 at the toe, with a cliffs stage: where the blocks it has shed lie. The largest of them roll furthest. The wall of a fall has one too, on its banks, as wide as that stage's talus makes it.
    pub apron: Option<Float32Array>,
    /// Distance to water in metres, if generated.
    pub shore: Option<Float32Array>,
    /// Channels and lake meshes for rendering and buoyancy.
    pub water: BasinWater,
    /// One lake index plus one per macro sample, zero outside lakes. Empty without water.
    pub lakeMap: Uint32Array,
}

/// Generate the terrain, its geological faces and channels in one solve. Use heightmap when only the ground is needed.
#[og::returns("Refused for invalid terrain inputs as in heightmap.")]
pub fn basin(
    /// The same stages and dimensions as heightmap.
    desc: TerrainDesc,
    /// Source heights when noise is absent.
    #[og::optional]
    heights: Option<Float32Array>,
    /// Preserve weights, if used.
    #[og::optional]
    preserve: Option<Float32Array>,
) -> Result<BasinResult> {
}

/// Blocks that lie along a river's banks, as under a cliff or in a gorge, where the water has not carried them far: thickest at the waterline, thinner up the bank.
#[og::desc]
pub struct RiverBlocksDesc {
    /// How much of the bank they take where they lie thickest. Near 1 they lie against one another.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cover: f32,
    /// How far up the bank from the waterline the last of them lie.
    #[og::default(2)]
    #[og::min(0.1)]
    #[og::max(20)]
    #[og::unit(m)]
    pub width: f32,
    /// The longest one's length. A few are near as long, most of them under a third of it.
    #[og::default(0.9)]
    #[og::min(0.1)]
    #[og::max(4)]
    #[og::unit(m)]
    pub size: f32,
    /// How round the water has worn them: 0 the joints' own edges, 1 a cobble.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub wear: f32,
    /// How high over the river the splash keeps them wet and dark. 0: as dry as the rest.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(5)]
    #[og::unit(m)]
    pub splash: f32,
}

/// River deposits and attached plants in the basin's corner-relative frame.
#[og::desc]
pub struct RiparianDesc {
    /// Final bed, in metres, from basin.terrain.
    pub heights: Float32Array,
    /// Samples per row.
    pub columns: u32,
    /// Terrain extent in metres along x and z.
    pub size: Vector2,
    /// Channels from basin.water, including fall landings.
    pub rivers: List<BasinRiver>,
    /// Lakes from basin.water.
    pub lakes: List<BasinLake>,
    /// Sea elevation in metres from basin.water, null inland.
    #[og::unit(m)]
    pub sea: Option<f32>,
    /// Faces from basin.cliffs to receive moss and ferns. Ferns root above the rivers, lakes and sea given here.
    pub cliffs: List<BasinCliff>,
    /// Long-term seepage at each bed sample, 0..1. No plants when absent.
    pub seepage: Option<Float32Array>,
    /// Gravel prototypes, 1..32. Index zero uses kind 0, subsequent indices i use kind i+3, leaving kinds 1..3 reserved.
    #[og::default(1)]
    pub gravelVariants: u32,
    /// Gravel candidate spacing in metres before flow sorting. Does not move boulders or change grain sizes.
    #[og::unit(m)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::default(0.064)]
    pub gravelSpacing: f32,
    /// Long-term sunward aspect for riverbed moss, degrees from +Z towards +X. The opposite face retains more water.
    #[og::unit(deg)]
    pub dryingAzimuth: f32,
    /// Over how many metres riverbed moss thins out from a closed mat to its last shoots, a third of it past where the mat would end. 0: it ends at a line.
    #[og::unit(m)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::default(0.14)]
    pub mossFringe: f32,
    /// Tufts of shoots a square metre standing out of the moss, in RiverbedResult.mossShoots; about 2500 of 16 mm hide the mat from close by. 0: none.
    #[og::min(0)]
    #[og::max(20000)]
    pub mossShoots: f32,
    /// Angular blocks along the banks in place of the few rounded boulders of the bed. They come in RiverbedResult.boulders, collide, and carry moss on what faces up where `seepage` wets them. Only for riverbed.
    pub blocks: Option<RiverBlocksDesc>,
    /// Placement stream.
    pub seed: u32,
}

/// Sort gravel by local flow and grow cover on wet ledges. GroundCover kinds: 0 gravel, 1 rounded boulders, 2 moss cushions (all centred unit diameters), 3 ferns (metre tall, rooted at zero). Decorative instances only, without collision or displacement of the bed.
#[og::returns(
    "Refused for invalid grids, channels, faces or seepage, over 4194304 samples, 16777216 candidate visits or 65536 instances."
)]
pub fn riparian(
    /// Carved terrain and drainage.
    desc: RiparianDesc,
) -> Result<PlaceResult> {
}

/// Physical river deposits, in the same corner-relative frame as basin.
pub struct RiverbedResult {
    /// Use instead of basin.terrain.heights. Only the bank transition is graded.
    pub heights: Float32Array,
    /// Flood exposure per graded bed sample, 0 sheltered to 1 submerged. A bank-height and channel-distance proxy, not a simulated flood history.
    pub inundation: Float32Array,
    /// Append to basin.cliffs before terrain.create for collision and river sampling. Uses terrain layer zero.
    pub boulders: List<BasinCliff>,
    /// Decorative skin on wet faces, empty without seepage. Draw once without collision.
    pub moss: SplineMesh,
    /// Linear RGBA per moss vertex, alpha how closely the shoots stand. Draw it with og.procgen.surface's moss albedo as it is and alphaTest 0.15: the mat then thins out over mossFringe, tallest shoots last.
    pub mossColors: Float32Array,
    /// Tufts on the moss, upright on its faces, fewer and shorter where it thins out: kind 0. Draw them with a CoverShape.moss prototype and its coarser levels on an og.GroundCover without seam.
    pub mossShoots: PlaceResult,
    /// Centred, unit-extent water-worn prototypes in gravelVariants order. Use their positions, indices and UVs with the gravel instances.
    pub gravel: List<GroundMesh>,
    /// GroundCover kinds: gravel as in gravelVariants and 3 ferns. Gravel tags hold wetness, 0 dry to 255 immersed, from the stone top relative to the local waterline.
    pub placement: PlaceResult,
}

/// Grade the banks, seat collision rocks and grow a continuous moss skin. Use instead of riparian for physical terrain.
#[og::returns(
    "Riparian input limits apply. At most 4194304 bank samples, 16777216 bank visits and 1048576 vertices each for rock and moss output."
)]
pub fn riverbed(
    /// Original carved terrain, drainage and faces.
    desc: RiparianDesc,
) -> Result<RiverbedResult> {
}

/// What a terrain volume does to the ground.
pub enum TerrainVolumeKind {
    /// Carve a tunnel: a tube along `points`, `radius` metres at each point (the last radius repeats), on a Catmull-Rom spline through them when `spline`.
    tunnel,
    /// Carve caves where 3D world-space `noise` exceeds `threshold`, inside the box `min` to `max`.
    cave,
    /// Add an arch of rock: a tube `radius[0]` metres thick along a half ellipse from `points[0]` to `points[1]`, its top `height` metres above their line and its feet sunk into the ground.
    arch,
}

/// One volume carved into a terrain or added onto it, in terrain-local metres (the terrain centred on its entity, as og.terrain.create's heights).
#[og::desc]
pub struct TerrainVolume {
    /// What it does.
    pub kind: TerrainVolumeKind,
    /// A tunnel's centre line (at least one point), or an arch's two feet.
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// A tunnel's radius at each point, or an arch's thickness: at least one, each above 0.
    #[og::unit(m)]
    pub radius: List<f32>,
    /// A tunnel passes through its points on a uniform Catmull-Rom spline instead of straight segments.
    pub spline: bool,
    /// An arch's rise above its feet.
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// A cave's noise: its seed, kind, octaves, frequency in cycles per metre, lacunarity and gain (always 3D, never warped).
    pub noise: FbmDesc,
    /// A cave's rock is carved where the noise is above this.
    #[og::min(-1)]
    #[og::max(1)]
    pub threshold: f32,
    /// A cave's box: its lowest corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// A cave's box: its highest corner.
    #[og::unit(m)]
    pub max: Vector3,
    /// Metres over which it rounds into the ground (a smooth minimum; 0: a sharp edge).
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    pub blend: f32,
}

/// A terrain's heights and the volumes carved into or added onto them, in order.
#[og::desc]
pub struct TerrainVolumeDesc {
    /// The terrain's extent along x and z, centred on its entity.
    #[og::default(256, 256)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Samples along x.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(257)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// The final row-major heights in metres (`columns * rows`), as the terrain draws them: carve after any erosion or edit.
    pub heights: Float32Array,
    /// The volumes, applied in order.
    pub volumes: List<TerrainVolume>,
    /// Voxels per terrain cell along x and z.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub subdivide: u32,
    /// Metres between voxel layers.
    #[og::default(0.5)]
    #[og::min(0.01)]
    #[og::max(100)]
    #[og::unit(m)]
    pub step: f32,
}

/// The surface the volumes make, and the terrain cells it replaces.
pub struct TerrainVolumeResult {
    /// Vertex positions in terrain-local metres, x y z per vertex.
    pub positions: Float32Array,
    /// Unit normals out of the rock, x y z per vertex.
    pub normals: Float32Array,
    /// Counter-clockwise triangle indices seen from outside the rock.
    pub indices: Uint32Array,
    /// The terrain's hole mask (`(columns - 1) * (rows - 1)` bytes, row-major; 1 where the mesh replaces the ground): og.terrain.create's or a file.terrain heightfield source's `holes`.
    pub holes: Uint8Array,
    /// Cells cut out of the terrain.
    pub cut: u32,
}

/// Caves, arches and overhangs on a heightfield: the volumes become signed distances in a voxel band around the ground they reach, and their surface is extracted by marching tetrahedra. The mesh meets the heightfield on its own edges where the hole mask ends, and two terrains that share an edge make the same vertices on it. Draw the mesh as an og.TerrainStamp (blend 1 or more) over a terrain with the holes, and make it solid with an og.Collider of shape trimesh; a cooked file.navmesh walks it as a model next to the terrain. Deterministic, bit for bit alike on every host.
#[og::aliases(
    "caves, cave generation, tunnels, overhangs, arches, voxel terrain, SDF terrain, marching cubes, dual contouring, carve terrain, 3D terrain"
)]
#[og::returns(
    "Refused for heights that do not match columns × rows, a volume without the points or radii its kind needs, non-finite values, or a voxel band over 33 million voxels."
)]
pub fn terrainVolume(
    /// The heights and the volumes.
    desc: TerrainVolumeDesc,
) -> Result<TerrainVolumeResult> {
}

/// Where a spline's heights come from.
pub enum SplineHeight {
    /// The curve's own y.
    spline,
    /// The ground under it (the curve's y where the ground has no sample), smoothed and graded by the profile.
    ground,
}

/// A spline's height profile: where its heights come from, then smoothed and held to a greatest grade.
pub struct SplineProfile {
    /// Where the heights come from.
    pub height: SplineHeight,
    /// Metres the heights are averaged over along the line (about a Gaussian this wide); 0 keeps them.
    #[og::min(0)]
    #[og::unit(m)]
    pub smooth: f32,
    /// The greatest rise per metre along the line (0.08 is an 8 % road); 0 sets none.
    #[og::min(0)]
    #[og::unit(ratio)]
    pub grade: f32,
    /// Metres added to every height.
    #[og::unit(m)]
    pub lift: f32,
    /// Metres a span's deck rises at its middle over the straight line between its ends (0: straight).
    #[og::min(0)]
    #[og::unit(m)]
    pub camber: f32,
}

/// The ground a spline lies on: heights over a rectangle of the world's sample lattice, as og.procgen.place's (sample [i, j] at (i · spacingX, j · spacingZ) metres; rows from -z, each from -x).
pub struct SplineGround {
    /// Metres between samples along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingX: f64,
    /// Metres between samples along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingZ: f64,
    /// The lattice column of the first sample.
    pub startX: f64,
    /// The lattice row of the first sample.
    pub startZ: f64,
    /// Samples along x.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub columns: u32,
    /// Samples along z.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub rows: u32,
    /// columns × rows metres.
    pub heights: Float32Array,
}

/// A spline over the ground: the curve (an og.path's CurveDesc, in world metres of the ground's lattice), its stations and its height profile. One line serves conform, along and ribbon, so a road's cut, its posts and its surface agree.
#[og::desc]
pub struct SplineDesc {
    /// The curve.
    pub curve: CurveDesc,
    /// The most metres between two stations; they close up where the curve turns.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub step: f32,
    /// Its heights.
    pub profile: SplineProfile,
    /// Distance ranges along the line [from, to] that a ground profile runs straight across (a bridge's deck between its abutments) and that conform leaves alone.
    #[og::unit(m)]
    pub spans: List<Vector2>,
    /// The ground; absent, the line keeps the curve's heights, conform has nothing to change and along and ribbon stand at the line.
    pub ground: Option<SplineGround>,
}

/// Where along a corridor one of its parts is laid.
pub enum CorridorOn {
    /// The whole corridor, a bridge's deck included.
    all,
    /// Off its bridges.
    ground,
    /// On its bridges only (a parapet, a deck's boards).
    bridge,
}

/// Beside what ground a corridor's part is laid. Elsewhere it is filled in: its top runs straight from the part inside it to the one outside, and it paints nothing.
pub enum CorridorBeside {
    /// Any ground.
    any,
    /// Where the hill beside stands over the road: a ditch at its foot.
    cut,
    /// Where the ground beside falls away: a bank of earth along the drop.
    fill,
}

/// How the ground lies under a corridor's section.
pub enum CorridorUnder {
    /// Level across the whole section, `clearance` under its lowest top: the corridor's own mesh covers it (a road, a street, a path).
    level,
    /// Each part's top less `clearance`: the ground is the corridor's surface (a channel, a ditch).
    shaped,
}

/// One band of a corridor's cross-section, mirrored either side of its line.
#[og::desc]
pub struct CorridorPart {
    /// What dressing names it by: `deck`, `shoulder`, `kerb`, `verge`, `parapet`, `bed`, `bank`.
    #[og::default("deck")]
    pub name: String,
    /// Metres it reaches outward from the part inside it (from the line, for the first).
    #[og::default(3)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f32,
    /// Metres above the line its top stands at its inner (x) and outer (y) edge: a kerb rises, a verge falls away.
    #[og::unit(m)]
    pub top: Vector2,
    /// The terrain layer it paints over its band into the paint overlay, 0 to 15; absent paints nothing. Under a bridge it paints only the ends, where the deck stands less than half a metre over the ground. og.GroundCover grows by layer: name the ground's own in its `layers` and the road stays clear.
    pub layer: Option<u32>,
    /// Where along the corridor it is laid.
    pub on: CorridorOn,
    /// Beside what ground a road's is laid, each side for itself: 0.2 m or more over or under the road, 3 m past its section, whole at 1 m. A street and a spline lay it beside any.
    pub beside: CorridorBeside,
}

/// A corridor's cross-section: its parts outward from the line, the ground graded under them, and banks that cut down into ground above the section and fill up from ground below it, rounded into the section and the ground at both toe and crest.
#[og::desc]
pub struct CorridorSection {
    /// Its parts, outward from the line, 1 to 8. The parts laid off bridges are graded and painted, and painted on where a bridge's ends lie on the ground; the cook sweeps every part into the corridor's mesh.
    pub parts: List<CorridorPart>,
    /// Metres the ground lies under the section, so the corridor's mesh covers it and its skirts hang below it.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::unit(m)]
    pub clearance: f32,
    /// How the ground lies under it.
    pub under: CorridorUnder,
    /// The cut bank's rise per metre where the ground stands above the section (1 is 45°, 0.5 is 2:1).
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(ratio)]
    pub cutSlope: f32,
    /// The fill bank's fall per metre where the ground lies below it.
    #[og::default(0.5)]
    #[og::min(0.001)]
    #[og::unit(ratio)]
    pub fillSlope: f32,
    /// The widest a bank reaches past the section; past it the ground is left, a bank that has not met the ground fading out over `round`.
    #[og::default(24)]
    #[og::min(0)]
    #[og::unit(m)]
    pub reach: f32,
    /// Metres the bank's crest and toe are rounded over.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub round: f32,
    /// It may lower the ground (cuts, a bed below the ground).
    #[og::default(true)]
    pub lower: bool,
    /// It may raise the ground (fills, embankments).
    #[og::default(true)]
    pub raise: bool,
}

/// What a road's surface lies by.
pub enum RoadSurfaceNear {
    /// The whole road.
    any,
    /// Its bridges, off their ends: a bridge's own deck is its section's part.
    bridge,
    /// Its fords.
    ford,
    /// Its own two ends.
    end,
}

/// A layer that takes over a road's paint for a stretch: gravel where it climbs, slabs at a bridge's ends, mud here and there. It lies where every rule given has it, and breaks up in patches into what it meets.
#[og::desc]
pub struct RoadSurfaceDesc {
    /// The terrain layer it paints, 0 to 15.
    #[og::max(15)]
    pub layer: u32,
    /// The section's parts it covers, by name; none: the whole section.
    pub parts: List<String>,
    /// Metres along the road it starts at.
    #[og::min(0)]
    #[og::unit(m)]
    pub from: f32,
    /// Metres along the road it stops at; 0 its end.
    #[og::min(0)]
    #[og::unit(m)]
    pub to: f32,
    /// What it lies by.
    pub near: RoadSurfaceNear,
    /// Metres along the road it reaches from what it lies by.
    #[og::default(12)]
    #[og::min(0)]
    #[og::unit(m)]
    pub within: f32,
    /// Only where the road rises or falls at least this much per metre; 0 anywhere.
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub climb: f32,
    /// About how much of the road its rules leave it covers, in stretches by the road's seed.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub share: f32,
    /// About how long those stretches are.
    #[og::default(40)]
    #[og::min(1)]
    #[og::unit(m)]
    pub length: f32,
    /// Metres along the road it breaks up over where it starts and stops, in streaks about as long and a fifth as wide, as wheels drag it out.
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(m)]
    pub fade: f32,
}

/// How a road's section changes along it: its parts' widths and tops from noise by the distance along the road, and from what the road does there (bends, climbs, low ground, rock). Its graded ground, paint, mesh and collider follow it alike, and it comes back to the plain section at a bridge. The section's whole width is the most a road reaches, so the outermost part gives way to the ones inside it. A part lying lower than the parts either side of it is worn: a wheel rut.
#[og::desc]
pub struct CorridorVaryDesc {
    /// The variation's seed; each road of the stage has its own stream of it.
    pub seed: u32,
    /// Metres along the road over which it changes; its mud and rock lie in streaks a quarter as long.
    #[og::default(45)]
    #[og::min(1)]
    #[og::unit(m)]
    pub wavelength: f32,
    /// How far each part's width strays from its own, as a share: the strip between the ruts, the shoulders, each side a little apart. A rut only widens.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub width: f32,
    /// How far each part's top strays from its own, as a share of its height: the crown, the ruts' depth.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    pub height: f32,
    /// Metres the wheels' line strays from the road's, toward the inside of its bends.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    pub wander: f32,
    /// Metres the ground's own layer reaches in tongues over the paint, from nothing where the wheels stop (the outermost rut, or the first part without one) to all of it at the section's edge. What grows by layer grows into the road with it.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    pub ragged: f32,
    /// How much deeper the ruts are on the inside of a bend, as a share of their depth at a radius of 20 m, less on wider ones.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub bend: f32,
    /// How much deeper water cuts the ruts where the road climbs, as a share of their depth at 15 in 100 and nothing under 5.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub climb: f32,
    /// How far low ground, dips and fords soften the road: deeper, wider ruts, and patches of `mudLayer`.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub mud: f32,
    /// The terrain layer its mud paints, 0 to 15; absent paints none.
    pub mudLayer: Option<u32>,
    /// How far rock shows through where the ground beside the road is steep: shallower ruts, and patches of `rockLayer`.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub rock: f32,
    /// The terrain layer its bare rock paints, 0 to 15; absent paints none.
    pub rockLayer: Option<u32>,
    /// Potholes: about how many each rut has in 100 m on the lowest ground, half as many on dry. A hole is a stretch of the rut worn wider and deeper, its bed soft: wheels drop into it, the ground's `tracks` draw it dark and the weather's water stands in it first. 0 has none, nor has a road without a rut.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(20)]
    pub holes: f32,
    /// About how long a hole is, 0.7 to 1.3 times this. The ground holds one no finer than its samples: from three of them long it comes out whole.
    #[og::default(3)]
    #[og::min(0.5)]
    #[og::max(20)]
    #[og::unit(m)]
    pub holeLength: f32,
    /// How deep a hole is under the rut.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(m)]
    pub holeDepth: f32,
}

/// The ground after a conform, and where it lies under the line.
pub struct SplineConformResult {
    /// columns × rows metres, as the ground's.
    pub heights: Float32Array,
    /// columns × rows in 0..1: 1 on the bed, falling to 0 across the shoulder (a road's material weight, a placement exclusion mask).
    pub weight: Float32Array,
}

/// Conform the ground to a spline: the section stamped along it, the level zone on the line's nearest point and the ground past it between all its banks (spans left alone).
#[og::aliases(
    "conform terrain to spline, carve road, road cut and fill, embankment, river bed, flatten along path, terrain spline stamp"
)]
#[og::returns(
    "Refused without a ground, for heights that do not match columns × rows, a curve og.path.create refuses, or a section value outside its range."
)]
pub fn splineConform(
    /// The line and its ground.
    desc: SplineDesc,
    /// The cross-section.
    section: CorridorSection,
) -> Result<SplineConformResult> {
}

/// Which way an instance laid along a spline faces (its +Z).
pub enum SplineFacing {
    /// Along the direction of travel.
    along,
    /// Away from the line (right of it for an offset at or past 0, left below).
    outward,
    /// Toward the line.
    inward,
    /// Any turn about y.
    random,
}

/// Instances laid along a spline: posts, lamps, rocks, kerb stones; with `stretch`, a panel between each two stations (a fence's rails, a wall's run).
#[og::desc]
pub struct SplineAlongDesc {
    /// Their kind, 0 to 65535.
    #[og::max(65535)]
    pub kind: u32,
    /// Bits every one carries.
    pub tags: u32,
    /// The stream's seed: `world.resource(og.Rng)`'s value `.fork("lamps").seed`.
    pub seed: u32,
    /// Metres between two along the line.
    #[og::default(10)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub spacing: f32,
    /// Distance along the line the first stands at.
    #[og::min(0)]
    #[og::unit(m)]
    pub from: f32,
    /// Distance along the line they stop at; 0 its end.
    #[og::min(0)]
    #[og::unit(m)]
    pub to: f32,
    /// Lateral offsets, right positive: each station lays one at each (none: one on the line).
    #[og::unit(m)]
    pub offsets: List<f32>,
    /// How far each moves along the line at random (half of it either way).
    #[og::min(0)]
    #[og::unit(m)]
    pub jitter: f32,
    /// How far each moves across the line at random (half of it either way).
    #[og::min(0)]
    #[og::unit(m)]
    pub lateralJitter: f32,
    /// The chance each is kept.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub chance: f32,
    /// Which way they face.
    pub facing: SplineFacing,
    /// How far they lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub lean: f32,
    /// The smallest uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub minScale: f32,
    /// The largest uniform scale.
    #[og::default(1)]
    #[og::min(0)]
    pub maxScale: f32,
    /// A panel's length along its own +Z: each is laid at the middle of two stations, stretched and pitched along their chord. 0: posts.
    #[og::min(0)]
    #[og::unit(m)]
    pub stretch: f32,
    /// Stand on the ground; otherwise at the line's heights (a bridge's railing).
    #[og::default(true)]
    pub onGround: bool,
    /// Distance ranges along the line [from, to] laid nothing in.
    #[og::unit(m)]
    pub skip: List<Vector2>,
}

/// Lay instances along a spline, in PlaceResult's 32-byte layout about (startX · spacingX, 0, startZ · spacingZ) of the ground (the world origin without one), ready for an instance set or og.procgen.place's exclusions.
#[og::aliases(
    "place along spline, fence posts, street lamps along road, scatter along path, railing, wall along curve, kerb stones, rocks along river"
)]
#[og::returns(
    "Refused for a curve og.path.create refuses, heights that do not match the ground, or a value outside its range."
)]
pub fn splineAlong(
    /// The line and its ground.
    desc: SplineDesc,
    /// What is laid and how.
    along: SplineAlongDesc,
) -> Result<PlaceResult> {
}

/// A cross-section swept along a spline.
#[og::desc]
pub struct SplineRibbonDesc {
    /// The section's points, left to right seen along the line: x metres to the right, y metres up. A point given twice makes a hard edge (a kerb's face).
    #[og::unit(m)]
    pub profile: List<Vector2>,
    /// Each point's u; empty is metres across from the first over uScale.
    pub u: List<f32>,
    /// Metres across per unit of u when u is empty.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub uScale: f32,
    /// Metres along the line per unit of v.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub vScale: f32,
    /// Distance along the line it starts at.
    #[og::min(0)]
    #[og::unit(m)]
    pub from: f32,
    /// Distance along the line it ends at; 0 its end.
    #[og::min(0)]
    #[og::unit(m)]
    pub to: f32,
    /// Lay each point on the ground plus its y and lift (a road on conformed ground); otherwise at the line's height plus its y.
    #[og::default(true)]
    pub drape: bool,
    /// Metres a draped point stands above the ground (against z-fighting).
    #[og::default(0.03)]
    #[og::unit(m)]
    pub lift: f32,
    /// Distance ranges [from, to] that keep the line's heights though draped (a bridge's deck over the river).
    #[og::unit(m)]
    pub follow: List<Vector2>,
    /// The profile's scale across as [distance, scale] keys in order of distance, linear between them and held past the ends; empty is 1 (a river widening down its course).
    pub widths: List<Vector2>,
    /// Each station's v as [distance, v] keys in order of distance, linear between them; empty is distance over vScale (a flow map's rows where the course needs them).
    pub v: List<Vector2>,
}

/// A swept mesh, as og.render.bufferGeometry takes it (world metres of the ground's lattice).
pub struct SplineMesh {
    /// x y z per vertex.
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex.
    pub normals: Float32Array,
    /// u v per vertex: u across, v along.
    pub uvs: Float32Array,
    /// Triangles, counter-clockwise seen from above.
    pub indices: Uint32Array,
}

/// Sweep a cross-section along a spline into a mesh: a road's surface with kerbs and verges, a river's water ribbon, a wall's cap.
#[og::aliases(
    "road mesh, ribbon mesh, sweep along spline, extrude profile along path, loft, river ribbon, spline mesh"
)]
#[og::returns(
    "Refused for a profile under two points, a u list of another length, a curve og.path.create refuses, or a value outside its range."
)]
pub fn splineRibbon(
    /// The line and its ground.
    desc: SplineDesc,
    /// The section and its texture coordinates.
    ribbon: SplineRibbonDesc,
) -> Result<SplineMesh> {
}

/// Where a modular rule places its piece. A piece's +z faces the space it serves.
pub enum ModularAt {
    /// A space cell's floor, at its centre (`outside`: the cell below).
    floor,
    /// A space cell's ceiling, at its centre under the slab above (`outside`: the cell above).
    ceiling,
    /// The face between a space cell and a solid one, at the edge's middle (`outside`: the solid cell).
    wall,
    /// A lattice point with one space cell of four (a room's corner); its +x+z quadrant is that cell.
    cornerIn,
    /// A lattice point with three space cells of four (a wall's end); its +x+z quadrant is opposite the solid one.
    cornerOut,
    /// The edge between two space cells of different values (a doorway), facing `inside`'s cell.
    threshold,
    /// A stairs cell, at its centre on its floor, facing up the flight (`outside`: the cell above).
    stairs,
}

/// One piece a modular rule may draw.
pub struct ModularPick {
    /// The piece's kind (the game's model index).
    pub kind: u32,
    /// Its share among the rule's pieces.
    #[og::min(0)]
    pub weight: f64,
}

/// Which piece goes where: the first rule at a place whose `inside` holds the space cell's value and `outside` the other cell's (each empty: any; cells beyond the grid match only an empty `outside`) draws one of its pieces by weight; with no pieces the place stays bare.
pub struct ModularRule {
    /// The place.
    pub at: ModularAt,
    /// The space cell's values it accepts.
    pub inside: List<u32>,
    /// The other cell's values it accepts.
    pub outside: List<u32>,
    /// The pieces it draws from.
    pub pieces: List<ModularPick>,
}

/// The grid's surfaces built as meshes: `floor`, `ceiling` (and a stair hole's rim), `wall`, `cap` (the top level's solid cells beside space) and `stairs`.
pub struct ModularShell {
    /// Metres of slab under each level's floor: a ceiling hangs this far under the floor above.
    #[og::unit(m)]
    #[og::min(0)]
    pub slab: f64,
    /// The greatest height of a step, metres; a flight takes as many as it needs.
    #[og::unit(m)]
    pub riser: f64,
}

/// A modular kit over a 3D grid: levels of cells stacked from the bottom, each cell the game's value (stack og.procgen.bsp's, roomGraph's or caves' cells, or wfc tiles mapped to values, one level after another).
#[og::desc]
pub struct ModularDesc {
    /// Seeds the piece draws: `world.resource(og.Rng)`'s value `.fork("kit").seed`.
    pub seed: u32,
    /// Columns, along x (at least 1).
    #[og::max(4096)]
    pub width: u32,
    /// Rows, along z (at least 1).
    #[og::max(4096)]
    pub depth: u32,
    /// Levels, from the bottom.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(256)]
    pub levels: u32,
    /// width × depth × levels values: level 0 first, each level row-major from the top (row r at z = r · size), as the 2D generators write them.
    pub cells: Uint8Array,
    /// Each cell's quarter turns clockwise seen from above (empty: none): a floor's, a ceiling's and a flight's.
    pub turns: Uint8Array,
    /// A cell's side.
    #[og::unit(m)]
    pub size: f64,
    /// A level's height, floor to floor.
    #[og::unit(m)]
    pub storey: f64,
    /// The values that are space (rooms, corridors, doors); every other value is solid.
    pub space: List<u32>,
    /// The values that are a flight rising one level up its turned +z, into the space above; a run of them with one turn is one flight.
    pub stairs: List<u32>,
    /// The rules, first match wins.
    pub rules: List<ModularRule>,
    /// The surfaces as meshes (absent: pieces only).
    pub shell: Option<ModularShell>,
}

/// A piece placed by og.procgen.modular.
pub struct ModularPiece {
    /// Its kind.
    pub kind: u32,
    /// The place it fills.
    pub at: ModularAt,
    /// Its foot (a ceiling's: under the slab).
    pub position: Vector3,
    /// Radians about +y turning its +z to face its space.
    pub yaw: f64,
    /// The same as quarter turns clockwise seen from above.
    pub turns: u32,
    /// Its level.
    pub level: u32,
    /// The column of the cell it serves (a corner's odd cell).
    pub x: u32,
    /// That cell's row.
    pub z: u32,
}

/// What og.procgen.modular made.
pub struct ModularResult {
    /// The pieces, level by level: each cell's floor, ceiling, walls and thresholds, then the corners.
    pub pieces: List<ModularPiece>,
    /// The shell's meshes by label, in label order (empty without a shell).
    pub parts: List<BuildingPart>,
    /// The shell's solid surfaces (a static mesh collider).
    pub collision: BuildingShape,
    /// The shell's floors and treads (a navmesh bake's input).
    pub walkable: BuildingShape,
}

/// Lay a modular kit over a 3D grid of cells: every floor, ceiling, wall face, inner and outer corner, doorway between two kinds of space and flight of stairs gets the piece the game's rules draw, turned to face its space; with a shell, those surfaces are built as meshes with a collider and walkable floors.
#[og::aliases(
    "modular kit, tile kit, dungeon kit, modular dungeon, 3D dungeon, interior generator, multi-level dungeon, dungeon tiles, auto tiling, wall corner pieces, blockout"
)]
#[og::returns(
    "Refused for cells or turns that are not one per cell, a size or storey not above 0, a negative weight, a shell whose slab is not under a storey or whose riser is not above 0, or stairs with no space above them."
)]
pub fn modular(
    /// The grid, its values, the rules and the shell.
    desc: ModularDesc,
) -> Result<ModularResult> {
}

/// Branching architecture of a procedural plant.
pub enum PlantGrowth {
    /// Broadleaf branching: every branch continues into deeper child levels.
    deciduous,
    /// Conifer branching: tapered stem with whorls shortening towards the apex.
    evergreen,
    /// The stem ends in its branches, the youngest upright at its tip and the oldest hanging: a palm's fronds.
    rosette,
}

/// Geometry built for each leaf. A custom leaf is `leafMesh`.
pub enum PlantLeafShape {
    /// A broad leaf, cupped along its midrib: six vertices round its `outline`, which PlantMeshResult.textures.leaves cuts (its alpha) and veins. Draw it with that map and alphaTest 0.5; without, the bare polygons show.
    blade,
    /// A conifer's tuft: four thin needles fanned in a cone round the leaf's stem, `width` the cone's half-width as a share of their length.
    needles,
    /// A conifer's needle cluster: two crossed UV-mapped cards for a branchlet's needle texture (PlantMeshResult.textures.leaves; a `file.model` plant's take it as made).
    tuft,
    /// A conifer's shoot, `size` long: a twig and the lesser ones that leave it as wide as `width` says, clad in needles `needleLength` long, which PlantMeshResult.textures.leaves cuts (its alpha). Draw it with that map and alphaTest 0.5. What pine, fir and spruce bear.
    shoot,
}

/// A named plant: its growth, crown, bark, leaves, flowers and its leaves' look (translucency, how they follow the year), as a `file.model` plant's `kind` grows it.
pub enum PlantKind {
    /// A broadleaf about 12 m with a round crown and furrowed bark; turns and drops in autumn.
    oak,
    /// A slender broadleaf with a narrow crown and pale peeling bark; turns yellow early.
    birch,
    /// A broadleaf about 9 m whose arching limbs hang their long shoots in a curtain nearly to the ground.
    willow,
    /// A cherry about 7 m, wide and low: in spring it stands in pink-white blossom before its leaves, and its petals drift down.
    cherry,
    /// A conifer about 14 m: a cone of whorled boughs of needle tufts, plated bark.
    pine,
    /// A mountain fir with widely separated, spreading tiers and short needle sprays.
    fir,
    /// A narrow spruce about 16 m: close tiers that come down off the stem and lift at their ends, scaly bark.
    spruce,
    /// A ringed stem crowned by long arching fronds.
    palm,
    /// A tall ringed cane with short leafy shoots.
    bamboo,
    /// A ribbed column with a few arms and flowers.
    cactus,
    /// A leafy flowering bush about 1.5 m.
    shrub,
    /// Arching fronds of paired leaflets.
    fern,
    /// Thin stems with blade leaves and brown plumes.
    reed,
    /// A small white flower over a rosette.
    daisy,
    /// A cupped red flower on a stem with two blades.
    tulip,
}

/// The volume a crown fills: its limbs bend back into it and stop past it.
pub enum PlantCrownShape {
    /// A cone for evergreen growth, else an ellipsoid.
    auto,
    /// Round to oval: most broadleaves.
    ellipsoid,
    /// Widest at its foot, to a point: a conifer.
    cone,
    /// As wide from foot to top: a poplar, a cypress.
    column,
    /// Wide and flat on top: an acacia, a stone pine.
    umbrella,
    /// Round on top, its last limbs hanging in a curtain below the crown's foot: a willow.
    weeping,
}

/// How a crown fills its volume. Its envelope is fitted to where the levels alone would grow; limbs then compete inside it for space and light.
#[og::desc]
pub struct PlantCrownDesc {
    /// The envelope's shape.
    pub shape: PlantCrownShape,
    /// How deep the leaves reach in from the crown's surface (0..1): 0 a thin leafy shell round a bare inside, 1 leafy through.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub density: f32,
    /// How strongly limbs compete (0..1): 0 they grow as the levels say; above it each leaves its parent towards the emptier, brighter side, bends back into the envelope, and the shaded inside keeps fewer leaves. Authored skeletons do not compete.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub competition: f32,
    /// How fully a deciduous crown's limbs reach its envelope (0..1): 0 each is as long as its level says, and where they stop short the crown has bays; 1 each that would is grown up to 1.5 times as long to end at the envelope, its thickness unchanged: a full, even outline of the same size. It evens out the limbs there are, so a crown of few limbs stays open. A weeping crown's hanging last limbs keep their length. Refused above 0 where no limb competes: a competition of 0, an evergreen, authored branches. og.procgen.plant also refuses it with a `kind`, whose crown is its own; a `file.model` plant takes it over its kind's.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fill: f32,
}

/// What a long life does to a tree: an open, clumped crown, a crooked rounded top, stubs of dead limbs. An old pine in a wood is { kind: 'pine', stand: 4, veteran: { opening: 0.7, rounding: 0.8, snags: 0.5 } }.
#[og::desc]
#[og::aliases("old tree, aged pine, gnarled, sparse crown, dead branches, snags, irregular treetop")]
pub struct PlantVeteranDesc {
    /// How far its crown has opened (0..1): up to three in four of the limbs on its stem are gone, and those left bear only on their outer part, so foliage stands in clumps with the sky between them.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub opening: f32,
    /// How far an evergreen's stem has lost its lead (0..1): 0 a spire, 1 a crooked top under a rounded, uneven crown, up to a sixth shorter. Refused above 0 for other growths, whose crowns are round already. None: 0.5 for the kind pine, or 0.
    pub rounding: Option<f32>,
    /// The share of its dead limbs that still stick out as stubs (0..1), fewer towards its foot. Limbs die of a `stand` or an `opening`; refused above 0 without either.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub snags: f32,
    /// The longest stub.
    #[og::default(0.6)]
    #[og::min(0.02)]
    #[og::max(10)]
    #[og::unit(m)]
    pub snagLength: f32,
}

/// What light from one side and the slope under it made of a tree's shape. Refused for authored branches; its crown also for a rosette.
#[og::desc]
pub struct PlantLeanDesc {
    /// The way it leans, about +Y from +Z towards +X.
    #[og::unit(deg)]
    pub bearing: f32,
    /// How one-sided its crown is (0..1): at 1 the limbs on the far side are three tenths as long as they would be, those on the near side a third longer. A tree at a wood's edge, or one in the wind.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub crown: f32,
    /// How far its foot leans before the stem rights itself over its lower third: a tree on a creeping slope.
    #[og::min(0)]
    #[og::max(68)]
    #[og::unit(deg)]
    pub sweep: f32,
}

/// What storms, shade and age took off a tree. Refused for a rosette, authored branches and a plant of no levels.
#[og::desc]
pub struct PlantLossDesc {
    /// The share of the limbs on its stem broken off short.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub broken: f32,
    /// The share of those left that are dead, the lower more often: bare, most of their twigs gone. 1: the whole tree is dead.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub dead: f32,
    /// The share of its height snapped off the top.
    #[og::min(0)]
    #[og::max(0.9)]
    #[og::unit(ratio)]
    pub top: f32,
}

/// Roots that run out from a stem's foot over the ground and into it, later down a slope than up it.
#[og::desc]
#[og::aliases("exposed roots, root flare, buttress, surface roots, tree stump roots")]
pub struct PlantRootsDesc {
    /// How many. 0: none.
    #[og::max(16)]
    pub count: u32,
    /// How far out the longest go.
    #[og::default(1.2)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    pub reach: f32,
    /// How far soil has washed off them (0..1): 0 they dive at the foot, 1 they lie bare most of their way.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub bare: f32,
}

/// How far plants of one description differ, so that a stand of one model does not repeat one plant. Every copy a file.scatter places of a plant stands taller or lower, wider or narrower, leaning and tinted by `height`, `crown`, `lean` and `color`, which costs no mesh; `density` and unlike limbs take a mesh each (`variants`, `individual`). All 0: copies are alike.
#[og::desc]
pub struct PlantVariationDesc {
    /// How much taller or lower than written, a share either way.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(0.6)]
    #[og::unit(ratio)]
    pub height: f32,
    /// How much wider or narrower the crown is for its height, a share either way.
    #[og::default(0.18)]
    #[og::min(0)]
    #[og::max(0.6)]
    #[og::unit(ratio)]
    pub crown: f32,
    /// The most one leans, at a random bearing; a set's grow lopsided by it too.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(deg)]
    pub lean: f32,
    /// How bare shade and storms leave the barest of a set (`variants`): limbs broken, dead and shed.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub density: f32,
    /// How much darker or paler, cooler or warmer each is. A scatter kind's own colorVariation and hueVariation replace it.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub color: f32,
}

/// The pattern a bark's texture draws.
pub enum PlantBarkPattern {
    /// Deep ridges along the stem: an oak, a pine's lower trunk.
    furrowed,
    /// Fine streaks: a beech, a young stem.
    smooth,
    /// Scales parted by cracks: a pine, a spruce.
    plates,
    /// Pale bark peeling in bands round the stem: a birch, a plane.
    peeling,
    /// Rings round the stem: a bamboo, a palm, a cherry.
    ringed,
    /// Green flesh in ribs set with spines, round at its end: a column cactus.
    ribbed,
}

/// Thin flakes of young bark over the top of a trunk whose foot has grown another, and on every limb, which is of the colour the trunk has where it leaves: an old pine's orange above its grey slabs.
#[og::desc]
pub struct PlantUpperBarkDesc {
    /// Linear colour of a flake.
    #[og::default(0.3, 0.193, 0.122)]
    pub color: Color,
    /// Where up the trunk it begins, as a share of its height. 0: from the ground.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub from: f32,
    /// The share of the height over which its colour comes in.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fade: f32,
}

/// The wood's surface: a colour and normal texture the generator paints (PlantMeshResult.textures), tiling every 0.45 m round the wood.
#[og::desc]
pub struct PlantBarkDesc {
    /// Linear colour the pattern is tinted by.
    #[og::default(0.16, 0.115, 0.08)]
    pub color: Color,
    /// The bark material's roughness.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(1)]
    pub roughness: f32,
    /// The pattern.
    pub pattern: PlantBarkPattern,
    /// How many times longer up the stem than across it a plate is: 1 a spruce's scales, 3 the long slabs of an old pine. Only for plates.
    #[og::default(3)]
    #[og::min(0.5)]
    #[og::max(8)]
    pub plateLength: f32,
    /// How much of it pale crusts of lichen cover (0..1).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub lichen: f32,
    /// The bark of the younger wood. None: as below.
    pub upper: Option<PlantUpperBarkDesc>,
}

/// How the crown is drawn.
pub enum PlantCanopy {
    /// Each leaf near; leaf-cluster cards (PlantMeshResult.textures.leaves) at the coarser levels. A realistic look.
    leaves,
    /// Solid flat-shaded masses of the leaves' extent, at every level. A `file.model` plant takes it under a faceted look (ArtShape normals flat, untextured).
    masses,
}

/// What a plant level's leaves mesh holds, for its material.
pub enum PlantLeafKind {
    /// The plant's own leaves and flowers in vertex colours (reading textures.leaves where the plant has one): double-sided, lit through.
    leaves,
    /// Leaf-cluster cards reading textures.leaves (uv), tinted by their vertex colours: double-sided, lit through, alpha cut at 0.5.
    cards,
    /// Solid masses, one flat colour a face: one-sided, no light through them.
    masses,
}

/// Growth parameters for one branch level (level 0 is the trunk).
#[og::desc]
pub struct PlantLevelDesc {
    /// Branch length.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub length: f32,
    /// Trunk base radius in metres, or child radius as a share of parent radius.
    #[og::default(0.6)]
    #[og::min(0)]
    pub radius: f32,
    /// Segments along the branch length.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(64)]
    pub sections: u32,
    /// Radial sides around the branch.
    #[og::default(4)]
    #[og::min(3)]
    #[og::max(32)]
    pub segments: u32,
    /// Radius loss towards branch tip (0..1).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub taper: f32,
    /// Random angular wander per section (radians).
    #[og::default(0.1)]
    #[og::min(-2)]
    #[og::max(2)]
    pub gnarliness: f32,
    /// Axial twist per section (radians).
    #[og::min(-3.1416)]
    #[og::max(3.1416)]
    pub twist: f32,
    /// Child branches spawned per parent branch.
    #[og::default(3)]
    #[og::max(400)]
    pub children: u32,
    /// Branching angle from parent.
    #[og::default(50)]
    #[og::min(0)]
    #[og::max(175)]
    #[og::unit(deg)]
    pub angle: f32,
    /// Fractional distance along parent where children begin (0..1).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub start: f32,
    /// The rows they stand in round their parent: 2 a flat spray, level with the ground, so that boughs near level stand in tiers with the sky between them; 0 anywhere round it. A plant with rows takes no force unless told one. An evergreen's boughs stand in whorls and their branchlets in two rows whatever this says.
    #[og::max(16)]
    pub rows: u32,
}

/// A broad leaf's outline: its lobes, teeth, tip and base. A plant paints four leaves by it, each a little unlike the others. An oak's is {lobes: 4, lobeDepth: 0.42, lobeRound: 0.9, veinAngle: 48, teeth: 0, widest: 0.62, tip: 0.15, base: 0.55}, a birch's {teeth: 14, toothDepth: 0.16, widest: 0.3, tip: 0.65}.
#[og::desc]
pub struct PlantLeafOutlineDesc {
    /// Lobes to a side, besides the one at its tip; 0 an unlobed leaf.
    #[og::max(12)]
    pub lobes: u32,
    /// How far the bays between lobes reach to the midrib (0..1).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub lobeDepth: f32,
    /// How round a lobe's end is: 0 a point, 1 a half circle.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub lobeRound: f32,
    /// The angle side veins leave the midrib at, and with them its lobes and teeth: smaller points them further to the tip.
    #[og::default(50)]
    #[og::min(15)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub veinAngle: f32,
    /// Teeth to a side.
    #[og::default(9)]
    #[og::max(60)]
    pub teeth: u32,
    /// How deep teeth cut, as a share of the leaf's half width there.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(ratio)]
    pub toothDepth: f32,
    /// Where along it the leaf is widest, from its stem.
    #[og::default(0.35)]
    #[og::min(0.1)]
    #[og::max(0.9)]
    #[og::unit(ratio)]
    pub widest: f32,
    /// How it closes at its tip: 0 blunt, 1 drawn out.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub tip: f32,
    /// How it closes at its stem: 0 blunt, 1 drawn out.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub base: f32,
}

/// Leaf foliage configuration on terminal branches.
#[og::desc]
pub struct PlantLeavesDesc {
    /// Leaf geometry kind.
    pub shape: PlantLeafShape,
    /// Leaves per terminal branch.
    #[og::default(24)]
    #[og::max(2000)]
    pub count: u32,
    /// Leaf area index (0 to 20), PlantCrown's leafArea over its groundArea: how leafy the plant is, whatever its leaves' size. Given, the engine works out the leaves per terminal branch and `count` is not read. A broadleaf in full leaf has 4 to 6, an open or young one 1 to 3. Smaller leaves at the same index are more leaves. Absent: `count`. og.procgen.plant refuses it with a `kind`, whose leaves are its own; a `file.model` plant takes it over its kind's, in place of `count`.
    pub areaIndex: Option<f32>,
    /// Start fraction along terminal branch (0..1).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub start: f32,
    /// End fraction along terminal branch (0..1).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub end: f32,
    /// Leaf angle from branch.
    #[og::default(45)]
    #[og::min(0)]
    #[og::max(175)]
    #[og::unit(deg)]
    pub angle: f32,
    /// How much leaves turn flat towards the light they see (0..1): the sky, and out of their side of the crown.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub facing: f32,
    /// Leaf phyllotaxis rows around the branch (0: spiral/random, 2: frond).
    #[og::max(16)]
    pub rows: u32,
    /// Leaf length.
    #[og::default(0.22)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub size: f32,
    /// Leaf width as a share of length.
    #[og::default(0.55)]
    #[og::min(0.02)]
    #[og::max(4)]
    pub width: f32,
    /// A blade's outline: lobes, teeth, tip and base. Refused with another `shape` or a `leafMesh`.
    pub outline: PlantLeafOutlineDesc,
    /// How long a `shoot`'s needles are: a spruce's 0.017, a fir's 0.024, a Scots pine's 0.055. Longer ones lie closer along their twig. `size` and `width` alone say how leafy a shoot is. Read by no other `shape`.
    #[og::default(0.03)]
    #[og::min(0.004)]
    #[og::max(0.3)]
    #[og::unit(m)]
    pub needleLength: f32,
    /// Per-leaf random size variation share (0..1).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sizeVariance: f32,
    /// Primary leaf colour: the light a leaf's tissue scatters back (linear), without its surface's gloss. Measured green leaves run from 0.02, 0.05, 0.002 (dark, 50 µg/cm² of chlorophyll) to 0.07, 0.1, 0.002 (young, 20 µg/cm²), green about 1.5 to 2.5 times red. A stronger green glows in shade, where light passes leaf after leaf.
    #[og::default(0.032, 0.067, 0.008)]
    pub color: Color,
    /// Secondary leaf colour, as `color`: each leaf takes one between the two.
    #[og::default(0.064, 0.097, 0.01)]
    pub color2: Color,
    /// Per-leaf brightness variation (0..1).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub colorVariation: f32,
    /// How much light the leaves let through from behind (0..1), returned as PlantMeshResult.translucency for the leaves' material (StandardMaterialDesc.foliage.translucency). Measured thin leaves pass what 0.9 to 1 gives; leathery leaves and needles pass less: an oak's here are 0.38, a birch's 0.55.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub translucency: f32,
    /// How far the leaves follow the year (og.Season): 0 evergreen, 1 they turn, brown and fall; as a `file.model` plant's leaves.season. Returned in PlantMeshResult.leafSeason.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub season: f32,
    /// Each leaf turns to a colour between this and autumnColor2 (linear) before it browns and falls.
    #[og::default(0.42, 0.12, 0.015)]
    pub autumnColor: Color,
    /// The other autumn colour.
    #[og::default(0.25, 0.025, 0.015)]
    pub autumnColor2: Color,
    /// Days the leaves run early (negative) or late in the year.
    #[og::min(-120)]
    #[og::max(120)]
    pub seasonShift: f32,
}

/// How a plant's leaves follow the year (og.Season), for its leaf geometry's foliage (GeometryFoliageDesc.season).
#[og::desc]
pub struct LeafSeason {
    /// How far they follow it: 0 evergreen, 1 they turn, brown and fall.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub season: f32,
    /// Each leaf turns to a colour between this and autumnColor2 (linear) before it browns and falls.
    #[og::default(0.42, 0.12, 0.015)]
    pub autumnColor: Color,
    /// The other autumn colour.
    #[og::default(0.25, 0.025, 0.015)]
    pub autumnColor2: Color,
    /// Days they run early (negative) or late in the year.
    #[og::min(-120)]
    #[og::max(120)]
    pub seasonShift: f32,
    /// Above 0 these are flowers, not leaves: the days from the first of a plant's to open to the last to drop its petals, seasonShift days after leaves bud. With og.Season off they stand open.
    #[og::min(0)]
    #[og::max(120)]
    pub bloom: f32,
    /// The plant flowers before these leaves: with og.Season off it stands in flower without them.
    pub afterFlowers: bool,
}

/// Blossom/flower configuration on terminal branches.
#[og::desc]
pub struct PlantFlowersDesc {
    /// Share of branch tips that flower (0..1).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub share: f32,
    /// Extra places along each terminal branch that flower.
    #[og::max(200)]
    pub count: u32,
    /// How many flowers open from one place, as an umbel.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(24)]
    pub cluster: u32,
    /// The length of each flower's stalk.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(m)]
    pub stalk: f32,
    /// Petals per flower.
    #[og::default(5)]
    #[og::min(1)]
    #[og::max(32)]
    pub petals: u32,
    /// Petal length.
    #[og::default(0.04)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub size: f32,
    /// Petal width as a share of length.
    #[og::default(0.6)]
    #[og::min(0.02)]
    #[og::max(4)]
    pub width: f32,
    /// Petal cup lift angle.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub cup: f32,
    /// How deep a petal's tip is notched, as a cherry's is.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub notch: f32,
    /// The days it stands in flower under og.Season, its petals falling over the last of them; the flowers then come apart from the leaves, as PlantMeshResult.blossom. 0: they come and go with the leaves.
    #[og::min(0)]
    #[og::max(120)]
    pub bloom: f32,
    /// How many days before the leaves bud the first flowers open (negative: after). Read with bloom.
    #[og::min(-120)]
    #[og::max(120)]
    pub early: f32,
    /// Primary petal colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Secondary petal colour.
    #[og::default(1, 1, 1)]
    pub color2: Color,
    /// Flower centre colour.
    #[og::default(1, 0.7, 0.05)]
    pub centerColor: Color,
}

/// One limb of an explicit parent-first plant skeleton. No procedural branches are added.
#[og::desc]
pub struct PlantBranchDesc {
    /// Earlier branch index; -1 only for the first, sole root.
    #[og::default(-1)]
    pub parent: i32,
    /// 2..1025 ring centres in metres. The first child centre lies on its parent's centreline within 0.000001 m. Consecutive centres differ.
    pub path: List<Vector3>,
    /// Radius per ring, in metres, each finite and at least 0.0001. Exact authored radii replace taper.
    pub radii: Float32Array,
    /// Sides per ring, 3..32.
    #[og::default(6)]
    pub segments: u32,
}

/// Optional centreline growth box in local metres, min < max on every axis.
#[og::desc]
pub struct PlantBoundsDesc {
    /// Inclusive minimum corner.
    pub min: Vector3,
    /// Inclusive maximum corner.
    pub max: Vector3,
}

/// Deterministic procedural tree, shrub or flower mesh specification (og-shape's growth engine), the same a `file.model` plant grows. Omitting `levelsSpec` uses a default ~9 m broadleaf tree.
#[og::desc]
pub struct PlantDesc {
    /// Grow curved blades, petals and florets at full detail and bake the leaf finish. Applies to named kinds too.
    pub botanical: bool,
    /// A named kind: its numbers replace every growth, crown, bark, leaves and flowers field here; `seed` and `canopy` still apply.
    pub kind: Option<PlantKind>,
    /// Deterministic seed.
    #[og::default(1)]
    pub seed: u32,
    /// How the crown fills its volume.
    pub crown: PlantCrownDesc,
    /// The wood's colour, roughness and pattern.
    pub bark: PlantBarkDesc,
    /// How the crown is drawn: leaves (cards farther) or solid masses.
    pub canopy: PlantCanopy,
    /// Branching habit (deciduous, evergreen or rosette).
    pub growth: PlantGrowth,
    /// Metres between it and its neighbours, of its own height, in the stand it grew up in: their shade kills its lower limbs and leaves a clear stem under the crown. A 13 m pine keeps limbs on the upper 45% of its height at 3 m, 70% at 6 m; a fir or a spruce, which bear more shade, on 55% and 80%. 0: it stood alone and keeps them to the ground. Applies to named kinds too.
    #[og::min(0)]
    #[og::max(200)]
    #[og::unit(m)]
    pub stand: f32,
    /// Whether it bears deep shade. Two things follow. Among neighbours (`stand`) its low limbs live on: 5 m from them a tree 16 m tall keeps limbs on about 67% of its height, one that does not on 56%. And a conifer (`growth` evergreen, `veteran.rounding` 0) keeps its pointed top and full spire however old it grows, where another's old ones round off. Left out: true of the kinds fir and spruce, false of every other plant; write true for a conifer of your own that grows as they do, a hemlock or a yew, false for a fir or spruce that thins like a pine. Applies to named kinds too.
    pub shadeTolerant: Option<bool>,
    /// What a long life did to it. Applies to named kinds too; refused for a rosette and authored branches.
    pub veteran: PlantVeteranDesc,
    /// Which way it grew. Applies to named kinds too.
    pub lean: PlantLeanDesc,
    /// What it lost. Applies to named kinds too.
    pub loss: PlantLossDesc,
    /// The roots that show at its foot. Applies to named kinds too.
    pub roots: PlantRootsDesc,
    /// How far moss has grown over its wood (0..1): over what looks up, round the foot of its stem, and higher up the side of it that faces away from the noon sun, where it hides the bark's lichen: +Z, or -Z where og.Season's latitude is south, turned with og.DayNight's azimuth, whichever way each copy is turned. Applies to named kinds too.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub moss: f32,
    /// How far plants of this description differ. Applies to named kinds too.
    pub variation: PlantVariationDesc,
    /// Which of the unlike plants this description grows: 0 as it is written, 1 and on what age, neighbours, light from one side and storms make of the same species, in the same bark and leaves. A `file.model` plant cooks several as a set by itself (its `variants`).
    #[og::max(1024)]
    pub individual: u32,
    /// Branching levels beyond the trunk (0 to 3).
    #[og::default(3)]
    #[og::max(3)]
    pub levels: u32,
    /// Per-level branch descriptors (up to 4 entries, index 0 = trunk; omitted levels take defaults).
    pub levelsSpec: List<PlantLevelDesc>,
    /// Optional 2..1025 authored trunk ring centres in metres; replaces trunk wandering and section count. Branches and foliage grow from these exact centres with the existing rules. Consecutive centres must differ.
    pub path: List<Vector3>,
    /// Optional complete parent-first skeleton; exclusive with path. Leaves and flowers grow on terminal limbs with the existing rules. At most 20000 limbs; no procedural continuation is added.
    pub branches: List<PlantBranchDesc>,
    /// Optional centreline box. Procedural limbs stop before their first outside ring, becoming terminal; fewer than two inside rings discard the limb. Explicit skeleton rings must all lie inside. Leaf/wood radii can extend outside; this is not triangle clipping.
    pub bounds: Option<PlantBoundsDesc>,
    /// Optional unit leaf geometry, replacing the built-in blade, needles or tuft. x is width, y is length, z faces out; scaled by each leaf's declared size and width. Buffer geometry validation, colours, UVs and generated wind apply.
    pub leafMesh: Option<BufferGeometryDesc>,
    /// Optional unit flower geometry replacing generated petals and centre; same axes and attributes as leafMesh, scaled by flower size and width.
    pub flowerMesh: Option<BufferGeometryDesc>,
    /// Tropism / gravity bend direction.
    #[og::default(0, 1, 0)]
    pub forceDirection: Vector3,
    /// Tropism bend strength, -2 to 2. Upwards it turns a branch most at its tip, 15 degrees in all by 0.015; downwards (negative) the thinner the wood the further it hangs. None: 0.015, or 0 where a branch level stands in rows, which it would bend out of level.
    pub forceStrength: Option<f32>,
    /// Optional foliage leaves (pass {} for standard broadleaf leaves; omit or null for bare winter wood).
    pub leaves: Option<PlantLeavesDesc>,
    /// Optional flowers on terminal shoots.
    pub flowers: Option<PlantFlowersDesc>,
}

/// One mesh part of a procedural plant (wood or foliage) with vertex and foliage-wind TypedArrays ready for og.render.bufferGeometry (windPivot and windLeaf as its foliage's pivots and anchors).
pub struct PlantMeshPart {
    /// Vertex positions, x y z per vertex.
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex.
    pub normals: Float32Array,
    /// UV coordinates, u v per vertex.
    pub uvs: Float32Array,
    /// Linear RGBA vertex colours (r g b a per vertex; empty when uniform white).
    pub colors: Float32Array,
    /// Counter-clockwise triangle indices.
    pub indices: Uint32Array,
    /// Limb sway pivot and stiffness (px py pz stiffness per vertex).
    pub windPivot: Float32Array,
    /// Leaf attachment anchor and flutter weight (ax ay az flutter per vertex).
    pub windLeaf: Float32Array,
}

/// One coarser level of a generated plant: its leaves on fewer triangles, or fewer limbs and fewer, larger leaves.
pub struct PlantMeshLevel {
    /// Geometric error in metres for CoverMesh.coarseError or farError.
    pub error: f32,
    /// Trunk and branch geometry.
    pub wood: PlantMeshPart,
    /// Leaves geometry, or null if none grew.
    pub leaves: Option<PlantMeshPart>,
    /// What `leaves` holds, for its material.
    pub leafKind: PlantLeafKind,
}

/// An RGBA8 image the generator painted. It is what og.load.imagePixels takes: give it one as it is.
pub struct PlantImage {
    /// Its width in texels.
    pub width: u32,
    /// Its height in texels.
    pub height: u32,
    /// width × height texels, r g b a each, rows from the top.
    pub rgba: Uint8Array,
    /// How its texels are read: color, or linear for a normal map or `finish`.
    pub kind: ImageKind,
    /// How many pictures `leaves` holds along each side, so its mips keep thin leaves from a distance; 0 for an image no material cuts.
    pub cutout: u32,
}

/// The textures a plant's materials read; og.load.imagePixels(w, name, image) makes each a Texture.
pub struct PlantTextures {
    /// Tangent-space microrelief of botanical blades and petals, red to the right and green up the image as in glTF and og.StandardMaterial, so towards the tip. Linear normalMap; flat on cluster cards.
    pub leafNormal: Option<PlantImage>,
    /// Linear roughnessMap for botanical leaves and for a flowerless plant's broad leaves: red optical thickness, its veins the thickest, green roughness. Enable foliage.thicknessFromRoughness and use roughness 1.
    pub finish: Option<PlantImage>,
    /// The bark's colour (sRGB, opaque), for the wood's map.
    pub bark: PlantImage,
    /// The bark's tangent-space normal map (linear), for the wood's normalMap.
    pub barkNormal: PlantImage,
    /// What every level's leaves read (sRGB colour near white for their vertex colours to tint, alpha their coverage), for one leaf material's map with alphaTest 0.5 that draws them all: the leaf-cluster cards' atlas when the plant has cards (the full level's leaves read its own tile of it: broad leaves' outlines, a tuft's needles, else white), the outlines or needles alone without; null when its leaves read no texture (vertex colours alone).
    pub leaves: Option<PlantImage>,
}

/// The fitted crown shared by a plant's meshes and levels, in the plant's space.
pub struct PlantCrown {
    /// The box's centre, in the plant's metres.
    pub centre: Vector3,
    /// The box's half size along each axis.
    pub halfExtent: Vector3,
    /// Linear mean colour of its leaves before lighting.
    pub albedo: Color,
    /// One side of all its full level's leaves, in square metres. 0 for a bare crown.
    pub leafArea: f32,
    /// The ground its leaves stand over, in square metres: inside their real outline seen straight from above, its bays left out. leafArea over it is the leaf area index. 0 for a bare crown.
    pub groundArea: f32,
    /// Typical leaf reach as a fraction of the box ellipsoid's radius, in six bands from straight down to straight up.
    pub reach: Float32Array,
    /// Extinction of light passing through the crown, per metre.
    pub extinction: f32,
    /// The share of its leaves' triangles their texture covers, 0 to 1; 1 without one.
    pub coverage: f32,
}

/// The crown of a plant that flowers on days of its own: drawn over the same wood as its leaves, with a material of its own (map, alphaTest 0.5, both sides).
pub struct PlantBlossom {
    /// Its flowers' geometry.
    pub flowers: PlantMeshPart,
    /// What its map reads (sRGB colour near white for their vertex colours to tint, alpha their coverage), for every level.
    pub texture: PlantImage,
    /// Their translucency, for their material's foliage.translucency.
    pub translucency: f32,
    /// The days they stand, for their geometry's foliage (GeometryFoliageDesc.season). Its leaves' is PlantMeshResult.leafSeason.
    pub season: LeafSeason,
    /// Their geometry on the plant's coarser levels, in the order of PlantMeshResult.levels; past the last, the last.
    pub levels: List<PlantMeshPart>,
}

/// Generated procedural plant meshes and statistics.
pub struct PlantMeshResult {
    /// Trunk and branch geometry.
    pub wood: PlantMeshPart,
    /// Leaves and flowers geometry, or null if none grew.
    pub leaves: Option<PlantMeshPart>,
    /// What `leaves` holds, for its material.
    pub leafKind: PlantLeafKind,
    /// The leaves' translucency, for their material's foliage.translucency.
    pub translucency: f32,
    /// How the leaves follow the year, for their geometry's foliage (GeometryFoliageDesc.season): the kind's, else PlantLeavesDesc's.
    pub leafSeason: LeafSeason,
    /// What moss makes of the wood's vertex colour on the side away from the sun, over as much as their alpha says, for its geometry's foliage (GeometryFoliageDesc.moss); null for a plant without moss.
    pub moss: Option<Color>,
    /// The textures the materials read.
    pub textures: PlantTextures,
    /// Its flowers, where they have days of their own (kind cherry, PlantFlowersDesc.bloom); else null, and `leaves` holds them.
    pub blossom: Option<PlantBlossom>,
    /// The crown, or null for a plant without one (a flower, a reed).
    pub crown: Option<PlantCrown>,
    /// Total branch count generated.
    pub branches: u32,
    /// Total leaf count generated.
    pub leafCount: u32,
    /// Total flower count generated.
    pub flowerCount: u32,
    /// Its coarser levels, finest first, as a file.model plant cooks them: of a botanical plant every leaf on fewer triangles, its veins left to textures.leafNormal; then leaf-cluster cards on coarser wood, then far cards on the trunk and its limbs (fewer masses for a masses canopy); draw each past the distance where its leaves cover a pixel.
    pub levels: List<PlantMeshLevel>,
}

/// Grow one tree, shrub or flower while the game runs, into GPU-ready TypedArray mesh buffers (pass directly to og.render.bufferGeometry); the same desc grows the same plant. Plants a level is built with are content instead: a `file.model` plant cooks to a set of unlike individuals with their levels and impostors, and a `file.scatter` whose `stands` name those models grows them into a wood of old, young and dead trees with its undergrowth. `og api show file:scatter` has such a wood to copy.
#[og::aliases("procedural tree, generate plant, foliage mesh, ez-tree, bush")]
#[og::returns("Refused if parameters are invalid or exceed branch/leaf limits.")]
pub fn plant(
    /// Growth habit, branch levels, leaves and flowers.
    desc: PlantDesc,
) -> Result<PlantMeshResult> {
}

/// Local relief added to an existing rectangular grid. Both inputs use the terrain's row order.
#[og::desc]
pub struct GroundReliefDesc {
    /// Source elevations in metres, unchanged by the call.
    pub heights: Float32Array,
    /// Samples along x; rows are inferred.
    pub columns: u32,
    /// Square sample spacing in metres.
    #[og::default(0.05)]
    pub step: f32,
    /// Random stream for the four bands of soil detail.
    pub seed: u32,
    /// Scale of the mound, ridge and clod heights; zero keeps only the track.
    #[og::default(1)]
    pub strength: f32,
    /// Optional signed distance to a trail centre line in metres, per sample.
    pub track: Option<Float32Array>,
    /// Track depth in metres at its centre.
    #[og::default(0.032)]
    pub depth: f32,
    /// Track radius in metres at which the depression falls to 1/e.
    #[og::default(0.447214)]
    pub radius: f32,
}

/// Add multiscale soil relief and a smoothly worn track before og.terrain.create.
#[og::returns(
    "Refused for malformed grids, nonfinite samples or invalid spacing, strength, depth or radius."
)]
pub fn groundRelief(
    /// Source terrain and wear settings.
    desc: GroundReliefDesc,
) -> Result<Float32Array> {
}

/// Microstructure of a repeating surface.
pub enum SurfacePattern {
    /// Aggregates, fine pores and embedded grit.
    soil,
    /// Fractured mineral grains and veins.
    stone,
    /// Longitudinal fibres and a raised central rib along v.
    blade,
    /// Sedimentary beds, exposed laminae and eroded joints.
    sandstone,
    /// Interlocking feldspar, mica and quartz grains.
    granite,
    /// Folded carbonate with branching mineral veins.
    marble,
    /// Fibres along v, latewood bands and knots.
    wood,
    /// Staggered fired clay courses with recessed mortar.
    brick,
    /// Cement paste, exposed aggregate and air pockets.
    concrete,
    /// Bitumen with embedded chips and worn fissures.
    asphalt,
    /// Brushed metal, pitting and dielectric oxide.
    metal,
    /// Plain weave with alternating warp and weft.
    cloth,
    /// Creased hide with follicle pores.
    leather,
    /// Wind-packed snow, sastrugi and ice grains.
    snow,
    /// Fractured surface ice with trapped air.
    ice,
    /// Rounded sediment over fine mineral grit.
    alluvium,
    /// Broken stones of every size from grit to a fist, each turned its own way, lying apart on bare soil in crowds and alone: a stony desert, a scree, a track. Stones keep their size whatever the repeat: 2 to 4 metres with a relief of 0.08 to 0.1, and a terrain layer's `displacement` the same, or they look like hollows.
    stony,
    /// Cushions of moss with clustered shoots and dry tips.
    moss,
    /// Trowelled lime render: shallow hollows, float strokes and fine sand, hairline cracks with exposure. A repeat of 2 to 3 metres with a relief of a few millimetres is a wall's.
    plaster,
    /// Six sawn boards side by side along v, each its own grain and tone, open joints between them and where they end: a floor's, at a repeat of 1.2 by 2.4 metres.
    boards,
    /// Wind-blown sand: fine grains, a few of them dark, in shallow ripples a hand's breadth apart whose crests run along u, bend, fork and die out; moisture packs it smooth and dark, as a wave leaves it, and weathering wears the ripples down. A repeat of 2 to 4 metres with a relief of 0.012, at `color: { r: 0.45, g: 0.34, b: 0.21 }` for a beach's and `{ r: 0.5, g: 0.27, b: 0.12 }` for a red desert's; the default colour is soil's.
    sand,
    /// Eight courses of eight lapped tiles, slates or shingles, hanging down v: a roof's, at a repeat of about 1.6 metres.
    tiles,
}

/// Absolute metres, including WorldOrigin. Keep both points in double precision until subtraction.
#[og::desc]
pub struct MaterialPoint {
    /// East.
    pub x: f64,
    /// Up.
    pub y: f64,
    /// World Z.
    pub z: f64,
}

/// A face of a solid. Share anchor, quaternion and seed across every cut and region.
#[og::desc]
pub struct MaterialCut {
    /// Stable material origin, e.g. the centre of the log at its base.
    pub anchor: MaterialPoint,
    /// Material to world rotation. Wood grows along material Y. Brick beds lie in XZ.
    pub quaternion: Quaternion,
    /// World position of UV (0,0).
    pub corner: MaterialPoint,
    /// Unit world direction of increasing column.
    #[og::default(1, 0, 0)]
    pub u: Vector3,
    /// Unit world direction of increasing row, perpendicular to u.
    #[og::default(0, 1, 0)]
    pub v: Vector3,
    /// The line the columns follow round a bent face, such as a gear's rim or a shaft's barrel: points in metres from corner, x along u and y along v × u. Walk it anticlockwise in those axes for a face that looks out, and set size.x to its length; the columns are spaced evenly along it. Empty: straight along u.
    pub outline: List<Vector2>,
    /// Half dimensions of the original rectangular metal stock in material axes, centred on anchor. Wear follows its edges, never a new cut or a tile border.
    pub stock: Option<Vector3>,
}

/// A material repeat or solid cut. Set size to the physical extent of the UV square, e.g. a blade's width and length.
#[og::desc]
pub struct SurfaceDesc {
    /// The structure of the surface.
    pub pattern: SurfacePattern,
    /// Stream shared by all maps.
    pub seed: u32,
    /// Texels per side, 32..2048.
    #[og::default(512)]
    pub side: u32,
    /// Width and height of one repeat in metres.
    #[og::default(0.5, 0.5)]
    pub size: Vector2,
    /// Metres across a crystal of granite, a few millimetres in most stone, or the thickness of a bed of sandstone; no other pattern takes it. Zero: crystals of 4 mm whatever the size, or 9 beds a repeat. A finer grain is steeper at the same relief. What is finer than a texel averages into even colour.
    #[og::unit(m)]
    pub grain: f32,
    /// How far sandstone has split into leaves as thick as `grain`, 0..1: each stands out by its own much, breaks back along the bed and leaves a dark crack where it parts from the next. The height, normal and colour carry it, so a cliff's rock shows layers finer than its mesh. No other pattern and no cut takes it.
    #[og::unit(ratio)]
    pub lamination: f32,
    /// How many of its knots wood has, 0..1: at 0 it is clear timber, as joiners pick it, at 1 a sawn plank's. No other pattern and no cut takes less than 1.
    #[og::default(1.0)]
    #[og::unit(ratio)]
    pub knots: f32,
    /// Peak-to-valley scale in metres for the normal map. Use the same displacement on a terrain layer. Zero gives a flat normal.
    #[og::default(0.01)]
    pub relief: f32,
    /// Linear base reflectance, before grain and moisture. Use near white for vertex-tinted meshes.
    #[og::default(0.12, 0.075, 0.04)]
    pub color: Color,
    /// Moisture in 0..1. Darkens all of the surface; a glossy film of water stands in its deepest hollows from about 0.4 and over most of a stone at 1, so a wet stone glints in patches.
    pub moisture: f32,
    /// Exposure in 0..1. Wear follows the material structure, independently of current moisture.
    pub weathering: f32,
    /// Pigment value steps, 2..32, or zero for continuous reflectance. Leaves physical maps unchanged.
    pub bands: u32,
    /// Nonrepeating stone, wood, metal or brick section. Requires continuous pigment. Write it in `file.surface`, which the cook makes: a face costs up to four times a repeat, seconds for metal at 1024 texels. The first and last texel centres lie on the face's edges, so clamp the images and inset the UVs by half a texel. For a quad ordered corner, +u, +u+v, +v: `const a = 0.5 / maps.side, b = 1 - a; const uvs = new Float32Array([a, a, b, a, b, b, a, b]);`
    pub cut: Option<MaterialCut>,
}

/// Three side × side RGBA8 images, rows from the top. Pass each to og.load.imagePixels.
pub struct SurfaceMaps {
    /// Texels along each side.
    pub side: u32,
    /// sRGB colour with linear height in alpha for terrain blending and displacement. Use kind color.
    pub albedo: Uint8Array,
    /// Tangent-space normal derived from the heightfield, red to the right and green up the image as in glTF, og.StandardMaterial and a terrain layer; opaque. Use kind linear.
    pub normal: Uint8Array,
    /// Ambient occlusion in red, roughness in green, metalness in blue, opaque. Use kind linear for aoMap, roughnessMap and metalnessMap.
    pub orm: Uint8Array,
}

/// Make PBR maps from one microstructure while the game runs, for a surface only known then: the game waits for it. Known beforehand, write the same parameters in `file.surface` (`og api show file:surface`), whose textures the cook makes and `og.load.texture` loads.
#[og::returns(
    "Refused for invalid dimensions, relief, colour, moisture, weathering, bands or cuts."
)]
pub fn surface(
    /// Pattern, physical scale, pigment and water content.
    desc: SurfaceDesc,
) -> Result<SurfaceMaps> {
}

/// The detail grown at each matching instance. Other kinds remain model instances.
pub enum CoverShape {
    /// Eight folded blades, as grassTufts.
    grass,
    /// A closed stone, as gravel.
    gravel,
    /// A curled fallen leaf with a dry petiole. Use a double-sided material and align placement to the slope.
    litter,
    /// A tapered, forked fallen twig.
    twig,
    /// A block broken off bedded rock, flat above and below, its sides split along joints and sharp: what lies under a cliff. Place it on og.procgen.basin's apron, whose reach is the cliffs stage's talus, and give that to og.procgen.outcrop as buried.
    slab,
    /// A tuft of moss shoots as tall as size, for a close look at a mat of moss: solid, so any opaque material does. A tint about one: give the material the moss's color. Place it with og.procgen.riverbed's mossShoots.
    moss,
}

/// Expand one kind once, using its vertical scale times size, upright at its placed position.
#[og::desc]
pub struct LandscapeCover {
    /// Cooked glTF path for a prototype, in place of growing a mesh. Pass it to og.load.gltf for og.CoverModel. Shape and size still determine soil contact; author the model at this size.
    pub model: Option<String>,
    /// Alternative prototype for this source kind, chosen by position. Reserve a distinct, otherwise unused kind for each alternative. Both entries must be prototypes of the same shape and size.
    pub variantOf: Option<u32>,
    /// Generate one local mesh at unit instance scale for CoverMesh, instead of expanding all copies. Its gravel has worn edges, at four times the triangles, and still banks the terrain at each placement.
    pub prototype: bool,
    /// PlaceLayer kind to expand.
    #[og::max(65535)]
    pub kind: u32,
    /// Geometry for this kind.
    pub shape: CoverShape,
    /// Blade length or stone radius in metres before instance scale.
    #[og::default(0.1)]
    pub size: f32,
    /// A slab's thickness as a share of its length: the bed of the rock it fell from over the joint. No other shape takes it.
    #[og::default(0.35)]
    #[og::min(0.05)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub thickness: f32,
    /// A slab's width as a share of its length, give or take a third: near 1 where joints cross evenly, less for the splinters of shale or slate. No other shape takes it.
    #[og::default(0.72)]
    #[og::min(0.1)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub aspect: f32,
    /// How many of a slab's corners have broken off, 0 none to 1 all. No other shape takes it.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub broken: f32,
    /// How long a slab has lain: 0 fresh off the face and pale, 0.5 the material's own color, 1 long weathered and dark. Each of its faces is a little older or younger. No other shape takes it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub age: f32,
    /// Shape stream, independent of placement.
    pub seed: u32,
    /// Fraction of dry blades or earthen clods. Of litter with a plant, how far it has browned: 0 as it fell, in its autumn colours, 1 all brown.
    #[og::default(0.25)]
    pub dry: f32,
    /// The plant that sheds this litter, as given to og.procgen.plant: its leaf's outline, width and autumn colours, or a conifer's needles, scattered 36 to a piece three needles across. Size is then one leaf's or one needle's length; needles over 3 cm lie in pairs, as a pine's. Without it, a leaf of no kind. Only for litter.
    pub plant: Option<PlantDesc>,
}

/// A finite landscape. Ship this description in game code and rebuild at load time.
#[og::desc]
pub struct LandscapeDesc {
    /// Bake an additional terrain control page from drainage, mineral patches and contact with the generated cover. Does not change placement masks.
    pub soilControl: bool,
    /// Loose soil relief in metres, applied after terrain stages and before placement. Zero keeps the input surface.
    pub soilRelief: f32,
    /// Fracture gravel and bank sediment around it (0..1). Roots follow the banked surface; material masks stay authored.
    pub weathering: f32,
    /// Heightmap recipe. Supply noise or pass source heights separately.
    pub terrain: TerrainDesc,
    /// Placement fields: height in metres at index 0, then control channels in page order, normalized to 0..1.
    pub layers: List<PlaceLayer>,
    /// Overrides in metres from the negative x,z corner, as in place.
    pub edits: List<PlaceEdit>,
    /// Optional detail meshes. Each kind may occur once.
    pub cover: List<LandscapeCover>,
}

/// Generated from one final heightfield. Translate placement and cover by minus half the terrain size to centre them on the terrain.
pub struct LandscapeResult {
    /// Model paths in cover order for og.load.gltf, empty string for a generated mesh. Generation does not access the asset store.
    pub models: List<String>,
    /// Optional normalized RGBA8 weights at the height samples: loam, exposed mineral, damp humus, contact soil. Pass as terrain.create control with four matching layers.
    pub soilControl: Option<Uint8Array>,
    /// Final heights including surface detail, with the original terrain stage masks and settlement metadata.
    pub terrain: HeightmapResult,
    /// All placements in place's packed format, including cover. Cells cut out of the terrain have no placements.
    pub placement: PlaceResult,
    /// One mesh per cover entry in order; empty for model references or when no sites matched.
    pub cover: List<GroundMesh>,
    /// A few triangles in place of each grass, litter, twig or moss prototype, for CoverMesh.coarse; empty for the others.
    pub coarse: List<GroundMesh>,
    /// How far each strays from its prototype in metres, for CoverMesh.coarseError.
    pub coarseErrors: Float32Array,
    /// Fewer triangles still for each grass, litter or moss prototype, for CoverMesh.far; empty for the others.
    pub far: List<GroundMesh>,
    /// How far each of those strays from its prototype in metres, for CoverMesh.farError.
    pub farErrors: Float32Array,
}

/// Reconstruct terrain, model instances and close ground geometry from a single recipe, without a world.
#[og::returns(
    "Refused for invalid terrain, placement or cover, more than 4194304 samples, 8192 tufts or 65536 stones in total. Split larger worlds into regions."
)]
pub fn landscape(
    /// Terrain and ecology rules.
    desc: LandscapeDesc,
    /// Optional scanned source in place of terrain noise.
    #[og::optional]
    heights: Option<Float32Array>,
    /// Optional weights for preserve stages.
    #[og::optional]
    preserve: Option<Float32Array>,
) -> Result<LandscapeResult> {
}

/// Sites chosen by the game, sampled on the final terrain. One tuft or stone per site.
#[og::desc]
pub struct GroundSitesDesc {
    /// Packed x,y,z in metres and positive size per site (blade length or stone radius).
    pub sites: Float32Array,
    /// Random stream for shape and colour.
    pub seed: u32,
    /// Fraction of dry blades or earthen clods instead of green blades or mineral stones.
    #[og::default(0.25)]
    pub dry: f32,
}

/// Indexed triangles ready for og.render.bufferGeometry, with generated normals on upload.
pub struct GroundMesh {
    /// xyz in metres.
    pub positions: Float32Array,
    /// Linear RGB per vertex, multiplied by the material's color and map. Grass, litter and twigs carry their pigment: leave the material white. Gravel is a tint about one: give the material the stone's color or map.
    pub colors: Float32Array,
    /// uv per vertex.
    pub uvs: Float32Array,
    /// Counterclockwise triangles.
    pub indices: Uint32Array,
    /// Whether it is of rock that runs into what it touches (BufferGeometryDesc.joins, which it is passed on as): a CoverShape.slab is.
    pub joins: bool,
}

/// Grow eight tapered, folded and twisting blades per site. Use a double-sided foliage material.
#[og::returns("Refused for invalid sites, dry outside 0..1 or more than 8192 tufts.")]
pub fn grassTufts(
    /// Root positions, blade lengths and dryness.
    desc: GroundSitesDesc,
) -> Result<GroundMesh> {
}

/// Low broad-leaved herbs, as pictures a field of blades wears.
#[og::desc]
pub struct HerbCardsDesc {
    /// Random stream for how each plant grows.
    pub seed: u32,
    /// How many plants, side by side: og.CoverBlades.variants takes the same.
    #[og::default(6)]
    #[og::min(1)]
    #[og::max(16)]
    pub variants: u32,
    /// Each picture's side, in texels.
    #[og::default(256)]
    #[og::min(32)]
    #[og::max(512)]
    pub texels: u32,
    /// Upright stems to a plant, its leaves along them and smaller towards the top, as nettles and willowherb grow. 0: a rosette, every leaf on its own stalk from the root, as butterbur and dock.
    #[og::max(12)]
    pub stems: u32,
    /// Leaves to a plant.
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(64)]
    pub leaves: u32,
    /// A leaf's length, as a share of the plant's height.
    #[og::default(0.52)]
    #[og::min(0.05)]
    #[og::max(1.5)]
    #[og::unit(ratio)]
    pub leafLength: f32,
    /// A leaf's width, as a share of its length.
    #[og::default(0.55)]
    #[og::min(0.05)]
    #[og::max(1.5)]
    #[og::unit(ratio)]
    pub leafWidth: f32,
    /// How far leaves bend over towards their tips: 0 straight, 1 arching to the ground.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub droop: f32,
    /// A leaf's outline.
    pub outline: PlantLeafOutlineDesc,
    /// The share of each upright stem its end spends as a spike of flowers or seeds: 0.3 for loosestrife or a dock gone to seed. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub spike: f32,
    /// The leaves' and stalks' own colour (linear), over the picture's near white. A plant of two colours wears a field whose baseColor and tipColor are white.
    #[og::default(1, 1, 1)]
    pub leafColor: Color,
    /// The spikes' colour (linear), likewise.
    #[og::default(1, 1, 1)]
    pub spikeColor: Color,
}

/// Pictures of low broad-leaved herbs, `variants` side by side with their roots along the bottom edge, near white unless coloured, for a field's own colours to tint: the closed green floor of a damp bank or a wood. og.load.imagePixels takes the image as it is; give the texture to og.CoverBlades.texture, with `crossed` and a `width` about its height, a few tens to the square metre.
#[og::aliases("undergrowth, forest floor plants, ground cover texture, weeds, billboard plants")]
#[og::returns("Refused for a number outside its range.")]
pub fn herbCards(
    /// How the plants grow.
    desc: HerbCardsDesc,
) -> Result<PlantImage> {
}

/// Make closed, irregular gravel and soil clods straddling the supplied surface points.
#[og::returns("Refused for invalid sites, dry outside 0..1 or more than 65536 stones.")]
pub fn gravel(
    /// Stone centres, radii and soil share.
    desc: GroundSitesDesc,
) -> Result<GroundMesh> {
}

/// A semicircular opening in the xy plane, centred on x=0 with feet at y=0.
#[og::desc]
pub struct ArchDesc {
    /// Clear span in metres.
    #[og::default(3)]
    pub span: f32,
    /// Height of the spring line in metres.
    #[og::default(2.4)]
    pub rise: f32,
    /// Width of a pier and radial thickness of the ring, in metres.
    #[og::default(0.45)]
    pub thickness: f32,
    /// Depth along +z in metres.
    #[og::default(0.6)]
    pub depth: f32,
    /// Number of stacked blocks per pier, 1..128.
    #[og::default(8)]
    pub courses: u32,
    /// Odd number of wedge stones including the keystone, 3..255.
    #[og::default(19)]
    pub wedges: u32,
    /// Joint clearance in metres at the inner radius.
    #[og::default(0.008)]
    pub joint: f32,
    /// Loss in 0..1, from the crown down, independently on either side.
    pub ruin: f32,
    /// Damage and dressing variation.
    pub seed: u32,
}

/// Reuse both profiles, extruded from z=0 to depth. The origin is the foot of the opening at mid-depth.
pub struct ArchResult {
    /// Kind 0 is a pier block and 1 a wedge. Use shapes:[profile] in extrudeGeometry.
    pub profiles: List<ShapePoints>,
    /// Metres to extrude each profile.
    pub depth: f32,
    /// GroundCover instances for the standing blocks, in arch-local metres.
    pub standing: PlaceResult,
    /// Detached blocks at their original transforms, for fracture, debris or physics.
    pub detached: PlaceResult,
}

/// Lay out an arch as two reusable solids. Damaging it partitions the same stones without changing the intact ones.
#[og::returns("Refused for invalid dimensions, counts, clearance or damage.")]
pub fn arch(
    /// Opening, block sizes and loss.
    desc: ArchDesc,
) -> Result<ArchResult> {
}

/// A spur gear in the xy plane. Matching gears share module and pressure angle. Axes are the sum of pitch radii apart.
#[og::desc]
pub struct GearDesc {
    /// Number of teeth, 18..256.
    #[og::default(24)]
    pub teeth: u32,
    /// Pitch diameter divided by tooth count, in metres.
    #[og::default(0.02)]
    pub module: f32,
    /// Pressure angle in degrees, 20..25.
    #[og::default(20)]
    pub pressure: f32,
    /// Shaft hole radius in metres, zero for solid.
    pub bore: f32,
    /// Samples per involute flank, 2..32.
    #[og::default(8)]
    pub samples: u32,
}

/// An involute profile with one tooth centred on +x. Extrude with shapes:[profile], bevelEnabled:false for nominal dimensions.
#[og::returns(
    "Refused for invalid teeth, module, pressure or sampling, or a bore reaching the root circle."
)]
pub fn gear(
    /// Gear pitch, contact angle and bore.
    desc: GearDesc,
) -> Result<ShapePoints> {
}

/// A shaft along +z.
#[og::desc]
pub struct MachineShaft {
    /// Its radius, which sets the bore of all on it and its holes.
    #[og::default(0.01)]
    #[og::unit(m)]
    pub radius: f64,
    /// Where it starts and ends along z.
    #[og::unit(m)]
    pub from: f64,
    /// Its end.
    #[og::default(0.1)]
    #[og::unit(m)]
    pub to: f64,
    /// Its middle in x and y. Absent, a mesh places it; shaft 0 stands at the origin.
    #[og::unit(m)]
    pub at: Option<Vector2>,
}

/// A spur gear fixed to a shaft, its teeth as og.procgen.gear's.
#[og::desc]
pub struct MachineGear {
    /// The shaft it turns with.
    pub shaft: u32,
    /// Its middle along z.
    #[og::default(0.05)]
    #[og::unit(m)]
    pub at: f64,
    /// Its thickness along z.
    #[og::default(0.02)]
    #[og::unit(m)]
    pub width: f64,
    /// Number of teeth, 18..256.
    #[og::default(24)]
    pub teeth: u32,
    /// Pitch diameter divided by tooth count.
    #[og::default(0.004)]
    #[og::unit(m)]
    pub module: f64,
    /// Pressure angle in degrees, 20..25.
    #[og::default(20)]
    #[og::unit(deg)]
    pub pressure: f64,
}

/// Two gears whose teeth mesh: one drives the other's shaft.
#[og::desc]
pub struct MachineMesh {
    /// The one gear.
    pub a: u32,
    /// The other.
    pub b: u32,
    /// Where `b`'s shaft stands from `a`'s, counter-clockwise from +x; unused where both have a place.
    #[og::unit(deg)]
    pub angle: f64,
}

/// The channel a rack slides in, fixed to a plate beside it.
#[og::desc]
pub struct MachineGuide {
    /// The plate that carries it.
    pub plate: u32,
    /// How thick its floor and its two sides are.
    #[og::default(0.004)]
    #[og::unit(m)]
    pub wall: f64,
    /// How long it is, its middle where the rack touches the gear.
    #[og::default(0.06)]
    #[og::unit(m)]
    pub length: f64,
}

/// A straight rack that a gear slides, cut to its teeth and as wide. It has the teeth its travel needs.
#[og::desc]
pub struct MachineRack {
    /// The gear that slides it, on a shaft that shaft 0 drives.
    pub gear: u32,
    /// Where it lies from the gear's middle, counter-clockwise from +x.
    #[og::unit(deg)]
    pub angle: f64,
    /// How far it slides back from where it stands, at most 0. Forwards is the way the gear's rim goes there when it turns counter-clockwise.
    #[og::max(0)]
    #[og::unit(m)]
    pub min: f64,
    /// How far it slides forwards, at least 0.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub max: f64,
    /// Its thickness behind the teeth.
    #[og::default(0.01)]
    #[og::unit(m)]
    pub back: f64,
    /// What it slides in, `fit` clear of it; absent, nothing holds it.
    pub guide: Option<MachineGuide>,
}

/// A ball bearing round a shaft, seated in the plate it stands in.
#[og::desc]
pub struct MachineBearing {
    /// The shaft it carries.
    pub shaft: u32,
    /// Its middle along z.
    #[og::unit(m)]
    pub at: f64,
    /// Its thickness along z.
    #[og::default(0.01)]
    #[og::unit(m)]
    pub width: f64,
    /// Its outer radius: its seat's in the plate.
    #[og::default(0.02)]
    #[og::unit(m)]
    pub outer: f64,
}

/// A flat plate across the shafts, with a hole for each bearing in it, shaft through it and bolt.
#[og::desc]
pub struct MachinePlate {
    /// Its middle along z.
    #[og::unit(m)]
    pub at: f64,
    /// Its thickness along z.
    #[og::default(0.01)]
    #[og::unit(m)]
    pub thickness: f64,
    /// Its corners in x and y, either way round.
    #[og::unit(m)]
    pub outline: List<Vector2>,
}

/// A bolt along z through plates, its head on the last one's outer face and its nut on the first's.
#[og::desc]
pub struct MachineBolt {
    /// Its middle in x and y.
    #[og::unit(m)]
    pub at: Vector2,
    /// Its radius: with the fit, its holes'.
    #[og::default(0.003)]
    #[og::unit(m)]
    pub radius: f64,
    /// The plates it holds together.
    pub plates: List<u32>,
}

/// Shafts along z with all that stands on and round them. Say each size once: a shaft's radius bores its gears, bearings and holes, and a mesh places its second shaft.
#[og::desc]
pub struct MachineDesc {
    /// Shaft 0 is driven, at speed 1.
    pub shafts: List<MachineShaft>,
    /// The gears on them.
    pub gears: List<MachineGear>,
    /// Which gears mesh.
    pub meshes: List<MachineMesh>,
    /// The racks they slide.
    pub racks: List<MachineRack>,
    /// Their bearings.
    pub bearings: List<MachineBearing>,
    /// The plates they stand in.
    pub plates: List<MachinePlate>,
    /// The bolts through the plates.
    pub bolts: List<MachineBolt>,
    /// How much wider in radius a bore or a bolt's hole is than what goes through it.
    #[og::unit(m)]
    pub fit: f64,
    /// Play between two gears' flanks along the pitch circle: their shafts stand that much further apart.
    #[og::unit(m)]
    pub backlash: f64,
}

/// One label's triangles: shaft or gear on a rotor; rack on a slider; plate, ring, ball, bolt or guide on the frame; pipe or support of a PipeWay.
pub struct MachinePart {
    /// The label.
    pub label: String,
    /// Its triangles.
    pub mesh: SplineMesh,
}

/// A shaft and the gears on it, which turn as one.
pub struct MachineRotor {
    /// Its axis at z = 0: turn it about +z through here.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its turns for each of shaft 0's, below 0 the other way; 0 where shaft 0 does not drive it.
    pub speed: f64,
    /// Its meshes, about `position`, their teeth meshed when every rotor stands unturned.
    pub parts: List<MachinePart>,
}

/// A rack, which slides as shaft 0 turns.
pub struct MachineSlider {
    /// Where it touches its gear's pitch circle when the machine stands unturned, at z = 0.
    #[og::unit(m)]
    pub position: Vector3,
    /// The unit way forwards.
    pub axis: Vector3,
    /// Metres it slides along `axis` for each radian shaft 0 turns, below 0 backwards.
    pub speed: f64,
    /// How far it slides back before a rack of the machine, this or another, comes to its end: over `speed`, how far shaft 0 turns.
    #[og::unit(m)]
    pub min: f64,
    /// How far forwards.
    #[og::unit(m)]
    pub max: f64,
    /// Its mesh, about `position`.
    pub parts: List<MachinePart>,
}

/// A machine's moving and standing parts.
pub struct MachineResult {
    /// One for each shaft, in their order.
    pub rotors: List<MachineRotor>,
    /// One for each rack, in their order.
    pub sliders: List<MachineSlider>,
    /// What stands still, about the machine's origin.
    pub frame: List<MachinePart>,
}

/// Put gears, racks, shafts, bearings, plates and bolts together from one set of sizes: meshing gears set their shafts' distance, their teeth's turn and the speed ratio. Turn each rotor and slide each slider by shaft 0's angle times its speed and the teeth stay meshed.
#[og::aliases("gearbox, gear train, rack and pinion, linear actuator, transmission, bearing, axle, shaft, bolt hole, fastener, mechanical assembly")]
#[og::returns(
    "Refused, naming the parts, for gears of unlike module or pressure angle, side by side or too far apart to mesh; gears that lock or whose teeth do not close round a loop; a shaft with no place; parts that overlap or reach past their shaft; a rack that slides nowhere or runs into another part in its travel; a guide in another part's way or off its plate; a hole that breaks out of its plate or into another; a gear og.procgen.gear refuses, or an index naming nothing."
)]
pub fn machine(
    /// The shafts and what stands on them.
    desc: MachineDesc,
) -> Result<MachineResult> {
}

/// Where a run ends, on a machine, a wall or in the air.
#[og::desc]
pub struct PipePort {
    /// The middle of its end.
    #[og::unit(m)]
    pub at: Vector3,
    /// The way it leaves by: along x, y or z, either way.
    #[og::default(0, 1, 0)]
    pub out: Vector3,
}

/// A solid box runs go round.
#[og::desc]
pub struct PipeObstacle {
    /// Its middle.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its rotation.
    pub quaternion: Quaternion,
    /// Its size.
    #[og::default(1, 1, 1)]
    #[og::unit(m)]
    pub size: Vector3,
    /// Room kept free round it, as to walk by or service it. A run that ends within goes straight through.
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f64,
    /// Whether supports may stand on it, as on a wall, a floor or a beam.
    pub holds: bool,
}

/// A box in which runs would rather go: a rack, a tray, a shaft.
#[og::desc]
pub struct PipeLane {
    /// Its least corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// Its greatest corner.
    #[og::unit(m)]
    pub max: Vector3,
    /// What a metre in it counts as, against 1 outside.
    #[og::default(0.3)]
    #[og::min(0.05)]
    #[og::max(1)]
    pub cost: f64,
}

/// A pipe, duct or cable from one port to another, by way of straights along x, y and z.
#[og::desc]
pub struct PipeRun {
    /// Its one end.
    pub from: PipePort,
    /// Its other end.
    pub to: PipePort,
    /// Its radius.
    #[og::default(0.05)]
    #[og::unit(m)]
    pub radius: f64,
    /// The radius its middle bends by, at least `radius`.
    #[og::default(0.15)]
    #[og::unit(m)]
    pub bend: f64,
    /// Room kept free round it. Between two things the larger of both rooms is kept.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::unit(m)]
    pub clear: f64,
    /// The most between two supports, or a support and an end; 0 needs none. PipeWay.unheld lists where that cannot be kept.
    #[og::min(0)]
    #[og::unit(m)]
    pub spacing: f64,
    /// The way it went, from PipeWay.way: kept while it still joins its ports clear of everything, so what changes elsewhere leaves it be.
    #[og::unit(m)]
    pub way: List<Vector3>,
}

/// Runs, what they go round and what holds them.
#[og::desc]
pub struct PipesDesc {
    /// The least corner of where their middles may go. From a port outside a run goes straight in: above the doors' height, runs leave the way under them free however low the machines are.
    #[og::unit(m)]
    pub min: Vector3,
    /// The greatest corner.
    #[og::unit(m)]
    pub max: Vector3,
    /// The spacing of the lines they may take, besides those through their ports.
    #[og::default(0.1)]
    #[og::unit(m)]
    pub cell: f64,
    /// The metres a bend counts as: more goes further for fewer bends.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub turn: f64,
    /// What they go round.
    pub obstacles: List<PipeObstacle>,
    /// Where they would rather go.
    pub lanes: List<PipeLane>,
    /// The runs. The first take their way first.
    pub runs: List<PipeRun>,
    /// The longest a support is, from a run's middle to where it stands.
    #[og::default(1)]
    #[og::unit(m)]
    pub reach: f64,
    /// The most a support leans, in degrees, from square to the face it stands on. A support stands square to its run, so on a wall that is not along the run it leans as far as the wall turns from it; 0 takes only faces it meets square.
    #[og::default(45)]
    #[og::min(0)]
    #[og::max(75)]
    pub lean: f64,
    /// How thick a support's rod is.
    #[og::default(0.02)]
    #[og::unit(m)]
    pub strut: f64,
    /// Sides of a run's round.
    #[og::default(16)]
    #[og::min(3)]
    #[og::max(64)]
    pub sides: u32,
}

/// What holds a run up at one place.
pub struct PipeSupport {
    /// The run's middle there.
    #[og::unit(m)]
    pub at: Vector3,
    /// Where it stands on an obstacle that holds.
    #[og::unit(m)]
    pub foot: Vector3,
    /// The way the face it stands on looks: a plate or bracket of your own lies square to it.
    pub face: Vector3,
}

/// A stretch of a run longer than its spacing that nothing holds up.
pub struct PipeSpan {
    /// Where it starts: at a support or the run's start.
    #[og::unit(m)]
    pub from: Vector3,
    /// Where it ends: at a support or the run's end.
    #[og::unit(m)]
    pub to: Vector3,
    /// Its length along the run's middle.
    #[og::unit(m)]
    pub length: f64,
    /// From halfway along it to the nearest obstacle that holds: over `reach`, a longer support or a beam nearer by would hold it; under, something is in the way or a support would lean more than `lean` from the face there. Null when no obstacle holds.
    #[og::unit(m)]
    pub nearest: Option<f64>,
}

/// A run's way and shape.
pub struct PipeWay {
    /// Its ends and the corners between them, before they are bent round. Write them to PipeRun.way to keep them.
    #[og::unit(m)]
    pub way: List<Vector3>,
    /// Whether PipeRun.way was kept.
    pub kept: bool,
    /// Its length along its middle.
    #[og::unit(m)]
    pub length: f64,
    /// Its supports, from its start.
    pub supports: List<PipeSupport>,
    /// The spans no support could be put on; empty when it is held all along.
    pub unheld: List<PipeSpan>,
    /// Its meshes, labelled pipe and support.
    pub parts: List<MachinePart>,
}

/// What og.procgen.pipes laid.
pub struct PipesResult {
    /// One for each run, in their order.
    pub runs: List<PipeWay>,
}

/// Lay pipes, ducts and cables between ports: round obstacles and the room kept free by them, clear of each other, with room for every bend, along lanes where that is shorter by their cost, and held by supports, naming the spans where none can stand. When a machine moves, pass each run's last way: only the runs it stands in the way of, or that end on it, are laid anew.
#[og::aliases("pipe routing, cable tray, ductwork, conduit, wiring, plumbing, pipe rack, pipe support, hanger")]
#[og::returns(
    "Refused, naming the run, for a port that does not leave along an axis, faces into an obstacle or stands nearer another run's than their radii and room; a run with no way clear of the obstacles or of the other runs; or more than 2 million crossings of lines: a wider cell has fewer."
)]
pub fn pipes(
    /// The runs and their surroundings.
    desc: PipesDesc,
) -> Result<PipesResult> {
}

/// A grooming stroke on a body in its rest pose. Paint from root toward tip.
#[og::desc]
pub struct CoatStroke {
    /// Start of the comb stroke in surface-local metres.
    pub start: Vector3,
    /// End of the stroke. Equal endpoints paint length and density only.
    pub end: Vector3,
    /// Influence radius in metres.
    #[og::default(0.1)]
    pub radius: f32,
    /// Relative hair length, 0.01..100.
    #[og::default(1)]
    pub length: f32,
    /// Relative root density, 0..1. Zero shaves the stroke centre.
    #[og::default(1)]
    pub density: f32,
}

/// Growth maps for og.groom.create(world, surface, { ...maps, length, strands }).
pub struct CoatMaps {
    /// Local xyz per vertex, projected onto the tangent plane.
    pub flow: Float32Array,
    /// Relative strand length per vertex.
    pub lengths: Float32Array,
    /// Root density per vertex.
    pub density: Float32Array,
}

/// Paint a generated or imported rest mesh. Apply strokes in order with a smooth falloff; the same maps follow the animated scalp through og.groom.step.
#[og::desc]
pub struct CoatDesc {
    /// Vertex positions xyz in metres.
    pub positions: Float32Array,
    /// Corresponding rest normals xyz.
    pub normals: Float32Array,
    /// Initial comb direction. Zero grows straight out.
    pub comb: Vector3,
    /// Root coverage outside strokes, 0..1.
    #[og::default(1)]
    pub density: f32,
    /// Local styling of fur, manes, hair or textile pile.
    pub strokes: List<CoatStroke>,
}

/// Generate length, density and flow on the rest surface without binding it to a world.
#[og::returns(
    "Refused for incomplete or invalid vertices, zero normals, invalid strokes or over 32 million vertex visits."
)]
pub fn coat(
    /// Surface and local grooming strokes.
    desc: CoatDesc,
) -> Result<CoatMaps> {
}

/// One bone of a CreatureLimb, from its joint to its end, where the next bone's joint is.
#[og::desc]
pub struct CreatureBone {
    /// A name of its own in the creature; a mirrored limb's bones become `name.L` and `name.R`.
    pub name: String,
    /// From its joint to its end at rest, before the limb's `length`.
    #[og::unit(m)]
    pub reach: Vector3,
    /// The axis it bends about, in the creature's frame. About +x a leg's bone swings its end back and a spine's bone turns its end down.
    #[og::default(1, 0, 0)]
    pub hinge: Vector3,
    /// How far it bends the negative way from rest, at most 0. The limit is the game's to choose, and the skin is only as good as the flesh allows: a bone whose flesh is one surface with its neighbour's stretches it, so a jaw grown shut (lips one skin with the muzzle) opens about 6 degrees before its corners tear into folds; for a mouth that opens, describe it open or as a part of its own.
    #[og::min(-180)]
    #[og::max(0)]
    #[og::unit(deg)]
    pub min: f32,
    /// How far it bends the positive way from rest, at least 0.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub max: f32,
    /// How far it swings off its hinge.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub swing: f32,
}

/// An elliptic cross-section of a limb. Between sections every number follows a monotone curve.
#[og::desc]
pub struct CreatureSection {
    /// Where, in bones: 0 the limb's root, 1.5 the middle of its second bone. A longer bone keeps its sections.
    #[og::min(0)]
    pub at: f32,
    /// Half its size along the limb's `side`.
    #[og::unit(m)]
    pub width: f32,
    /// Half its size through the limb: along the way the limb runs crossed with `side` (up for a trunk running to +z, forwards for a leg running down).
    #[og::unit(m)]
    pub height: f32,
    /// How far its middle stands off the bones, through the limb.
    #[og::unit(m)]
    pub lift: f32,
    /// The length of the coat there; 0 bare.
    #[og::min(0)]
    #[og::unit(m)]
    pub coat: f32,
    /// How much of the skin there grows the coat.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub density: f32,
    /// How far the coat stands off the skin: 0 lies flat along `lay`, 90 straight out. A brush of a tail or a ruff gets its thickness from this and `coat`; sleek hair has little.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub stand: f32,
}

/// The skin's or a blade's look at one place. Between those written it changes evenly.
#[og::desc]
pub struct CreatureTone {
    /// Where: on a limb in bones, as CreatureSection.at; on blades a share of their length, 0 their roots and 1 their tips. An eye's rings leave it 0.
    #[og::min(0)]
    pub at: f32,
    /// Where round the limb, both sides alike: 0 its back, 90 its side, 180 its belly. For an eye's ring, how far from the way it faces the ring reaches.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub around: f32,
    /// Linear reflectance.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How rough.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub roughness: f32,
    /// How metallic: a fish's silver is about 0.6, a beetle's green more.
    #[og::min(0)]
    #[og::max(1)]
    pub metalness: f32,
    /// How much it hides, for a material that is `transparent` or has an `alphaTest`: a fin's web about 0.5, a fly's wing 0.15.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
}

/// A pattern of one colour: spots, bars across a limb, stripes along it, pits, warts or a line of pores, all by its size and spacing. Blades webbed together carry one pattern over the row, loose ones one each.
#[og::desc]
pub struct CreatureMark {
    /// Where it starts along the limb or blade, as CreatureTone.at.
    #[og::min(0)]
    pub from: f32,
    /// Where it ends.
    #[og::default(1)]
    #[og::min(0)]
    pub to: f32,
    /// Where it starts round the limb, both sides alike: 0 the back. Blades have no use for it.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub above: f32,
    /// Where it ends round the limb: 180 the belly.
    #[og::default(180)]
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub below: f32,
    /// Half of one: x along the limb or blade, y round or across it. A spot has both alike, a bar a long y, a stripe a long x.
    #[og::default(0.002, 0.002)]
    #[og::unit(m)]
    pub size: Vector2,
    /// From one to the next, the same ways; every other row starts half a step on. 0 is a single one, in the middle of its range.
    #[og::unit(m)]
    pub spacing: Vector2,
    /// How far those half way between `above` and `below` lie further along the limb than those at either: bars bowed back, or forward below 0. Blades have no use for it.
    #[og::unit(m)]
    pub arch: f32,
    /// How far each strays from its place and its size: 0 a grid, 1 a scatter.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub stray: f32,
    /// How many of its places have one.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fill: f32,
    /// How soft its edge is, over its size.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub soft: f32,
    /// How ragged its outline is, over its size: long stripes break up and run together.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ragged: f32,
    /// Linear reflectance.
    pub color: Color,
    /// How rough.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub roughness: f32,
    /// How metallic.
    #[og::min(0)]
    #[og::max(1)]
    pub metalness: f32,
    /// How much of what is under it it covers; 0 leaves only its relief.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub cover: f32,
    /// How wide the ring round each is, over its size; 0 none.
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub halo: f32,
    /// The ring's colour.
    pub haloColor: Color,
    /// How high each stands off the skin in the normal map; below 0 a pit.
    #[og::unit(m)]
    pub relief: f32,
}

/// Overlapping scales, or contour feathers, over a limb: as many round it everywhere, so they shrink where it does and close without a seam. Their free edges point the way the limb's coat lies.
#[og::desc]
pub struct CreatureScales {
    /// Where they start along the limb, as CreatureTone.at.
    #[og::min(0)]
    pub from: f32,
    /// Where they end.
    #[og::default(1)]
    #[og::min(0)]
    pub to: f32,
    /// Where they start round the limb, both sides alike: 0 the back.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub above: f32,
    /// Where they end round the limb: 180 the belly.
    #[og::default(180)]
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub below: f32,
    /// How many round the whole limb: a trout has some 120, a carp 24.
    #[og::default(60)]
    #[og::min(3)]
    #[og::max(4096)]
    pub rows: u32,
    /// How far each reaches past the one before, over its width.
    #[og::default(0.6)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::unit(ratio)]
    pub aspect: f32,
    /// How far its free edge stands up in the normal map.
    #[og::min(0)]
    #[og::unit(m)]
    pub relief: f32,
    /// How dark its free edge is.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub rim: f32,
    /// How much each differs from the next in brightness, metalness and tilt.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub glint: f32,
    /// How far each comes apart into barbs, along its edge and down its face: 0 a fish's scale, 0.6 a bird's body feather.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fray: f32,
}

/// A line of one colour on a blade.
#[og::desc]
pub struct CreatureLine {
    /// Linear reflectance.
    pub color: Color,
    /// How wide at the blade's root; 0 none.
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
}

/// What a CreatureMass does to the flesh round it.
pub enum CreatureMassKind {
    /// Adds an ellipsoid of flesh: a muscle, a cheek, a toe.
    flesh,
    /// Takes one away: an eye's socket, an ear's cup.
    hollow,
}

/// An ellipsoid on a limb. Its offset and radii run across (`side`), through and along the limb there.
#[og::desc]
pub struct CreatureMass {
    /// Where, in bones, as CreatureSection.at.
    #[og::min(0)]
    pub at: f32,
    /// Its middle off the limb's.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Its radii.
    #[og::unit(m)]
    pub radius: Vector3,
    /// Flesh added or taken.
    pub kind: CreatureMassKind,
    /// How far it runs into the flesh round it.
    #[og::min(0)]
    #[og::unit(m)]
    pub blend: f32,
    /// The separate surface it makes (an eyeball, a hoof), with a material of the game's own; empty: its limb's.
    pub part: String,
    /// The way a mass with a `part` looks, across, through and along the limb; zero is out along the limb's side it is on.
    pub facing: Vector3,
    /// Its colours in rings from the way it faces, from the middle out by `around`: a pupil, an iris, a white; one ring is one colour. A hollow without a `part` takes its first for its inside: a mouth, a nostril.
    pub rings: List<CreatureTone>,
}

/// A blade of a CreatureBlades row, round at its tip. Between those written every number follows a monotone curve.
#[og::desc]
pub struct CreatureBlade {
    /// Where its root is, in bones, as CreatureSection.at.
    #[og::min(0)]
    pub at: f32,
    /// On which side of the limb: 0 through it (a trunk's back), 90 on its `side`, 180 or -180 opposite 0 (its belly).
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub around: f32,
    /// From its root, a little under the skin, to its tip.
    #[og::unit(m)]
    pub length: f32,
    /// Its own width, across the row.
    #[og::unit(m)]
    pub width: f32,
    /// How far round the limb from `around` it points, instead of straight out there: a covert rooted at 60 with 30 lies along the feathers rooted at 90.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub lean: f32,
    /// How far it leans from there along the limb: 90 lies along the limb towards its tip, -90 towards its root.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub sweep: f32,
    /// How much further it leans that way by its tip: a curved quill.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub bend: f32,
    /// How far it turns out of its row's face by its tip.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub bow: f32,
    /// How far it curves across, from one edge to the other, its edges bent away from its row's face: a feather's 30 to 60, so it lies over the next one round-backed. Only without a `web`.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub cup: f32,
    /// How far it is turned about its own length: a few degrees lay wide feathers over one another where flat ones would cut through.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub roll: f32,
}

/// Thin solid pieces rooted in a row along a limb: a fin's rays and the web between them, a wing's feathers, a crest's spines. They bend with the limb, and may be thinner than any `cell`. On the surface they make, u runs once over the row and v from its roots to its tips, the part's rows one below the other in the order they are described.
#[og::desc]
pub struct CreatureBlades {
    /// The separate surface they make (`fin`), which no flesh may share; several rows may.
    pub part: String,
    /// How many, spread evenly from the first of `blades` to the last.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(512)]
    pub count: u32,
    /// Give each a bone of its own, `remex` for `remex1` to `remex12` (each with `.L` or `.R` on a mirrored limb), hung from the limb's bone it is rooted on and without joint limits: og.Fan folds and spreads them. Empty: they bend with the limb.
    pub bones: String,
    /// The `bones` of a row above on the same limb that these move with: coverts over the feathers they cover.
    pub follows: String,
    /// How much of their length a web joins each to the next: 0 feathers, 0.9 a fin with frayed ends, 1 one sheet with a ridge at each ray.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub web: f32,
    /// How thick each is at its root, down its middle: it thins to its tip, and without a `web` to a quarter beside its shaft and to nothing at its edges.
    #[og::default(0.001)]
    #[og::unit(m)]
    pub thick: f32,
    /// From the limb's root to its tip, one or more.
    pub blades: List<CreatureBlade>,
    /// Their paint from root to tip, by `at`.
    pub tones: List<CreatureTone>,
    /// Spots and bars over it.
    pub marks: List<CreatureMark>,
    /// The line down each one's middle: a fin's ray, a feather's shaft, an insect's vein.
    pub shaft: CreatureLine,
    /// The line round each one's edge, fading in from its width: a covert's pale fringe, a fin's dark hem.
    pub margin: CreatureLine,
    /// How much of its colour the margin shows: 1 a drawn line.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub marginStrength: f32,
    /// From one barb to the next; 0 none. Finer than two texels it blurs away.
    #[og::min(0)]
    #[og::unit(m)]
    pub barbs: f32,
    /// The angle barbs leave the shaft at: 90 the joints of a fin's ray.
    #[og::default(40)]
    #[og::min(3)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub barbAngle: f32,
    /// How high barbs stand in the normal map.
    #[og::min(0)]
    #[og::unit(m)]
    pub barbRelief: f32,
    /// How frayed the free edge is where barbs part, for a material that is `transparent` or has an `alphaTest`.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fray: f32,
}

/// A chain of bones and the flesh round it: a trunk, a neck, a leg, an ear, an antler.
#[og::desc]
pub struct CreatureLimb {
    /// A name of its own.
    pub name: String,
    /// The bone it hangs from, of a limb above it in the list; empty for the first, the trunk. A limb on a mirrored limb's bone is mirrored with it.
    pub parent: String,
    /// Where along that bone.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub along: f32,
    /// Its root from there.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Grow it on both sides: as described at the creature's left (+x), reflected at its right.
    pub mirror: bool,
    /// The way its sections' widths run.
    #[og::default(1, 0, 0)]
    pub side: Vector3,
    /// Its bones' lengths over what is written, sizes round it kept: longer legs, a longer trunk or tail.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(ratio)]
    pub length: f32,
    /// Its sections, masses and coat over what is written, lengths kept.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(ratio)]
    pub girth: f32,
    /// How evenly it curves through its joints: 1 turns all along its bones (an antler, a bushy tail), 0 leaves a thin limb straight along each bone and turning near the joint. A trunk as thick as its bones are long always curves.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub curve: f32,
    /// How far its flesh runs into its parent's, all along where it lies inside it: a shoulder's or a thigh's is about its own thickness, so the skin runs over it. It fades out where the limb stands clear, so two limbs side by side stay two.
    #[og::min(0)]
    #[og::unit(m)]
    pub blend: f32,
    /// How far its root reaches past its first section, tapering on as its sections do there: a snout. 0 rounds it off as far as it is thick.
    #[og::min(0)]
    #[og::unit(m)]
    pub rootEnd: f32,
    /// How far its tip reaches past its last section, tapering on as its sections do there: long and from narrowing sections for a claw, a beak or a sting. 0 rounds it off as far as it is thick.
    #[og::min(0)]
    #[og::unit(m)]
    pub tipEnd: f32,
    /// The separate surface it makes (`antler`); empty: the body's.
    pub part: String,
    /// The creature stands on its last bone. Such a limb needs three bones or more. One whose bones are too short for the ground its longest leg stands on is refused, as when limbs of two animals are put together.
    pub foot: bool,
    /// Which way the coat lies: 1 towards its tip, -1 towards its root. Where the limb is sunk in its parent's flesh the parent's coat runs on over it.
    #[og::default(1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub lay: f32,
    /// From root to tip.
    pub bones: List<CreatureBone>,
    /// From root to tip, two or more.
    pub sections: List<CreatureSection>,
    /// Muscles, toes, eyes and sockets.
    pub masses: List<CreatureMass>,
    /// Fins and feathers.
    pub blades: List<CreatureBlades>,
    /// Its skin's colour, from root to tip and at each place from the back to the belly: a dark back over a pale belly is two at one `at`. Where it runs into its parent the two blend.
    pub tones: List<CreatureTone>,
    /// Spots, bars, stripes and pits, each over the ones before.
    pub marks: List<CreatureMark>,
    /// Scales over them.
    pub scales: List<CreatureScales>,
}

/// A body plan as numbers: the engine knows no species. y is up, the creature faces +z and its left is +x.
#[og::desc]
pub struct CreatureDesc {
    /// The individual: `world.resource(og.Rng)`'s value `.fork("fox").seed`.
    #[og::default(1)]
    pub seed: u32,
    /// How far each limb's length and girth stray from the description by the seed, a share either way.
    #[og::min(0)]
    #[og::max(0.3)]
    #[og::unit(ratio)]
    pub variation: f32,
    /// Everything's size over what is written.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::max(1000)]
    pub scale: f32,
    /// The body surface's sample spacing, before `scale`: about the smallest toe's radius. A body thinner than it anywhere is refused; parts of their own are sampled as finely as they need.
    #[og::default(0.005)]
    #[og::unit(m)]
    pub cell: f32,
    /// How much of the coat's length the surface is grown out by: 0 the skin og.groom grows from, above it the coat's outline as one solid (a far level, a hit shape).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub fill: f32,
    /// Hair roots spread over each part that has a coat, by its density.
    #[og::max(1048576)]
    pub roots: u32,
    /// Texels along each side of the images each painted part gets, a quarter as many for one of eyes alone; 0 paints none. At 1024 a creature takes some seconds: grow it in the cook (file.model).
    #[og::max(4096)]
    pub texels: u32,
    /// Parents before children, the trunk first; at most 128 with both sides counted.
    pub limbs: List<CreatureLimb>,
}

/// A creature part's paint over its uvs: three side × side RGBA8 images, rows from the top. Pass each to og.load.imagePixels.
pub struct CreatureMaps {
    /// Texels along each side.
    pub side: u32,
    /// sRGB colour, opacity in alpha. Use kind color.
    pub color: Uint8Array,
    /// Tangent-space normal, opaque. Use kind linear.
    pub normal: Uint8Array,
    /// Roughness in green, metalness in blue, opaque. Use kind linear for roughnessMap and metalnessMap, with the material's roughness and metalness 1.
    pub orm: Uint8Array,
}

/// One closed surface of a creature, for og.render.bufferGeometry, with its skin and coat.
pub struct CreaturePart {
    /// Its CreatureLimb.part or CreatureMass.part; empty for the body, which comes first.
    pub name: String,
    /// xyz per vertex in metres.
    pub positions: Float32Array,
    /// Unit normals xyz per vertex.
    pub normals: Float32Array,
    /// u v per vertex: a chart per limb, in one texel density, cut along the side its sections' height turns from.
    pub uvs: Float32Array,
    /// Counter-clockwise triangles.
    pub indices: Uint32Array,
    /// Four indices into CreatureResult.bones per vertex, heaviest first.
    pub joints: Uint32Array,
    /// Their weights, summing to 1.
    pub weights: Float32Array,
    /// The longest coat on it, for og.groom.create's length; 0: bare.
    #[og::unit(m)]
    pub coatLength: f32,
    /// The coat's lay, length over coatLength and density, for og.groom.create.
    pub coat: CoatMaps,
    /// Root anchors as og.groom.create takes them: a triangle, then the shares of its second and third vertex.
    pub roots: Float32Array,
    /// Its paint; null without CreatureDesc.texels or where nothing on it is painted.
    pub maps: Option<CreatureMaps>,
}

/// A creature's bone at rest. Rest rotations are none, so an axis reads the same in its frame and the creature's.
pub struct CreatureJoint {
    /// Its CreatureBone.name, with `.L` or `.R` on a mirrored limb.
    pub name: String,
    /// Its parent's index, or -1.
    pub parent: i32,
    /// Its joint.
    #[og::unit(m)]
    pub head: Vector3,
    /// Its end.
    #[og::unit(m)]
    pub tail: Vector3,
    /// Its hinge, for og.JointLimit.axis.
    pub axis: Vector3,
    /// For og.JointLimit.twistMin.
    #[og::unit(rad)]
    pub twistMin: f32,
    /// For og.JointLimit.twistMax.
    #[og::unit(rad)]
    pub twistMax: f32,
    /// For og.JointLimit.swing.
    #[og::unit(rad)]
    pub swing: f32,
}

/// A bone's flesh as a capsule at rest: a hit shape, a ragdoll's body, what a coat must not pass.
pub struct CreatureCapsule {
    /// The bone it moves with.
    pub bone: u32,
    /// One end's centre.
    pub a: Vector3,
    /// The other's.
    pub b: Vector3,
    /// Its radius.
    #[og::unit(m)]
    pub radius: f32,
}

/// A limb the creature stands on.
pub struct CreatureLeg {
    /// Its bones, from the body to the one that stands.
    pub bones: List<u32>,
    /// The lowest point under its last bone at rest.
    #[og::unit(m)]
    pub sole: Vector3,
}

/// What og.procgen.creature grew, standing on y = 0.
pub struct CreatureResult {
    /// The body, then its parts as they are first described.
    pub parts: List<CreaturePart>,
    /// The skeleton, parents before children.
    pub bones: List<CreatureJoint>,
    /// One per bone of a limb, in bone order; a blade's bone has none.
    pub capsules: List<CreatureCapsule>,
    /// The limbs with `foot`, left before right.
    pub legs: List<CreatureLeg>,
}

/// Grow a body from a description of its limbs: closed surfaces with uvs, a skeleton with joint ranges, skin weights, capsules and a coat's lay and roots. The same description and seed give the same creature on every host.
#[og::aliases(
    "procedural animal, creature generator, quadruped, fox, deer, monster, skinned mesh, body plan, Spore creature"
)]
#[og::returns(
    "Refused, naming the limb or bone, for a parent that is not above it, a bone without length, a joint that rests outside its own range, a foot with too few bones, sections out of order, or flesh that comes apart at this cell."
)]
pub fn creature(
    /// The body plan, its individual and its detail.
    desc: CreatureDesc,
) -> Result<CreatureResult> {
}

/// A static indexed trunk with optional wrapped UVs and a signed relief map.
#[og::desc]
pub struct BarkReliefDesc {
    /// Packed xyz in metres, local y up from the root.
    pub positions: Float32Array,
    /// Counterclockwise triangles.
    pub indices: Uint32Array,
    /// Optional packed uv per vertex, after the texture transform for sampling.
    pub uvs: Option<Float32Array>,
    /// Optional linear RGBA per vertex.
    pub colors: Option<Float32Array>,
    /// Signed height samples in -1..1, row major. Without a map use procedural furrows.
    pub heights: Option<Float32Array>,
    /// Width of the height map, in samples.
    pub columns: u32,
    /// Displacement in metres.
    #[og::default(0.009)]
    pub depth: f32,
    /// Edge length in metres at the base, relaxing towards the crown.
    #[og::default(0.009)]
    pub edge: f32,
    /// Maximum edge splits along a path, 0..5.
    #[og::default(3)]
    pub passes: u32,
}

/// A displaced static mesh. UV cuts keep distinct attributes but share displacement and normals.
pub struct BarkMesh {
    /// xyz in metres.
    pub positions: Float32Array,
    /// Recomputed unit normals.
    pub normals: Float32Array,
    /// Interpolated UVs when supplied.
    pub uvs: Option<Float32Array>,
    /// Interpolated RGBA when supplied.
    pub colors: Option<Float32Array>,
    /// Counterclockwise triangles.
    pub indices: Uint32Array,
}

/// Refine long edges and displace a trunk along welded normals. Pass only the wood primitive.
#[og::returns(
    "Refused for invalid attributes, degenerate geometry, invalid settings or more than one million triangles."
)]
pub fn barkRelief(
    /// Trunk and displacement settings.
    desc: BarkReliefDesc,
) -> Result<BarkMesh> {
}

/// Deterministic 3D Voronoi fracture of a closed triangle mesh into solid pieces and Blast-style contact bonds.
#[og::desc]
pub struct FractureDesc {
    /// Closed mesh vertex positions, x y z per vertex.
    pub positions: Float32Array,
    /// Counter-clockwise triangle indices (multiple of 3).
    pub indices: Uint32Array,
    /// Optional 2..128 distinct finite Voronoi cell centres in mesh metres; replaces chunks, seed and impact sampling. Site order determines cell ids, including empty cells outside the mesh.
    pub sites: List<Vector3>,
    /// Target number of Voronoi seed cells.
    #[og::default(8)]
    #[og::min(2)]
    #[og::max(128)]
    pub chunks: u32,
    /// Deterministic RNG seed for cell centres.
    #[og::default(1)]
    pub seed: u32,
    /// Anisotropic Voronoi distance metric (smaller component stretches shards along that axis, e.g. wood splinters).
    #[og::default(1, 1, 1)]
    pub metric: Vector3,
    /// Optional impact point in mesh space to cluster smaller shards nearby.
    #[og::unit(m)]
    pub impact: Option<Vector3>,
    /// Cluster radius around `impact` (0 uses half the mesh size).
    #[og::min(0)]
    #[og::unit(m)]
    pub impactRadius: f32,
    /// Box-projection UV repeats per metre on interior cut faces.
    #[og::default(1)]
    #[og::min(0.001)]
    pub uvScale: f32,
}

/// One solid fractured shard mesh in the input mesh's coordinate space.
pub struct FracturePiece {
    /// Voronoi cell index.
    pub cell: u32,
    /// Vertex positions, x y z per vertex.
    pub positions: Float32Array,
    /// Vertex normals, x y z per vertex.
    pub normals: Float32Array,
    /// UV coordinates, u v per vertex.
    pub uvs: Float32Array,
    /// Counter-clockwise triangle indices.
    pub indices: Uint32Array,
    /// Enclosed volume.
    pub volume: f32,
    /// Centre of mass in input space.
    #[og::unit(m)]
    pub centroid: Vector3,
}

/// A shared contact face between two touching fracture pieces.
pub struct FractureBond {
    /// First piece index (`a < b`).
    pub a: u32,
    /// Second piece index.
    pub b: u32,
    /// Area-weighted contact centroid.
    #[og::unit(m)]
    pub centroid: Vector3,
    /// Unit contact normal from piece `a` towards piece `b`.
    pub normal: Vector3,
    /// Contact surface area.
    pub area: f32,
}

/// Solid pieces and structural contact bonds produced by og.procgen.fracture.
pub struct FractureResult {
    /// Closed shard meshes (hand each to og.render.bufferGeometry).
    pub pieces: List<FracturePiece>,
    /// Contact bonds between adjacent shards.
    pub bonds: List<FractureBond>,
}

/// Fracture a closed mesh deterministically into solid Voronoi shards and contact bonds, returned as TypedArrays.
#[og::aliases("voronoi fracture, shatter mesh, breakable chunks, destructible pieces")]
#[og::returns("Refused for an open/zero-volume mesh, invalid indices or out-of-range settings.")]
pub fn fracture(
    /// Input closed mesh buffers and fracture settings.
    desc: FractureDesc,
) -> Result<FractureResult> {
}

/// Something that keeps sun and rain off what og.procgen.weathering ages: the roof over a room, the house next door, a hill.
#[og::desc]
pub struct WeatheringShelter {
    /// x y z per vertex, in the frame of the mesh it shelters.
    #[og::unit(m)]
    pub positions: Float32Array,
    /// Triangles.
    pub indices: Uint32Array,
    /// Years ago it went, as a roof that fell in: what lay under it has been in the open only since. 0: it still stands.
    #[og::min(0)]
    pub gone: f32,
}

/// What a surface's colour is multiplied by where each change is complete, linear. (1, 1, 1) leaves it.
#[og::desc]
pub struct WeatheringTints {
    /// Bleached by the sun.
    #[og::default(1.25, 1.2, 1.1)]
    pub fade: Color,
    /// Rusted, or whatever damp turns the material.
    #[og::default(0.8, 0.36, 0.16)]
    pub rust: Color,
    /// Streaked by what water has carried down.
    #[og::default(0.42, 0.4, 0.37)]
    pub stain: Color,
    /// Overgrown by moss and algae.
    #[og::default(0.45, 0.62, 0.2)]
    pub moss: Color,
}

/// A mesh to age: where it stands, its climate and how long each change takes. y is up.
#[og::desc]
pub struct WeatheringDesc {
    /// x y z per vertex, as the mesh stands in the world.
    #[og::unit(m)]
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex, split at creases; null shades every shared vertex smooth.
    pub normals: Option<Float32Array>,
    /// u v per vertex; null is 0 0.
    pub uvs: Option<Float32Array>,
    /// Triangles, counter-clockwise seen from outside.
    pub indices: Uint32Array,
    /// Cuts its faces along a grid this wide, so a wall of two triangles has places of its own to age; 0 keeps the mesh. Streaks and patches come out no finer.
    #[og::min(0)]
    #[og::unit(m)]
    pub step: f32,
    /// What else stands round it, or did.
    pub shelters: List<WeatheringShelter>,
    /// Where its patches lie.
    pub seed: u32,
    /// How long it has stood.
    #[og::default(50)]
    #[og::min(0)]
    #[og::max(10000)]
    pub years: f32,
    /// Years ago each vertex came into the open, at most `years`: 5 on a break five years old. Empty: all since it was built.
    pub bared: Float32Array,
    /// Degrees north of the equator, as og.Season.latitude: which sides the sun reaches.
    #[og::default(45)]
    #[og::min(-90)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub latitude: f32,
    /// The heading the sun rises at, as og.DayNight.azimuth: about +Y from +Z towards +X.
    #[og::default(90)]
    #[og::unit(deg)]
    pub azimuth: f32,
    /// How wet the climate is: 0 a desert, 1 a rainforest. Rust and stains go at its pace, and moss gets as far as it lets it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub rain: f32,
    /// How far the prevailing wind carries rain along x and z (a Vector2's y is z) for each metre it falls: (0.5, 0) beats on walls that face -x.
    pub slant: Vector2,
    /// The ground's height, which rain splashes up from.
    #[og::unit(m)]
    pub ground: f32,
    /// How far up from the ground splashes and damp reach; 0: not at all.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub splash: f32,
    /// Years for the sun to half bleach what faces it all day; 0: it never fades.
    #[og::default(40)]
    #[og::min(0)]
    pub fadeYears: f32,
    /// Years for the wettest places to half rust; 0: it never rusts.
    #[og::min(0)]
    pub rustYears: f32,
    /// Years for the strongest runs of water to half stain what they run down; 0: it never stains.
    #[og::default(25)]
    #[og::min(0)]
    pub stainYears: f32,
    /// Years for moss to come half way to as far as it gets, which damp and light decide place by place (`mossCover`); 0: none grows.
    #[og::default(30)]
    #[og::min(0)]
    pub mossYears: f32,
    /// How much moss covers in the end, however long it stands, of what is dampest, lit and out of the sun. Drier, sunnier and steeper places stay barer in proportion.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub mossCover: f32,
    /// The size of the patches each change takes hold in.
    #[og::default(0.4)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub patch: f32,
    /// How far it goes by patches: 0 evenly, 1 bare here and done there.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub patchiness: f32,
    /// The colours of each change in WeatheringResult.colors.
    pub tints: WeatheringTints,
}

/// An aged mesh, for og.render.bufferGeometry as it is, and what has happened to each of its vertices, 0 to 1.
pub struct WeatheringResult {
    /// x y z per vertex: the mesh's own, then those `step` added.
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex.
    pub normals: Float32Array,
    /// u v per vertex.
    pub uvs: Float32Array,
    /// Triangles.
    pub indices: Uint32Array,
    /// Linear r g b per vertex: the tints of all four changes, one over the other.
    pub colors: Float32Array,
    /// The year's sun, against open level ground.
    pub sun: Float32Array,
    /// How much of the rain meets it.
    pub rain: Float32Array,
    /// How much water runs down it, from itself and from what drips on it.
    pub runoff: Float32Array,
    /// How damp it stays.
    pub damp: Float32Array,
    /// How far it has bleached.
    pub fade: Float32Array,
    /// How far it has rusted.
    pub rust: Float32Array,
    /// How far it is stained.
    pub stain: Float32Array,
    /// How far it is overgrown. Thresholded, a mask for plants or a coat of moss.
    pub moss: Float32Array,
}

/// Age a mesh where it stands: sun bleaches what it reaches, water rusts what stays damp and streaks what it runs down, moss takes what is damp, lit and shaded. Rooms stay as built. The same desc ages the same on every host; bake it in the cook or once when the world is made, as each place on it costs some eighty rays, which vertices there that face alike share.
#[og::aliases(
    "weathering, aging, rust, patina, moss, dirt streaks, water stains, bleaching, decay, ruins, abandoned, exposure, ambient exposure, runoff, grime"
)]
#[og::returns(
    "Refused for a mesh that is empty, not finite, past four million vertices once split or past a million places to look out from (age it in parts, the others as shelters), normals, uvs or bared of another length, indices out of range, a value outside its range, or shelters gone at more than eight different times."
)]
pub fn weathering(
    /// The mesh, its climate and its age.
    desc: WeatheringDesc,
) -> Result<WeatheringResult> {
}

/// A surface to climb, where from and how. y is up.
#[og::desc]
pub struct ClimbDesc {
    /// x y z per vertex of what is climbed, and of the ground it stands on if a root starts there.
    #[og::unit(m)]
    pub positions: Float32Array,
    /// Triangles, counter-clockwise seen from outside.
    pub indices: Uint32Array,
    /// How well it does at each vertex, 0 to 1; it makes for more and does not grow at 0. Empty: 1 everywhere. og.procgen.weathering's damp or sun, or a mask that keeps doors clear.
    pub favour: Float32Array,
    /// Where each plant starts: the nearest place on the surface.
    #[og::unit(m)]
    pub roots: List<Vector3>,
    /// Which ways its stems turn.
    pub seed: u32,
    /// How far a stem reaches from its root, along itself: its age in length.
    #[og::default(6)]
    #[og::min(0.01)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub length: f32,
    /// How thick a stem is at its root, thinning to a tenth.
    #[og::default(0.012)]
    #[og::min(0.0003)]
    #[og::max(1)]
    #[og::unit(m)]
    pub radius: f32,
    /// Between two rings of a stem: how closely it follows the surface. What is narrower it steps over.
    #[og::default(0.08)]
    #[og::min(0.005)]
    #[og::max(10)]
    #[og::unit(m)]
    pub step: f32,
    /// How strongly it makes for the top: 0 it creeps any way, 1 straight up.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub rise: f32,
    /// How much it strays.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub wander: f32,
    /// Between two forks along a stem: the shorter, the fuller it covers.
    #[og::default(0.7)]
    #[og::min(0.01)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub fork: f32,
    /// How near two stems come. A stem with no way left stops.
    #[og::default(0.12)]
    #[og::min(0.005)]
    #[og::max(10)]
    #[og::unit(m)]
    pub spacing: f32,
    /// Between two leafy shoots along a stem.
    #[og::default(0.12)]
    #[og::min(0.005)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub shoots: f32,
    /// How long those shoots are, standing off the surface; 0: bare stems.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub shoot: f32,
}

/// One climbing plant, ready to grow.
pub struct ClimbPlant {
    /// Its stems and shoots, for PlantDesc.branches: og.procgen.plant puts wood on them all and leaves and flowers on the shoots. Empty where its root found no surface or no way on.
    pub branches: List<PlantBranchDesc>,
}

/// What og.procgen.climb grew.
pub struct ClimbResult {
    /// A plant per root, in their order.
    pub plants: List<ClimbPlant>,
}

/// Grow the stems of climbing plants over a mesh: ivy up a wall, a creeper over a boulder, roots down a temple. Stems turn corners, go over edges, fork and keep clear of each other. Hand each plant's branches to og.procgen.plant with leaves of the species' own.
#[og::aliases(
    "ivy, vines, climbing plant, creeper, liana, overgrown building, ivy generator, roots over ruins"
)]
#[og::returns(
    "Refused for a mesh that is empty or not finite, indices out of range, favour of another length, more than 256 roots, or a value outside its range."
)]
pub fn climb(
    /// The surface, the roots and the habit.
    desc: ClimbDesc,
) -> Result<ClimbResult> {
}

/// What a plant is drawn as from a size up.
#[og::desc]
pub struct SuccessionForm {
    /// The share of its full size it takes this form at.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub from: f32,
    /// Its instances' kind, 0 to 65535.
    #[og::max(65535)]
    pub kind: u32,
    /// The share of full size its model is drawn at. 1: a model of the plant full grown, which instances scale down, its leaves and bark with it. A young plant's own model, a 4 m sapling of a 13 m tree, says 0.3: it stands at its own size with leaves as large as a grown one's.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub size: f32,
}

/// A kind of plant in og.procgen.succession. A pioneer has a low shade, many seeds that arrive from afar and a short life; what follows it the reverse.
#[og::desc]
pub struct SuccessionSpecies {
    /// What it is drawn as, smallest first: a seedling's model, a sapling's, a tree's, each written as tall as it stands, with that share of full size in its `size`.
    pub forms: List<SuccessionForm>,
    /// The kind it is drawn as dead on its feet, lying (its model upright, laid down here; null: as snag) and cut. Null: not at all.
    pub snag: Option<u32>,
    /// The kind of its fallen trunk.
    pub log: Option<u32>,
    /// The kind of its stump.
    pub stump: Option<u32>,
    /// Bits every one of its instances carries.
    pub tags: u32,
    /// How well a place suits it, the product of these bands (none: 1 everywhere): it comes up as often and grows by it. Where it is 0 no trunk of its lies either: none falls across a road it keeps off.
    pub habitat: List<PlaceBand>,
    /// Its crown's radius full grown: what it shades.
    #[og::default(3)]
    #[og::min(0.05)]
    #[og::max(32)]
    #[og::unit(m)]
    pub crown: f32,
    /// How tall it is full grown. The taller shades the shorter.
    #[og::default(12)]
    #[og::min(0.01)]
    #[og::max(200)]
    #[og::unit(m)]
    pub height: f32,
    /// Years to half its full size in the open; shade slows it.
    #[og::default(15)]
    #[og::min(0.1)]
    #[og::max(1000)]
    pub growth: f32,
    /// The years it lives, a third more or less, if nothing shades it out.
    #[og::default(120)]
    #[og::min(0.5)]
    #[og::max(10000)]
    pub life: f32,
    /// How well it does in shade: 0 only in the open, 1 under a closed canopy.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub shade: f32,
    /// Seedlings a year on 100 m² of open ground at its best.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1000)]
    pub seeds: f32,
    /// The share of those that arrive on the wind or with birds; the rest need a parent near.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub arrival: f32,
    /// How far from a parent its seeds fall.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(64)]
    #[og::unit(m)]
    pub spread: f32,
    /// The scale of its smallest full-grown instance.
    #[og::default(0.8)]
    #[og::min(0)]
    pub minScale: f32,
    /// The scale of its largest.
    #[og::default(1.2)]
    #[og::min(0)]
    pub maxScale: f32,
    /// How far it leans with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub align: f32,
    /// The most it leans from there, at a random bearing.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub tilt: f32,
    /// How deep it is set into the ground, as PlaceLayer.sink.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sink: f32,
}

/// What a disturbance leaves of the plants it kills.
pub enum SuccessionLeaves {
    /// Dead on their feet: a fire, a drought, beetles.
    standing,
    /// Lying where they fell: a storm.
    fallen,
    /// Stumps, the wood carried off: a felling.
    stumps,
    /// Nothing: a clearing, a flood, grazing.
    nothing,
}

/// Something that kills plants once. The light it lets in brings the first comers back.
#[og::desc]
pub struct SuccessionDisturbance {
    /// The year it comes, from the start. One past the `years` asked for has not happened.
    #[og::min(0)]
    pub year: f32,
    /// Where, in the world frame; null: everywhere.
    pub area: Option<EditShape>,
    /// The share of the plants it reaches that it kills.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub share: f32,
    /// The least share of its full size a plant is taken at: 0.5 fells the grown and leaves the young.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub minSize: f32,
    /// The most.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub maxSize: f32,
    /// The species it takes, by index; empty: all.
    pub species: List<u32>,
    /// What it leaves.
    pub leaves: SuccessionLeaves,
    /// The heading a storm lays trunks along, as og.DayNight.azimuth: about +Y from +Z towards +X; null: any way.
    #[og::unit(deg)]
    pub azimuth: Option<f32>,
}

/// A stand of plants over a rectangle of the world's sample lattice, as PlaceDesc's, from bare soil to `years` later.
#[og::desc]
pub struct SuccessionDesc {
    /// Metres between samples along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingX: f64,
    /// Metres between samples along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingZ: f64,
    /// The lattice column of the rectangle's first sample.
    pub startX: f64,
    /// The lattice row of the rectangle's first sample.
    pub startZ: f64,
    /// Samples along x, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub columns: u32,
    /// Samples along z, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub rows: u32,
    /// Samples beyond the rectangle on every side, which a neighbour owns.
    #[og::max(4096)]
    pub halo: u32,
    /// The ground's height at each sample, halo included, as PlaceDesc.heights. Empty: y = 0.
    pub heights: Float32Array,
    /// The fields habitats read, each as many samples as heights, one after another.
    pub fields: Float32Array,
    /// What grows here.
    pub species: List<SuccessionSpecies>,
    /// Fellings, storms and fires, in any order. A game's own: add one for what the player cut and the stand grows back from it, the same after a load.
    pub disturbances: List<SuccessionDisturbance>,
    /// The stand's own chance.
    pub seed: u32,
    /// How long it has grown since bare soil. The same desc at another year is the same stand, older or younger.
    #[og::default(60)]
    #[og::min(0)]
    #[og::max(2000)]
    pub years: f32,
    /// Years between two looks at who shades whom. Shorter follows short lives closer and takes longer. Keep it when only `years` changes, and `years` a multiple of it.
    #[og::default(2)]
    #[og::min(0.1)]
    #[og::max(50)]
    pub step: f32,
    /// Years a full-grown trunk takes to rot away; a thin one goes sooner.
    #[og::default(25)]
    #[og::min(0)]
    #[og::max(1000)]
    pub decay: f32,
}

/// What stands, lies and is left of a stand. Per plant, in the instances' order.
pub struct SuccessionResult {
    /// The plants the rectangle owns, as PlaceResult.instances: hand them to og.terrain.createInstances.
    pub instances: Uint8Array,
    /// How many.
    pub count: u32,
    /// How far a plant's fate can depend on others, in metres: a halo this wide is seamless. It grows with the years; most of it is settled within a few crowns.
    pub reach: f64,
    /// Its species.
    pub species: Uint32Array,
    /// Its age; a dead one's, when it died.
    pub ages: Float32Array,
    /// Its size as a share of its full one.
    pub sizes: Float32Array,
    /// The light that reaches it, 0 to 1.
    pub light: Float32Array,
    /// Years since it died; -1: it lives.
    pub dead: Float32Array,
}

/// Grow a wood, a meadow or an overgrown lot through the years instead of scattering it: seedlings come up where they can live, compete for light, are shaded out, age, fall and rot, and gaps fill again. The same stand can be asked for at any year, before and after a felling.
#[og::aliases(
    "forest simulation, ecological succession, forest growth, plant competition, regrowth, logging recovery, forest age, ecosystem, gap dynamics, deforestation"
)]
#[og::returns(
    "Refused for a field or height array of the wrong size, a band's field or a disturbance's species naming none, a species of no form or a kind past 65535, a value outside its range, more than 1000 steps, or a stand past a million plants."
)]
pub fn succession(
    /// The ground, the species and the years.
    desc: SuccessionDesc,
) -> Result<SuccessionResult> {
}

/// What a kind of plant drops, in og.procgen.litter.
#[og::desc]
pub struct LitterShed {
    /// The kind of the instances that drop it.
    #[og::max(65535)]
    pub kind: u32,
    /// Its crown's radius at scale 1; an instance's scale widens it.
    #[og::default(3)]
    #[og::min(0.01)]
    #[og::max(64)]
    #[og::unit(m)]
    pub radius: f32,
    /// How many deep its leaves lie under its middle: at 1 about two thirds of the ground is covered, at 3 nearly all. Needles, as leaves.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::max(16)]
    pub leaves: f32,
    /// The same of its twigs.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(16)]
    pub twigs: f32,
}

/// The plants of a stretch of ground and what each drops, over a rectangle of samples as PlaceDesc's.
#[og::desc]
pub struct LitterDesc {
    /// Metres between samples along x.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingX: f32,
    /// Metres between samples along z.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub spacingZ: f32,
    /// Samples along x, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub columns: u32,
    /// Samples along z, its halo not included.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(8193)]
    pub rows: u32,
    /// Samples beyond the rectangle on every side.
    #[og::max(4096)]
    pub halo: u32,
    /// The ground's height at each sample, halo included, as PlaceDesc.heights. Empty: level.
    pub heights: Float32Array,
    /// The plants, as og.procgen.place's or og.procgen.succession's instances over the same rectangle; with a halo, those that stand in it too.
    pub plants: Uint8Array,
    /// What each kind drops; kinds not named drop nothing.
    pub sheds: List<LitterShed>,
    /// How far the wind carries a falling leaf along x and z (a Vector2's y is z). Twigs fall straight.
    #[og::unit(m)]
    pub drift: Vector2,
    /// How readily it slides downhill: 0 it lies where it falls, 1 it leaves steep ground for the hollows and the feet of slopes. Twigs catch sooner.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub slide: f32,
    /// How far each sample is kept clear, 0 to 1: a stream, a path, a yard. Empty: nowhere.
    pub swept: Float32Array,
}

/// The share of the ground each covers, 0 to 1 at every sample, halo included: fields for og.procgen.place's bands, or a layer's weight in a control map.
pub struct LitterResult {
    /// Fallen leaves.
    pub leaves: Float32Array,
    /// Fallen twigs.
    pub twigs: Float32Array,
    /// How far what lies at a sample can have come, in metres: a halo this wide is seamless.
    pub reach: f64,
}

/// Where what plants shed comes to lie: under their crowns and downwind, off the steep and into the hollows, not in the water. Feed the fields to og.procgen.place and draw og.procgen.landscape's litter and twig prototypes there, or models. Stones under cliffs have a field already: og.procgen.basin's scree.
#[og::aliases(
    "leaf litter, fallen leaves, forest floor, ground debris, twigs, pine needles, detritus, undergrowth, ground clutter"
)]
#[og::returns(
    "Refused for a height or swept array of the wrong size, plants not of 32 bytes each, or a value outside its range."
)]
pub fn litter(
    /// The ground, its plants and what they drop.
    desc: LitterDesc,
) -> Result<LitterResult> {
}

/// What a DressLayer stands on.
pub enum DressOn {
    /// The mesh of `positions` and `indices`.
    mesh,
    /// The faces of `cliffs`.
    cliffs,
    /// The ground of `heights`.
    ground,
}

/// Loose pieces that lie about. Each keeps plants off as the box round it, unless it is under 0.1 m across: they come up between leaves, twigs and grit.
#[og::desc]
pub struct DressStrewn {
    /// As PlaceResult.instances.
    pub instances: Uint8Array,
    /// Their prototypes: LandscapeResult.cover, RiverbedResult.gravel.
    pub meshes: List<GroundMesh>,
    /// The kind each mesh is drawn for. Instances of any other kind are passed over. Empty: 0, 1, 2 and on.
    pub kinds: Uint32Array,
}

/// One thing to place.
#[og::desc]
pub struct DressLayer {
    /// What it stands on.
    pub on: DressOn,
    /// Its instances' kind, 0 to 65535.
    #[og::max(65535)]
    pub kind: u32,
    /// Bits every one of its instances carries.
    pub tags: u32,
    /// The stream's seed. Its places are its own: another layer's do not move them.
    pub seed: u32,
    /// How often it stands at each vertex of the mesh or sample of the ground, 0 to 1; not for the cliffs, which take damp. Empty: everywhere. og.procgen.weathering's moss, damp or runoff on the same mesh, or 1 less one of them.
    pub density: Float32Array,
    /// How far it keeps to where a cliff's weathering leaves it wet or overgrown: 0 it stands on any of its faces, 1 on those alone. For a layer on the cliffs.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub damp: f32,
    /// The least distance between two. Where the density falls they thin out and the rest keep their places.
    #[og::default(0.2)]
    #[og::min(0.001)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub radius: f32,
    /// The least steep face it stands on: 0 level ground, 90 a wall, 180 a ceiling.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub minSlope: f32,
    /// The steepest.
    #[og::default(180)]
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub maxSlope: f32,
    /// How far past either it thins out.
    #[og::min(0)]
    #[og::max(180)]
    #[og::unit(deg)]
    pub slopeFade: f32,
    /// The size of the patches clusterThreshold gathers instances into.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub clusterScale: f32,
    /// Gathers its instances into patches, as PlaceLayer.clusterThreshold: kept only where a smooth noise of clusterScale patches (0 to 1, about half of it past 0.5) rises past this, thinning over a band of 0.1 either side, where they also stand nearer minScale. Plants on a rock face come so, where one keeps the soil for the next. 0: everywhere.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub clusterThreshold: f32,
    /// The smallest instance's scale.
    #[og::default(1)]
    #[og::min(0)]
    pub minScale: f32,
    /// The largest's.
    #[og::default(1)]
    #[og::min(0)]
    pub maxScale: f32,
    /// 0: upright; 1: along the surface's way out, as moss on a wall.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub align: f32,
    /// The most it leans from there, at a random bearing.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub tilt: f32,
    /// How deep it is set into the surface, as a share of its scale.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sink: f32,
    /// The open height it needs straight above. It stands nowhere the mesh or anything else given hangs over it lower than this, nor on a face that lies inside another part of them, as where a cliff's blocks run into each other. 0: on the mesh alone anywhere; with cliffs, an outcrop or strewn pieces, anywhere outside them.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub headroom: f32,
}

/// What to place things over, what stands in their way and what to place.
#[og::desc]
pub struct DressDesc {
    /// A mesh of one's own, x y z per vertex. Empty: none.
    #[og::unit(m)]
    pub positions: Float32Array,
    /// Triangles, counter-clockwise seen from outside.
    pub indices: Uint32Array,
    /// The ground, in the same frame: heights in rows from its zero towards +x and +z, as basin, riverbed and landscape give them. Nothing stands on a face under it. Empty: none.
    pub heights: Float32Array,
    /// The ground's samples along x.
    pub columns: u32,
    /// Its sample spacing along x and z.
    #[og::default(1, 1)]
    #[og::unit(m)]
    pub spacing: Vector2,
    /// Rock faces: basin.cliffs, and riverbed's boulders after them. Layers on the cliffs stand on them; none stands inside one.
    pub cliffs: List<BasinCliff>,
    /// What og.procgen.outcrop laid: nothing stands inside its blocks or, short of its headroom, under them.
    pub outcrop: Option<OutcropBlocks>,
    /// Loose pieces to keep out of in the same way: slabs and stones.
    pub strewn: List<DressStrewn>,
    /// What to place, in order.
    pub layers: List<DressLayer>,
}

/// Instances over rock and ground that keep out of what lies there: grass and ferns on the ledges of a cliff and between the slabs under it, moss on a wall, rubble on a stair. For a valley hand it basin.cliffs, the outcrop and the strewn pieces as they came: `{cliffs: basin.cliffs, outcrop, strewn: [{instances: slabs.placement.instances, meshes: slabs.cover}], heights, columns, spacing, layers: [{on: 'cliffs', damp: 0.7, headroom: 0.4}, {on: 'ground', density, headroom: 0.4}]}`. They sit on the triangles themselves, in the frame of what was given; give the entity that draws them its transform. Hand the instances to og.terrain.createInstances.
#[og::aliases(
    "scatter on mesh, surface scatter, place on mesh, moss on walls, plants on ruins, grass on ledges, mesh instances, dressing"
)]
#[og::returns(
    "Refused with nothing to stand on, for a mesh that is empty or not finite, indices out of range, a density of another length or outside 0 to 1, a value outside its range, or a radius so small it draws more than four million places."
)]
pub fn dress(
    /// The mesh and its layers.
    desc: DressDesc,
) -> Result<PlaceResult> {
}
