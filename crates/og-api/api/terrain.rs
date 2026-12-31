//! Terrain: a height field over a rectangle, cooked by og cook from a TS file.terrain declaration (an image, noise or evaluated heightfield source, control maps, up to sixteen layered materials and a holes map) into tiles; drawn as a clipmap around the camera, collided with as a height field, baked into navmeshes.
//! Load it with og.terrain.load, then place it with an og.Terrain: it is drawn and solid. Edits are world state. Its tiles stream; no tick reads which are resident.
#![og::module(
    terrain,
    split(world3d),
    core(
        Terrain,
        load,
        sample,
        edit,
        TerrainInfo,
        TerrainSampleDesc,
        TerrainSample,
        TerrainBrush
    )
)]

/// A loaded terrain: its heights, control map and layers.
#[og::handle]
pub struct TerrainData;

/// A TerrainData handle field.
#[og::column(array = Uint32Array, stride = 2, value = TerrainData)]
pub struct TerrainData;

/// An instance set: placed copies of a few kinds, 32 bytes each (og.procgen.place's layout). A cooked one holds what a TS file.scatter places and loads with the scene that names it; og.terrain.createInstances makes one at run time. og.GroundCover draws its instances of one kind and og.Collider stands a shape at each.
#[og::handle]
pub struct InstanceSet;

/// An InstanceSet handle field.
#[og::column(array = Uint32Array, stride = 2, value = InstanceSet)]
pub struct InstanceSet;

/// What og.terrain.edit does under its brush.
pub enum TerrainBrushMode {
    /// Raise the heights by `strength` metres at the centre.
    raise,
    /// Lower them by `strength` metres at the centre.
    lower,
    /// Pull them towards the brush centre's y, by `strength` (0 to 1) at the centre.
    flatten,
    /// Pull each towards its neighbours' mean, by `strength` (0 to 1) at the centre.
    smooth,
    /// Paint `layer` into the control map, by `strength` (0 to 1) at the centre.
    paint,
    /// Cut holes: every cell whose centre the brush weighs at least half (its falloff times `strength`) is cut out of the surface, neither drawn nor collided with.
    hole,
    /// Fill holes in again where `hole` would cut them.
    fill,
}

/// What og.terrain.stamp does to the height field under a stamp's mesh.
pub enum TerrainStampMode {
    /// Lower the ground under the mesh to `depth` below its underside (the lowest of its triangles over each height sample), so the mesh is the surface there; on the edge of what it covers, to the underside itself. Ground already lower is left as it is.
    carve,
    /// Cut out every cell whose centre the mesh covers (seen from above), neither drawn nor collided with: the mesh stands in the ground's place (a cave mouth, a tunnel's portal).
    hole,
}

/// Draws a loaded terrain placed by the entity's world transform (centred on its position, turned and scaled with it), with its layers (as cooked, or as og.terrain.setLayer left them), casting shadows unless told not to.
/// It is solid: as it is added its entity gets an og.Collider of shape heightfield naming the terrain's TerrainInfo.geometry, cliffs and boulders included, unless the entity has an og.Collider or the terrain's `collision` is off. For another friction, layers or mask insert an og.Collider of your own there, before or after; to take the ground away, despawn the entity. None in a 2D project.
/// A terrain loaded from a runtime bundle is freed once that bundle is released (og.load.release) and its last og.Terrain has despawned (with every other record naming it); the boot bundle's terrains stay loaded.
#[og::component]
pub struct Terrain {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// Draw it; false keeps it only as the ground its og.GroundCover copies stand on (nothing else sees it).
    #[og::default(true)]
    pub visible: bool,
    /// Cast the directional and local lights' shadows (it always receives them).
    #[og::default(true)]
    pub castShadows: bool,
    /// Shade it by its horizon: past the sun's shadow cascades a valley behind a ridge falls into its shade (to the horizon), and everywhere the sky a valley's walls hide lights it less. The terrains og.terrain.create made shade each other too, those drawn with castShadows and the same turn and scale: the shade of one that is destroyed or hidden goes with it at once, so keep each loaded as far as its shade reaches past the ground still seen: its height above that ground over the tangent of the lowest sun (60 m under a sun 6° up: 570 m). A terrain the cook baked is shaded by its own ground alone.
    #[og::default(true)]
    pub horizonShadows: bool,
    /// Show the terrain material through gaps between resolved grass blades. The meadow tint takes over as the blades fade into the distant field.
    pub exposeSoil: bool,
    /// The finest clipmap level's spacing (0: the terrain file's, or the samples' spacing).
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub lodSpacing: f32,
    /// Quads per side of every clipmap level at least (0: the terrain file's, else 64, or 256 for a terrain whose layers displace it; 16 to 256, rounded to a multiple of 4). Levels grow to 128 quads where a coarser level's height error would show (`lodError`).
    #[og::min(0)]
    #[og::max(256)]
    pub lodRing: u32,
    /// Pixels of height error a coarser clipmap level may show before the finer one reaches further out (0: 1), as far as levels of 128 quads reach: past that the error may exceed it (a lodRing of 256 halves every level's spacing at a distance). Larger draws fewer vertices.
    #[og::min(0)]
    #[og::max(64)]
    #[og::tunable]
    pub lodError: f32,
    /// Metres from the camera within which layers with a `displacement` raise and lower the drawn ground, fading out over the last 40%. Near the camera the clipmap's levels then grow finer and denser to carry the relief (`lodSpacing` and `lodRing` above 0 decide instead). 0: no displacement, as always under og.MaterialStyle's `toon`, whose ground is painted flat.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub displacementDistance: f32,
    /// How damp its open, level ground is, 0 dry to 1 wet: the moisture every og.GroundCover over it grows by (moistureMin, moistureMax) and its far look dries by; below about 0.3 its earth no longer darkens at the foot of a wall (StandardMaterialDesc.seamWidth). The five fields after this one shape it from there; where og.Water stands over the ground it is 1 whatever they say. Default 0.62. 0.3: a dry steppe, where a cover with moistureMin 0.75 grows only by the water and under the trees.
    #[og::default(0.62)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moisture: f32,
    /// How much drier a slope is than level ground: this times one less the slope's cosine, so the default 0.55 takes 0.16 off at 45° and 0.55 off a wall. 0: slopes are as damp as the flat; 1: only hollows and flats stay damp.
    #[og::default(0.55)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moistureSlope: f32,
    /// How much damper the ground is under a closed canopy (the trees og.GroundCover.shadeMin describes), in proportion under a thinner one. Default 0.35: open ground at 0.62 reaches 0.97 under a closed wood. 0: trees do not change it.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moistureCanopy: f32,
    /// How far the ground's moisture wanders either way in smooth patches of moisturePatchSize, the same patches on every run. Default 0.15: open level ground lies between 0.47 and 0.77. 0: even everywhere; 0.4: damp hollows and dry rises a cover's moisture range plainly follows.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moisturePatches: f32,
    /// The size of the patches moisturePatches varies it in. Default 96. 20: a mosaic of damp and dry within one glade; 400: whole valleys damper than their neighbours.
    #[og::default(96)]
    #[og::min(1)]
    #[og::max(10000)]
    #[og::unit(m)]
    #[og::tunable]
    pub moisturePatchSize: f32,
    /// How high above an og.Water surface's resting level the ground is still wetted by it: 1 at the waterline, falling to the ground's own moisture at this height. Default 1. 0: only the ground under water is wet; 4: a broad marsh around a lake on gentle banks.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub moistureBank: f32,
}

