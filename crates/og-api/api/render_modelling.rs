#![og::part(render)]

/// A shape as points, what og.Shape.extractPoints returns and what shapeGeometry, extrudeGeometry and sweepGeometry read: the outline, then each hole. A repeated closing point is dropped, as three.js drops it.
pub struct ShapePoints {
    /// The outline's points, in order.
    pub shape: List<Vector2>,
    /// Each hole's points, in order.
    pub holes: List<List<Vector2>>,
}

/// A flat shape with holes in the xy plane facing +Z, as three.js ShapeGeometry(shapes, curveSegments): triangulated by earcut (three.js's own port), the outline made clockwise and the holes counter-clockwise first, so its vertices and triangles are three.js's for the same shape. uvs are world x and y (v flipped to run down the image).
#[og::desc]
pub struct ShapeGeometryDesc {
    /// One og.Shape (an og.Path2 is a shape without holes), a list of them, the outline's points, or a list of ShapePoints (og.Shape.extractPoints; what an og.Shape crosses to the engine as). Without it, three.js's default triangle (0, 0.5), (-0.5, -0.5), (0.5, -0.5).
    pub shapes: Option<OneOf<Path2, OneOf<List<Path2>, OneOf<List<Vector2>, List<ShapePoints>>>>>,
    /// Points per curve when an og.Shape's curves are flattened (three.js extractPoints(curveSegments); an ellipse takes twice as many, a spline as many per point).
    #[og::default(12)]
    #[og::min(1)]
    pub curveSegments: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too (BufferGeometryDesc.physics).
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later (BufferGeometryDesc.dynamic).
    pub dynamic: bool,
}

