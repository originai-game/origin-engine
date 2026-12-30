//! Ground cover: what grows over a loaded terrain by rules (grass, flowers, shrubs, stones, a wood) and its form beside it on the same entity: blades of grass (og.CoverBlades), copies of a mesh (og.CoverMesh) or of a whole glTF such as a tree (og.CoverModel). og.GroundCover alone is a whole meadow: a short sward, bents gone to seed where the ground is drier, clover and plantain low in it, docks and nettles where it is damp, flowers in drifts, and fallen leaves, moss and broad leaves in place of the grass under trees. Under a stylised look (og.Stylise, og.MaterialStyle) it is one even sward of grass lit as the ground under it, with tall tufts, drifts of open flowers and low bushes in patches, without the other plants and the litter. One og.CoverBlades beside it is one species instead; write several og.GroundCover for a community of your own. Trees and the bushes and ferns under them are a `file.scatter` with `stands` (`og api show file:scatter` has a wood to copy), which cooks its own covers: every copy an unlike plant, standing where it grew.
//! The renderer places every form by one kernel, the same bits on every device and after any camera path; it draws each from near detail out to the horizon (blades, then strips, then the ground's colour; a mesh, then its impostor, then the ground's colour; a tree, then its leaf cards, its impostor, the canopy and the ground's colour) by its size on screen and RenderQuality.vegetation, never by an authored distance. Wind (og.Wind), seasons (og.Season), pushers (og.CoverPusher) and clearings (og.CoverClearing) reach every form. Visual only: nothing in the simulation reads it; for copies that collide or are entities, place them with og.procgen.place (the same kernel) and draw that set here (`instances`).
#![og::module(cover, split(world3d), core(GroundCover, CoverBlades, CoverPusher, CoverClearing))]

