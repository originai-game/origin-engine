//! Hair and fur on an animated triangle surface. A Groom is a visual TypeScript value like Shape, not simulation state. Recreate it on world reset. Pass its geometry to og.render.bufferGeometry once, then og.render.updateGeometry after stepping. Use a double-sided material with hair and vertex colours.
#![og::module(groom, place = root, core(Groom, GroomDesc, GroomStep))]

/// How to grow a coat. The scalp, guide curves and all motion are in the same space, in metres. The scalp triangles face outwards.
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
    /// How far the tips gather around their nearest guide (0 to 1).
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
    /// Optional density per scalp vertex. Zero excludes a region.
    pub density: Option<Float32Array>,
    /// Authored roots in guide order: triangle number, weight of its second vertex, weight of its third. Omit to sample by density. Visible hairs always sample the painted surface.
    pub roots: Option<Float32Array>,
    /// Guide rest edges in each triangle's local frame (edge, across, outward), xyz per segment in guide order. Overrides length, comb and curl.
    pub edges: Option<Float32Array>,
    /// Resistance to bending away from the groomed shape (0 to 1).
    #[og::default(0.25)]
    pub stiffness: f32,
    /// Velocity lost per second as a drag coefficient.
    #[og::default(5)]
    pub drag: f32,
    /// Minimum separation of different guides' moving nodes. Zero disables self contact.
    pub separation: f32,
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

/// Inputs for one tick, all in the space of the surface vertices.
#[og::desc]
pub struct GroomStep {
    /// New scalp positions with the original indexing. Omit to keep the last surface.
    pub positions: Option<Float32Array>,
    /// Acceleration, default (0, -9.81, 0).
    pub gravity: Option<Vector3>,
    /// Air velocity in metres per second.
    pub wind: Option<Vector3>,
    /// Head, shoulders and other obstacles.
    pub capsules: List<GroomCapsule>,
}

/// A coat with fixed barycentric roots. Render buffers are reused and updated in place.
pub trait Groom {
    /// Guide positions as packed xyz from root to tip, segments + 1 points per curve. Read only.
    #[og::prop]
    #[og::host(false)]
    const guides: Float32Array;
    /// Return to the bound rest pose and discard velocity, e.g. after teleporting.
    #[og::host(false)]
    fn reset(
        /// Optional new surface positions.
        #[og::optional]
        positions: Option<Float32Array>,
    );
    /// Advance guides with pinned roots, length and shape constraints, drag and contact.
    #[og::host(false)]
    fn step(
        /// Time in seconds, positive and at most 0.1.
        dt: f32,
        /// Surface motion and forces.
        input: GroomStep,
    );
    /// Tapered ribbons oriented toward the eye. This does not advance dynamics.
    #[og::host(false)]
    fn geometry(
        /// Eye position in the space of the coat.
        eye: Vector3,
    ) -> BufferGeometryDesc;
}

/// Build a coat on an indexed scalp or a triangle soup. The surface's linear RGB or RGBA vertex colours tint the hairs at their roots (alpha is ignored).
pub trait GroomClass {
    /// One visual coat per name per world. The first call builds it. Call reset after og.WorldRestored, or pass a new name for a different style.
    #[og::host(false)]
    fn forWorld(
        /// The owning session.
        world: World,
        /// Stable coat name within the session.
        name: String,
        /// Rest surface.
        scalp: BufferGeometryDesc,
        /// Growth parameters.
        desc: GroomDesc,
    ) -> Groom;
    /// Throws for invalid geometry, counts or styling.
    #[og::host(false)]
    fn new(
        /// Positions and optional indices of the growth surface.
        scalp: BufferGeometryDesc,
        /// Styling and simulation parameters.
        desc: GroomDesc,
    ) -> Groom;
}

/// Hair or fur: `new og.Groom(scalp, { length: 0.12 })`.
#[og::value]
pub const Groom: GroomClass = value;