/// Shapes pushed along +Z, or along a path, as three.js ExtrudeGeometry(shapes, options) with its option names and defaults: a closed solid, its lids from earcut and its walls ring by ring, rounded by a bevel of bevelSegments rings at each face. Unindexed as three.js's (every triangle its own vertices, flat normals), three.js's vertex order and counts; uvs from three.js's WorldUVGenerator (v flipped to run down the image).
#[og::desc]
pub struct ExtrudeGeometryDesc {
    /// One og.Shape, a list of them, the outline's points, or a list of ShapePoints (og.Shape.extractPoints). Without it, three.js's default square of side 1.
    pub shapes: Option<OneOf<Path2, OneOf<List<Path2>, OneOf<List<Vector2>, List<ShapePoints>>>>>,
    /// How far the shape is pushed along +Z (without extrudePath).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub depth: f32,
    /// Rings along the depth or the path.
    #[og::default(1)]
    #[og::min(1)]
    pub steps: u32,
    /// Round the edges of both faces.
    #[og::default(true)]
    pub bevelEnabled: bool,
    /// How far the bevel reaches beyond each face, along z.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(m)]
    pub bevelThickness: f32,
    /// How far the bevel reaches out from the outline. Null or unset, bevelThickness - 0.1, as three.js derives it (0.1 at the default thickness, 0 at a thickness of 0.1).
    #[og::unit(m)]
    pub bevelSize: Option<f32>,
    /// How far the bevel starts out from the outline.
    #[og::unit(m)]
    pub bevelOffset: f32,
    /// Rings in each bevel.
    #[og::default(3)]
    #[og::min(1)]
    pub bevelSegments: u32,
    /// Points per curve when an og.Shape's curves are flattened.
    #[og::default(12)]
    #[og::min(1)]
    pub curveSegments: u32,
    /// A path (og.path.create or og.path.find) to extrude along instead of +Z: the shape's x along the path's normal and y along its binormal (three.js's Frenet frames), steps rings evenly spaced along it. A path turns the bevel off, as three.js. 0 extrudes along +Z.
    pub extrudePath: Path,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// A profile turned round +Y, as three.js LatheGeometry(points, segments, phiStart, phiLength): vases, bottles, columns, wheels. three.js's vertices, indices and smooth normals; u round the axis, v along the profile (flipped to run down the image). A whole turn's seam meets exactly.
#[og::desc]
pub struct LatheGeometryDesc {
    /// The profile, x the distance from the axis and y the height, in order (at least two). Without it, three.js's default (0, -0.5), (0.5, 0), (0, 0.5).
    #[og::unit(m)]
    pub points: List<Vector2>,
    /// Segments round the axis.
    #[og::default(12)]
    #[og::min(1)]
    pub segments: u32,
    /// Where the turn starts, from +Z towards +X.
    #[og::unit(rad)]
    pub phiStart: f32,
    /// How far it turns; 2 pi is whole (clamped to it).
    #[og::default(6.283185307179586)]
    #[og::unit(rad)]
    pub phiLength: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// A polyhedron from vertices and faces, every face subdivided `detail` times and every vertex pushed onto the sphere of `radius`, as three.js PolyhedronGeometry(vertices, indices, radius, detail): unindexed, flat normals at detail 0 and the sphere's above, three.js's spherical uvs.
#[og::desc]
pub struct PolyhedronGeometryDesc {
    /// The corners, x y z each (three.js's flat array).
    pub vertices: List<f32>,
    /// The faces, three corner indices each, counter-clockwise seen from outside.
    pub indices: List<u32>,
    /// The sphere the vertices are pushed onto.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Subdivisions of each face: (detail + 1)² triangles a face.
    #[og::max(64)]
    pub detail: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// A rock as stone breaks, built by exact plane cuts (the fracture kernel's): a faceted ellipsoid blank cut to the anisotropic Voronoi cell of its centre (joints long across the bedding, short through it), flat beds top and bottom, stepped ledges notched out of its upper layers, chips of varied size off its edges, then tessellated linearly and roughened by noise squeezed across the bedding. Its facets shade sharp (normals split at `crease`). It rests at y 0 on its bottom bed, centred in x and z; uvs are a box projection in metres. The same desc gives the same bytes on every host.
#[og::desc]
pub struct RockGeometryDesc {
    /// The ellipsoid it is cut from: width, height and depth.
    #[og::default(1, 0.7, 0.9)]
    #[og::unit(m)]
    pub size: Vector3,
    /// Picks another rock of the same desc.
    #[og::default(1)]
    pub seed: u32,
    /// How square two sets of joints have cut it: 0 a blank worn round, 1 a block whose sides stand on its bedding and nearly square to each other, as bedded rock breaks out of a ledge (og.procgen.outcrop). Its facets and chips then only take its corners.
    #[og::min(0)]
    #[og::max(1)]
    pub jointed: f32,
    /// Voronoi neighbours round its centre: the joint faces it may have.
    #[og::default(14)]
    #[og::max(64)]
    pub facets: u32,
    /// How much shorter the Voronoi cells are through the bedding than across it: 0 isotropic, 0.8 slabby.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    pub anisotropy: f32,
    /// How far the bedding tilts against the blank's own axes: the rock rests on its bottom bed, so this leans its shape, joints and ledges against the level layers.
    #[og::default(0.15)]
    #[og::unit(rad)]
    pub dip: f32,
    /// The azimuth the bedding dips toward.
    #[og::unit(rad)]
    pub strike: f32,
    /// Stepped ledges notched out of its upper layers.
    #[og::default(2)]
    #[og::max(8)]
    pub ledges: u32,
    /// How far the deepest ledge cuts in, as a share of its width.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    pub ledgeDepth: f32,
    /// Chips taken off its edges and corners, their sizes over a power law.
    #[og::default(10)]
    #[og::max(64)]
    pub chips: u32,
    /// The largest chip, as a share of its least size.
    #[og::default(0.18)]
    #[og::min(0)]
    #[og::max(1)]
    pub chipSize: f32,
    /// The bedding noise's height, as a share of its least size.
    #[og::default(0.025)]
    #[og::min(0)]
    #[og::max(1)]
    pub relief: f32,
    /// Linear tessellation levels under the noise, four times the triangles each.
    #[og::default(3)]
    #[og::max(5)]
    pub detail: u32,
    /// Faces meeting at more than this shade apart.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    pub crease: f32,
    /// How far moss has grown over it (0..1): over what looks up first, in patches, as vertex colours that darken and green its material's. 0.6: a stone of a wood's floor.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub moss: f32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// A regular solid, as three.js IcosahedronGeometry, DodecahedronGeometry, OctahedronGeometry and TetrahedronGeometry(radius, detail): PolyhedronGeometryDesc with the solid's own vertices and faces. An icosahedron at detail 2 or more is a sphere with even triangles.
#[og::desc]
pub struct SolidGeometryDesc {
    /// The radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Subdivisions of each face.
    #[og::max(64)]
    pub detail: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// A value at a fraction of a sweep's path: linear between keys, held before the first and past the last.
pub struct SweepKey {
    /// The fraction of the path's length, 0 to 1.
    #[og::unit(ratio)]
    pub t: f32,
    /// The value there.
    pub value: f32,
}

/// A section swept along a path, scaled and twisted over it: horns, tusks, handles, blades, tapered pipes, twisted columns (img2threejs's tapered sweep; three.js has no class for it). The section's x lies along the path's normal and y along its binormal (three.js's Frenet frames), rings evenly spaced along the path's length; u runs along the path, v round the section (flipped to run down the image), the sides smooth. An open path's ends are capped.
#[og::desc]
pub struct SweepGeometryDesc {
    /// The section's outline: an og.Shape or og.Path2 (flattened by curveSegments; holes are not swept), its points, at least three, either winding, or a ShapePoints (its holes are not swept).
    pub section: Option<OneOf<Path2, OneOf<List<Vector2>, ShapePoints>>>,
    /// The path (og.path.create or og.path.find).
    pub path: Path,
    /// Rings along the path, less one.
    #[og::default(64)]
    #[og::min(1)]
    pub steps: u32,
    /// The section's scale over the path (none: 1 throughout). A horn: [{ t: 0, value: 1 }, { t: 1, value: 0.05 }].
    pub scale: List<SweepKey>,
    /// The section's turn round the path over its length, in radians (none: 0).
    pub twist: List<SweepKey>,
    /// Close the ends of an open path.
    #[og::default(true)]
    pub caps: bool,
    /// Points per curve when an og.Shape section is flattened.
    #[og::default(12)]
    #[og::min(1)]
    pub curveSegments: u32,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// The world axis a part is mirrored along, after its placement.
pub enum MirrorAxis {
    /// Not mirrored.
    none,
    /// x negated: the mirror image across the yz plane.
    x,
    /// y negated: across the xz plane.
    y,
    /// z negated: across the xy plane.
    z,
}

/// A geometry placed as an Object3D is (scale, then rotate, then move), then mirrored: one part of og.render.mergeGeometries or an operand of og.render.csgGeometry.
#[og::desc]
pub struct GeometryPart {
    /// Any geometry: made, a primitive or a loaded glTF's.
    pub geometry: Geometry,
    /// Where it goes.
    #[og::unit(m)]
    pub position: Vector3,
    /// How it turns.
    pub quaternion: Quaternion,
    /// Its scale (a negative component mirrors it as `mirror` does).
    #[og::default(1, 1, 1)]
    pub scale: Vector3,
    /// Mirror it along a world axis after placing it: a symmetric prop is one half twice, the second mirrored.
    pub mirror: MirrorAxis,
}

/// A boolean operation on two solids.
pub enum CsgOp {
    /// Everything in either: a + b.
    union,
    /// What of a is not in b: a - b (holes, notches, a dice's pips).
    subtract,
    /// What is in both.
    intersect,
}

/// Two closed geometries combined by a boolean operation, each placed first: a box with a hole bored through it, a dice, a window cut in a wall. The result is closed when both are (every edge shared by two triangles, wound opposite), every piece keeps its source's normals, uvs and colours (b's turned inside out where it is subtracted). Where a plane side or an edge crossing is decided, the decision is exact (Shewchuk's predicates), so every host makes the same cuts; faces that coincide keep one copy or none, as the operation says.
#[og::desc]
pub struct CsgGeometryDesc {
    /// The operation.
    pub op: CsgOp,
    /// The first operand.
    pub a: GeometryPart,
    /// The second operand.
    pub b: GeometryPart,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// Geometries placed and merged into one, as three.js BufferGeometryUtils.mergeGeometries after applying each part's matrix: a prop of parts drawn in one draw, a mirrored half, an array (the same part at several placements). Normals follow each placement; a mirrored part turns its triangles so they still face out. Vertex colours are kept when any part has them.
#[og::desc]
pub struct MergeGeometriesDesc {
    /// The parts, in order (at least one).
    pub parts: List<GeometryPart>,
    /// How many times a texture repeats across it, along u and v: its UVs scaled by uvRepeat (three.js texture.repeat, here on the geometry; material textures sample with repeat wrapping).
    #[og::default(1, 1)]
    pub uvRepeat: Vector2,
    /// Register it as a physics mesh too.
    #[og::default(true)]
    pub physics: bool,
    /// Whether og.render.updateGeometry may rewrite it later.
    pub dynamic: bool,
}

/// Make a flat shape for og.Mesh (one-sided, as circleGeometry): an og.Shape with holes, or a points array. Physics can use it as a triangle-mesh Collider.mesh. Free it with og.render.destroyGeometry.
#[og::custom]
#[og::returns("Refused for a shape whose points are not finite or that triangulates to nothing.")]
pub fn shapeGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The shapes and their tessellation.
    desc: ShapeGeometryDesc,
) -> Result<Geometry> {
}

/// Make an extruded solid for og.Mesh: a three.js extrusion is a paste (`og.render.extrudeGeometry(world, { shapes: shape, depth: 0.2, bevelEnabled: true })`). Gears, signs, keys, logos, cookie cutters; along a path, a rail or a moulding. Free it with og.render.destroyGeometry.
#[og::custom]
#[og::returns(
    "Refused for a shape whose points are not finite or that triangulates to nothing, or an extrudePath that is not alive."
)]
pub fn extrudeGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The shapes, depth, bevel and path.
    desc: ExtrudeGeometryDesc,
) -> Result<Geometry> {
}

/// Make a solid of revolution for og.Mesh: a profile turned round +Y. Free it with og.render.destroyGeometry.
#[og::returns("Refused for fewer than two points or one that is not finite.")]
pub fn latheGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The profile and the turn.
    desc: LatheGeometryDesc,
) -> Result<Geometry> {
}

/// Make a polyhedron from vertices and faces for og.Mesh, subdivided onto a sphere. Free it with og.render.destroyGeometry.
#[og::returns(
    "Refused for no faces, an index past the vertices, or a count that is not a multiple of three."
)]
pub fn polyhedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The vertices, faces, radius and detail.
    desc: PolyhedronGeometryDesc,
) -> Result<Geometry> {
}