/// Grows over a loaded terrain where its layers show, by rules every form shares: on a grid fixed to the world, each copy kept with the chance of its layers' presence there, its density map and its patches, clear of holes, clearings, water deeper or shallower than it grows in (waterDepthMin, waterDepthMax), within the canopy, the moisture, the distance from a road and the slope it grows by (shadeMin to shadeMax, moistureMin to moistureMax, roadMin to roadMax, slopeMin to slopeMax) and clear of the footprints of the covers placed before it. Across a layer's edge the cover thins out and its copies shrink towards minScale over `edge` spacings, in uneven tongues. What grows is its form on the same entity (og.CoverBlades, og.CoverMesh or og.CoverModel; none: a meadow of several species, each on its own ground and in its own patches within these rules, none of it under water). It grows over the og.Terrain drawing the same data, placed as it is, and the terrain takes its colour under and past it, so the cover meets the ground without a seam and reaches the horizon.
#[og::component]
pub struct GroundCover {
    /// Draw this cover independently of the ground. Hiding it keeps its instance set and colliders in place.
    #[og::default(true)]
    pub visible: bool,
    /// The terrain (og.terrain.load's TerrainInfo.data).
    pub data: TerrainData,
    /// The terrain layers it grows on, a bit each (1 the first layer, 2 the second, 5 the first and third). It grows by their presence: their summed weight's lead over the strongest other layer's, 0 from 0.45 behind to 1 from 0.25 ahead, so none grows where a trace of its layers underlies another. 0: every layer, `densityMap` and the other rules alone say where.
    #[og::default(1)]
    pub layers: u32,
    /// How wide a layer's edge is, in the copies' spacing (clump spacing for grass): the cover thins out and shrinks across it, at least two control-map texels wide. 0: as hard as the layer's weights.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub edge: f32,
    /// The size of the patches `patchThreshold` gathers copies or blades into.
    #[og::default(8)]
    #[og::min(0.1)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub patchSize: f32,
    /// Gathers the copies or blades into patches: one grows only where a smooth noise of patchSize patches (0 to 1, about half of it past 0.5) rises past this, the patches' edges thinning out and their copies and blades shrinking over the 0.1 either side of it. Each cover's seed draws its own patches: two blade covers of one seed share them, of different seeds they mingle. A cover without a form has all its species in these patches. 0: everywhere.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub patchThreshold: f32,
    /// How far, along x and z, its copies keep from the copies of every og.GroundCover placed before it over the same terrain: the larger of the two footprints (trees placed first keep flowers from their trunks). 0: none.
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub footprint: f32,
    /// Covers of a higher priority over the same terrain are placed first, their footprints cleared in the ones after; equal priorities are placed in entity order.
    pub priority: u32,
    /// The shallowest water it grows in: the resting level of the og.Water surface over its ground (an endless sea everywhere) less the ground's height, negative where the ground stands above the water. Ground within 24 m of a surface is measured from the nearest of it, each metre away counting as 0.125 m higher, and is never under it. -0.3 with waterDepthMax 0.5: reeds from the bank's foot into the shallows; 0.5 with waterDepthMax 4: a lake's bed. A cover in water stands on the ground under it. At -1000000 it has no least depth and grows on ground no water lies over too; above it, only by the water.
    #[og::default(-1000000)]
    #[og::unit(m)]
    #[og::tunable]
    pub waterDepthMin: f32,
    /// The deepest water it grows in, as waterDepthMin. -3: only where the ground stands 3 m or more above the water, or where there is none; 0: nowhere under water. 1000000: any depth.
    #[og::default(1000000)]
    #[og::unit(m)]
    #[og::tunable]
    pub waterDepthMax: f32,
    /// How far past waterDepthMin and waterDepthMax it fades out, thinning and its copies and blades shrinking as at a layer's edge. waterDepthMax -1.6 with 1.2 here: herbs whole from 1.6 m above the water up, thinning down the bank to 0.4 m above it. 0: a hard line.
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(m)]
    #[og::tunable]
    pub waterDepthFade: f32,
    /// The least canopy it grows under: the share of the sky the crowns of trees 3 m tall or more shut over the place, 0 in the open to about 1 under a closed wood: those of the og.CoverModel covers placed before it over the same terrain, and those that stand in an instance set (a file.scatter's wood). The canopy is where those covers grow by their own rules, the same at every distance and on every device. Blades are placed after every such cover; copies after those of a higher priority. 0.4: ferns of the wood's floor.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadeMin: f32,
    /// The most canopy it grows under, as shadeMin. 0.5 with shadeFade 0.3: a meadow that thins and shortens under the wood's edge and is gone under its closed canopy. 1: any.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadeMax: f32,
    /// How far past shadeMin and shadeMax it fades out, thinning and its copies and blades shrinking as at a layer's edge.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub shadeFade: f32,
    /// The driest ground it grows on. The ground's moisture is its og.Terrain's (moisture, moistureSlope, moistureCanopy, moisturePatches, moisturePatchSize, moistureBank): as that component leaves it, 0.62 on open level ground, less on slopes (0.16 less at 45°), up to 0.35 more under a canopy, 0.15 either way in patches of about 100 m, and whole where og.Water stands over it, rising to that over the last metre above the water. 0.75: moss and ferns under the trees and by the water.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moistureMin: f32,
    /// The dampest ground it grows on, as moistureMin. 0.55: dry-ground herbs on the open slopes. 1: any.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moistureMax: f32,
    /// How far past moistureMin and moistureMax it fades out, as shadeFade.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moistureFade: f32,
    /// The least it grows past the edge of the nearest road of a cooked terrain (its og.terrain.roads, off their bridges): 0 on the edge, below 0 on the road, 16 and more where none is near and on a terrain without roads. 0.3: nothing on the road. -4: any.
    #[og::default(-4)]
    #[og::min(-4)]
    #[og::max(16)]
    #[og::unit(m)]
    #[og::tunable]
    pub roadMin: f32,
    /// The most it grows past a road's edge, as roadMin. 3 with roadFade 2: weeds along the verge. 16: any.
    #[og::default(16)]
    #[og::min(-4)]
    #[og::max(16)]
    #[og::unit(m)]
    #[og::tunable]
    pub roadMax: f32,
    /// How far past roadMin and roadMax it fades out, thinning and its copies and blades shrinking as at a layer's edge.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::unit(m)]
    #[og::tunable]
    pub roadFade: f32,
    /// The gentlest ground it grows on. 25: only on slopes.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub slopeMin: f32,
    /// The steepest ground it grows on. 90: any.
    #[og::default(90)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub slopeMax: f32,
    /// How far past slopeMin and slopeMax it fades out, as roadFade.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub slopeFade: f32,
    /// Multiplies its density over the terrain's extent (its red channel, the top row along the terrain's -z edge as the control map; loaded linear): black grows none, a path through the meadow. 0: none.
    pub densityMap: Texture,
    /// The smallest copy's uniform scale (copies of a mesh or model).
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::tunable]
    pub minScale: f32,
    /// The largest copy's uniform scale (copies of a mesh or model).
    #[og::default(1.2)]
    #[og::min(0)]
    #[og::tunable]
    pub maxScale: f32,
    /// How copies' scales lean between minScale and maxScale: 0 evenly; above 0 most stand small, the median at 0.5^(2^scaleSkew) of the way (at 1 a quarter: a wood's many young trees under few old ones); below 0 most stand large.
    #[og::min(-4)]
    #[og::max(4)]
    #[og::tunable]
    pub scaleSkew: f32,
    /// How far each axis's scale strays from the uniform one, as a share either way (0: uniform).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub scaleJitter: f32,
    /// The most each copy leans from the up it is aligned to, at a random bearing.
    #[og::min(0)]
    #[og::max(90)]
    #[og::unit(deg)]
    #[og::tunable]
    pub tilt: f32,
    /// How deep each copy is set into the ground at scale 1, as PlaceLayer.sink.
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub sink: f32,
    /// How far out its foot reaches at scale 1, as PlaceLayer.girth.
    #[og::min(0)]
    #[og::max(64)]
    #[og::unit(m)]
    #[og::tunable]
    pub girth: f32,
    /// How far copies lean with the ground: 0 upright, 1 along its normal.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub align: f32,
    /// How much each copy's brightness varies, lighter or darker by up to this share, near and far alike (blades vary by clump, blade and patch), so a wood of one model does not read as one green. 0: none.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub colorVariation: f32,
    /// How far each copy's colour turns warmer (towards yellow) or cooler (towards blue) at its brightness, up to this share, near and far alike. 0: none.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub hueVariation: f32,
    /// Whether its copies' feet (og.CoverMesh, og.CoverModel) blend into the ground they stand in, over their material's seamWidth, as Mesh.seam: rocks and trunks grow out of it instead of standing on it. Copies of an og.render.rockGeometry, or of a BufferGeometryDesc that `joins`, run into the rocks they touch too (SeamMode's join). Blades have no foot to blend, and cut-out leaves keep their edges.
    #[og::default(true)]
    pub seam: bool,
    /// Whether og.GlobalIllumination's probes see the copies of `instances`: the light they stop and the colour they give back. Each copy costs every ray that passes it, so say false for what is many, small and flat against something larger (shutters and pipes on a wall): the wall behind bounces nearly the same light. They are lit and cast shadows either way. Copies placed over data are never traced.
    #[og::default(true)]
    pub globalIllumination: bool,
    /// Whether its leaves and blades follow og.Season: they turn, dry, brown and fall by the leaf calendar (a mesh only where it carries leaf data). False: evergreen.
    #[og::default(true)]
    pub seasonal: bool,
    /// Another seed places the copies elsewhere.
    #[og::default(1)]
    pub seed: u32,
    /// Draws this set's copies of `kind` where it put them, in the entity's frame, instead of placing copies over data (which may then be none; the placement fields do nothing). None: placed over data.
    pub instances: InstanceSet,
    /// The kind of `instances` drawn.
    #[og::max(65535)]
    pub kind: u32,
}

