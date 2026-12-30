//! Props that break (walls, crates, pillars, glass) and 2D ground that carves. A model cooked with a `fracture { }` block is cut by the cook into Voronoi chunks bonded where they touch; hits, og.destruction.damage and explode break an og.Destructible's bonds, each unanchored island falls as one body, and a stress solver (NVIDIA Blast's) breaks what can no longer carry its own weight. og.PixelTerrain is 2D ground of cells.
//! It runs in the tick after the game's systems, before og.physics, in fixed arithmetic order; bonds, islands, chunks and cells are world state on both hosts.
#![og::module(
    destruction,
    split(destruction, physics),
    core(
        Destructible,
        Chunk,
        Fractured,
        PixelTerrain,
        PixelDetached,
        damage,
        explode,
        info,
        material,
        fill2d,
        explode2d,
        MATERIAL_BRICK,
        MATERIAL_CONCRETE,
        MATERIAL_GLASS,
        DamageDesc,
        ExplosionDesc,
        DestructibleInfo,
        Fill2dDesc,
        Explosion2dDesc
    )
)]

/// Fractured.cause: a collision's impulse (og.CollisionStarted) past the prop's impactThreshold.
pub const CAUSE_IMPACT: u32 = 0;

/// Fractured.cause: og.destruction.damage.
pub const CAUSE_DAMAGE: u32 = 1;

/// Fractured.cause: og.destruction.explode; PixelDetached.cause: og.destruction.explode2d.
pub const CAUSE_EXPLOSION: u32 = 2;

/// Fractured.cause: the stress solver: a part that could no longer hold its own weight.
pub const CAUSE_STRESS: u32 = 3;

/// Fractured.cause: a chunk with children (the fracture block's `children`) took three times the damage that breaks a bond of its cross-section, and broke into them: they fly free, each its own body, leaving a hole.
pub const CAUSE_SHATTER: u32 = 4;

/// og.destruction.material: brickwork in mortar (no-tension masonry: stands by its weight, steps back over its piers).
pub const MATERIAL_BRICK: u32 = 0;

/// og.destruction.material: plain concrete (strong, breaks in chunky lumps, holds what is left).
pub const MATERIAL_CONCRETE: u32 = 1;

/// og.destruction.material: timber boards (light and weak across the grain: splinters where it lands or is struck).
pub const MATERIAL_WOOD: u32 = 2;

/// og.destruction.material: a glass pane (shatters at a touch, no stress solver).
pub const MATERIAL_GLASS: u32 = 3;

/// og.destruction.material: dry-laid stone (masonry with no mortar: no tension, heavier and tougher than brick).
pub const MATERIAL_STONE: u32 = 4;

/// Fractured.cause: og.destruction.fracture; PixelDetached.cause: og.destruction.fracture2d.
pub const CAUSE_FRACTURE: u32 = 5;

/// PixelDetached.cause: og.destruction.carve2d cut it loose.
pub const CAUSE_CARVE: u32 = 6;

