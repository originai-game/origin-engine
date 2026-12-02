//! Terrain: a height field over a rectangle, cooked by og cook from a TS file.terrain declaration (an image, noise or evaluated heightfield source, control maps, up to sixteen layered materials and a holes map) into tiles; drawn as a clipmap around the camera, collided with as a height field, baked into navmeshes.
//! Load it with og.terrain.load, then place it with an og.Terrain and an og.Collider of shape heightfield naming TerrainInfo.geometry. Edits are world state. Its tiles stream; no tick reads which are resident.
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

/// A cooked instance set: the copies a TS file.scatter places, 32 bytes each (og.procgen.place's layout), loaded with the scene that names it. og.TerrainScatter draws its instances of one kind and og.Collider stands a shape at each.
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
/// A terrain loaded from a runtime bundle is freed once that bundle is released (og.load.release) and its last og.Terrain has despawned (with every other record naming it); the boot bundle's terrains stay loaded.
#[og::component]
pub struct Terrain {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// Draw it; false keeps it only as the ground its og.TerrainScatter copies stand on (nothing else sees it).
    #[og::default(true)]
    pub visible: bool,
    /// Cast the directional and local lights' shadows (it always receives them).
    #[og::default(true)]
    pub castShadows: bool,
    /// Shade it by its own horizon, baked by the cook: past the sun's shadow cascades a valley behind a ridge falls into its shade (to the horizon), and everywhere the sky a valley's walls hide lights it less.
    #[og::default(true)]
    pub horizonShadows: bool,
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
    /// Metres from the camera within which layers with a `displacement` raise and lower the drawn ground, fading out over the last 40%. Near the camera the clipmap's levels then grow finer and denser to carry the relief (`lodSpacing` and `lodRing` above 0 decide instead). 0: no displacement.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub displacementDistance: f32,
}

/// Draws a mesh as part of a loaded terrain (a cliff, arch or overhang), placed by the entity's world transform. Within `blend` metres of the ground's surface it takes the ground's look and normal, so it meets it without a seam; past that its faces take the layers by their own slope and altitude rules (biplanar where steep), never a surfaceOnly layer under the ground, and they see only the sky the ground around them leaves (a cave is dark inside but by its openings). Drawn with the og.Terrain of the same data; carve the ground under it (og.terrain.stamp) and collide it with an og.Collider.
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