/// The og.GroundCover on the same entity grows blades of grass: curved blades on a blue-noise pattern fixed to the terrain, in clumps sharing tint and height, bent by og.Wind and pressed by og.CoverPusher; near blades are drawn one by one, farther ones as strips, past them the ground takes the field's colour. The same tick draws the same blades on every run.
#[og::component]
pub struct CoverBlades {
    /// Blades per square metre near the camera where its layers' presence is 1.
    #[og::default(400)]
    #[og::min(0)]
    #[og::max(4000)]
    #[og::tunable]
    pub density: f32,
    /// How much og.Wind bends the blades: 1 as it blows, 0 still.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
    /// The tallest blade. All fields of blades are drawn as far as the tallest-standing of them needs, so one taller than the meadow beside it draws the meadow farther too; a textured field ends by its own height, within that.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// How much shorter blades are than the tallest, each by its own share, its clump's and that of the swales the field lies in (a few clumps across): 0 all alike, 1 down to nothing.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub heightVariation: f32,
    /// A blade's width at its root.
    #[og::default(0.016)]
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
    #[og::default(1.1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub clumpSize: f32,
    /// How far blades lean out from their clump's centre, as a share of their height.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub clumpLean: f32,
    /// How far blades are pulled in towards their clump's centre: 0 an even lawn, 1 tight tufts, each a mound a fifth shorter at its rim. A tight tuft still opens by `clumpLean`, as a tussock does: its stems part from the one root.
    #[og::default(0.08)]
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
    /// Dry grass's colour (linear): where the ground is dry, the season turns it and tips dry.
    #[og::default(0.45, 0.38, 0.17)]
    pub dryColor: Color,
    /// How dry the field is at heart: the blades dry by it times the season and the ground's dryness (dry slopes facing the sun first), over patches of every size.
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
    /// The blade's roughness.
    #[og::default(0.6)]
    #[og::min(0.04)]
    #[og::max(1)]
    #[og::tunable]
    pub roughness: f32,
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
    /// How long blades pressed by an og.CoverPusher take to stand again after it leaves.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(120)]
    #[og::unit(s)]
    #[og::tunable]
    pub recovery: f32,
    /// How much of a blade's root width stays at its tip: 0 pointed grass, 0.4 a broad leaf or reed, 1 a strip as wide all the way up. A blade with a `texture` is its whole card, whatever this says.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub tipWidth: f32,
    /// Grows each blade as two crossed at a right angle, so broad leaves and textured tufts keep their volume from every side. Twice the triangles.
    #[og::default(false)]
    pub crossed: bool,
    /// The picture each blade is a card of, its root along the bottom edge: its colour multiplies the blade's own (`baseColor` to `tipColor`; keep both white to show it as painted) and its alpha cuts the blade out (import a sheet from a file with `usage: "cutout"`, or its thin stems fade away with distance). `variants` pictures stand side by side in it, each as wide as the others. 0: none, a plain blade.
    pub texture: Texture,
    /// How many pictures `texture` holds side by side; each blade grows as one of them.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    #[og::tunable]
    pub variants: u32,
    /// Which of the `variants` a blade grows as: false each blade its own, true every blade of a clump the same.
    #[og::default(false)]
    pub variantByClump: bool,
    /// Multiplies the blades' height over the terrain's extent (its red channel, laid out as the control map; loaded linear): short grass by a path, tall in the hollows. 0: none.
    pub heightMap: Texture,
}

