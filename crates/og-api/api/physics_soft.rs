#![og::part(physics)]

/// A garment: what its model says it is made of. A cloth: cotton.
pub const FABRIC_OWN: u32 = 0;
/// Plain cotton, sample C5 (Kuijpers, Manchester, 2017, tables 3.1 and 5.1, appendix 7).
pub const FABRIC_COTTON: u32 = 1;
/// Finished denim (Soni, Kolhatkar & Laddha, Fiber Fabric & Fashion Research Journal 1(2), 2021, tables 2 and 3). One value for warp and weft.
pub const FABRIC_DENIM: u32 = 2;
/// Single jersey cotton knit (Ramaiah, Radhalakshmi & Nachane, fibre2fashion 5963, sample A, tables 2 and 3). One value for both ways.
pub const FABRIC_JERSEY: u32 = 3;
/// Silk, sample S2 (Kuijpers, Manchester, 2017, tables 3.1 and 5.1, appendix 7).
pub const FABRIC_SILK: u32 = 4;
/// Cowhide 1.2 mm thick, the mean of nine (Roh, Journal of Engineered Fibers and Fabrics 15, 2020, doi 10.1177/1558925020968825, table 3, CC BY 4.0). Its friction is an estimate.
pub const FABRIC_LEATHER: u32 = 5;
/// Soft rubber sheet, estimated from 1 mm thickness, 2 MPa Young's modulus and 1100 kg/m³ density. No measurements.
pub const FABRIC_RUBBER: u32 = 6;

/// What a fabric does, as a laboratory measures it: og.Cloth and og.Garment take the same fields. The warp runs down a cloth and up a generated garment. Every `maxStretch` is an estimate.
pub struct Fabric {
    /// Surface mass in kg/m².
    pub density: f32,
    /// Stiffness along the warp in N/m: force over width for a strain of 1.
    pub warp: f32,
    /// As `warp`, along the weft.
    pub weft: f32,
    /// As `warp`, for a shear of 1 radian.
    pub shear: f32,
    /// Flexural rigidity in N m, bent along the warp: a strip that hangs over an edge bends over the cube root of this over its weight.
    pub bendWarp: f32,
    /// As `bendWarp`, along the weft.
    pub bendWeft: f32,
    /// Fraction of sliding lost per contact step, approximated by the fabric's friction coefficient.
    pub friction: f32,
    /// The strain it gives no further at.
    pub maxStretch: f32,
}

/// The numbers of a FABRIC_*. og.Cloth and og.Garment take the kind itself as `fabric`, and any of these fields beside it: `{ fabric: FABRIC_DENIM, pins: PIN_LEFT, bendWarp: 1e-4 }`. Points further apart than a fabric bends over (1.6 cm silk, 3.4 cm leather) fold it at every point, whatever it is.
#[og::returns("Refused for an unknown fabric.")]
pub fn fabric(
    /// The world.
    world: World,
    /// FABRIC_*.
    kind: u32,
) -> Result<Fabric> {
}

/// A small-step XPBD rope with explicit velocities and point masses. Its start and end follow any Transform entity. Changing length reels it without rebuilding its points; coupling applies endpoint and solid contact impulses to dynamic bodies. Points, velocities and broken links are world state.
#[og::aliases("chain, cable, swinging lantern, hanging rope, XPBD rope")]
#[og::component]
pub struct Rope {
    /// The number of links (points minus one).
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(256)]
    pub segments: u32,
    /// The rope's length at rest.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub length: f32,
    /// The start's offset from the entity's position (world axes).
    #[og::unit(m)]
    pub offset: Vector3,
    /// The entity the far end is tied to; 0 leaves it free.
    pub end: Entity,
    /// The far end's offset from `end`'s position.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub endOffset: Vector3,
    /// Physical XPBD axial stiffness in N/m; compliance is 1/stiffness (0: constraints off).
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// Mass of each free point in kg (0: fixed).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// Small steps per tick (0: simulation off).
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(16)]
    pub substeps: u32,
    /// Apply endpoint and solid contact reactions to dynamic bodies.
    pub coupling: bool,
    /// Break links above this force in N (0: unbreakable). Broken links stay broken until rebuilt.
    #[og::min(0)]
    pub breakForce: f32,
    /// XPBD constraint passes per substep; stiffness sets physical compliance.
    #[og::default(12)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// How fast points approach the local air velocity (0: no air drag). Each substep h keeps 1 / (1 + damping * h) of their velocity relative to the air.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// A steady acceleration independent of og.Wind. It still applies when damping is zero.
    #[og::unit(mps2)]
    #[og::tunable]
    pub wind: Vector3,
    /// The thickness it collides at (0: no collision). A rope tied inside a dynamic body passes through that body; tie it at the surface to have it lie on the body.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The drawn width.
    #[og::default(0.08)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// The drawn colour.
    #[og::default(0.55, 0.42, 0.28)]
    pub color: Color,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
}

