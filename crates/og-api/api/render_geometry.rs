#![og::part(render)]

/// Horizontal slices of one part, packed without gutters in equal cells from the top left, across then down, lowest slice first.
#[og::desc]
pub struct SpriteStackGeometryDesc {
    /// Whole atlas width in pixels, a multiple of cellWidth.
    pub width: u32,
    /// Whole atlas height in pixels, a multiple of cellHeight.
    pub height: u32,
    /// RGBA8, rows from the top, sRGB. Zero alpha leaves a hole; any other alpha fills a solid pixel.
    pub rgba: Uint8Array,
    /// Pixels along local +X (right) in each slice.
    pub cellWidth: u32,
    /// Pixels along local +Z (down the image) in each slice.
    pub cellHeight: u32,
    /// Number of slices along +Y. Omit to use all cells, or leave trailing cells unused.
    pub layers: Option<u32>,
    /// Width and depth of a pixel in world units.
    #[og::default(1)]
    pub pixelSize: f32,
    /// Thickness of a slice in world units. Defaults to pixelSize.
    pub layerHeight: Option<f32>,
}

/// Build a sprite stack once as a closed, flat-shaded surface with its origin at the bottom centre of the cell. Put each part on an og.Mesh with its own Transform and a white standardMaterial: vertex colours supply the artwork, with ordinary depth testing, lights and shadows. Share the geometry between instances. For 2D pixel art, aim an orthographic Camera at the XZ plane from above and orbit about Y; use DirectionalLight or PointLight. Free with og.render.destroyGeometry.
#[og::aliases("sprite stacking, slice atlas, voxel sprite, pixel art")]
#[og::returns("Refused for invalid dimensions, byte count, layer count or scale, an empty stack, more than 16,777,216 pixels in the selected layers or more than 262,144 exposed rectangles after merging adjacent faces of the same colour.")]
pub fn spriteStackGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// One part's atlas and scale.
    desc: SpriteStackGeometryDesc,
) -> Result<Geometry> {
}

/// Geometry from attribute arrays, as three.js BufferGeometry with its attributes set: one item per vertex in each array, triangles three indices each (or, with no indices, every three vertices).
/// Missing normals are computed, as three.js computeVertexNormals (area-weighted: shared vertices shade smooth, an unindexed geometry flat), split at creases sharper than `crease`; missing tangents are generated when a normal map needs them. An unindexed geometry whose vertex count is not a multiple of three has no triangles: it draws nothing as an og.Mesh and is a vertex set for og.Lines and og.Points.
#[og::desc]
pub struct BufferGeometryDesc {
    /// The vertex positions, x y z per vertex (three.js `position`); at least one vertex.
    pub positions: Float32Array,
    /// Unit normals, x y z per vertex; null computes them.
    pub normals: Option<Float32Array>,
    /// With normals null, the angle past which faces sharing a vertex shade apart (three.js toCreasedNormals): the vertex is copied once per side, so facets and cut edges read sharp. 0 smooths every shared vertex (computeVertexNormals). Creasing changes the vertex count and order.
    #[og::unit(rad)]
    #[og::min(0)]
    #[og::max(3.1416)]
    pub crease: f32,
    /// Texture coordinates, u v per vertex, v down the image (glTF's, as og-render's); null is 0 0.
    pub uvs: Option<Float32Array>,
    /// Linear vertex colours, r g b or r g b a per vertex, multiplied into the material's colour (three.js `color` with vertexColors); null is white.
    pub colors: Option<Float32Array>,
    /// Tangents, x y z w per vertex (glTF's: w the bitangent's sign); null generates them.
    pub tangents: Option<Float32Array>,
    /// Triangles, three vertex indices each, counter-clockwise seen from the front; null takes every three vertices as one.
    pub indices: Option<Uint32Array>,
    /// Whether og.render.updateGeometry may rewrite it (a mesh made each tick: water, a deforming terrain, a trail of geometry). A static geometry is refused there.
    pub dynamic: bool,
    /// Register it as a physics mesh too, so an og.Collider with it as `mesh` (shape trimesh or convex) collides with what is drawn; equivalent to og.physics.setMesh with its positions and indices. An update re-registers it.
    #[og::default(true)]
    pub physics: bool,
    /// Whether it is of rock, as og.render.rockGeometry's: an og.Mesh of it under SeamMode's auto, or a GroundCover's copies of it with `seam`, then run into the rocks and cliffs they touch as SeamMode's join does. An update keeps it.
    pub joins: bool,
}

