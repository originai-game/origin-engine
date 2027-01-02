#![og::part(physics)]

/// 3D height-field water centred on the entity at its rest level. Waves travel at waveSpeed with CFL substeps; moving hulls raise wakes. Finite-depth volumes merge by the highest enclosing level. An og.Water on the same entity (a rectangular og.Lake) draws its heights.
#[og::component]
pub struct WaterSurface {
    /// Grid points along each side.
    #[og::default(64)]
    #[og::min(8)]
    #[og::max(256)]
    pub resolution: u32,
    /// The side of the square of water.
    #[og::default(16)]
    #[og::min(0.1)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: f32,
    /// Vertical depth below the surface; zero disables the water volume.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
    /// How fast waves travel.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub waveSpeed: f32,
    /// Exponential wave velocity damping per second; zero preserves motion.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Width of the absorbing border; zero disables it.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub spongeWidth: f32,
    /// Extra exponential damping at the outer edge; zero disables it.
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub spongeDamping: f32,
    /// How strongly bodies push waves.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub splash: f32,
    /// Upward force per displaced cubic metre. Planar convex hulls and oriented boxes use clipped volume; other shapes approximate the immersed fraction. Zero disables lift.
    #[og::default(9.81)]
    #[og::min(0)]
    #[og::tunable]
    pub buoyancy: f32,
    /// How much a submerged body's velocity is slowed.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub drag: f32,
}

/// 2D shallow water: a width × depth pool at the entity's y, centred on its x. Waves travel at sqrt(gravity × depth), with CFL substeps and reflecting walls. Bodies crossing splash it and float by buoyancy; og.Water2D draws it.
#[og::component]
pub struct WaterLine {
    /// The pool's width.
    #[og::default(12)]
    #[og::min(0.1)]
    #[og::unit(m)]
    #[og::tunable]
    pub width: f32,
    /// The pool's depth below the surface.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub depth: f32,
    /// Grid points along the surface.
    #[og::default(96)]
    #[og::min(4)]
    #[og::max(512)]
    pub columns: u32,
    /// Exponential horizontal momentum damping per second; zero preserves motion.
    #[og::default(2.5)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// How strongly crossing bodies splash.
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::tunable]
    pub splash: f32,
    /// The upward force on a submerged body per square metre of its box under water (0: bodies sink).
    #[og::default(12)]
    #[og::min(0)]
    #[og::tunable]
    pub buoyancy: f32,
    /// How much a submerged body's velocity is slowed.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub drag: f32,
}

/// Floats a rigid body in 2D or 3D, or a limp ragdoll's actual bone volumes; a 3D character swims. Cached collider-volume samples accumulate lift, drag and torque from one substep snapshot. Overlaps lift once at the highest enclosing level. Replaces the pool's automatic lift.
#[og::aliases("bob on the sea, float on water, floating, buoyant hull, boat, ship, keel, hull resistance")]
#[og::component]
pub struct Buoyancy {
    /// The water's density, in og.Collider.density's units: the default 2 floats a body of the colliders' default density 1 half under, as wood floats; at 1 the same body hangs just under the surface, under it sinks.
    /// For og.CharacterController, lift balances gravity at submerged = 1 / waterDensity in still water, regardless of mass. At 4 only a quarter of the character stays under: a swim threshold of 0.45 would switch back to walking after the splash.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(kgPerM3)]
    #[og::tunable]
    pub waterDensity: f32,
    /// Cells along each side of its colliders' box (1: one point at its centre; up to 12³ points): more follow its shape and the waves more closely. Each step costs about as much as there are points: 6 a side is over three times the work of 4.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(12)]
    pub samples: u32,
    /// How much of its speed through the water it loses each second when fully under (in part when in part); off-centre cells slow its turning too, so it settles instead of bobbing.
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub drag: f32,
    /// How much of `drag` acts along each of the entity's own axes: 1 all of it, 0 none. A boat facing +Z takes (1, 1, 0.05): it glides ahead, holds against sliding sideways and settles instead of bobbing. A turn is slowed as it moves the hull along them, so a hull held hard against rising and falling (0.3, 1, 0.01) still answers its helm.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub dragAxes: Vector3,
    /// How much of its spin it loses each second when fully under (in part when in part).
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub angularDrag: f32,
    /// Written: the fraction of its hull under water after the last step (0 above it or out of water, 1 sunk): for wakes, splashes and a sinking ship; of a limp ragdoll's mass or a character's height.
    #[og::min(0)]
    #[og::max(1)]
    #[og::readonly]
    pub submerged: f32,
}