/// Scatters copies of a mesh (grass, flowers, stones) over a loaded terrain near the camera, where one of its layers shows: on a jittered grid fixed to the terrain, each cell growing one with the chance of the layer's presence there (see `layer`); or draws the copies of an InstanceSet (`instances`). Over the outer `fade` of `distance` copies shrink and thin out. The renderer places them a chunk at a time, once. They grow over the og.Terrain drawing the same data, placed as it is. Drawn only: no colliders, and the copies are not entities.
#[og::component]
pub struct TerrainScatter {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The mesh, its origin at its root. When it belongs to the named impostor model, all of that primitive's node placements are applied in model space, at every distance (including impostorDistance 0). Other geometry must already be in that space.
    pub geometry: Geometry,
    /// Its material.
    pub material: Material,
    /// The terrain layer that places it, 0 to 15. A copy grows with the chance of the layer's presence: its weight's lead over the strongest other layer's, 0 from 0.45 behind to 1 from 0.25 ahead, averaged over two points up to 1.25 m either side of the copy, about where a slow noise moves the edge by a metre or two. So the layer's plants thin out and shrink (to 0.45 of their size) over a couple of metres across its edge, in uneven tongues, a few straying past where its texture gives way, and none grows on ground where a trace of the layer underlies another.
    #[og::max(15)]
    pub layer: u32,
    /// Grow on every layer, `layer` unread: densityMap and the other rules say where (a cooked file.scatter GPU layer).
    pub anyLayer: bool,
    /// Copies per square metre where the layer's weight is 1.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(400)]
    #[og::tunable]
    pub density: f32,
    /// How far from the camera, along x and z, copies are placed: a wood drawn as impostors reaches the horizon.
    #[og::default(40)]
    #[og::min(0)]
    #[og::max(8000)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The outer part of `distance` over which copies shrink and thin out to nothing.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub fade: f32,
    /// The smallest copy's uniform scale.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::tunable]
    pub minScale: f32,
    /// The largest copy's uniform scale.
    #[og::default(1.2)]
    #[og::min(0)]
    #[og::tunable]
    pub maxScale: f32,
    /// How copies' scales lean between minScale and maxScale: 0 evenly; above 0 most stand small, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large. Placed instances keep their layer's.
    #[og::min(-4)]
    #[og::max(4)]
    #[og::tunable]
    pub scaleSkew: f32,
    /// How far each axis's scale strays from the uniform one, as a share either way (0: uniform). Placed instances keep their layer's.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub scaleJitter: f32,
    /// The most each copy leans from the up it is aligned to, at a random bearing. Placed instances keep their layer's.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub tilt: f32,
    /// How deep each copy is set into the ground, as a share of its height scale times one plus the ground's gradient. Placed instances keep their layer's.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sink: f32,
    /// How much each copy's brightness varies, lighter or darker by up to this share, its mesh and its impostor alike (from a hash of its place), so a wood of one model does not read as one green. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub colorVariation: f32,
    /// How far each copy's colour turns warmer (towards yellow) or cooler (towards blue) at its brightness, up to this share, its mesh and its impostor alike. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub hueVariation: f32,
    /// How far copies lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub align: f32,
    /// Another seed places the copies elsewhere.
    #[og::default(1)]
    pub seed: u32,
    /// Whether the copies cast shadows (grass usually does not: three.js meshes cast only with castShadow set).
    #[og::default(true)]
    pub castShadows: bool,
    /// How much og.Wind sways the copies: 0 still (the default: stones, lamps, furniture), 1 as it blows (grass, leaves), between for stiffer stems. Each vertex above the mesh's origin moves by its height, so model the copy with its root at the origin.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// A glTF (og.load.gltf) of the same mesh cooked with an octahedral impostor (`model { impostor true }`): copies past impostorDistance draw as it. Mesh and impostor bounds must agree in model space, else the scatter is skipped (render.scatterIssue). None: the mesh at every distance.
    pub impostor: Asset,
    /// How far from the camera, along x and z, copies draw as their mesh before the impostor takes over (crossfaded over the last tenth); past it, out to `distance` (the far field), only cards draw. 0: where a card texel covers a pixel on a copy of maxScale.
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    #[og::tunable]
    pub impostorDistance: f32,
    /// The size of the patches noiseThreshold gathers copies into.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub noiseScale: f32,
    /// Gathers the copies into patches: a cell grows its copy only where a smooth noise of noiseScale patches (0 to 1, about half of it past 0.5) rises past this, the patches' edges thinning out and their copies shrinking (as at a layer's edge) over the 0.1 either side of it. 0: everywhere.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub noiseThreshold: f32,
    /// How far, along x and z, this scatter's copies keep from the copies of every og.TerrainScatter placed before it over the same og.Terrain: the larger of the two footprints (trees placed first keep flowers from their trunks). 0: none.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub footprint: f32,
    /// Scatters of a higher priority over the same og.Terrain are placed first, their footprints cleared in the ones after; equal priorities are placed in entity order.
    pub priority: u32,
    /// Grows no copy whose ground stands less than this above an og.Water surface over it (an endless sea everywhere), nor under it: reeds stop short of the shore. 0: anywhere.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub avoidWater: f32,
    /// Thins the copies where its red channel is below 1, over the terrain's extent (top row along -z, loaded linear), each copy kept while its own value is below the map's. Drawn only, where the renderer culls on the GPU (RenderCapabilities.compute). 0: none.
    pub densityMap: Texture,
    /// Place the copies on the GPU, a chunk per compute pass by the same rules, nothing per copy on the CPU; matching the CPU's but for the last bits. Without compute (RenderCapabilities.compute), or for a footprint chain too long or wide, the CPU places them. False places every chunk on the CPU.
    #[og::default(true)]
    pub gpuPlacement: bool,
    /// A glTF (og.load.gltf) scattered whole, in place of geometry and material: every part with its own material, as one copy, placed and swaying together (a grown tree's wood and its leaves). Cooked with an impostor, copies past impostorDistance draw as it. None: geometry and material.
    pub model: Asset,
    /// Draws this set's copies of `kind` where it put them, in the entity's frame, instead of placing copies over data (which may then be none; the placement fields do nothing). None: placed over data.
    pub instances: InstanceSet,
    /// The kind of `instances` drawn.
    #[og::max(65535)]
    pub kind: u32,
}