/// The og.GroundCover on the same entity grows copies of a mesh in one material: flowers, a shrub, stones. Near copies draw as the mesh's levels of detail; far ones fade into the ground's colour. Drawn only: no colliders, and the copies are not entities.
#[og::component]
pub struct CoverMesh {
    /// The mesh, its origin at its root.
    pub geometry: Geometry,
    /// Optional coarser mesh sharing the same material, origin and axes.
    pub coarse: Geometry,
    /// Maximum displacement in metres introduced by coarse. Zero disables the level.
    pub coarseError: f32,
    /// Optional second level after coarse, with the same material.
    pub far: Geometry,
    /// Maximum displacement in metres from the original, larger than coarseError.
    pub farError: f32,
    /// Its material.
    pub material: Material,
    /// Copies per square metre where its layers' presence is 1. Not read with GroundCover.instances.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(400)]
    #[og::tunable]
    pub density: f32,
    /// How much og.Wind sways the copies: 0 still (stones), 1 as it blows (flowers, leaves), between for stiffer stems. Each vertex above the mesh's origin moves by its height.
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
}

/// The og.GroundCover on the same entity grows copies of a whole glTF (og.load.gltf): every part with its own material as one copy, a tree's wood and its leaves together. Near copies draw as the model's levels (its trunk, branches and leaves swaying by their stiffness), then its leaf cards and its octahedral impostor where it was cooked with one, then a wood's canopy and the ground's colour. Drawn only: no colliders, and the copies are not entities.
#[og::component]
pub struct CoverModel {
    /// The glTF. A plant is a set of unlike ones (file.model plant.variants), which loads whole with its first, and the copies are shared out evenly between its plants; GroundCover.instances name each copy's own.
    pub model: Asset,
    /// Copies per square metre where its layers' presence is 1 (0.02: a tree every 50 m², a wood). Not read with GroundCover.instances.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(400)]
    #[og::tunable]
    pub density: f32,
    /// How much og.Wind sways the copies: 1 as it blows, 0 still. The model's cooked foliage data sets how stiff its trunk, branches and leaves are.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sway: f32,
}

/// Presses what covers the ground where the entity stands: a vertical capsule from its position up `height`, reaching `radius` on the ground. Blades bend away and flatten, standing again over their field's `recovery` after it passes (a trail behind a walker); copies of a mesh or model part the same way; snow and sand lying on a terrain (og.Weather) keep a track that fills in over four minutes. What a pusher floats above is not touched. Visual only, where the renderer can (RenderCapabilities.compute; elsewhere nothing): the simulation reads none of it. The 32 nearest the camera press.
#[og::component]
#[og::split(world3d, render3d)]
pub struct CoverPusher {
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

/// Grows no ground cover inside a box: no copy whose root stands in it and no blade (a house's floor, a paved yard, a slab or a road laid over a terrain). The box is centred on the entity and follows its whole world transform, turned and scaled with it, so a slab's own entity can carry it. A copy is kept out by its root on the ground, so the box reaches below the ground and above the floor. Moving one places the copies again. Visual only. The 16 clearings nearest the camera clear.
#[og::aliases(
    "no-grow zone, foliage blocker, clear the grass, keep plants off a floor, Unreal procedural foliage blocking volume, Unity detail exclusion, Unity tree exclusion"
)]
#[og::component]
pub struct CoverClearing {
    /// The box's full extents along the entity's own x, y and z, before its world scale. 0 on any axis: no clearing.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub size: Vector3,
}