/// Draws a mesh as part of a loaded terrain (a cliff, arch or overhang), placed by the entity's world transform. Within `blend` metres of the ground's surface it takes the ground's look and normal, so it meets it without a seam; past that its faces take the layers by their own slope and altitude rules (biplanar where steep), a layer without a slope rule only where the control map paints it, never a surfaceOnly layer under the ground, and they see only the sky the ground around them leaves (a cave is dark inside but by its openings). Drawn with the og.Terrain of the same data; carve the ground under it (og.terrain.stamp) and collide it with an og.Collider.
#[og::component]
pub struct TerrainStamp {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The mesh.
    pub geometry: Geometry,
    /// Metres from the ground's surface over which the mesh fades into the ground's look: wholly the ground within about a third of it, then fading to the mesh's own, the band's top wandering by a quarter either way along the foot (0: a hard edge). In the band the layers the ground's rules give are blended with those the mesh's own faces take, never the slopes between; a face lying along the ground takes its normal, a wall keeps its own.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub blend: f32,
    /// Draw it.
    #[og::default(true)]
    pub visible: bool,
    /// Cast shadows (with its terrain's own castShadows).
    #[og::default(true)]
    pub castShadows: bool,
}

/// A loaded terrain.
pub struct TerrainInfo {
    /// Its handle, for og.Terrain.data and this module's functions.
    pub data: TerrainData,
    /// The height field physics has under this handle: the mesh of the og.Collider of shape heightfield that comes with its og.Terrain, or of one of your own.
    pub geometry: Geometry,
    /// Its extent along x and z, centred on its entity.
    #[og::unit(m)]
    pub size: Vector2,
    /// Height samples along x.
    pub columns: u32,
    /// Height samples along z.
    pub rows: u32,
    /// The lowest point above its entity.
    #[og::unit(m)]
    pub minHeight: f32,
    /// The highest.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// Its material layers (up to 16).
    pub layers: u32,
    /// Whether it is solid where an og.Terrain places it (its terrain file's `collision`, default true). false: `geometry` names nothing and what stands on it falls through.
    pub collision: bool,
    /// Its terrain file's `castShadows`.
    pub castShadows: bool,
    /// Whether it has holes (its terrain file's `holes` map, or og.terrain.edit's `hole` brush): cells cut out of the surface, neither drawn nor collided with.
    pub holes: bool,
    /// A generated terrain's sea level (`generate.sea`) above its entity, which an og.TerrainWater naming the og.Terrain draws as an og.Sea; null without a sea.
    #[og::unit(m)]
    pub seaLevel: Option<f32>,
    /// The rivers its water stage made: an og.TerrainWater whose `terrain` is the og.Terrain's entity draws them.
    pub rivers: u32,
    /// The lakes its water stage made, drawn by the same og.TerrainWater.
    pub lakes: u32,
}

/// Where og.terrain.sample looks.
#[og::desc]
pub struct TerrainSampleDesc {
    /// The terrain.
    pub data: TerrainData,
    /// Where it stands: its og.Terrain entity's world position.
    #[og::unit(m)]
    pub origin: Vector3,
    /// How it is turned: its og.Terrain entity's world rotation (the zero value: along world x and z).
    pub quaternion: Quaternion,
    /// How it is scaled: its og.Terrain entity's world scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// The world x.
    #[og::unit(m)]
    pub x: f32,
    /// The world z.
    #[og::unit(m)]
    pub z: f32,
}

/// The terrain under a point.
pub struct TerrainSample {
    /// The world y of the surface (the triangles drawn at the finest level and collided with) on the terrain's up axis through (x, z): straight down for a terrain turned only about y.
    #[og::unit(m)]
    pub height: f32,
    /// The surface normal, smoothed between samples as the renderer shades it.
    pub normal: Vector3,
    /// The normal's angle from straight up.
    #[og::unit(deg)]
    pub slope: f32,
    /// Whether the point is over the terrain (outside, the nearest edge answers).
    pub inside: bool,
    /// Whether the point is over one of its holes: nothing collides there, and `height` is the surface the hole was cut from.
    pub hole: bool,
    /// The dominant material layer index at this point: the control map's heaviest channel as the terrain's paint stands now (cooked, edited or restored), whether or not anything has decoded its field yet. With a control map the layers' slope and altitude bands do not count here, though they do where the layers are drawn: a layer painted here but faded out by its bands is still the answer. Without one, the layer whose bands weigh most.
    pub layer: u32,
}

/// A regular grid of world points starting at `first`, advancing along x then z.
#[og::desc]
pub struct TerrainGridDesc {
    /// The terrain, its placement and the first world point.
    pub first: TerrainSampleDesc,
    /// Samples along x.
    pub columns: u32,
    /// Samples along z.
    pub rows: u32,
    /// Positive world spacing in metres along x and z respectively.
    pub spacing: Vector2,
}

/// Arbitrary world points on a single placed terrain.
#[og::desc]
pub struct TerrainPointsDesc {
    /// The terrain.
    pub data: TerrainData,
    /// World position of the terrain entity.
    pub origin: Vector3,
    /// World rotation of the terrain entity.
    pub quaternion: Quaternion,
    /// World scale of the terrain entity.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// Interleaved world x, z pairs in metres.
    pub xz: Float32Array,
}

/// Parallel arrays in input order (row-major for sampleGrid); each index corresponds to one og.terrain.sample.
pub struct TerrainGrid {
    /// Surface heights in metres, including the underlying surface at holes.
    pub heights: Float32Array,
    /// Slopes in degrees.
    #[og::unit(deg)]
    pub slopes: Float32Array,
    /// Dominant layer indices.
    pub layers: Uint8Array,
    /// 1 on solid ground, 0 outside the terrain or over a hole.
    pub solid: Uint8Array,
}

/// A terrain's box in world space.
pub struct TerrainBounds {
    /// The lowest corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// The highest corner.
    #[og::unit(m)]
    pub max: Vector3,
}

/// One runtime edit of a terrain (og.terrain.edit).
#[og::desc]
pub struct TerrainBrush {
    /// What it does.
    pub mode: TerrainBrushMode,
    /// Where the terrain stands: its og.Terrain entity's world position.
    #[og::unit(m)]
    pub origin: Vector3,
    /// How it is turned: its og.Terrain entity's world rotation.
    pub quaternion: Quaternion,
    /// How it is scaled: its og.Terrain entity's world scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// The brush's centre in world space; its y is flatten's target height.
    #[og::unit(m)]
    pub center: Vector3,
    /// The brush's radius in world metres (across the terrain's surface).
    #[og::default(8)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub radius: f32,
    /// World metres at the centre (raise, lower), or how far to go, 0 to 1 (flatten, smooth, paint; hole and fill cut where it times the falloff is at least half).
    #[og::default(1)]
    #[og::min(0)]
    pub strength: f32,
    /// The outer part of the radius over which it fades to nothing (0: a hard edge, 1: fading from the centre).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub falloff: f32,
    /// paint: the layer painted, 0 to 15.
    #[og::max(15)]
    pub layer: u32,
}