/// A field of grass over a loaded terrain where one of its layers shows, generated on the GPU every frame out to `distance`: curved blades on a blue-noise pattern fixed to the terrain, growing where the layer's weight is, never over holes, in clumps sharing tint and height; thinning with distance, the terrain under and past them taking `farTint`. Bent by og.Wind. Visual only: nothing in the simulation reads it, and the same tick draws the same blades on every run. It grows over the og.Terrain drawing the same data (a visible one).
#[og::component]
pub struct Grass {
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The terrain layer that places it, 0 to 15. Blades grow by the layer's presence: its weight's lead over the strongest other layer's, 0 from 0.45 behind to 1 from 0.25 ahead (as og.TerrainScatter's), so the field thins and shortens across the layer's edge, and none grows where a trace of the layer underlies another.
    #[og::max(15)]
    pub layer: u32,
    /// Blades per square metre near the camera where the layer's weight is 1.
    #[og::default(300)]
    #[og::min(0)]
    #[og::max(4000)]
    #[og::tunable]
    pub density: f32,
    /// How far from the camera blades are drawn; they thin out to nothing there.
    #[og::default(150)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The terrain takes the field's average colour under its blades, where they thin out and past them, so the gaps and the far field read as the same grass.
    #[og::default(true)]
    pub farTint: bool,
    /// The tallest blade.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// How much shorter blades are than the tallest: 0 all alike, 1 down to nothing.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub heightVariation: f32,
    /// A blade's width at its root.
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// How far blades droop along their length: 0 straight, 1 arching over.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub curve: f32,
    /// How far blades lean at rest, as a share of their height.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub lean: f32,
    /// The size of the clumps blades grow in, sharing their tint and height.
    #[og::default(1.2)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub clumpSize: f32,
    /// How far blades lean out from their clump's centre, as a share of their height.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub clumpLean: f32,
    /// How far blades are pulled in towards their clump's centre: 0 an even lawn, 1 tight tufts.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub tufts: f32,
    /// The roots' colour (linear).
    #[og::default(0.04, 0.085, 0.024)]
    pub baseColor: Color,
    /// The tips' colour (linear).
    #[og::default(0.235, 0.39, 0.11)]
    pub tipColor: Color,
    /// Dry grass's colour (linear): dry clumps and drying tips.
    #[og::default(0.45, 0.38, 0.17)]
    pub dryColor: Color,
    /// How much blades vary in brightness by clump, blade and patch.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub colorVariation: f32,
    /// The share of clumps that are dry, and how far tips dry.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub dryness: f32,
    /// How much sunlight passes through a blade lit from behind, tinted by it.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub translucency: f32,
    /// The upper blade's gloss: gusts show as a moving sheen.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sheen: f32,
    /// The blade's roughness.
    #[og::default(0.6)]
    #[og::min(0.04)]
    #[og::max(1)]
    #[og::tunable]
    pub roughness: f32,
    /// How much og.Wind bends the blades: 1 as it blows, 0 still.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// How stiff the blades are: 0 bends furthest, 1 least, and sways faster.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub stiffness: f32,
    /// How much the tips of near blades shiver in the wind.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub flutter: f32,
    /// Whether the blades cast the sun's shadows (near the camera, into the first two cascades). Either way a blade is shaded by the field's own canopy between it and the sun, darker towards the roots the denser the field and the lower the sun.
    #[og::default(true)]
    pub castShadows: bool,
    /// Another seed places the blades elsewhere.
    #[og::default(1)]
    pub seed: u32,
    /// How long blades pressed by an og.GrassPusher take to stand again after it leaves.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(120)]
    #[og::unit(s)]
    #[og::tunable]
    pub recovery: f32,
    /// Up to three more kinds of blade among its own: entities carrying an og.GrassType (the field's own fields are its first kind). Each clump grows one kind, by `typeMap` or else the kinds' `share`; 0s and entities without an og.GrassType are skipped.
    pub types: List<Entity, 3>,
    /// Where each of `types` grows, over the terrain's extent (its top row along the terrain's -z edge, as the control map; loaded linear): red, green and blue the share of the first, second and third of `types` at each point, the rest the field's own kind. 0: every kind everywhere, by its share.
    pub typeMap: Texture,
    /// Multiplies the blades' density over the terrain's extent (its red channel, laid out as typeMap; loaded linear): black grows none, a path through the meadow. 0: none.
    pub densityMap: Texture,
    /// Multiplies the blades' height over the terrain's extent (its red channel, laid out as typeMap; loaded linear): short grass by a path, tall in the hollows. 0: none.
    pub heightMap: Texture,
    /// Grows no blade whose ground stands less than this above an og.Water surface over it (planar waters, endless seas, rivers and lakes), nor under it: grass stops short of the waterline. 0: anywhere.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub avoidWater: f32,
}