/// Where a cloth, a garment, a soft body or a 3D fluid is simulated: Cloth.simulation, Garment.simulation, SoftBody.simulation and Fluid3D.simulation.
pub enum Simulation {
    /// In the physics step on the CPU, deterministic: its points are world state that snapshots, replays, lockstep and the hash carry, and that og.physics.clothPoints, softBodyPoints and garmentPoints read. The default.
    gameplay,
    /// By the renderer on the GPU for looks only, never read back. The tick's points are the rest shape carried rigidly by the entity (a garment's: the skinned pose). Without RenderCapabilities.visualSimulation it draws that shape.
    visual,
}

/// Shading of a 2D fluid surface. A mixed group follows its first lane.
pub enum FluidShading {
    /// Follow the display's pixel-art setting.
    auto,
    /// Smooth depth and antialiased edges.
    smooth,
    /// Discrete colour bands.
    pixel,
}

/// A FluidShading field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = FluidShading)]
pub struct FluidShading;

/// A Simulation field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = Simulation)]
pub struct Simulation;

/// `Cloth.pins` bit: the whole top row is pinned.
pub const PIN_TOP: u32 = 1;

/// `Cloth.pins` bit: the top-left and top-right corners are pinned.
pub const PIN_TOP_CORNERS: u32 = 2;

/// `Cloth.pins` bit: the whole left column is pinned (a flag on a pole).
pub const PIN_LEFT: u32 = 4;

/// `Cloth.pins` bit: every fourth point of the top row (curtain rings).
pub const PIN_TOP_RINGS: u32 = 8;