/// What an edit changed.
pub struct TerrainEdit {
    /// Height or control-map samples it touched.
    pub samples: u32,
    /// The terrain's lowest point now.
    #[og::unit(m)]
    pub minHeight: f32,
    /// Its highest now.
    #[og::unit(m)]
    pub maxHeight: f32,
    /// og.terrain.stamp: the stamp's id, for og.terrain.unstamp (from 1). 0 for every other edit.
    pub stamp: u32,
}

/// One stamp of a mesh into a terrain (og.terrain.stamp).
#[og::desc]
pub struct TerrainStampDesc {
    /// The terrain.
    pub data: TerrainData,
    /// Where the terrain stands: its og.Terrain entity's world position.
    #[og::unit(m)]
    pub origin: Vector3,
    /// How it is turned: its og.Terrain entity's world rotation.
    pub quaternion: Quaternion,
    /// How it is scaled: its og.Terrain entity's world scale.
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// The mesh (its og.TerrainStamp's geometry).
    pub geometry: Geometry,
    /// Where the mesh stands: its og.TerrainStamp entity's world position.
    #[og::unit(m)]
    pub meshPosition: Vector3,
    /// How the mesh is turned: its entity's world rotation.
    pub meshQuaternion: Quaternion,
    /// How the mesh is scaled: its entity's world scale.
    #[og::default(1, 1, 1)]
    pub meshScale: Vector3,
    /// What it does to the ground.
    pub mode: TerrainStampMode,
    /// carve: how far below the mesh's underside the ground goes, so it stays hidden under the mesh.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f32,
}

/// What gives under what bears on it, for a terrain layer's `ground`: wheels, feet and bodies sink into it and leave their marks, and an og.Vehicle's wheels raise its dust or its powder behind them. Each has the depth, pressure, rim and look of its kind; the layer's `soft` (TerrainSoftDesc) changes them one by one.
pub enum TerrainGround {
    /// Settled snow, 0.24 m of it: a car's tyre sinks nearly through, a boot leaves a clear print, and what falls fills the marks.
    snow,
    /// Wet mud, 0.18 m: glossy, dark ruts with a high rim of lumps, their print blurred.
    mud,
    /// Loose dry sand, 0.1 m: shallow, rounded ruts whose sides have run in, low banks, and no more than a trace of a print.
    sand,
    /// Loose dirt over a packed bed, 0.08 m: two plain grooves, the stones shoved to their sides.
    dirt,
}

/// How ground gives, in place of what its layer's `ground` (TerrainGround) says: name the ground there first, and write here only what this place has otherwise. A field left out takes the ground's own, or without a `ground` the value it names. Wheels, feet and bodies press it down by their weight over what they bear with, push a rim up beside them and leave a track that stays. An og.Vehicle's wheels stand in it as deep as they press, og.physics.sunk tells how deep a thing stands, og.physics.pressed how deep a point is; grip and drag are the game's. The marks are part of the world, saved and rolled back with it. The ground's collision surface stays where it is; the marks are drawn within og.Terrain's `displacementDistance` as ground really pressed down, and shaded beyond.
#[og::desc]
pub struct TerrainSoftDesc {
    /// How thick the soft ground lies on hard ground: the deepest it is pressed. 0: it does not give, whatever its ground. Without a `ground`: 0.
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(m)]
    pub depth: Option<f32>,
    /// The pressure that presses it all the way down, in kPa: fresh snow 20 to 60, mud 60 to 200, loose dirt 200 to 600. A boot bears with about 30 (standing on it whole), a car's tyre with 150 to 250. Less presses it by its share, sliding presses it up to twice as hard and digs on where it spins on the spot, and each further pass a little more. Without a `ground`: 150.
    #[og::min(0.1)]
    pub firmness: Option<f32>,
    /// How high the rim beside a mark stands, as a share of its depth. It stands unevenly, broken in places, and higher on the side a tread slides to. Without a `ground`: 0.3.
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(ratio)]
    pub rim: Option<f32>,
    /// How long a mark takes to close again; 0: it stays. A world keeps 16384 marks (a wheel makes one about every 4 m), and the oldest fade as new ones need their room. Without a `ground`: 0.
    #[og::min(0)]
    #[og::unit(s)]
    pub recovery: Option<f32>,
    /// How clearly it takes a tread's print: packed snow and damp silt 1, wet mud about 0.4 (blurred), loose dirt and gravel near 0 (two plain packed grooves, the stones shoved aside). A tread that slides smears its print whatever this is. Without a `ground`: 1.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub print: Option<f32>,
    /// How large the lumps are that it breaks into, which make the rim: powder 0.02, gravel 0.05, wet mud 0.12. Without a `ground`: 0.04.
    #[og::min(0)]
    #[og::max(0.25)]
    #[og::unit(m)]
    pub clods: Option<f32>,
    /// How steeply a mark's walls stand in it at their steepest: snow, mud and damp earth hold about 65, dry sand and grain run out to 34. A track shallow for its width is rounder than that, as a tyre's shoulders press it. Without a `ground`: 65.
    #[og::min(15)]
    #[og::max(80)]
    #[og::unit(deg)]
    pub slope: Option<f32>,
    /// How much darker pressed ground is than the ground beside it, as a share; below 0 brighter. Without a `ground`: 0.25.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub dark: Option<f32>,
    /// How slick pressed ground is, most where it is pressed deep: 0 as the layer, 1 wet. Without a `ground`: 0.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub gloss: Option<f32>,
    /// How much of it an og.Vehicle's wheels raise, the more the faster they roll and slide: a long low trail of dust that the car's air rolls along and the wind takes, of og.WeatherState.dustColor, or of snow where the `ground` is snow. It takes no `depth`: hard ground under loose grit, such as a graded gravel road, is `{ ground: "dirt", soft: { depth: 0 } }`. Rain (og.WeatherState.wetness), a shore and tyres still wet from a ford lay the dust, not the snow. 0: none, for a game that throws its own. Without a `ground`: 0; snow and dirt 1, sand 0.7, mud 0.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub dust: Option<f32>,
}

