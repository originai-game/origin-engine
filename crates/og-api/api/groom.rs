//! Hair and fur on an animated triangle surface. og.groom.create grows a coat and gives a Geometry: put it on an og.Mesh with a double-sided material that has hair, and call og.groom.step each tick. The renderer draws the strands around the simulated guides and turns them towards the eye.
//! A coat is for looks: it is not world state, so no snapshot carries it. Call og.groom.reset after og.WorldRestored.
#![og::module(groom, core(create, step, GroomDesc, GroomStep, GroomSkin))]

/// How to grow a coat. The scalp, guide curves and all motion are in the same space, in metres. The scalp triangles face outwards. Hair lies on the skin that triangles join to its root's (vertices in the same place count as one) and passes through any other: join a patch it grows from to the head with triangles of density 0.
#[og::desc]
pub struct GroomDesc {
    /// Stable distribution of roots, lengths and flyaways.
    #[og::default(1)]
    pub seed: u32,
    /// Number of simulated curves.
    #[og::default(96)]
    pub guides: u32,
    /// Number of visible hairs.
    #[og::default(2048)]
    pub strands: u32,
    /// Edges along each guide and visible hair.
    #[og::default(12)]
    pub segments: u32,
    /// Uncut length before variation.
    #[og::default(0.15)]
    pub length: f32,
    /// Diameter at the root.
    #[og::default(0.001)]
    pub width: f32,
    /// How far the tips gather into a lock around their nearest guide (0 to 1): less the nearer a hair is to the next lock, so that no skin shows between them; at 1 every tip reaches its guide's.
    #[og::default(0.45)]
    pub clump: f32,
    /// Helix radius in metres.
    pub curl: f32,
    /// Turns of curl per strand.
    #[og::default(2)]
    pub turns: f32,
    /// Lay along this direction, growing out of the surface first. Null grows straight out.
    pub comb: Option<Vector3>,
    /// Painted lay in scalp space, xyz per vertex. Overrides comb. Zero grows along the surface normal.
    pub flow: Option<Float32Array>,
    /// Positive length multiplier per vertex. Sampled at each guide root, before curl. Explicit edges override it.
    pub lengths: Option<Float32Array>,
    /// Colour of the hairs' tips, linear r g b per scalp vertex: agouti fur, dark guard hairs, bleached ends. Hairs differ at random in how light they are, each the same at its root and its tip. Omit for hairs of one colour.
    pub tipColors: Option<Float32Array>,
    /// Where along a hair its root's colour starts to turn into that of tipColors, which it reaches at its end (0 is the root, below 1). Unused without tipColors.
    #[og::default(0.5)]
    pub tipStart: f32,
    /// Optional density per scalp vertex. Zero excludes a region.
    pub density: Option<Float32Array>,
    /// Authored roots in guide order: triangle number, weight of its second vertex, weight of its third. Omit to sample by density. Visible hairs always sample the painted surface.
    pub roots: Option<Float32Array>,
    /// Guide rest edges in each triangle's local frame (edge, across, outward), xyz per segment in guide order. Overrides length, comb and curl.
    pub edges: Option<Float32Array>,
    /// How a hair resists bending out of its groomed shape under its own weight,
    /// wind and motion: 0 hangs limp, 0.25 bends as a human hair of its length
    /// does (2 cm stand, 7 cm droop, 20 cm hang), 1 keeps its shape.
    #[og::default(0.25)]
    pub stiffness: f32,
    /// Velocity lost per second as a drag coefficient.
    #[og::default(5)]
    pub drag: f32,
    /// Minimum separation of different guides' moving nodes. Zero disables self contact.
    pub separation: f32,
    /// Which way gravity pulled while the shape was combed, in the space of the surface vertices, usually (0, -9.81, 0); only its direction counts. With the head upright the hair then hangs close to that shape. Of a 32 cm arch in 8 segments the tip strays 5 mm at stiffness 0.7 and 28 mm at 0.25, in 16 segments 26 and 104: use about 8 to hold a shape. The hold fades as the head tips (at 0.7, 39 mm at 5 degrees and 104 at 10) and is gone on its side, where the hair falls freely. Omit for the shape the hair would have without weight: it sags out of it.
    pub hang: Option<Vector3>,
    /// Hold the tips where the guides are groomed to end, over the scalp there: hair drawn back into a tie or a bun. Grow what hangs from the tie as a coat of its own. With clump 1 every hair ends at its guide's tip.
    pub tied: bool,
}