/// Make an icosahedron (twenty faces) for og.Mesh; with detail, a geodesic sphere. Free it with og.render.destroyGeometry.
pub fn icosahedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and detail.
    desc: SolidGeometryDesc,
) -> Result<Geometry> {
}

/// Make a dodecahedron (twelve pentagons, thirty-six triangles) for og.Mesh. Free it with og.render.destroyGeometry.
pub fn dodecahedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and detail.
    desc: SolidGeometryDesc,
) -> Result<Geometry> {
}

/// Make an octahedron (eight faces) for og.Mesh. Free it with og.render.destroyGeometry.
pub fn octahedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and detail.
    desc: SolidGeometryDesc,
) -> Result<Geometry> {
}

/// Make a tetrahedron (four faces) for og.Mesh. Free it with og.render.destroyGeometry.
pub fn tetrahedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and detail.
    desc: SolidGeometryDesc,
) -> Result<Geometry> {
}

/// Make a rock for og.Mesh: planar joints, bedding ledges and chipped edges, never a sphere. Free it with og.render.destroyGeometry.
#[og::aliases("rock, boulder, stone, crag, scree, cliff block, procedural rock")]
#[og::returns("Refused for a size that is not positive or planes that keep nothing.")]
pub fn rockGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its size, joints, ledges, chips and relief.
    desc: RockGeometryDesc,
) -> Result<Geometry> {
}