/// A small-step XPBD cloth: a columns by rows grid, pinned to its entity, with stretch, dihedral bending, long-range attachments, relative-air drag and lift, and self-collision. Velocities and area-lumped inverse masses are explicit world state; there is no self-collision speed cap.
#[og::aliases("flag, banner, curtain, sail, Unity Cloth, Unreal Chaos Cloth")]
#[og::component]
pub struct Cloth {
    /// Points across.
    #[og::default(12)]
    #[og::min(2)]
    #[og::max(64)]
    pub columns: u32,
    /// Points down.
    #[og::default(12)]
    #[og::min(2)]
    #[og::max(64)]
    pub rows: u32,
    /// The rest distance between neighbouring points.
    #[og::default(0.15)]
    #[og::min(0.001)]
    #[og::unit(m)]
    #[og::tunable]
    pub spacing: f32,
    /// Which points are pinned, a sum of PIN_* bits (1 top row, 2 top corners, 4 left column, 8 top rings).
    #[og::default(1)]
    pub pins: u32,
    /// What it is made of, a FABRIC_*. Each number of a fabric below is the fabric's while it is -1.
    #[og::max(6)]
    pub fabric: u32,
    /// Surface mass density in kg/m² (0: fixed).
    #[og::default(-1)]
    #[og::min(-1)]
    pub density: f32,
    /// Stiffness along the warp in N/m (0: it gives up to maxStretch).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub warp: f32,
    /// As `warp`, along the weft.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub weft: f32,
    /// As `warp`, in shear (0: off).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub shear: f32,
    /// Flexural rigidity in N m, bent along the warp (0: off).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub bendWarp: f32,
    /// As `bendWarp`, along the weft.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub bendWeft: f32,
    /// The strain it gives no further at.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub maxStretch: f32,
    /// Long-range attachment stiffness in N/m (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub tether: f32,
    /// Quadratic relative-air drag coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub drag: f32,
    /// Relative-air lift coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub lift: f32,
    /// XPBD constraint passes per substep.
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Air velocity added to the per-point wind field. Drag and lift use air minus point velocity; both coefficients zero disable aerodynamic forces.
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// How much the wind varies over the cloth and the tick (0: steady).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub gust: f32,
    /// The thickness it collides at (0: no collision).
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Self-collision: how far apart its points keep from the points of the cloth that are not their near neighbours (0: none). About `spacing` keeps a cloth that folds or piles up from passing through itself.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// Small steps per tick, each integrating explicit velocity and solving iterations XPBD passes (0: off).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    pub substeps: u32,
    /// How much of its sliding a point touching a solid loses each step (0: it slides freely; near 1 it sticks where it lands, so a cloth lowered onto the floor folds instead of spreading).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub friction: f32,
    /// The material it is drawn with (og.render.standardMaterial); 0 is a plain cloth.
    pub material: Material,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
    /// gameplay (in the tick, world state) or visual (on the GPU, for looks only).
    pub simulation: Simulation,
}

/// A skinned small-step XPBD garment with area-lumped masses and relative-air drag and lift. Scaled maxDistance bounds each point about its skinned target; backstopRadius enables a spherical backstop behind it. bodyRadius enables skeleton capsules. Generated wear keeps its corrective pose shapes; imported cloth uses pinTop and vertex red times alpha, without blendshapes. teleportDistance resets large pose jumps. world.instantiate puts one (visual, with settings for it) on a model whose import's `wear` has a hanging hem, a long skirt or coat, the lowest where it has two: set its fields to change it, remove it to leave the cloth on the skeleton. It fades back to the skeleton from 15 m to 30 m from the camera (sleepDistance), and costs nothing beyond. To have that cloth in world state, `world.set(person, og.Garment, { simulation: "gameplay", proxySpacing: 0.09, iterations: 1 })` is light enough for a few people. Gameplay garments load at boot and exchange momentum with dynamic bodies. A streamed visual garment runs only while resident and has no tick points. 3D only.
#[og::component]
pub struct Garment {
    /// The glTF mesh of the entity's model that is the garment (its primitives together), as og.Blendshapes.mesh. On a generated human select a wear top or bottom, not shoes, head or body. The fitted skin follows the joints; the hem or trouser legs can swing out from it.
    pub mesh: u32,
    /// Proxy spacing in bind metres. Generated wear uses a periodic sheet per hem (zero selects 0.055 m). Imported cloth uses connected patches and their pinned borders, or all welded points at zero. Both keep the full drawing mesh.
    #[og::min(0)]
    #[og::unit(m)]
    pub proxySpacing: f32,
    /// Contact thickness within this mesh and between enabled garments of the same simulation mode (visual: nearby particles; gameplay: vertex-face and edge-edge). Zero disables garment contact. Keep below the proxy edge spacing.
    #[og::min(0)]
    #[og::unit(m)]
    pub thickness: f32,
    /// Visual simulation only: fade to skin from half this camera distance and sleep at this distance. Zero keeps simulating.
    #[og::min(0)]
    #[og::unit(m)]
    pub sleepDistance: f32,
    /// How far a point may stray from where the skinned pose puts it.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// Points within this height of the garment's top at rest (the bind pose, the model's +y) stay on the skinned pose: a skirt's waistband, a cape's collar.
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub pinTop: f32,
    /// The height below pinTop over which imported cloth comes free of the skeleton, from held to all of maxDistance (0: at once).
    #[og::min(0)]
    #[og::unit(m)]
    pub pinFade: f32,
    /// Offset of the spherical backstop behind the skin, scaled by the pose; used with backstopRadius.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub backstop: f32,
    /// Spherical backstop radius, scaled by the pose (0: off).
    #[og::min(0)]
    #[og::unit(m)]
    pub backstopRadius: f32,
    /// Radius of skeleton bone capsules in model metres, scaled by the character. 0: as thick as `wear` measured the body where the garment hangs, else none.
    #[og::min(0)]
    #[og::unit(m)]
    pub bodyRadius: f32,
    /// Reset on target translations larger than this, scaled by the pose (0: off).
    #[og::min(0)]
    #[og::unit(m)]
    pub teleportDistance: f32,
    /// What it is made of, a FABRIC_*. Each number of a fabric below is the fabric's while it is -1.
    #[og::max(6)]
    pub fabric: u32,
    /// Surface mass density in kg/m² (0: fixed).
    #[og::default(-1)]
    #[og::min(-1)]
    pub density: f32,
    /// Stiffness along the warp in N/m (0: it gives up to maxStretch).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub warp: f32,
    /// As `warp`, along the weft.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub weft: f32,
    /// As `warp`, in shear (0: off).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub shear: f32,
    /// Flexural rigidity in N m, bent along the warp (0: off).
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub bendWarp: f32,
    /// As `bendWarp`, along the weft.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub bendWeft: f32,
    /// The strain it gives no further at.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::tunable]
    pub maxStretch: f32,
    /// Quadratic relative-air drag coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub drag: f32,
    /// Relative-air lift coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub lift: f32,
    /// Constraint passes per substep; visual solves bending, the body and garment contact once in them.
    #[og::default(6)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Simulation steps per tick.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    pub substeps: u32,
    /// Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity.
    #[og::default(1.85)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Air velocity added to the per-point wind field. Drag and lift act on relative air velocity (zero coefficients: off).
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// How much the wind varies over the garment and the tick (0: steady).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub gust: f32,
    /// The thickness it collides with solid colliders at (0: no collision; the skinned pose, through `maxDistance` and `backstop`, holds it on the body). A character's own collider counts: keep it inside the body, or leave this 0.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// How much of its sliding a point touching a solid loses each step.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub friction: f32,
    /// gameplay (in the tick, world state) or visual (on the GPU, for looks only).
    pub simulation: Simulation,
}