/// One material layer of a terrain: its look and the rules that place it. A layer shows where its control-map channel (1 without a map) times its slope band times its altitude band is high; the layers' weights are normalised.
#[og::desc]
pub struct TerrainLayerDesc {
    /// Its colour texture (og.load.texture's; sRGB, its alpha the layer's height for heightBlend), repeated every `tile` metres. 0: none, `color` under the procedural grain.
    pub albedo: Texture,
    /// Its tangent-space normal map (og.load.texture's, cooked with `texture { kind normal }`; linear), red to the right and green up the image as in glTF and og.StandardMaterial. 0: none.
    pub normal: Texture,
    /// Multiplies the layer's texture (linear). A layer without textures is this colour under a procedural grain, patches of two `tile`s down to clods a twentieth of one, with loose grey stones on it, 7 cm down to 8 mm at the default `tile`, so it never reads as flat paint; on a face steeper than about 43° it is bare weathered rock of this colour, laid in beds (`bedding`) and streaked by water. A cliff's, a cave's or an og.TerrainStamp's own faces are that rock whichever way they turn, with no stones on their ledges: strew those as og.CoverMesh copies of an og.render.rockGeometry (og.GroundCover.instances puts them where you say).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Its roughness.
    #[og::default(0.9)]
    #[og::min(0.04)]
    #[og::max(1)]
    pub roughness: f32,
    /// Metres across one repeat of its textures, their width on the ground. An image that is not square keeps its shape: one of 2048 by 1024 texels is half as long as it is wide.
    #[og::default(4)]
    #[og::min(0.01)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub tile: f32,
    /// Sample by three projections blended by the normal. Otherwise the layer takes the two projections facing the surface most (biplanar): from above alone up to about 35°, the side one fading in on steeper ground, so a steep face never streaks.
    pub triplanar: bool,
    /// How far the texture's repeat is broken: each point blends three hexagonal tiles of it, each turned (by up to half a turn at 1) and moved by its own hash, so no period shows across a field. 0: the plain repeat (one read, not three). On by default: a repeat shows on any ground across a slope.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub antiTiling: f32,
    /// Whether the texture lies one way: wind ripples, furrows. `antiTiling` then turns its tiles by 5 degrees at most, so the lines run on over the ground instead of breaking into patches that point everywhere.
    pub directed: bool,
    /// How sharp the height blend (the terrain file's `heightBlend`) is at this layer's edges: 0 the default window, 1 ten times narrower (a crisp rim).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub heightContrast: f32,
    /// How far the layer (snow, sand, silt, water) settles into the hollows of the layers it blends with: in the height blend its height becomes theirs inverted, so partial cover fills their low points first and its edge thins out. 0: its own height map; 1: theirs inverted.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cover: f32,
    /// A slow drift of tone over the ground, so a field of one layer does not read as one tint: its brightness moves by up to 30 % either way over 5 to 16 of its repeats, and patches over 40 of them lean towards `macroColor` by as much. Read across a steep face along the face, not stretched down it. 0: none. On by default, for the same reason as antiTiling.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub macroTint: f32,
    /// What the macro tint's patches multiply the layer's colour by (linear), at full tint: such as a drier, yellower grass among green. White: brightness alone.
    #[og::default(1, 1, 1)]
    pub macroColor: Color,
    /// Gullies and spurs of 3 to 96 m laid over the layer where it lies on a slope (its normal bent and its shade lighter on the spurs, darker in the gullies, by this share), each size coming in as it spans a few pixels, so a mountain far off keeps its relief where the layer's own maps have filtered down to their mean. None on level ground. RenderSettings.terrainQuality sets how many sizes are drawn. 0: none.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub macroRelief: f32,
    /// Metres the drawn ground moves along its normal by the layer's height map (its albedo's alpha, about its middle) within og.Terrain's `displacementDistance`, where the layer shows, cliffs included. Only drawn: collision, og.terrain.sample and picking keep the height field. 0: flat.
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    pub displacement: f32,
    /// How much each cell of the layer's pattern takes its own tone: its normal map's alpha names the cell (0 to 1; opaque for none), and at 1 each cell's brightness and warmth move by up to 25 % and 20 %. 0: none, every cell the same.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cellVariation: f32,
    /// Metres from one bed of the layer's rock to the next, drawn where it lies on a slope: level beds, each its own tone, lit on top and in shade where it is worn back under the next, parted by joints, so rock still reads as rock where its maps have filtered down to their mean. Four together show from farther off, and none show so near that one would span some 110 pixels: the maps alone are the rock there. Shading alone: the ground keeps its shape, and cliffs have beds of their own. A layer without textures has them where it is rock, on faces steeper than about 43°, at every distance, and near the eye in depth: its blocks stand out by up to some 40 cm, hide what lies behind them and shift against it as the camera moves, inside the ground's own outline. 0: none, so a layer without textures has smooth weathered walls. Left out: 0.3 of its `tile` without textures, none with them, and none under a stylised look (og.Stylise, og.MaterialStyle), as long as it is on.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    pub bedding: Option<f32>,
    /// How strongly its normal map bends the surface.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub normalStrength: f32,
    /// Close to the camera its normal map is read again this many times finer and the two reads' slopes added, so the ground keeps grain where one repeat spans metres (a detail normal; its mips flatten it with distance, it is not read past 64 of its repeats, nor below high terrainQuality). A layer without textures takes the engine's own grain and pits of rock on its steep faces, repeated this many times in one `tile`, so the finest are some 3 mm at the default `tile`; a layer with an albedo alone has none. 0 or 1: none.
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(64)]
    pub detail: f32,
    /// How strongly the detail read bends the surface, and, on a layer without textures, darkens and lightens it. 0: not read.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(4)]
    pub detailStrength: f32,
    /// Shown only on the ground and what stands above it: never on an og.TerrainStamp's faces under the ground's surface (a cave's floor and walls take the other layers by their own rules).
    pub surfaceOnly: bool,
    /// The flattest slope it shows on.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMin: f32,
    /// The steepest.
    #[og::default(90)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeMax: f32,
    /// How far past its slopes it fades out.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    pub slopeFade: f32,
    /// The lowest height above the terrain's origin it shows at.
    #[og::default(-1000000)]
    #[og::unit(m)]
    pub altitudeMin: f32,
    /// The highest.
    #[og::default(1000000)]
    #[og::unit(m)]
    pub altitudeMax: f32,
    /// How far past its heights it fades out.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub altitudeFade: f32,
    /// What the ground is made of where this layer weighs most: a contact, ray or shape cast that touches the terrain there answers this `surfaceTag` instead of the og.Collider's own. Where layers blend, the one og.terrain.sample's `layer` names, never a mix; a cliff drawn with a layer of its own answers that layer's. Paint, stamps and setLayer change it from the next tick. 0: the og.Collider's surfaceTag.
    pub surfaceTag: u32,
    /// Which ground that gives it is, if any: write it for every layer of snow, mud, sand or loose dirt, so that wheels, feet and bodies leave marks where it weighs most. Left out, it is hard ground (rock, turf, gravel, a road's deck) unless `soft` gives it a depth. og.terrain.layer answers what it came to in `soft`, and here only `snow`, for a layer whose `dust` is snow.
    pub ground: Option<TerrainGround>,
    /// What of its `ground` is otherwise here, one by one; `soft: { depth: 0 }` keeps it hard.
    pub soft: TerrainSoftDesc,
}