/// What a geometry holds (og.render.geometryInfo).
pub struct GeometryInfo {
    /// Vertices.
    pub vertices: u32,
    /// Triangles.
    pub triangles: u32,
    /// The bounds' least corner in the geometry's own space, as three.js boundingBox.min.
    #[og::unit(m)]
    pub min: Vector3,
    /// The bounds' greatest corner.
    #[og::unit(m)]
    pub max: Vector3,
    /// How far above y = 0 its outline first reaches 85% of its widest on every bearing: set this deep into level ground (PlaceLayer.sink), a boulder shows no gap under its sides. For what lies on the ground; of a tree it is up in the crown.
    #[og::unit(m)]
    pub bed: f32,
    /// How far its outline reaches from the y axis (PlaceLayer.girth).
    #[og::unit(m)]
    pub girth: f32,
    /// Whether og.render.updateGeometry may rewrite it.
    pub dynamic: bool,
}

/// Make a geometry from attribute arrays (three.js BufferGeometry): procedural levels, 2D polygons, meshes a tool made. It draws as any geometry (og.Mesh), og.render.raycast tests it, and (desc.physics) it is a Collider.mesh at once. Free it with og.render.destroyGeometry.
#[og::returns(
    "Refused for an attribute whose length does not fit the vertex count, an index past the vertices, or a number that is not finite (the reason names the attribute)."
)]
pub fn bufferGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The attributes.
    desc: BufferGeometryDesc,
) -> Result<Geometry> {
}

/// Free a geometry made at run time (the og.render geometry calls): its vertices, its GPU buffers, its raycast BVH and its physics mesh. Its handle then names nothing and is never given to another geometry; updateGeometry and the other calls refuse it. Not in a snapshot: restoring one taken before the free does not bring it back, and an og.Mesh that names it then draws nothing. Call it between ticks, after despawning what draws or collides with it.
#[og::aliases("free geometry, dispose geometry, delete mesh, BufferGeometry.dispose")]
#[og::returns(
    "Refused for a geometry not made at run time (a loaded model's goes with its bundle: og.load.release) or one destroyed, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroyGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The geometry.
    geometry: Geometry,
) -> Result<Void> {
}

/// Rewrite a dynamic geometry's attributes in place (desc as og.render.bufferGeometry's, every attribute given again; `dynamic`, `physics` and `joins` keep their values from when it was made). The same vertex and index counts rewrite its GPU buffers in place; other counts reallocate them, which costs more and is fine now and then. Its physics mesh is re-registered (colliders made from it are rebuilt at the next step). Every og.Mesh, og.Lines and og.Points showing it changes.
#[og::returns(
    "Refused for a dead or static geometry, or attributes og.render.bufferGeometry refuses."
)]
pub fn updateGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// A geometry og.render.bufferGeometry made with dynamic true.
    geometry: Geometry,
    /// The new attributes.
    desc: BufferGeometryDesc,
) -> Result<Void> {
}

/// What a geometry's vertices carry for og.Wind and og.Season, as a cooked plant model's foliage does: og.procgen.plant's parts and result give every array and value. Give every part of one plant (its wood and its leaves) the same top and crown, so they bend as one.
#[og::desc]
pub struct GeometryFoliageDesc {
    /// Per vertex, the pivot its limb sways about and that limb's stiffness (0..1): px py pz stiffness, in the geometry's own space (PlantMeshPart.windPivot).
    pub pivots: Float32Array,
    /// Per vertex, the point its leaf hangs from and how much it flutters (0..1): ax ay az flutter (PlantMeshPart.windLeaf).
    pub anchors: Float32Array,
    /// Its triangles are leaves: they turn, brown and fall with the year (season) and fill the crown.
    pub leaves: bool,
    /// The plant's top in the geometry's own space: where the trunk's bend is full.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub top: f32,
    /// PlantMeshResult.crown, shared by the wood, leaves and every coarser level. Null for a plant without a crown.
    pub crown: Option<PlantCrown>,
    /// How its leaves follow the year (PlantMeshResult.leafSeason).
    pub season: LeafSeason,
    /// Of a mossy plant's wood, what moss makes of its vertex colour on the side away from the noon sun, over as much as their alpha says (PlantMeshResult.moss). Null: none.
    pub moss: Option<Color>,
}