/// Make a section swept along a path for og.Mesh, tapered and twisted by keys. Free it with og.render.destroyGeometry.
#[og::custom]
#[og::returns(
    "Refused for a path that is not alive, a section of fewer than three points or of no area, or a value that is not finite."
)]
pub fn sweepGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The section, path, keys and caps.
    desc: SweepGeometryDesc,
) -> Result<Geometry> {
}

/// Make the union, difference or intersection of two placed geometries for og.Mesh. Chain calls for more operands (a cube minus six spheres is six calls); each result is a geometry like any other. Free it with og.render.destroyGeometry.
#[og::returns(
    "Refused for a dead geometry, a placement with a zero scale, or a position that is not finite."
)]
pub fn csgGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The operation and its operands.
    desc: CsgGeometryDesc,
) -> Result<Geometry> {
}

/// Make one geometry of several placed ones for og.Mesh: one draw instead of many, mirrored halves, arrays. Free it with og.render.destroyGeometry.
#[og::returns("Refused for no parts, a dead geometry, or a placement with a zero scale.")]
pub fn mergeGeometries(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The parts and their placements.
    desc: MergeGeometriesDesc,
) -> Result<Geometry> {
}

/// How a line set's points join, as three.js's three line objects.
pub enum LineMode {
    /// One polyline through every point, as three.js Line.
    strip,
    /// Pairs of points, each its own segment, as three.js LineSegments.
    segments,
    /// A polyline closed back to its first point, as three.js LineLoop.
    r#loop,
}