/// How a terrain draws the wheel ruts of its roads: each pixel by where across the road it lies, so a rut narrower than the distance between two samples keeps its edges. Its roads' `section` and `vary` say where the ruts lie and how deep they are worn; this, how they look. Shading alone: heights, collision and driving keep the ground as it is graded.
#[og::desc]
pub struct TerrainTrackLook {
    /// How much brighter the packed ground of a dry rut is, as a share; below 0 darker.
    #[og::default(0.25)]
    #[og::min(-1)]
    #[og::max(4)]
    #[og::unit(ratio)]
    pub bright: f32,
    /// How far the wheels press the stones in and flatten the ground, 0 (the layer as it is) to 1.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub smooth: f32,
    /// How deep a rut is shaded.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(m)]
    pub depth: f32,
    /// How much darker the loose ground between and beside the ruts is, as a share; below 0 brighter.
    #[og::default(0.25)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub loose: f32,
    /// How far a rut's edges stray, as a share of its half width.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ragged: f32,
    /// How dark and slick a rut is on soft low ground (where `vary.mud` softens the road), 0 to 1.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub wet: f32,
}

/// Create a terrain directly at run time from a heightmap Float32Array (for example from og.procgen.heightmap or og.procgen.noiseGrid), with optional biome control map, holes, material layers (with their textures) and height-field collision. Drawn, sampled, edited, stamped and collided with exactly like a cooked terrain; freed with og.terrain.destroy.
#[og::desc]
pub struct TerrainCreateDesc {
    /// Corner-relative rock faces and river ledges from procgen.basin, drawn with the terrain and included in its collider.
    pub cliffs: List<BasinCliff>,
    /// Rivers and lakes from procgen.basin at this size. Place og.TerrainWater on an og.Water and name this terrain's entity.
    pub water: Option<BasinWater>,
    /// World extent along x and z.
    #[og::default(64, 64)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Height samples along x (at least 2), its halo not included.
    #[og::default(65)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Height samples along z (at least 2), its halo not included.
    #[og::default(65)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// Samples beyond the terrain on every side, a neighbour's own (og.procgen.terrainTile's halo): read for the normals along its edges and for its coarser levels there, so two terrains sharing an edge shade it alike; the control map's texels there blend the layers across it. og.GroundCover near an edge decides by them where it grows, so plants keep their spacing across it: that takes about four times a cover's spacing and footprint, added over the covers placed before it, and a warning names the halo wanted when this one is short. Neither drawn nor collided with. Edits move it too: terrains of one `ground` take each other's by themselves; between terrains without one, give each brush to every terrain whose edge lies within its radius and the halo (a stamp does not reach it there). 0: the ground ends at the edge.
    #[og::max(4096)]
    pub halo: u32,
    /// The world's column of the first sample, for a terrain that is one tile of a larger ground: its og.GroundCover counts from the world's sample 0, so tiles grow what one terrain over them all would. Give tile x of og.procgen.terrainTile `x * (columns - 1)`; it may be negative. It follows the data, not the entity: og.WorldOrigin moves neither. Whole, at most 4,000,000 samples and metres from 0.
    pub startX: f64,
    /// The world's row of the first sample, as startX.
    pub startZ: f64,
    /// The larger ground this terrain is a tile of, by a name of the game's (each streamed world its own): its tiles share their edits. An edit, stamp or hole map given to one of them is made on every tile it touches, once: do not repeat it for the neighbours. It is kept by startX and startZ on the ground's grid of samples, so a tile created later, or destroyed and created again, takes the edits it touches in the order they were made, in whatever order the tiles come, and a save restores them whichever are loaded. They stay until og.terrain.clearEdits. Its tiles have the same distance between samples and the same layers. With a halo as wide as the smooth brushes laid over one another there, tiles stay alike along their edges. Empty: the terrain is its whole ground, and its edits go with it (og.terrain.destroy).
    pub ground: String,
    /// Row-major heights in metres (`(columns + 2 * halo) * (rows + 2 * halo)` values, -z to +z, -x to +x).
    pub heights: Float32Array,
    /// Optional RGBA8 control map pages (`controlWidth * controlHeight * 4 * pages` bytes, 4 layers per page). With a texel per sample, each lies on its sample; any other size is stretched over the terrain.
    pub control: Option<Uint8Array>,
    /// Control map width in texels (0 defaults to `columns`; with both 0 the map holds the halo's texels too, as og.procgen.terrainTile answers it).
    #[og::max(4096)]
    pub controlWidth: u32,
    /// Control map height in texels (0 defaults to `rows`, as controlWidth).
    #[og::max(4096)]
    pub controlHeight: u32,
    /// Where wheels run on its roads, as og.procgen.heightmap and og.procgen.terrainTile answer it: RGBA8 a sample, the halo's too. Needs a control map with a texel per sample.
    pub tracks: Option<Uint8Array>,
    /// How its tracks are drawn.
    pub trackLook: Option<TerrainTrackLook>,
    /// Optional per-cell hole mask (`(columns - 1 + 2 * halo) * (rows - 1 + 2 * halo)` bytes, the halo's cells too; non-zero cuts a hole).
    pub holes: Option<Uint8Array>,
    /// Material layers (up to 16; empty draws the engine's default ground: turf on gentle slopes, bare earth from about 25°, rock from about 40°).
    pub layers: List<TerrainLayerDesc>,
    /// Height-blend transition window between layers (0: linear weights).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    pub heightBlend: f32,
    /// Reference sea level height reported in TerrainInfo.seaLevel. With water, the basin's optional sea takes precedence.
    #[og::unit(m)]
    pub seaLevel: f32,
    /// Solid where an og.Terrain places it. false: only drawn, for ground no one reaches (far mountains); it then has no height field with physics.
    #[og::default(true)]
    pub collision: bool,
    /// Whether the terrain casts shadows by default.
    #[og::default(true)]
    pub castShadows: bool,
}

/// A tile's address: its place, counted in tiles from the world's zero (TerrainDetailDesc.firstX), negative on the -x and -z sides.
pub struct TileAddress {
    /// Column.
    pub x: i32,
    /// Row.
    pub z: i32,
}

/// One tile ready to mount.
pub struct ResidentTile {
    /// Tile column.
    pub x: i32,
    /// Tile row.
    pub z: i32,
    /// Output of og.procgen.terrainTile at this address.
    pub data: HeightmapResult,
}

/// Changes to the resident set og.terrain.streamTiles was given. Only the world owns residency.
pub struct TerrainChanges {
    /// Tiles ready to mount, nearest first.
    pub loaded: List<ResidentTile>,
    /// Tiles to unmount and free.
    pub released: List<TileAddress>,
    /// Tiles missing in the squares that are not in `loaded`: still being made, or over the budget.
    pub pending: u32,
}

/// A tiled world's tiles, made beside the game as og.terrain.streamTiles asks for them.
#[og::handle]
pub struct TerrainStream;

/// A TerrainStream handle field (0 is none): a stream og.terrain.stream answered.
#[og::column(array = Uint32Array, stride = 2, value = TerrainStream)]
pub struct TerrainStream;