/// Give a geometry foliage (desc), or take it away (null): copies an og.CoverMesh draws of it then sway with og.Wind and their leaves follow og.Season, as a cooked plant model's copies do. An og.Mesh draws it as before: only cooked models' clustered meshes sway and turn as og.Mesh. og.render.updateGeometry takes it away: set it again after.
#[og::aliases("procedural tree wind, sway a generated plant, seasonal leaves for a generated mesh")]
#[og::returns(
    "Refused for a dead geometry, or arrays that are not 4 numbers a vertex, a number that is not finite, or a stiffness or flutter past 0..1."
)]
pub fn setGeometryFoliage(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The geometry.
    geometry: Geometry,
    /// Its foliage; null takes it away.
    desc: Option<GeometryFoliageDesc>,
) -> Result<Void> {
}

/// A geometry's counts and bounds.
#[og::returns("Refused for a dead geometry.")]
pub fn geometryInfo(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Any geometry: made, a primitive or a loaded glTF's.
    geometry: Geometry,
) -> Result<GeometryInfo> {
}

/// A cylinder (or a truncated cone) along +Y centred at the origin, as three.js CylinderGeometry(radiusTop, radiusBottom, height, radialSegments, heightSegments, openEnded, thetaStart, thetaLength).
#[og::desc]
pub struct CylinderGeometryDesc {
    /// The radius at the top.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radiusTop: f32,
    /// The radius at the bottom.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radiusBottom: f32,
    /// Its extent along y.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Segments around.
    #[og::default(32)]
    #[og::min(3)]
    pub radialSegments: u32,
    /// Rows along the height.
    #[og::default(1)]
    #[og::min(1)]
    pub heightSegments: u32,
    /// Leave the ends open (no caps).
    pub openEnded: bool,
    /// Where the side starts around y, from +Z towards +X.
    #[og::unit(rad)]
    pub thetaStart: f32,
    /// How far around the side goes; 2 pi is whole.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub thetaLength: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A cone along +Y centred at the origin, its tip up, as three.js ConeGeometry(radius, height, radialSegments, heightSegments, openEnded).
#[og::desc]
pub struct ConeGeometryDesc {
    /// The base's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Its extent along y.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Segments around.
    #[og::default(32)]
    #[og::min(3)]
    pub radialSegments: u32,
    /// Rows along the height.
    #[og::default(1)]
    #[og::min(1)]
    pub heightSegments: u32,
    /// Leave the base open.
    pub openEnded: bool,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A capsule along +Y centred at the origin, as three.js CapsuleGeometry(radius, height, capSegments, radialSegments, heightSegments): a cylinder of `height` between two hemispheres, `height + 2 radius` long in all (an og.Collider capsule of halfHeight height / 2 and that radius matches it).
#[og::desc]
pub struct CapsuleGeometryDesc {
    /// The radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The straight middle's length.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// Rows in each hemisphere.
    #[og::default(4)]
    #[og::min(1)]
    pub capSegments: u32,
    /// Segments around.
    #[og::default(8)]
    #[og::min(3)]
    pub radialSegments: u32,
    /// Rows along the middle.
    #[og::default(1)]
    #[og::min(1)]
    pub heightSegments: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A torus in the xy plane around +Z, as three.js TorusGeometry(radius, tube, radialSegments, tubularSegments, arc).
#[og::desc]
pub struct TorusGeometryDesc {
    /// From the centre to the tube's centre.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The tube's radius.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub tube: f32,
    /// Segments around the tube.
    #[og::default(12)]
    #[og::min(2)]
    pub radialSegments: u32,
    /// Segments around the ring.
    #[og::default(48)]
    #[og::min(3)]
    pub tubularSegments: u32,
    /// How far around the ring goes.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub arc: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A flat ring in the xy plane facing +Z, as three.js RingGeometry(innerRadius, outerRadius, thetaSegments, phiSegments, thetaStart, thetaLength).
#[og::desc]
pub struct RingGeometryDesc {
    /// The hole's radius.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub innerRadius: f32,
    /// The ring's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub outerRadius: f32,
    /// Segments around.
    #[og::default(32)]
    #[og::min(3)]
    pub thetaSegments: u32,
    /// Rings from the inside out.
    #[og::default(1)]
    #[og::min(1)]
    pub phiSegments: u32,
    /// Where it starts, from +X towards +Y.
    #[og::unit(rad)]
    pub thetaStart: f32,
    /// How far around it goes.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub thetaLength: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A disc (or a sector) in the xy plane facing +Z, as three.js CircleGeometry(radius, segments, thetaStart, thetaLength): a 2D polygon's simplest shape.
#[og::desc]
pub struct CircleGeometryDesc {
    /// The radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Segments around.
    #[og::default(32)]
    #[og::min(3)]
    pub segments: u32,
    /// Where it starts, from +X towards +Y.
    #[og::unit(rad)]
    pub thetaStart: f32,
    /// How far around it goes.
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub thetaLength: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// A tube along a curve, as three.js TubeGeometry(curve, tubularSegments, radius, radialSegments, closed): its rings are evenly spaced along the curve's length (three.js getPointAt), u runs along it, v around. The curve is `path` when set (an og.path, whatever its kind, followed exactly: a scene's or a timeline's path becomes a tube), otherwise new CatmullRomCurve3(points, closed, 'centripetal') through `points`, which may come from anywhere: a rope's points, a spline a tool made.
#[og::desc]
pub struct TubeGeometryDesc {
    /// The points the curve passes through, in order (at least two), when `path` is 0.
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// A path (og.path.create, or a scene's `path` by og.path.find) the tube follows instead of the points: its own curve, kind and closed flag (`closed` is the path's then). 0 uses the points.
    pub path: Path,
    /// Segments along the tube.
    #[og::default(64)]
    #[og::min(1)]
    pub tubularSegments: u32,
    /// The tube's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Segments around it.
    #[og::default(8)]
    #[og::min(3)]
    pub radialSegments: u32,
    /// Join the last point back to the first.
    pub closed: bool,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
}

/// Make a cylinder geometry for og.Mesh (give its body a cylinder-like Collider: a capsule, a convex Collider.mesh of it, or the geometry itself). Free it with og.render.destroyGeometry.
pub fn cylinderGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radii, height and tessellation.
    desc: CylinderGeometryDesc,
) -> Result<Geometry> {
}

/// Make a cone geometry for og.Mesh. Physics can use it as a convex Collider.mesh. Free it with og.render.destroyGeometry.
pub fn coneGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius, height and tessellation.
    desc: ConeGeometryDesc,
) -> Result<Geometry> {
}

/// Make a capsule geometry for og.Mesh (its body's Collider is a capsule of the same radius and half the height). Free it with og.render.destroyGeometry.
pub fn capsuleGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius, length and tessellation.
    desc: CapsuleGeometryDesc,
) -> Result<Geometry> {
}

/// Make a torus geometry for og.Mesh. Physics can use it as a triangle-mesh Collider.mesh. Free it with og.render.destroyGeometry.
pub fn torusGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radii and tessellation.
    desc: TorusGeometryDesc,
) -> Result<Geometry> {
}

/// Make a ring geometry for og.Mesh (one-sided: give it a double-sided material to see it from behind). Free it with og.render.destroyGeometry.
pub fn ringGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radii and tessellation.
    desc: RingGeometryDesc,
) -> Result<Geometry> {
}

/// Make a circle geometry for og.Mesh (one-sided, as ringGeometry). Free it with og.render.destroyGeometry.
pub fn circleGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and tessellation.
    desc: CircleGeometryDesc,
) -> Result<Geometry> {
}

/// Make a tube along a curve through points for og.Mesh: pipes, cables, rails, a path shown as a ribbon of geometry. Physics can use it as a triangle-mesh Collider.mesh. Free it with og.render.destroyGeometry.
#[og::returns(
    "Refused for fewer than two points or a point that is not finite (without a path), or a path that is not alive."
)]
pub fn tubeGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The points, radius and tessellation.
    desc: TubeGeometryDesc,
) -> Result<Geometry> {
}