/// A LineMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = LineMode)]
pub struct LineMode;

/// Lines through points, drawn this frame only (immediate mode, as og.render.sprite): submit them every tick they should show. three.js Line, LineSegments and LineLoop with a LineBasicMaterial or LineDashedMaterial, but any width (each segment is a quad in screen space with a feathered edge; WebGPU has no line width).
/// World lines are drawn in the scene after the transparent meshes and particles, exposed, bloomed and tone mapped with it; screen lines over the finished frame, after every post effect and under the UI.
#[og::desc]
pub struct LinesDesc {
    /// The points, in order: world positions, or with screen CSS pixels from the top left of the play surface with y down (z ignored).
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// Per point linear colours, blended along each segment (three.js vertexColors); empty is `color` for all.
    pub colors: List<Color>,
    /// The linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// How the points join.
    pub mode: LineMode,
    /// The width: CSS pixels, or world units with worldUnits.
    #[og::default(1)]
    #[og::min(0)]
    pub width: f32,
    /// Measure width in world units (a line that thins with distance) instead of CSS pixels (as wide at any distance).
    pub worldUnits: bool,
    /// Hidden behind nearer geometry, as three.js Material.depthTest; false draws it over the scene. Screen lines are never depth tested.
    #[og::default(true)]
    pub depthTest: bool,
    /// Draw in screen space over the finished frame: points in CSS pixels, width in CSS pixels.
    pub screen: bool,
    /// Dashes, as three.js LineDashedMaterial: dashSize on, gapSize off, along the line from its first point.
    pub dashed: bool,
    /// A dash's length: world units (CSS pixels for screen lines).
    #[og::default(3)]
    #[og::min(0)]
    pub dashSize: f32,
    /// A gap's length.
    #[og::default(1)]
    #[og::min(0)]
    pub gapSize: f32,
}