/// Breaks the entity's og.Model, cooked with a `fracture` block, into its chunks (3D profile). A standing prop (no og.RigidBody, or a static one) is its chunks from the first tick: each a static og.Collider (its piece's hull) on an og.Chunk, replacing the entity's own Collider and RigidBody. A moving prop (a dynamic or kinematic body) collides as itself until its first break, when its chunks replace its Collider, RigidBody and Velocity, moving as it moved. Then each chunk draws its piece of the hidden model (its tint, variant, shadows).
/// Chunks' colliders and mass follow og.Transform.scale's mean.
#[og::aliases("breakable, destructable, destructible prop, fracture, Unreal Geometry Collection")]
#[og::component]
#[og::split(destruction3d, physics)]
pub struct Destructible {
    /// How much damage a square metre of bond takes before it breaks: an impulse of that many newton-seconds through 1 m² (a hit spreads over impactRadius). Glass about 50, wood 300, brick 800, concrete 2000.
    #[og::default(800)]
    #[og::min(0)]
    #[og::unit(newtonSecondPerM2)]
    #[og::tunable]
    pub toughness: f32,
    /// The stress its bonds hold in tension and shear before they weaken; compression holds thirty times as much, shear more by `friction`, and a bond breaks outright at twice the stress. A brick or stone wall `h` metres high of density `d` needs at least d × 9.81 × h / 30 to bear its own weight, and about 3.5 times that to stand beside a hole: 7.2 m of brick at 1900 kg/m³ needs 4500, with a hole 2.4 m wide about 15,000. 0 turns the stress solver off.
    #[og::default(30000)]
    #[og::min(0)]
    #[og::unit(pascal)]
    #[og::tunable]
    pub strength: f32,
    /// How much more shear a bond holds per pascal of compression across it (Mohr–Coulomb: the tangent of the friction angle). 0 is shear at strength alone.
    #[og::default(0.7)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub friction: f32,
    /// The stress its bonds hold pulled apart, as a fraction of strength (shear and compression keep strength's); 1 is tension at strength. At 0.1 or below, with strength above 0, its joints only press, as masonry's do: they open where they would pull and bear on what stays shut, and a standing block with nothing under it comes loose whole.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub tension: f32,
    /// The chunks' density: their mass as bodies and their weight in the stress solver.
    #[og::default(1000)]
    #[og::min(1)]
    #[og::unit(kgPerM3)]
    #[og::tunable]
    pub density: f32,
    /// A collision's impulse (og.CollisionStarted.impulse, without the weight a body bears down with) that does no damage: the excess is the hit's damage and, on a prop that stood still, the push its broken-loose pieces take along the striker's path (shared by falloff, none faster than the striker closed); a moving prop's keep their velocity.
    #[og::default(30)]
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    #[og::tunable]
    pub impactThreshold: f32,
    /// How far a hit's damage reaches round its point (all of it within a third of this, falling to nothing at it). Every bond within reach takes the hit's whole impulse, not a share of it, so a wide reach multiplies the damage: past about 1 m, a wall of large blocks (a tonne and more) breaks up in a chain as its loose blocks knock the rest.
    #[og::default(0.4)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub impactRadius: f32,
    /// Whether its anchors (the chunks on its floor) hold it to the world; false, every island falls.
    #[og::default(true)]
    pub anchored: bool,
    /// A one-shot emitter (og.load.emitter, `looping false`) distributed over freshly broken faces. Its amount follows Destruction.breakEmission. 0 none.
    pub breakFx: ParticleEmitter,
    /// A one-shot emitter burst at each hit that damages it: the material's own, grit and a puff off stone, splinters off wood, glints off glass; sparks only off metal, and a few. 0 none.
    pub hitFx: ParticleEmitter,
    /// A composed effect (og.load.vfx) beside breakFx. Emitter-only effects spread over the crack. Effects with sounds, shake or other elements keep their island's original position and only thin their particles. 0 none.
    pub breakVfx: VfxAsset,
    /// A composed effect (og.load.vfx) played at each hit that damages it, beside hitFx. 0 none.
    pub hitVfx: VfxAsset,
    /// GPU-only debris: a shattering chunk's pieces under og.Destruction.debrisVolume never become bodies but fly on the GPU for debrisLifetime, never touching the simulation (none drawn without visualDebris); this mesh-particle emitter bursts finer grains where they land. 0: every piece is a body.
    pub debris: ParticleEmitter,
    /// Written: true from its first break (the model hidden, its chunks drawn).
    #[og::readonly]
    pub fractured: bool,
    /// Written: its bonds broken so far.
    #[og::readonly]
    pub broken: u32,
    /// Written: its chunks that have broken loose and still exist.
    #[og::readonly]
    pub loose: u32,
}

/// One chunk of an og.Destructible, written by og.destruction when the prop fractures. A loose chunk is a dynamic body (with og.RigidBody and og.Velocity, or a child collider of its island's body); an anchored one a static collider. Drawn with its part of the destructible's model. Despawn it to clear it away.
#[og::component]
#[og::split(destruction3d, physics)]
pub struct Chunk {
    /// The og.Destructible it belongs to.
    #[og::readonly]
    pub destructible: Entity,
    /// Its index in the fracture asset.
    #[og::readonly]
    pub chunk: u32,
    /// 1 a support chunk, 2 a chunk's child.
    #[og::readonly]
    pub level: u32,
    /// The entity whose og.RigidBody moves it: its own, its island's body, or 0 while anchored.
    #[og::readonly]
    pub body: Entity,
    /// The tick it broke loose; 4294967295 while anchored.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    #[og::readonly]
    pub looseTick: u32,
}