/// What a soft body is built as: SoftBody.shape.
pub enum SoftBodyShape {
    /// A sphere of `radius` (an icosphere; 2D a ring).
    sphere,
    /// A box of `size` (each face a grid of `detail` + 1 cells; 2D a rectangle).
    r#box,
    /// The closed surface of geometry `mesh` (3D only).
    mesh,
}

/// A SoftBodyShape field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SoftBodyShape)]
pub struct SoftBodyShape;

/// An XPBD soft volume with explicit velocities, area-lumped masses, edge constraints and centroid-relative signed volume (2D: area). tetraStiffness enables local hydrostatic volume constraints on a centroid fan. Solid contacts exchange momentum with dynamic bodies. Built at the entity's world pose when its shape or mesh revision changes. Points are world state; og.physics.softBodyPoints reads them and material draws the surface.
/// Gameplay volumes also contact other volumes, cloth, garments, rope links and fluid particles once per tick. Set thickness to zero to disable contact or put the other entity in og.ContactHook.ignore. This is discrete contact: keep motion per tick below the combined contact radii for thin or fast surfaces.
#[og::component]
pub struct SoftBody {
    /// sphere, box or mesh.
    pub shape: SoftBodyShape,
    /// A sphere's radius.
    #[og::default(0.5)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// A box's full extents.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub size: Vector3,
    /// How finely its surface is divided: a sphere 0 to 3 (12, 42, 162 or 642 points; 2D 12 to 96), a box 0 to 7 (cells along a face's edge, minus one).
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(7)]
    pub detail: u32,
    /// The mesh shape's geometry: a loaded glTF's (registered automatically) or one given to og.physics.setMesh; closed, its vertices welded where they meet.
    pub mesh: Geometry,
    /// Physical XPBD edge stiffness in N/m; compliance is 1/stiffness (0: off).
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// The volume it keeps, as a share of its rest volume: 1 holds it, above inflates it, 0 holds none (it slumps like cloth).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub pressure: f32,
    /// Physical XPBD volume stiffness (0: off). Volume and gradients use centroid-relative coordinates.
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub volumeStiffness: f32,
    /// Per-tetrahedron hydrostatic volume stiffness about the centroid (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub tetraStiffness: f32,
    /// Surface mass density in kg/m² (0: fixed).
    #[og::default(1)]
    #[og::min(0)]
    pub density: f32,
    /// Constraint passes per substep.
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Simulation steps per tick.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub substeps: u32,
    /// How fast points approach the local air velocity (0: wind has no effect). Each substep h keeps 1 / (1 + damping * h) of their velocity relative to the air.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// The distance its points keep from solids (0: no collision).
    #[og::default(0.03)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// How much of its sliding a point touching a solid loses each step.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub friction: f32,
    /// Points within this height of its top at rest are pinned to the entity and follow it (0: none): a water balloon on a string.
    #[og::min(0)]
    #[og::unit(m)]
    pub pinTop: f32,
    /// The material it is drawn with (og.render.standardMaterial); 0 is a plain one.
    pub material: Material,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
    /// gameplay (in the tick, world state) or visual (on the GPU, for looks only).
    pub simulation: Simulation,
    /// Written: its volume (2D: area) now over its rest volume; below 1 squashed, above inflated; 1 when simulation is visual.
    #[og::default(1)]
    #[og::readonly]
    pub volume: f32,
    /// Written: the mean of its points, in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub center: Vector3,
}