/// Another kind of blade for og.Grass fields that list this entity in their `types`: its shape and colours replace the field's for the clumps that grow it, the rest (density, wind, lighting, dryness) is the field's.
#[og::component]
pub struct GrassType {
    /// The tallest blade of this kind.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// A blade's width at its root.
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// How far its blades droop along their length: 0 straight, 1 arching over.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub curve: f32,
    /// The roots' colour (linear).
    #[og::default(0.04, 0.085, 0.024)]
    pub baseColor: Color,
    /// The tips' colour (linear): a flower's petals.
    #[og::default(0.235, 0.39, 0.11)]
    pub tipColor: Color,
    /// How many clumps grow this kind for each one of the field's own, where no typeMap says.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::tunable]
    pub share: f32,
}

/// Presses what covers the ground where the entity stands: a vertical capsule from its position up `height`, reaching `radius` on the ground. og.Grass blades bend away and flatten, standing again over the field's `recovery` after it passes (a trail behind a walker); og.TerrainScatter copies part the same way; snow and sand lying on a terrain (og.Weather) keep a track that fills in over four minutes. What a pusher floats above is not touched. Visual only, where the renderer can (RenderCapabilities.compute; elsewhere nothing): the simulation reads none of it. The 32 nearest the camera press.
#[og::component]
#[og::split(world3d, render3d)]
pub struct GrassPusher {
    /// How far it reaches on the ground.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// How tall it is: its bottom is the entity's position.
    #[og::default(1.8)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// How hard it presses: 1 flattens the blades, 0.3 parts them.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub strength: f32,
}

/// Grows nothing inside a box: no og.TerrainScatter copy whose root stands in it and no og.Grass blade (a house's floor, a paved yard, a slab or a road laid over a terrain). The box is centred on the entity and follows its whole world transform, turned and scaled with it, so a slab's own entity can carry it. A copy is kept out by its root on the ground, so the box reaches below the ground and above the floor. Moving one places the copies again. Visual only. Grass skips the 16 clearings nearest the camera; scatters read every one, placed on the CPU past 16.
#[og::aliases(
    "no-grow zone, foliage blocker, clear the grass, keep plants off a floor, Unreal procedural foliage blocking volume, Unity detail exclusion, Unity tree exclusion"
)]
#[og::component]
pub struct ScatterClearing {
    /// The box's full extents along the entity's own x, y and z, before its world scale. 0 on any axis: no clearing.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub size: Vector3,
}