/// An island of chunks broke loose from a destructible during the tick (or the destructible shattered): read the tick after, for its sound, its camera shake, its score. Sent in the order the islands broke.
#[og::event]
#[og::split(destruction3d, physics)]
pub struct Fractured {
    /// The og.Destructible.
    pub entity: Entity,
    /// The island's body: the entity with its og.RigidBody.
    pub body: Entity,
    /// Its chunks.
    pub chunks: u32,
    /// Where it broke: the centre of its broken bonds.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// Its volume.
    #[og::unit(m3)]
    pub volume: f32,
    /// Its mass.
    #[og::unit(kg)]
    pub mass: f32,
    /// What broke it: one of the CAUSE_* codes.
    pub cause: u32,
}

/// The world's destruction budgets.
#[og::resource]
#[og::split(destruction3d, physics)]
pub struct Destruction {
    /// The most loose chunks alive at once, over every destructible: past it the oldest loose islands (the smallest first among those that broke in the same tick) despawn, each with every chunk it carries.
    #[og::default(256)]
    #[og::min(1)]
    #[og::max(4096)]
    #[og::tunable]
    pub maxChunks: u32,
    /// A loose island smaller than this is debris: it despawns debrisLifetime after it broke loose.
    #[og::default(0.004)]
    #[og::min(0)]
    #[og::unit(m3)]
    #[og::tunable]
    pub debrisVolume: f32,
    /// How long debris lasts (0: until maxChunks takes it).
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub debrisLifetime: f32,
    /// Despawn a loose island of any size after this long in continuous supporting contact, with linear and angular speeds below Physics.sleepSpeed. Does not require sleeping. 0 disables this rule. debrisLifetime and maxChunks still apply.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub settledLifetime: f32,
    /// How long a breakFx or hitFx burst's entity lasts before og.destruction despawns it.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(s)]
    pub fxLifetime: f32,
    /// Multiply breakFx and breakVfx emission. Each square metre of fresh fracture and each 10 kJ of impact energy above threshold contributes one burst, shared equally among detached islands with effect slots. Above one burst per island, breakFx and emitter-only breakVfx grow in area up to four times (twice the diameter). Mixed effects stop at full emission so sound and shake stay unchanged. 0 suppresses break particles without changing entity allocation. At most eight effects including hits and debris per tick across all props.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub breakEmission: f32,
    /// Scale sustained loads from other objects on destructible chunks. 1 applies normal force and friction at the contact point, including their bending moment. 0 leaves only self-weight. The first contact still deals impact damage independently. Pieces of the same prop do not load each other through their broken faces.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub contactLoad: f32,
    /// Contact projection rounds per solve. 0 (default) checks for equilibrium or overload for up to 600 rounds and breaks the most strained joints if still unresolved. A positive cap uses the forces reached at that round without forcing a break.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1000)]
    pub stressIterations: u32,
    /// Sparse block work per tick across destructibles in entity order. One 6×6 matrix-vector product costs one unit, a block product six. Assembly costs 24 per joint; a projection costs four per joint plus one per free node and two per factor link. Finish the current joint, pivot or round before pausing. Lower budgets spread a collapse over more ticks; 0 sets no limit. Only a finished solve damages joints, and hits during a pause still apply immediately.
    #[og::default(39000)]
    #[og::min(0)]
    #[og::tunable]
    pub stressBudget: u32,
}

/// A radial damage for og.destruction.damage.
#[og::desc]
pub struct DamageDesc {
    /// Where it lands, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// How far it reaches; it falls linearly to nothing here from innerRadius.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Within this the bonds take the whole amount.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub innerRadius: f32,
    /// The damage, as an impulse through a bond (Destructible.toughness says how much a square metre takes).
    #[og::default(500)]
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    pub amount: f32,
    /// The momentum the blow carries, along its direction (a hammer, a wrecking ball, a shot): the pieces it breaks loose share it by its falloff and fly on, as a hit's do. Zero, the default, crushes without pushing, and what it breaks out of a standing prop can stay standing on what holds it.
    #[og::unit(newtonSecond)]
    pub impulse: Vector3,
}