/// A tiled world to stream.
#[og::desc]
pub struct TerrainStreamDesc {
    /// The world's recipe, with `detail`.
    pub terrain: TerrainDesc,
    /// The macro source when terrain.noise is absent, as terrainTile's.
    pub heights: Option<Float32Array>,
    /// The preserve stage's weights, as terrainTile's.
    pub preserve: Option<Float32Array>,
    /// Every tile's halo, as terrainTile's.
    #[og::max(4096)]
    pub halo: u32,
    /// How far tiles are kept about each centre, in tiles, with any prefetch margin. A hill's far shade goes with its tile: og.Terrain.horizonShadows says how far to keep one.
    #[og::default(1)]
    #[og::max(63)]
    pub radius: u32,
    /// Ticks from the first streamTiles that misses a tile to the tick it is ready, whether it is made or read from the disk: give it the time a tile usually takes, and a radius that asks for tiles that long ahead. A scripted run (og test, og render) and an og.net session wait for a tile that takes longer; on the display it is ready when it is made, at a tick og.load.completions records. What the world's first tick asks for is answered in that tick.
    #[og::default(30)]
    #[og::max(36000)]
    #[og::unit(ticks)]
    pub delayTicks: u32,
    /// Bytes of tiles kept in memory once they are mounted or left behind: their heights, control, holes, settlement and roads. 0 keeps none.
    #[og::unit(bytes)]
    pub cacheBytes: u32,
}

/// Stream a tiled world: og.terrain.streamTiles then answers the tiles to mount about each player. Tiles are made on threads of their own and kept on the disk (natively, up to 1 GiB in the user's cache directory, by the recipe and the engine's build; OG_TERRAIN_CACHE names another directory, `off` keeps none), so a tile made once is read back in milliseconds; the cache holds no edit, and deleting it only costs the time to make its tiles again. On the web each tile is made as a tick starts. The same desc answers the same stream: its players share one og.terrain.streamTiles call.
#[og::aliases("terrain streaming, open world, load terrain chunks, background terrain generation")]
#[og::returns("Refused for anything og.procgen.terrainTile refuses.")]
pub fn stream(
    /// The world the tiles are for.
    world: World,
    /// The recipe, how far and how long ahead.
    desc: TerrainStreamDesc,
) -> Result<TerrainStream> {
}

/// The tiles to mount and unmount about `centres`. Asks once for every missing tile in the squares about them and answers those that are ready; call it again each tick with the tiles then mounted until `pending` is 0 (og.loading.idle is false while a tile asked for is not ready). In the world's first tick (and in GameDesc.start) it waits and answers every missing tile at once, whatever the budget, so the opening scene stands on its ground: give it the opening's centres then, since the tiles of a centre given later come in play. A tile outside every square given is no longer asked for, so give all the centres in one call: a call for each player would drop the others' tiles. What was asked for is world state: decide `centres` from the simulation (a player's Transform), never from the camera or the frame time.
#[og::returns(
    "Refused for a tile outside the world, one listed twice, a budget of 0, or a tile that could not be made (its reason)."
)]
pub fn streamTiles(
    /// The stream's world.
    world: World,
    /// The stream.
    stream: TerrainStream,
    /// The tiles mounted now, from the world (a restored save's too).
    resident: List<TileAddress>,
    /// The tiles to keep ground about, one for each player or other place the game needs it; the same tile may repeat, and none releases everything.
    centres: List<TileAddress>,
    /// The most tiles to answer, at least one, those nearest a centre first; the first tick answers them all.
    budget: u32,
) -> Result<TerrainChanges> {
}

/// Load a cooked TS file.terrain output by canonical module/content ID and its layers' textures (kept resident while it is loaded), ready to be placed, drawn and solid, by an og.Terrain. Loading the same ID again answers the same terrain. A runtime bundle's terrain is freed with the bundle (og.load.release). A terrain in a streaming group (a scene's `streams`) loads once the group is resident and stays loaded after it unloads.
#[og::returns(
    "Refused for a path that is not a cooked terrain, one whose streaming group is not resident yet, or a layer texture that does not load."
)]
pub fn load(
    /// The world.
    world: World,
    /// The canonical terrain output ID, such as base/terrain/island.
    path: String,
) -> Result<TerrainInfo> {
}

/// Create a procedural terrain at run time from height, control and hole TypedArrays, ready for og.Terrain (which draws it and makes it solid), og.GroundCover, og.terrain.sample, edit and stamp. Free it with og.terrain.destroy.
#[og::aliases("runtime terrain, terrain at run time, heightfield from arrays, create heightfield")]
#[og::returns(
    "Refused for invalid dimensions, mismatched array lengths, non-finite heights, more than 16 layers, a startX or startZ that is not whole, or samples spaced or layers counted unlike those of its `ground`."
)]
pub fn create(
    /// The world.
    world: World,
    /// Dimensions, heights, optional control/holes and layers.
    desc: TerrainCreateDesc,
) -> Result<TerrainInfo> {
}

/// The surface under a world point: its height, normal and slope. Each height-field cell splits along the diagonal whose corner heights differ less; ties keep the (-x, -z) to (+x, +z) diagonal. Sampling, rendering at the finest level and the native height-field collider use this same rule. Callable inside systems (it reads the terrain, not the world).
#[og::returns("Refused for an unknown terrain.")]
pub fn sample(
    /// The world.
    world: World,
    /// The terrain, where it stands and the point.
    desc: TerrainSampleDesc,
) -> Result<TerrainSample> {
}

/// Sample a grid for placement or navigation in one call, including edits and restores. Pass its heights to og.procgen.place.
#[og::returns(
    "Refused for an unknown terrain, invalid spacing or a grid outside 1 to 1048576 points."
)]
pub fn sampleGrid(
    /// The world.
    world: World,
    /// Where to sample.
    desc: TerrainGridDesc,
) -> Result<TerrainGrid> {
}

/// Sample arbitrary points in one call, for example along a road. Reads the same edits and restores as og.terrain.sampleGrid.
#[og::returns("Refused for an unknown terrain or unless given 1 to 1048576 finite x, z pairs.")]
pub fn samplePoints(
    /// The world.
    world: World,
    /// The placed terrain and world points.
    desc: TerrainPointsDesc,
) -> Result<TerrainGrid> {
}

/// A terrain's box in world space when it stands at `origin`, turned by `quaternion` and scaled by `scale` (its entity's world transform): the box around its turned corners.
#[og::returns("Refused for an unknown terrain.")]
pub fn bounds(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Where it stands.
    #[og::optional]
    origin: Vector3,
    /// How it is turned.
    #[og::optional]
    quaternion: Quaternion,
    /// How it is scaled.
    #[og::optional]
    scale: Vector3,
) -> Result<TerrainBounds> {
}

/// Change a terrain under a round brush: raise, lower, flatten or smooth its heights (the renderer, physics and og.terrain.sample see the change from the next frame and tick), or paint a layer into its control map (making one when it has none). Every tile of the terrain's `ground` (TerrainCreateDesc) that it touches changes, loaded or not.
#[og::aliases("deform terrain, sculpt, dig, crater, heightmap edit, Unity TerrainData.SetHeights")]
#[og::returns(
    "Refused for an unknown terrain, a layer beyond its layers, or a brush that misses it."
)]
pub fn edit(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// What to do and where.
    brush: TerrainBrush,
) -> Result<TerrainEdit> {
}