/// Draw lines this frame. Systems and commands may call it; the list is cleared at every tick, so submit them every tick they should show (og.Lines keeps a static set).
#[og::returns(
    "Refused for fewer than two points or a colours list whose length is not the points'."
)]
pub fn lines(
    /// The world whose renderer draws them.
    world: World,
    /// The points and the look.
    desc: LinesDesc,
) -> Result<Void> {
}

/// A point cloud drawn this frame only (immediate mode), as three.js Points with a PointsMaterial: a square per point facing the camera. Submit it every tick it should show (og.Points keeps a static set).
#[og::desc]
pub struct PointsDesc {
    /// The positions: world, or with screen CSS pixels from the top left, y down.
    #[og::unit(m)]
    pub points: List<Vector3>,
    /// Per point linear colours; empty is `color` for all.
    pub colors: List<Color>,
    /// The linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The side of each square: world units with sizeAttenuation, else CSS pixels.
    #[og::default(1)]
    #[og::min(0)]
    pub size: f32,
    /// Size in world units, smaller with distance, as three.js PointsMaterial.sizeAttenuation; false keeps every point `size` CSS pixels.
    #[og::default(true)]
    pub sizeAttenuation: bool,
    /// Hidden behind nearer geometry; false draws them over the scene.
    #[og::default(true)]
    pub depthTest: bool,
    /// Draw in screen space over the finished frame, positions and size in CSS pixels.
    pub screen: bool,
}

/// Draw a point cloud this frame. Systems and commands may call it; the list is cleared at every tick.
#[og::returns("Refused for a colours list whose length is not the points'.")]
pub fn points(
    /// The world whose renderer draws it.
    world: World,
    /// The positions and the look.
    desc: PointsDesc,
) -> Result<Void> {
}

/// Draws a geometry's vertices as lines at the entity's MatrixWorld, every frame (three.js Line, LineSegments or LineLoop over a BufferGeometry): a static set of lines kept as data, a level's outline, a track, a constellation. The vertices are taken in order (the geometry's indices are not read), with its vertex colours times color.
#[og::component]
pub struct Lines {
    /// The vertices (og.render.bufferGeometry: an unindexed one of any count).
    pub geometry: Geometry,
    /// How the vertices join.
    pub mode: LineMode,
    /// The linear colour, times the vertex colours (white without the attribute): the light it gives off, exposed with the scene, in the frame's unit of light (1 is 28 571 cd/m²; og.PointLight.intensity has a night's magnitudes).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// CSS pixels, or world units with worldUnits.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub width: f32,
    /// Width in world units.
    pub worldUnits: bool,
    /// Hidden behind nearer geometry.
    #[og::default(true)]
    pub depthTest: bool,
    /// Dashes' length in world units along the line; 0 is solid (three.js LineDashedMaterial.dashSize).
    #[og::min(0)]
    pub dashSize: f32,
    /// Gaps' length between dashes.
    #[og::default(1)]
    #[og::min(0)]
    pub gapSize: f32,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: drawn by every camera whose mask shares a bit with it (og.Camera, og.CameraView, og.Mirror).
    #[og::default(1)]
    pub layers: u32,
}