/// An explosion for og.destruction.explode.
#[og::desc]
pub struct ExplosionDesc {
    /// Ray-test each chunk against live physics; intervening colliders shield it from damage and push. Off by default.
    pub occlusion: bool,
    /// Its centre, in world space.
    #[og::unit(m)]
    pub point: Vector3,
    /// How far it reaches.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Within this everything takes the whole damage and push.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub innerRadius: f32,
    /// The damage to every destructible's bonds in reach, as og.destruction.damage's amount.
    #[og::default(3000)]
    #[og::min(0)]
    #[og::unit(newtonSecond)]
    pub damage: f32,
    /// The push outwards on every loose piece in reach, per square metre of the face it shows the blast (the two-thirds power of its volume), at its centre, falling off as the damage does. The pieces it drives apart pull on the bonds between them.
    #[og::default(2000)]
    #[og::min(0)]
    #[og::unit(newtonSecondPerM2)]
    pub impulse: f32,
}

/// What a destructible holds and how much of it stands (og.destruction.info).
pub struct DestructibleInfo {
    /// Its support chunks.
    pub chunks: u32,
    /// Their children, all told.
    pub children: u32,
    /// The bonds of its support graph.
    pub bonds: u32,
    /// The bonds not yet broken.
    pub intact: u32,
    /// Its islands now.
    pub islands: u32,
    /// Its support chunks still held to the world.
    pub anchored: u32,
    /// Its bonds' remaining health over their total, 1 intact to 0 rubble.
    #[og::min(0)]
    #[og::max(1)]
    pub health: f32,
    /// Its fine pieces on the GPU now (og.Destructible.debris): broken off within og.Destruction.debrisLifetime, whether or not this device draws them.
    pub debris: u32,
    /// Its broken joints shedding grit on the GPU now (og.Destructible.debris): a few clay and mortar chips each, broken within og.Destruction.debrisLifetime (at most 48 joints a tick, spread over all that broke), whether or not this device draws them.
    pub crumbs: u32,
}

/// A material's og.Destructible fields (og.destruction.material): spread it into the component and add the material's fx, `{ ...og.destruction.material(world, MATERIAL_BRICK), breakFx }`, so a prop is tuned by what it is made of rather than by numbers in the scene. Its fields are og.Destructible's, for a prop of about a metre; override any one after the spread.
pub struct DestructibleMaterial {
    /// og.Destructible.toughness.
    #[og::unit(newtonSecondPerM2)]
    pub toughness: f32,
    /// og.Destructible.strength.
    #[og::unit(pascal)]
    pub strength: f32,
    /// og.Destructible.friction.
    pub friction: f32,
    /// og.Destructible.tension.
    pub tension: f32,
    /// og.Destructible.density.
    #[og::unit(kgPerM3)]
    pub density: f32,
    /// og.Destructible.impactThreshold.
    #[og::unit(newtonSecond)]
    pub impactThreshold: f32,
    /// og.Destructible.impactRadius.
    #[og::unit(m)]
    pub impactRadius: f32,
}

/// What destruction does on this device.
pub struct DestructionCapabilities {
    /// Whether og.Destructible.debris pieces and bursts are simulated and drawn on the GPU here (a renderer with compute passes: og.render.capabilities' compute); false draws none. Pieces given to `debris` are never bodies, on any device, so a game never depends on it.
    pub visualDebris: bool,
    /// The most fine pieces the GPU layer holds at once: past it the oldest go first (og.Destruction.debrisLifetime takes them sooner).
    pub maxVisualDebris: u32,
    /// What the GPU pieces collide with: `world` (the colliders that are boxes, spheres and terrains); they pass through each other and through the chunks that are bodies.
    pub visualDebrisContacts: String,
}