/// Deterministic 2D Position Based Fluids in the xy plane: predicted-position neighbour hashing, symmetric mass-weighted density projection, artificial pressure, stable XSPH viscosity and optional vorticity confinement. Groups interpolate material properties by mix; solid contacts exchange impulses with dynamic bodies. Count, seed or size changes rebuild the spawn lattice. Particles and mix are world state; drawn as metaballs on layer.
#[og::component]
pub struct Fluid2D {
    /// How many particles (spawned when the component appears or count changes).
    #[og::default(1000)]
    #[og::min(0)]
    #[og::max(8192)]
    pub count: u32,
    /// The spawn box, centred on the entity.
    #[og::default(4, 3)]
    #[og::unit(m)]
    pub size: Vector2,
    /// The container around the entity (0 0: none; colliders still hold it).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub bounds: Vector2,
    /// The interaction radius: particles closer than this push and drag each other. A body in the fluid floats or sinks as its density says when this is at most about a quarter of the body's smallest side; coarser particles push it unevenly.
    #[og::default(0.18)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Target poly6 count including self, multiplied by material density (0: pressure off).
    #[og::default(2)]
    #[og::min(0)]
    #[og::tunable]
    pub restDensity: f32,
    /// PBF density relaxation fraction per iteration (0: off).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub stiffness: f32,
    /// Dimensionless PBF artificial pressure s_corr coefficient (0: off).
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::tunable]
    pub nearStiffness: f32,
    /// Stable, mass-conserving XSPH velocity smoothing rate.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub viscosity: f32,
    /// Fluids sharing a group above 0 push, drag and (by `mixing`) mix with each other as one fluid, at most four to a group (in entity order; a fifth is simulated alone), and are drawn as one surface whose colour follows the mix; 0 keeps the fluid to itself.
    pub group: u32,
    /// Its density in kg/m², as og.Collider.density: what it weighs on bodies, by the volume its particles hold at rest. In a group a heavier fluid sinks under a lighter one.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::tunable]
    pub density: f32,
    /// How readily it mixes with the group's other fluids: 0 keeps them apart in layers (the boundary held), 1 blends them where they touch (their mix, colour and weight even out).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub mixing: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Simulation steps per tick.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub substeps: u32,
    /// PBF density projection passes per substep (0: pressure off).
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(64)]
    pub solverIterations: u32,
    /// Vorticity confinement acceleration coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub vorticity: f32,
    /// The seed of the spawn jitter.
    pub seed: u32,
    /// The surface's colour.
    #[og::default(0.15, 0.45, 0.95)]
    pub color: Color,
    /// Override the rim colour derived from color with rimColor.
    pub customRim: bool,
    /// Linear edge colour when customRim is true.
    #[og::tunable]
    pub rimColor: Color,
    /// Width in field units. Zero disables the rim and pixel outline.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::tunable]
    pub rimWidth: f32,
    /// Surface style, shared by the first lane of a mixed group.
    pub shading: FluidShading,
    /// The surface's opacity.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The drawn size of each particle's blob (times radius).
    #[og::default(1.6)]
    #[og::min(0.1)]
    #[og::max(4)]
    pub blobScale: f32,
    /// The field value where the surface starts (higher: thinner, separate drops).
    #[og::default(0.45)]
    #[og::min(0.01)]
    #[og::max(4)]
    pub threshold: f32,
    /// The sprite layer it is drawn on.
    pub layer: i32,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
}