/// A solid capsule. Equal endpoints give a sphere.
pub struct GroomCapsule {
    /// First endpoint.
    pub a: Vector3,
    /// Second endpoint.
    pub b: Vector3,
    /// Radius in metres.
    pub radius: f32,
}

/// The skin of an animated model a scalp lies on.
pub struct GroomSkin {
    /// The entity with the og.Model and its og.Skeleton.
    pub entity: Entity,
    /// Zero-based primitive in the model asset.
    pub primitive: u32,
}

/// Inputs for one tick.
#[og::desc]
pub struct GroomStep {
    /// The entity the coat's og.Mesh is on, e.g. one that og.BoneAttachment holds on a head. With it gravity, wind and capsules are in the world, the coat blows in the world's air (og.Wind with og.Weather's, and every og.WindMotor in reach) and swings as the entity moves and turns. It goes along as it hangs, and swings on, where the entity or what it is under is moved by og.render.snap or past RenderSettings.snapDistance, and where the pose it is held by is cut: a clip sought, or a change of clip or graph state without a fade. Omit to give them in the space of the surface vertices, which then stands still.
    pub entity: Option<Entity>,
    /// New scalp positions with the original indexing, in the space of the surface vertices. Omit to keep the last surface.
    pub positions: Option<Float32Array>,
    /// Instead of positions: the engine moves the scalp with this skin, as joints and blendshapes last posed it: this tick's pose in a late system (SystemDesc.phase), the tick before's in an update system, where the hair would trail a fast head. Give the scalp to og.groom.create where it lies on the model as authored, in the model's space; it needs no vertex or joint in common with it, only to lie on it. With entity, its og.Mesh is best on a child of the model that does not move by itself. A skin not loaded or not posed yet leaves the scalp where it is. Declare read access to og.Model and og.Skeleton.
    pub skin: Option<GroomSkin>,
    /// Acceleration, default (0, -9.81, 0).
    pub gravity: Option<Vector3>,
    /// Air velocity in metres per second, added to the world's with an entity.
    pub wind: Option<Vector3>,
    /// Head, shoulders and other obstacles, in the same order each tick: each goes from its last place to this one, and hair it crosses on the way is caught.
    pub capsules: List<GroomCapsule>,
}

/// Grow a coat at rest on an indexed scalp or a triangle soup. The surface's linear RGB or RGBA vertex colours tint the hairs at their roots (alpha is ignored). Free it with og.render.destroyGeometry.
#[og::aliases("hair, fur, strands, coat, mane")]
#[og::returns("Refused for an invalid scalp, count or style (the reason names it).")]
pub fn create(
    /// The world whose renderer owns the coat.
    world: World,
    /// Rest surface: its positions, indices and colors. The coat lies on all of it and hangs free past its edge: for long hair give the whole head, with a density of zero where none grows.
    scalp: BufferGeometryDesc,
    /// Growth parameters.
    desc: GroomDesc,
) -> Result<Geometry> {
}

/// Advance the guides with pinned roots, length and shape constraints, drag and contact. The coat lies on its own scalp; capsules are for what lies past the scalp, e.g. a neck, shoulders or a hand. A refusal changes nothing.
#[og::returns("Refused for a geometry og.groom.create did not make, or inputs that are not finite.")]
pub fn step(
    /// The world whose renderer owns the coat.
    world: World,
    /// The coat.
    geometry: Geometry,
    /// Time in seconds, positive and at most 0.1.
    dt: f32,
    /// Surface motion and forces.
    input: GroomStep,
) -> Result<Void> {
}

/// Return to the rest pose on the surface and discard velocity, e.g. after og.WorldRestored or for a character that respawns.
#[og::returns("Refused for a geometry og.groom.create did not make, or positions that do not fit its scalp.")]
pub fn reset(
    /// The world whose renderer owns the coat.
    world: World,
    /// The coat.
    geometry: Geometry,
    /// New surface positions; null keeps the last ones.
    #[og::optional]
    positions: Option<Float32Array>,
) -> Result<Void> {
}

/// The guides' points as packed xyz from root to tip, segments + 1 points per curve: for tools and tests, not for game rules.
#[og::returns("Refused for a geometry og.groom.create did not make.")]
pub fn guides(
    /// The world whose renderer owns the coat.
    world: World,
    /// The coat.
    geometry: Geometry,
) -> Result<Float32Array> {
}