/// Damage a destructible at a point: every bond, anchor and chunk within reach takes the amount, all of it within innerRadius and falling to nothing at radius. Applied by og.destruction after the game's systems this tick (in the order called), so a bond broken now splits the prop before this tick's physics step. Naming a chunk from a system needs read access to og.Chunk.
#[og::returns("Refused for an entity that is neither, or a point that is not finite.")]
pub fn damage(
    /// The world.
    world: World,
    /// An entity with og.Destructible, or one of its chunks.
    entity: Entity,
    /// Where, how far and how much.
    desc: DamageDesc,
) -> Result<Void> {
}

/// An explosion: damage to every destructible in reach (as og.destruction.damage), then a push outwards to their loose chunks. An og.Water in reach is struck too: it sinks, throws up drops and sends out a wave that rocks what floats. Applied by og.destruction this tick, as damage. Push other bodies with og.physics.applyImpulse.
#[og::aliases("blast, explosion, shatter, demolish, blow apart")]
#[og::returns("Refused for a point that is not finite.")]
pub fn explode(
    /// The world.
    world: World,
    /// Its centre, reach, damage and push.
    desc: ExplosionDesc,
) -> Result<Void> {
}

/// Break every bond of a destructible at once (this tick, as damage): its anchored chunks stay, the rest fall.
#[og::returns("Refused for an entity without one.")]
pub fn fracture(
    /// The world.
    world: World,
    /// An entity with og.Destructible.
    entity: Entity,
) -> Result<Void> {
}

/// How much of a destructible stands. From a system, declare read access to og.Model.
#[og::returns(
    "Refused for an entity without one, or one whose model is not loaded or has no fracture."
)]
pub fn info(
    /// The world.
    world: World,
    /// An entity with og.Destructible.
    entity: Entity,
) -> Result<DestructibleInfo> {
}

/// A material's og.Destructible tuning (MATERIAL_*): toughness, strength, friction, tension, density and how hard a hit must be to hurt it, measured against a brick wall 2.4 m high, a concrete pillar, a crate and a pane. Its strength is for props of that size: override og.Destructible.strength for a taller wall. Pair it with a model whose fracture block has the same `style` (brick, concrete, wood, glass).
#[og::returns("Refused for a kind that is none of MATERIAL_*.")]
pub fn material(
    /// The world.
    world: World,
    /// MATERIAL_*.
    kind: u32,
) -> Result<DestructibleMaterial> {
}

/// What destruction does on this device.
pub fn capabilities(
    /// The world.
    world: World,
) -> DestructionCapabilities {
}