/// A loaded terrain.
pub struct TerrainInfo {
    /// Its handle, for og.Terrain.data and this module's functions.
    pub data: TerrainData,
    /// The height field registered with physics under this handle: the mesh of an og.Collider of shape heightfield.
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
    /// Whether its terrain file asks for a collider (`collision`, default true).
    pub collision: bool,
    /// Its terrain file's `castShadows`.
    pub castShadows: bool,
    /// Whether it has holes (its terrain file's `holes` map, or og.terrain.edit's `hole` brush): cells cut out of the surface, neither drawn nor collided with.
    pub holes: bool,
    /// A generated terrain's sea level (`generate.sea`) above its entity: place an og.Water there, the terrain's size; null without a sea.
    #[og::unit(m)]
    pub seaLevel: Option<f32>,
    /// The rivers its water stage made: an og.Water whose `terrain` is the og.Terrain's entity draws them.
    pub rivers: u32,
    /// The lakes its water stage made, drawn by the same og.Water.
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
    /// The dominant material layer index at this point from the control map (0 when the terrain has no control map).
    pub layer: u32,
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

/// One material layer of a terrain: its look and the rules that place it. A layer shows where its control-map channel (1 without a map) times its slope band times its altitude band is high; the layers' weights are normalised.
#[og::desc]
pub struct TerrainLayerDesc {
    /// Multiplies the layer's texture (linear). A layer without textures is this colour under a procedural grain (clods and grit at its `tile`'s scale, shading the colour and bending the normal), so it never reads as flat paint.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Its roughness.
    #[og::default(0.9)]
    #[og::min(0.04)]
    #[og::max(1)]
    pub roughness: f32,
    /// Metres per repeat of its textures.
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
    /// How much each cell of the layer's pattern takes its own tone: its normal map's alpha names the cell (0 to 1; opaque for none), and at 1 each cell's brightness and warmth move by up to 25 % and 20 %. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub cellVariation: f32,
    /// How strongly its normal map bends the surface.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub normalStrength: f32,
    /// Close to the camera its normal map is read again this many times finer and the two reads' slopes added, so the ground keeps grain where one repeat spans metres (a detail normal; its mips flatten it with distance, and it is not read past 64 of its repeats). 0 or 1: none.
    #[og::min(0)]
    #[og::max(64)]
    pub detail: f32,
    /// How strongly the detail read bends the surface. 0: not read.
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
}

/// Create a terrain directly at run time from a heightmap Float32Array (for example from og.procgen.heightmap or og.procgen.noiseGrid), with optional biome control map, holes, material layers and height-field collision. Drawn, sampled, edited, stamped and collided with exactly like a cooked terrain.
#[og::desc]
pub struct TerrainCreateDesc {
    /// World extent along x and z.
    #[og::default(64, 64)]
    #[og::unit(m)]
    pub size: Vector2,
    /// Height samples along x (at least 2).
    #[og::default(65)]
    #[og::min(2)]
    #[og::max(4097)]
    pub columns: u32,
    /// Height samples along z (at least 2).
    #[og::default(65)]
    #[og::min(2)]
    #[og::max(4097)]
    pub rows: u32,
    /// Row-major heights in metres (`columns * rows` values, -z to +z, -x to +x).
    pub heights: Float32Array,
    /// Optional RGBA8 control map pages (`controlWidth * controlHeight * 4 * pages` bytes, 4 layers per page).
    pub control: Option<Uint8Array>,
    /// Control map width in texels (0 defaults to `columns`).
    #[og::max(4096)]
    pub controlWidth: u32,
    /// Control map height in texels (0 defaults to `rows`).
    #[og::max(4096)]
    pub controlHeight: u32,
    /// Optional per-cell hole mask (`(columns - 1) * (rows - 1)` bytes; non-zero cuts a hole).
    pub holes: Option<Uint8Array>,
    /// Material layers (up to 16; empty draws the engine's default ground: turf on gentle slopes, bare earth from about 25°, rock from about 40°).
    pub layers: List<TerrainLayerDesc>,
    /// Height-blend transition window between layers (0: linear weights).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    pub heightBlend: f32,
    /// Reference sea level height reported in TerrainInfo.seaLevel.
    #[og::unit(m)]
    pub seaLevel: f32,
    /// Register a physics height-field collider under TerrainInfo.geometry.
    #[og::default(true)]
    pub collision: bool,
    /// Whether the terrain casts shadows by default.
    #[og::default(true)]
    pub castShadows: bool,
}

/// Load a cooked TS file.terrain output by canonical module/content ID and its layers' textures (kept resident while it is loaded), and register its height field with physics under TerrainInfo.geometry. Loading the same ID again answers the same terrain. A runtime bundle's terrain is freed with the bundle (og.load.release).
#[og::returns(
    "Refused for a path that is not a cooked terrain, or a layer texture that does not load."
)]
pub fn load(
    /// The world.
    world: World,
    /// The canonical terrain output ID, such as base/terrain/island.
    path: String,
) -> Result<TerrainInfo> {
}

/// Create a procedural terrain at run time from height, control and hole TypedArrays, ready for og.Terrain, og.Collider (shape heightfield), og.Grass, og.TerrainScatter, og.terrain.sample, edit and stamp.
#[og::aliases("runtime terrain, terrain at run time, heightfield from arrays, create heightfield")]
#[og::returns(
    "Refused for invalid dimensions, mismatched array lengths, non-finite heights or more than 16 layers."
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

/// Change a terrain under a round brush: raise, lower, flatten or smooth its heights (the renderer, physics and og.terrain.sample see the change from the next frame and tick), or paint a layer into its control map (making one when it has none).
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

/// A terrain's layer as it is now (for a tuning tool: read it, change it, setLayer it).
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

/// Replace a terrain's layer look and rules (its textures stay). Drawn from the next frame.
#[og::returns("Refused for an unknown terrain or layer.")]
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