/// Deterministic 3D Position Based Fluids with predicted-position neighbour hashing, symmetric mass-weighted density projection, artificial pressure, stable XSPH viscosity and optional vorticity confinement. Groups interpolate material properties by mix. Contacts exchange impulses with dynamic bodies. An open mesh collider holds fluid on the side its faces look to only: fluid under it is pushed up through it, so use a thin box where both sides must hold. The emitter and sink use entity-local axes. Count, seed or size changes rebuild the lattice; lowering maxCount truncates in particle order even with emission off. World state; rendered as a refracting and reflecting surface.
#[og::component]
#[og::split(physics, world3d)]
pub struct Fluid3D {
    /// How many particles to spawn in the box (when the component appears or count or seed changes; 0: none, the emitter fills it). The tick simulates at most 32768; a visual fluid (simulation visual) up to 262144.
    #[og::default(2000)]
    #[og::max(262144)]
    pub count: u32,
    /// The spawn box, centred on the entity.
    #[og::default(2, 1, 2)]
    #[og::unit(m)]
    pub size: Vector3,
    /// The container around the entity (0 on an axis: open on that axis; colliders and the terrain still hold it).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub bounds: Vector3,
    /// The interaction radius: particles closer than this push and drag each other. A body in the fluid floats or sinks as its density says when this is at most about a quarter of the body's smallest side; coarser particles push it unevenly.
    #[og::default(0.2)]
    #[og::min(0.02)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Target poly6 count including self, multiplied by material density (0: pressure off).
    #[og::default(2)]
    #[og::min(0)]
    #[og::tunable]
    pub restDensity: f32,
    /// PBF density relaxation fraction per iteration (0: off).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub stiffness: f32,
    /// Dimensionless PBF artificial pressure s_corr coefficient (0: off).
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::tunable]
    pub nearStiffness: f32,
    /// Stable, mass-conserving XSPH velocity smoothing rate.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub viscosity: f32,
    /// Fluids sharing a group above 0 push, drag and (by `mixing`) mix with each other as one fluid, at most four to a group (in entity order; a fifth is simulated alone); 0 keeps the fluid to itself.
    pub group: u32,
    /// Its density in kg/m³, as og.Collider.density: what it weighs on bodies, by the volume its particles hold at rest. In a group a heavier fluid sinks under a lighter one.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::tunable]
    pub density: f32,
    /// How readily it mixes with the group's other fluids: 0 keeps them apart in layers (the boundary held), 1 blends them where they touch (their mix, colour and weight even out).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub mixing: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Simulation steps per tick (each costs a full pass over the particles).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub substeps: u32,
    /// PBF density projection passes per substep (0: pressure off).
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(64)]
    pub solverIterations: u32,
    /// Vorticity confinement acceleration coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub vorticity: f32,
    /// The seed of the spawn and emitter jitter.
    pub seed: u32,
    /// The most particles alive at once (the emitter stops there).
    #[og::default(8192)]
    #[og::min(0)]
    #[og::max(262144)]
    pub maxCount: u32,
    /// Particles the emitter adds per second (0: no emitter).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::tunable]
    pub emitRate: f32,
    /// The emitter's offset in entity-local axes.
    #[og::unit(m)]
    pub emitOffset: Vector3,
    /// Emitted velocity in entity-local axes, rotated into the world.
    #[og::unit(mps)]
    #[og::tunable]
    pub emitVelocity: Vector3,
    /// The half-size of the cube new particles appear in around the emitter.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub emitRadius: f32,
    /// The sink's centre in entity-local axes; the box rotates with it.
    #[og::unit(m)]
    pub sinkOffset: Vector3,
    /// The sink box: particles that enter it are removed (0 0 0: no sink).
    #[og::unit(m)]
    pub sinkSize: Vector3,
    /// The fluid's colour (what light passing through it keeps).
    #[og::default(0.2, 0.55, 0.9)]
    pub color: Color,
    /// How opaque a metre of it is (0: clear as glass, 1: opaque).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// How much it reflects (scales the Fresnel term).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub reflectivity: f32,
    /// How far refraction bends what is seen through it.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub refraction: f32,
    /// The drawn size of each particle (times radius).
    #[og::default(0.6)]
    #[og::min(0.1)]
    #[og::max(2)]
    pub drawScale: f32,
    /// How much the surface is smoothed (0: beads, 1: one surface).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub smoothing: f32,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
    /// gameplay (in the tick, world state) or visual (MLS-MPM on the GPU, for looks only): the tick holds none of its particles, so og.physics.fluid3dParticles answers none and buoyancy and groups ignore it. Without RenderCapabilities.visualSimulation it draws the spawn box still.
    pub simulation: Simulation,
}