/// Destructible 2D ground of square cells: ground, bedrock or empty. Its og.Transform's position is cell (0, 0)'s bottom-left corner, x right, y up (keep its rotation and scale at identity: its colliders are its children). Filled the first tick it is seen; carve2d, fill2d, explode2d and fracture2d change it in the tick (og.destruction2d, before og.physics).
/// Each `chunk` × `chunk` block with a solid cell is a child entity of the terrain (its og.Parent, as an og.PixelPiece's colliders are the piece's) with a static native polyline og.Collider of its outline smoothed within `tolerance`, rebuilt only when a change touches it: a hit or ray on the ground names that child, whose og.Parent is the terrain (world.children of the terrain lists them). Ground no longer joined through cell sides to bedrock or the bottom row falls as og.PixelPiece entities.
#[og::aliases(
    "destructible terrain, pixel terrain, worms terrain, noita, carve ground, deformable terrain, 2D destruction"
)]
#[og::component]
#[og::split(destruction2d, physics)]
pub struct PixelTerrain {
    /// Its cells across. Changing it starts the terrain over, filled again.
    #[og::default(256)]
    #[og::min(1)]
    #[og::max(4096)]
    pub width: u32,
    /// Its cells up. Changing it starts the terrain over, filled again.
    #[og::default(128)]
    #[og::min(1)]
    #[og::max(4096)]
    pub height: u32,
    /// A cell's side.
    #[og::default(0.0625)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// The side of the blocks of cells that collide and rebuild together: smaller rebuilds less per carve and makes more colliders. Changing it starts the terrain over, filled again.
    #[og::default(32)]
    #[og::min(4)]
    #[og::max(256)]
    pub chunk: u32,
    /// How much of its height is ground (bedrock included) when it is first filled; 0 starts it empty, to build with fill2d.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ground: f32,
    /// The rows of bedrock at its bottom when it is first filled: never carved, and what the ground must stay joined to (as to the bottom row) to stand.
    #[og::default(1)]
    pub bedrock: u32,
    /// The seed of its grain and of the pieces explode2d and fracture2d cut.
    pub seed: u32,
    /// The ground's colour.
    #[og::default(0.30, 0.18, 0.09)]
    pub color: Color,
    /// The bedrock's colour.
    #[og::default(0.10, 0.10, 0.11)]
    pub bedrockColor: Color,
    /// How much each ground cell's brightness varies, fixed per cell by the seed (pieces keep the grain of the ground they were).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    pub grain: f32,
    /// Its sprite's draw order (its pieces' too); higher draws on top.
    pub layer: i32,
    /// Its colliders' and its pieces' friction.
    #[og::default(0.6)]
    #[og::min(0)]
    pub friction: f32,
    /// Its pieces' density (per square metre in 2D).
    #[og::default(1000)]
    #[og::min(1)]
    #[og::unit(kgPerM3)]
    pub density: f32,
    /// Its colliders' and pieces' collision layers, as og.Collider.layers.
    #[og::default(1)]
    pub layers: u32,
    /// The layers they collide with, as og.Collider.mask.
    #[og::default(4294967295)]
    pub mask: u32,
    /// How far, in cells, the collision outline may cut across the cells' stair steps.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(4)]
    pub tolerance: f32,
    /// An island cut loose with fewer cells vanishes instead of falling as an og.PixelPiece.
    #[og::default(4)]
    pub minPiece: u32,
    /// The most og.PixelPiece entities of this terrain at once: past it the oldest despawn.
    #[og::default(64)]
    #[og::min(1)]
    #[og::max(1024)]
    pub maxPieces: u32,
    /// Written: its solid cells (ground and bedrock).
    #[og::readonly]
    pub solid: u32,
}

/// A piece of an og.PixelTerrain cut loose (an island carve2d cut free, a piece explode2d threw or fracture2d broke off), written by og.destruction2d: a dynamic og.RigidBody with compound convex colliders preserving its cells' concavities and holes, drawn as its cells at its og.Transform (the bottom-left corner of its cell (0, 0), turning with the body). Its cells are world state; despawn it to clear it away.
#[og::component]
#[og::split(destruction2d, physics)]
pub struct PixelPiece {
    /// The og.PixelTerrain it was part of.
    #[og::readonly]
    pub terrain: Entity,
    /// Its cells across.
    #[og::readonly]
    pub width: u32,
    /// Its cells up.
    #[og::readonly]
    pub height: u32,
    /// Its solid cells.
    #[og::readonly]
    pub cells: u32,
    /// The tick it broke loose.
    #[og::readonly]
    pub tick: u32,
}

/// Cells of an og.PixelTerrain (or of an og.PixelPiece fracture2d broke) broke loose during the tick, read the tick after: one for each piece, in the order they were cut, for its sound, its dust, its score.
#[og::event]
#[og::split(destruction2d, physics)]
pub struct PixelDetached {
    /// The og.PixelTerrain.
    pub terrain: Entity,
    /// The og.PixelPiece it became; 0 for an island under minPiece, which vanished.
    pub piece: Entity,
    /// Its cells.
    pub cells: u32,
    /// Its centre.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// What broke it loose: CAUSE_CARVE, CAUSE_EXPLOSION or CAUSE_FRACTURE.
    pub cause: u32,
}

/// A round hole for og.destruction.carve2d.
#[og::desc]
pub struct Carve2dDesc {
    /// Its centre, in world space (its xy).
    #[og::unit(m)]
    pub point: Vector3,
    /// Its radius: every cell whose centre is within it is emptied (bedrock stays).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
}

/// A round patch of ground for og.destruction.fill2d.
#[og::desc]
pub struct Fill2dDesc {
    /// Its centre, in world space (its xy).
    #[og::unit(m)]
    pub point: Vector3,
    /// Its radius: every cell whose centre is within it is made solid.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Fill with bedrock (never carved) instead of ground.
    pub bedrock: bool,
}