/// Carve a terrain under a mesh (its og.TerrainStamp's), or cut holes under it: the triangles are rasterised from above over the height samples, deterministically, and what changed is world state like og.terrain.edit's (a snapshot keeps it, the world hash covers it, a restore replays it, and the replay needs only the log, not the mesh). The renderer, physics and og.terrain.sample see the change from the next frame and tick. Answers the stamp's id in TerrainEdit.stamp.
#[og::returns(
    "Refused for an unknown terrain, a geometry that is not loaded, or a mesh that covers none of the terrain."
)]
pub fn stamp(
    /// The world.
    world: World,
    /// The terrain, the mesh, where both stand, and what to do.
    desc: TerrainStampDesc,
) -> Result<TerrainEdit> {
}

/// Take a stamp back: the terrain is rebuilt from its initial heights with every other edit and stamp replayed in order, as if it had never been made.
#[og::returns("Refused for an unknown terrain or a stamp it does not hold.")]
pub fn unstamp(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The id og.terrain.stamp answered.
    stamp: u32,
) -> Result<TerrainEdit> {
}

/// A terrain's layer as it is now, its textures' handles included (for a tuning tool: read it, change it, setLayer it).
#[og::returns("Refused for an unknown terrain or layer.")]
pub fn layer(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The layer, from 0.
    index: u32,
) -> Result<TerrainLayerDesc> {
}

/// Replace a terrain's layer: its textures, look and rules. The layer takes the desc's `albedo` and `normal` as they are (0 takes the texture away), so start from og.terrain.layer's answer to keep them. Drawn from the next frame.
#[og::returns(
    "Refused for an unknown terrain or layer, or an albedo or normal that is not a loaded texture."
)]
pub fn setLayer(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The layer, from 0.
    index: u32,
    /// The layer.
    layer: TerrainLayerDesc,
) -> Result<Void> {
}

/// Replace a terrain's hole map whole: one byte per cell, row by row from -z, each row from -x; non-zero cuts the cell out of the surface, the collider and og.terrain.sample. Of a named `ground` it replaces the cells the terrain and its halo lie over, on the neighbours too. World state like og.terrain.edit's (a snapshot keeps it, the world hash covers it, a restore replays it in order with the brushes and stamps). The renderer and physics see it from the next frame and tick.
#[og::aliases("cave entrance, cut hole, terrain holes, tunnel mouth, Unity TerrainData.SetHoles")]
#[og::returns(
    "Refused for an unknown terrain or a map that is not `(columns - 1 + 2 * halo) * (rows - 1 + 2 * halo)` bytes. TerrainEdit.samples counts the cells that changed."
)]
pub fn setHoles(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// The hole map, `(columns - 1 + 2 * halo) * (rows - 1 + 2 * halo)` bytes: the halo it was made with, 0 without one.
    holes: Uint8Array,
) -> Result<TerrainEdit> {
}

/// Free a terrain made with og.terrain.create: its heights, its height-field collider geometry and the renderer's terrain. The edits of a tile of a named `ground` stay with the ground: create the tile again and it takes them back. A terrain without one takes its edits with it. Its handle then names nothing and is never given to another terrain: restoring a snapshot taken before the free does not bring it back, and an og.Terrain that names it then draws nothing. A save names a ground by its name, whatever order its tiles are created in; a created terrain without one by its place among the terrains the session loaded and created, so a session that restores a save creates those in the order the saved one did. Call it between ticks (GameDesc.start, a command), after despawning what draws or collides with it.
#[og::aliases("unload terrain, free terrain, delete terrain, streaming chunk out")]
#[og::returns(
    "Refused for an unknown terrain, a cooked one (it goes with its bundle: og.load.release), inside a system, or while a record still names it or its geometry (the refusal names the record)."
)]
pub fn destroy(
    /// The world.
    world: World,
    /// The terrain og.terrain.create answered.
    data: TerrainData,
) -> Result<Void> {
}

/// Forget every edit of a named ground (TerrainCreateDesc.ground), stamps and hole maps too: its loaded tiles stand as created again and later ones take none. For a level left behind: a ground's edits are otherwise kept, and saved, for as long as the world. World state like og.terrain.edit's. A name nothing was edited under is no mistake.
#[og::aliases("reset terrain edits, clear terrain changes, undo digging, forget level")]
#[og::returns("Refused for an empty name.")]
pub fn clearEdits(
    /// The world.
    world: World,
    /// The ground's name.
    ground: String,
) -> Result<Void> {
}

/// Make an instance set at run time from instances in og.procgen.place's 32-byte layout (PlaceResult.instances as it is): og.GroundCover.instances draws its copies of one kind in its entity's frame, og.Collider.instances stands a shape at each. Its positions are metres in that frame. A session asset like a created terrain: not in a snapshot, so a session that restores a save makes its sets again. Free it with og.terrain.destroyInstances.
#[og::aliases(
    "runtime scatter, spawn trees at run time, procedural foliage, instanced props, place result to instances"
)]
#[og::returns(
    "Refused for a length that is not a multiple of 32 bytes, or an instance with a position or scale that is not finite or a zero quaternion."
)]
pub fn createInstances(
    /// The world.
    world: World,
    /// The instances, 32 bytes each.
    instances: Uint8Array,
) -> Result<InstanceSet> {
}

/// Replace an instance set's instances whole (a felled tree gone, a chunk regrown): drawn from the next frame, and the colliders made from it are built again at the next tick.
#[og::returns(
    "Refused for a set og.terrain.createInstances did not make (a cooked one stays as cooked), or instances createInstances refuses."
)]
pub fn updateInstances(
    /// The world.
    world: World,
    /// The set og.terrain.createInstances answered.
    set: InstanceSet,
    /// The instances, 32 bytes each.
    instances: Uint8Array,
) -> Result<Void> {
}

/// Free an instance set made with og.terrain.createInstances. Its handle then names nothing and is never given to another set. Not in a snapshot: restoring one taken before the free does not bring it back, and an og.GroundCover or og.Collider that names it then draws and collides with nothing until the game makes the set again and names the new handle, which a restart check reads as the old when made from the same instances. Call it between ticks, after despawning what draws or collides with it.
#[og::returns(
    "Refused for a set og.terrain.createInstances did not make (a cooked one goes with its bundle), inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroyInstances(
    /// The world.
    world: World,
    /// The set og.terrain.createInstances answered.
    set: InstanceSet,
) -> Result<Void> {
}

// ── Persisted World Semantics (og.WorldSemantics) ────────────────────────

/// Optional filter for persisted world-semantics queries.
#[og::desc]
pub struct WorldSemanticsFilter {
    /// Filter by feature kind (`"settlement"`, `"outpost"`, `"landmark"`, `"cave_mouth"`, `"plot_building"`, `"cave_volume"`, `"bridge_end"`). Empty matches all.
    pub kind: String,
    /// Filter by parent site id (-1 matches all).
    #[og::default(-1)]
    pub siteId: i32,
    /// Filter by portal owner id (-1 matches all).
    #[og::default(-1)]
    pub ownerId: i32,
    /// Return only paved roads.
    pub pavedOnly: bool,
    /// Return only roads that include a bridge crossing.
    pub bridgesOnly: bool,
    /// Return only roads that include a ford crossing.
    pub fordsOnly: bool,
}