/// An explicit rest-pose rig of shaped bones and limited joints. Selected boneMask indices become dynamic with weight, inheriting animation COM velocities; other bones follow animation. Local rotations blend with FK over blendTime. Optional PD motors track animation and driveTransform follows the root. Owner and adjacent contacts are excluded pairwise; other ragdolls can collide. Bodies and motors are saved state, not entities.
#[og::aliases(
    "physical animation, death fall, limp body, Unreal physics asset, Unity ragdoll wizard"
)]
#[og::component]
pub struct Ragdoll {
    /// Rig indices of dynamic bones; an empty list enables none.
    pub boneMask: List<u32, 64>,
    /// PD joint restoring stiffness; zero disables position drive.
    #[og::min(0)]
    #[og::tunable]
    pub motorStiffness: f32,
    /// PD joint velocity damping; zero disables it.
    #[og::min(0)]
    #[og::tunable]
    pub motorDamping: f32,
    /// Move the entity with the simulated root bone.
    pub driveTransform: bool,
    /// Collision membership bits; zero disables contacts.
    pub layers: u32,
    /// Collision filter bits; zero disables contacts.
    pub mask: u32,
    /// 0 animated, 1 ragdoll. Set it to 1 on a hit; back to 0 to recover.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// How long the blend between animation and physics takes, both ways.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub blendTime: f32,
    /// Mass shared by length among bones without a per-bone mass override.
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(kg)]
    #[og::tunable]
    pub mass: f32,
    /// A bone capsule's radius as a fraction of its length.
    #[og::default(0.22)]
    #[og::min(0.01)]
    #[og::max(1)]
    #[og::tunable]
    pub thickness: f32,
    /// How much of their motion the bones lose per second.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Total activation impulse distributed among newly dynamic bones in proportion to mass.
    pub impulse: Vector3,
    /// Written: the blend in use (0 animation .. 1 physics).
    #[og::readonly]
    pub blend: f32,
}