/// Something crossed a water surface (an og.Water, og.WaterSurface or og.WaterLine): for the rules of the game (og.SurfaceContact is for its sounds and particles). Read the next tick.
#[og::event]
pub struct Splash {
    /// The water's entity.
    pub water: Entity,
    /// What crossed it.
    pub entity: Entity,
    /// Where it crossed the surface.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// Its vertical speed (negative going in).
    #[og::unit(mps)]
    pub speed: f32,
}

/// The water at a point (og.physics.water): whose it is, where its surface stands over the point and how it moves there.
pub struct WaterPoint {
    /// The water's entity (its og.Water, og.WaterSurface or og.WaterLine).
    pub water: Entity,
    /// The surface over the point (world y), as it is drawn: og.physics.waterHeight's.
    #[og::unit(m)]
    pub height: f32,
    /// How far the enclosed point is below the surface.
    #[og::unit(m)]
    pub depth: f32,
    /// How much of `height` is the waves things raise (a body's own among them): `height - raised` is the wind's waves, the swell and the current alone. Follow that with what floats, or it rocks on the waves it raises itself.
    #[og::unit(m)]
    pub raised: f32,
    /// How the water moves at the surface there: a sea's waves carrying it round, a river's current, a splash's rise; zero on still water.
    #[og::unit(mps)]
    pub velocity: Vector3,
    /// How the water's velocity changes there (a sea's waves; zero elsewhere): what a floating thing feels beside gravity.
    #[og::unit(mps2)]
    pub acceleration: Vector3,
    /// The surface's unit normal there: up on still water, leaning with a wave's slope (z is 0 on an og.WaterLine).
    pub normal: Vector3,
}

/// The highest water volume enclosing the world point, between its surface and depth below it: its entity, surface height, submerged depth, motion and slope. Null above, below or outside all volumes. Inside a system reads og.Water, its form (og.Sea, og.Lake, og.River, og.TerrainWater), og.Transform and, for a sea driven by world wind, both og.Wind and og.Weather.
#[og::aliases(
    "is underwater, water depth, in water, swimming, water current, flow velocity, wave normal, water at point"
)]
#[og::returns(
    "Null over no water. An og.Lake over a mesh (`geometry`) is water only over its triangles, still, at their height."
)]
pub fn water(
    /// The world.
    world: World,
    /// The point, in world space, in metres (an og.WaterLine reads x and y).
    point: Vector3,
) -> Result<Option<WaterPoint>> {
}

/// The water's surface at a point (world y), as it is drawn: an og.Water's level, with its og.Sea's waves or its og.River's course at this tick, plus the waves bodies raised on an og.WaterSurface or og.WaterLine (at `x`; `z` ignored) as the last step left them. For boats that bob and spray that starts on the surface.
/// For a sea driven by world wind, declare read access to both og.Wind and og.Weather.
#[og::returns("Refused for an entity without water; outside the water, its rest level.")]
pub fn waterHeight(
    /// The world.
    world: World,
    /// The water's entity.
    entity: Entity,
    /// World x, in metres.
    x: f32,
    /// World z, in metres (3D).
    z: f32,
) -> Result<f32> {
}

/// The water breaking near a point (og.physics.breakingWater).
pub struct BreakingWater {
    /// The power it loses there, in watts: a brook tens a metre, a rapid thousands, a fall 9.81 kW for each cubic metre a second and metre it drops. What is lost farther from the point counts less, none at `radius`, so nothing starts or stops at once as the point moves.
    pub power: f32,
    /// The middle of where it is lost, in world space: where the sound comes from.
    #[og::unit(m)]
    pub point: Vector3,
}

/// How hard the world's water breaks near a point and where: rivers over their beds and in their falls, by the water they carry this tick (a flood is louder, a dry river silent), and the surf on an og.Sea's shore, rising and falling with each wave. For the sound of water: turn a live synth's knobs or a loop's volume with it (loudness goes with the square root of the power) and put the og.AudioSource at `point`. Ask at the listener, or at a fall and a rapid each with its own radius to hear them apart.
/// Inside a system reads what og.physics.water does.
#[og::aliases(
    "river sound, waterfall sound, surf sound, wave sound, water loudness, rapids noise, breaking waves, water ambience"
)]
#[og::returns("Null where no water breaks within `radius`: still water, and the open sea.")]
pub fn breakingWater(
    /// The world.
    world: World,
    /// The point, in world space, in metres.
    point: Vector3,
    /// How far from the point it is heard, in metres.
    radius: f32,
) -> Result<Option<BreakingWater>> {
}