/// One settlement, outpost, landmark or cave mouth from `og.WorldSemantics`.
pub struct WorldSiteInfo {
    /// Deterministic site identifier.
    pub id: u32,
    /// Site name.
    pub name: String,
    /// Site kind: `"settlement"`, `"outpost"`, `"landmark"` or `"cave_mouth"`.
    pub kind: String,
    /// Site centre in the terrain's frame: x and z about its centre (as og.procgen.heightmap's settlement), y the ground's height there; its entity's og.Transform places it in the world.
    #[og::unit(m)]
    pub position: Vector3,
    /// Metres from its centre to the farthest corner of its plots (0 without plots).
    #[og::unit(m)]
    pub radius: f32,
    /// Suitability score computed during worldgen.
    pub score: f32,
    /// Horizontal distance from query point (`0` for unfiltered lists).
    #[og::unit(m)]
    pub distance: f32,
}

/// One sampled station along a road centreline.
pub struct WorldRoadStationInfo {
    /// Station position in the terrain's frame.
    #[og::unit(m)]
    pub position: Vector3,
    /// Cumulative arc-length from road start in metres.
    #[og::unit(m)]
    pub distance: f32,
    /// Crossing type: `"ground"`, `"ford"` or `"bridge"`.
    pub crossing: String,
}

/// One road polyline connecting sites or districts.
pub struct WorldRoadInfo {
    /// Deterministic road identifier.
    pub id: u32,
    /// Origin site id (`0xFFFF_FFFF` if none).
    pub fromSite: u32,
    /// Destination site id (`0xFFFF_FFFF` if none).
    pub toSite: u32,
    /// Metres across the ground its section covers, both sides of its line.
    #[og::unit(m)]
    pub width: f32,
    /// Whether the road is paved.
    pub paved: bool,
    /// Whether the road crosses water via a bridge.
    pub hasBridge: bool,
    /// Whether the road crosses water via a ford.
    pub hasFord: bool,
    /// Sampled centreline stations from start to end.
    pub stations: List<WorldRoadStationInfo>,
}

/// Nearest road and closest centreline station to a query point.
pub struct WorldRoadMatch {
    /// Matched road.
    pub road: WorldRoadInfo,
    /// Closest centreline station on `road`.
    pub station: WorldRoadStationInfo,
    /// Horizontal distance in metres.
    #[og::unit(m)]
    pub distance: f32,
}

/// One building plot footprint along a street or settlement.
pub struct WorldPlotInfo {
    /// Deterministic plot identifier.
    pub id: u32,
    /// Parent site id (`0xFFFF_FFFF` if outside a named site).
    pub siteId: u32,
    /// Adjacent road id (`0xFFFF_FFFF` if none).
    pub roadId: u32,
    /// Assigned building asset/entity name (empty if vacant).
    pub building: String,
    /// Four counter-clockwise footprint corners `(x, z)` in the terrain's frame, where `corners[0] -> corners[1]` faces the road.
    pub corners: List<Vector2>,
    /// Plot levelled pad elevation in metres.
    #[og::unit(m)]
    pub height: f32,
    /// Lowest ground height across the plot footprint.
    #[og::unit(m)]
    pub low: f32,
    /// Highest ground height across the plot footprint.
    #[og::unit(m)]
    pub high: f32,
    /// Slope across the plot in degrees.
    #[og::unit(deg)]
    pub slopeDeg: f32,
    /// Whether a structure occupies this plot.
    pub occupied: bool,
    /// Whether the terrain was levelled for this plot.
    pub levelled: bool,
}

/// One interior doorway, cave entrance or bridge end portal.
pub struct WorldPortalInfo {
    /// Deterministic portal identifier.
    pub id: u32,
    /// Owner kind: `"plot_building"`, `"cave_volume"` or `"bridge_end"`.
    pub ownerKind: String,
    /// Owner row id (plot, volume or road id).
    pub ownerId: u32,
    /// Portal threshold position in the terrain's frame.
    #[og::unit(m)]
    pub position: Vector3,
    /// Outward-facing unit direction vector.
    pub direction: Vector3,
    /// Opening width in metres.
    #[og::unit(m)]
    pub width: f32,
    /// Opening height in metres.
    #[og::unit(m)]
    pub height: f32,
}

/// One biome entry sampled from the persisted biome grid.
pub struct WorldBiomeInfo {
    /// Numeric biome identifier.
    pub id: u32,
    /// Canonical biome name.
    pub name: String,
}

/// List persisted world sites (settlements, outposts, landmarks, cave mouths) for a terrain. Deterministic and read-only.
#[og::returns("Refused for an unknown terrain.")]
pub fn sites(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Optional site kind filter.
    #[og::optional]
    filter: WorldSemanticsFilter,
) -> Result<List<WorldSiteInfo>> {
}

/// Return the nearest persisted site to `(x, z)` on a terrain, or `null` if the terrain has no persisted sites.
#[og::returns("Refused for an unknown terrain.")]
pub fn nearestSite(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Query x coordinate in metres.
    x: f32,
    /// Query z coordinate in metres.
    z: f32,
) -> Result<Option<WorldSiteInfo>> {
}

/// List persisted roads (with centreline stations and bridge/ford crossings) for a terrain.
#[og::returns("Refused for an unknown terrain.")]
pub fn roads(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Optional road filter (`pavedOnly`, `bridgesOnly`, `fordsOnly`).
    #[og::optional]
    filter: WorldSemanticsFilter,
) -> Result<List<WorldRoadInfo>> {
}

/// Return the nearest persisted road and closest station to `(x, z)`, or `null` if none exist.
#[og::returns("Refused for an unknown terrain.")]
pub fn nearestRoad(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Query x coordinate in metres.
    x: f32,
    /// Query z coordinate in metres.
    z: f32,
) -> Result<Option<WorldRoadMatch>> {
}

/// List persisted building plots for a terrain, optionally filtered by `siteId`.
#[og::returns("Refused for an unknown terrain.")]
pub fn plots(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Optional plot filter (`siteId`).
    #[og::optional]
    filter: WorldSemanticsFilter,
) -> Result<List<WorldPlotInfo>> {
}

/// Return the building plot containing point `(x, z)` in the terrain's frame, or `null` if outside all plots.
#[og::returns("Refused for an unknown terrain.")]
pub fn plotAt(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Query x coordinate in metres.
    x: f32,
    /// Query z coordinate in metres.
    z: f32,
) -> Result<Option<WorldPlotInfo>> {
}

/// List persisted portals (building doors, cave entrances, bridge ends) for a terrain.
#[og::returns("Refused for an unknown terrain.")]
pub fn portals(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Optional portal filter (`kind`, `ownerId`).
    #[og::optional]
    filter: WorldSemanticsFilter,
) -> Result<List<WorldPortalInfo>> {
}

/// Return the persisted biome at point `(x, z)` in the terrain's frame, or `null` if the terrain has no biome grid.
#[og::returns("Refused for an unknown terrain.")]
pub fn biomeAt(
    /// The world.
    world: World,
    /// The terrain.
    data: TerrainData,
    /// Query x coordinate in metres.
    x: f32,
    /// Query z coordinate in metres.
    z: f32,
) -> Result<Option<WorldBiomeInfo>> {
}