/// A blast for og.destruction.explode2d.
#[og::desc]
pub struct Explosion2dDesc {
    /// Its centre, in world space (its xy).
    #[og::unit(m)]
    pub point: Vector3,
    /// The hole it blows in every og.PixelTerrain in reach.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// The width of the ring of ground round the hole that it breaks into pieces and throws (0 none): the ground there is cut into Voronoi pieces of about pieceCells cells, each an og.PixelPiece.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(m)]
    pub debris: f32,
    /// About how many cells each thrown piece has.
    #[og::default(24)]
    #[og::min(4)]
    pub pieceCells: u32,
    /// How fast it throws the pieces it cuts and the islands it cuts loose outwards, at its centre, falling linearly to nothing at radius plus debris; the og.PixelPiece entities already in reach take the same push on their og.Velocity.
    #[og::default(8)]
    #[og::min(0)]
    #[og::unit(mps)]
    pub speed: f32,
}

/// How og.destruction.fracture2d breaks a piece.
#[og::desc]
pub struct Fracture2dDesc {
    /// How many Voronoi pieces (fewer when some are under the terrain's minPiece cells).
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(256)]
    pub pieces: u32,
}

/// Empty a round hole in an og.PixelTerrain, this tick (applied by og.destruction2d after the game's systems, in the order called): the chunks it touches collide as their new outline before this tick's physics step, and what it cuts loose falls.
#[og::aliases("dig, carve terrain, crater, destroy ground")]
#[og::returns(
    "Refused for an entity without og.PixelTerrain, or a point or radius that is not finite."
)]
pub fn carve2d(
    /// The world.
    world: World,
    /// An entity with og.PixelTerrain.
    entity: Entity,
    /// Where and how big.
    desc: Carve2dDesc,
) -> Result<Void> {
}

/// Make a round patch of an og.PixelTerrain solid (ground, or bedrock), this tick, as carve2d. Bedrock stays bedrock.
#[og::aliases("build terrain, add ground, paint terrain")]
#[og::returns(
    "Refused for an entity without og.PixelTerrain, or a point or radius that is not finite."
)]
pub fn fill2d(
    /// The world.
    world: World,
    /// An entity with og.PixelTerrain.
    entity: Entity,
    /// Where, how big and what with.
    desc: Fill2dDesc,
) -> Result<Void> {
}

/// A blast on every og.PixelTerrain in reach, this tick, as carve2d: a hole of `radius`, the ring of ground `debris` wide round it cut into Voronoi pieces and thrown outwards, the islands it cuts loose and the pieces already in reach pushed outwards. Push other bodies with og.physics.applyImpulse.
#[og::aliases("2D explosion, worms explosion, blast terrain")]
#[og::returns("Refused for a point or a size that is not finite.")]
pub fn explode2d(
    /// The world.
    world: World,
    /// Its centre, reach and push.
    desc: Explosion2dDesc,
) -> Result<Void> {
}

/// Break an og.PixelPiece (or every cell of an og.PixelTerrain but its bedrock) into Voronoi pieces, this tick, as carve2d: each piece is an og.PixelPiece moving as what it broke from moved; the piece broken is despawned.
#[og::aliases("shatter 2D, break sprite, voronoi 2D")]
#[og::returns("Refused for an entity with neither.")]
pub fn fracture2d(
    /// The world.
    world: World,
    /// An entity with og.PixelPiece or og.PixelTerrain.
    entity: Entity,
    /// How many pieces.
    desc: Fracture2dDesc,
) -> Result<Void> {
}

/// The cell of an og.PixelTerrain under a world point, as the last tick left it: 0 empty, 255 bedrock, any other ground (fill2d writes 1). Outside the terrain, 0.
#[og::returns(
    "Refused for an entity without og.PixelTerrain, or one og.destruction2d has not yet filled (the tick after it is added)."
)]
pub fn cell2d(
    /// The world.
    world: World,
    /// An entity with og.PixelTerrain.
    entity: Entity,
    /// A world point (its xy).
    point: Vector3,
) -> Result<u32> {
}