/// Draws a geometry's vertices as a point cloud at the entity's MatrixWorld, every frame (three.js Points over a BufferGeometry): star fields, scanned surfaces, sparse markers kept as data. Vertex colours times color.
#[og::component]
pub struct Points {
    /// The vertices.
    pub geometry: Geometry,
    /// The linear colour, times the vertex colours (white without the attribute): the light it gives off, exposed with the scene, in the frame's unit of light (1 is 28 571 cd/m²; og.PointLight.intensity has a night's magnitudes).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub opacity: f32,
    /// World units with sizeAttenuation, else CSS pixels.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub size: f32,
    /// Size in world units, smaller with distance.
    #[og::default(true)]
    pub sizeAttenuation: bool,
    /// Hidden behind nearer geometry.
    #[og::default(true)]
    pub depthTest: bool,
    /// Whether it is drawn.
    #[og::default(true)]
    pub visible: bool,
    /// Three.js layers, as Mesh.layers: drawn by every camera whose mask shares a bit with it (og.Camera, og.CameraView, og.Mirror).
    #[og::default(1)]
    pub layers: u32,
}

/// Which meshes og.render.raycast tests, as three.js Raycaster's near, far and layers.
#[og::desc]
pub struct RaycastGeometryDesc {
    /// How far the ray reaches (three.js Raycaster.far); 0 is unbounded.
    #[og::min(0)]
    #[og::unit(m)]
    pub maxDistance: f32,
    /// Answer only the nearest hit (cheaper: the BVH stops early).
    pub first: bool,
    /// A bit mask of the layers tested, as three.js Raycaster.layers: an og.Mesh or og.Model is tested when its own layers (Mesh.layers, Model.layers, 1 by default) share a bit with it, so the default tests every mesh on layer 0.
    #[og::default(1)]
    pub layers: u32,
    /// Test meshes whose visible is false too.
    pub invisible: bool,
}

/// Where a ray meets a drawn triangle, as three.js Raycaster's intersection.
pub struct GeometryHit {
    /// The og.Mesh's or og.Model's entity.
    pub entity: Entity,
    /// The geometry hit.
    pub geometry: Geometry,
    /// From the ray's origin along its normalised direction.
    #[og::unit(m)]
    pub distance: f32,
    /// Where, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// The triangle's face normal in world space (its front side, counter-clockwise), unit length.
    pub normal: Vector3,
    /// The texture coordinates there, interpolated.
    pub uv: Vector2,
    /// The triangle's index in the geometry, as three.js faceIndex.
    pub faceIndex: u32,
}

/// Every drawn triangle a ray crosses, nearest first, as three.js Raycaster.intersectObjects: what is drawn, not the colliders (og.physics.castRay answers those). It tests og.Mesh and og.Model entities at their world transforms through a BVH per geometry (a cooked model brings its own unless its `raycast` is false; any other is built by the first ray that meets the geometry's box after it is made or updated, about a second for a million triangles), both faces of each triangle, skinned models in their bind pose. Read the world as of the call; inside a system, its transforms as earlier systems left them.
#[og::returns("Refused for a zero or non-finite direction.")]
pub fn raycast(
    /// The world asked.
    world: World,
    /// The ray; its direction need not be normalised and must not be zero.
    ray: Ray,
    /// Reach, nearest only and layers.
    desc: RaycastGeometryDesc,
) -> Result<List<GeometryHit>> {
}

/// The 2D light reaching a point, for game rules: the sum of every og.Light2D whose layers share a bit with `layers`, each its color times intensity times its falloff (and a spot's cone), blocked when castShadows and an og.Occluder2D on its layers stands between it and the point (not one holding the point or the light). Ambient light is not included. Read at world transforms as of the call.
/// The same bits on every host (og-core's deterministic math, never the GPU), so a system may store it. Inside a system, declare reads of og.Light2D, og.Occluder2D, og.Transform and og.Parent.
#[og::aliases(
    "is the player lit, standing in the dark, side-view stealth game, light level at a point, 2D light probe"
)]
#[og::returns("Refused for a non-finite point, or inside a system that did not declare the reads.")]
pub fn light2dAt(
    /// The world asked.
    world: World,
    /// The point in the 2D plane, in world units.
    point: Vector2,
    /// The light layers the point is on, a bit per layer as og.LightMask2D.layers.
    #[og::default(1)]
    layers: u32,
) -> Result<Color> {
}
