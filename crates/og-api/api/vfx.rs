//! Composed effects: one effect (a fireball's impact, a heal, a level-up) as a timeline of elements in a `file.vfx` declaration: emitters, meshes, trails, beams, lights, decals, glows, flipbooks, shakes and sounds.
//! An og.Vfx plays one from its startTick at its entity's MatrixWorld. Its visuals come from (asset, seed, startTick, the tick) alone, never world state, so a replay, restore or seek draws the same. In the tick the og.vfx system sends an og.VfxEvent for each `event` line, plays each `shake` and `sound`, and despawns an ended non-looping effect with its sounds (unless `despawn` is false).
#![og::module(vfx, core(VfxEvent, spawn, VfxSpawnDesc))]

/// A loaded composed effect (og.load.vfx): its elements and the emitters, effect materials, meshes, textures and sounds they name.
#[og::handle]
pub struct VfxAsset;

/// A VfxAsset handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = VfxAsset)]
pub struct VfxAsset;

/// Plays a composed effect at the entity's MatrixWorld from startTick (og.vfx.spawn makes one in a call).
#[og::component]
pub struct Vfx {
    /// The effect (og.load.vfx); 0 plays nothing.
    pub asset: VfxAsset,
    /// Its random seed: what `random` values, emitters and sound pitches pick (instances with different seeds differ).
    pub seed: u32,
    /// The tick it started: write the tick (`world.tick`) to play it, or to play it again. Its default, never written, waits: an effect spawned ahead of its use plays nothing until a tick is written.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    pub startTick: u32,
    /// Its size: offsets, meshes, trails, beams, lights' reach, decals and glows scale with it; its emitters are placed and shaped by the scaled transform.
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Multiplies the colour of everything it draws (linear; above 1 brightens).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// The share of its emitters' particles that are born (0 to 1): 0.5 draws half the sparks and smoke of the same effect, each emitter thinned by its own pick, so a smaller fire or a distant one costs less.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Turns the hue of everything it draws, about the grey axis after its tint: the same fire blue for ice (about 3.1) or green for poison; white, grey and black stay. Trails', beams' and decals' textures keep their colours.
    #[og::unit(rad)]
    pub hue: f32,
    /// Its values of the effect's `param` lines, in the order declared (og.vfx.info's params); past the list's length a param's default. Elements read them with `when` and `amount` (file:vfx): one file, a critical hit or a weaker cast.
    pub params: List<f32, 4>,
    /// Despawn the entity on the tick after a non-looping effect ends.
    #[og::default(true)]
    pub despawn: bool,
    /// Three.js layers, as Mesh.layers: its emitters and effect meshes are drawn by cameras whose masks share a bit with it.
    #[og::default(1)]
    pub layers: u32,
    /// Draw it in the 2D sprite order at `layer` (a hit spark over a tile background) instead of with the 3D scene: its flipbooks become flat sprites, its glows and meshes, trails and sprite-mode emitters draw at that layer. Spawning one with a beam, light, decal or a billboard or mesh emitter is refused (og.vfx.spawn), as those have no 2D draw.
    pub layered: bool,
    /// With layered: the sprite layer it is drawn in, before that layer's sprites.
    pub layer: i32,
    /// Written by og.vfx: the last tick it ran this effect through (its events, shakes and sounds up to there are sent). Writing startTick again plays it from the start.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    #[og::readonly]
    pub ran: u32,
    /// Written by og.vfx: scaled seconds elapsed since startTick (advances with the entity's og.TimeGroup).
    #[og::unit(s)]
    #[og::readonly]
    pub elapsed: f64,
}

/// A composed effect reached one of its `event` lines (an `impact` line included, named `impact`): the frame a fireball lands, a slash connects, a spell resolves. Read in the tick after, like every event; a replay sends the same.
#[og::event]
pub struct VfxEvent {
    /// The entity with the og.Vfx.
    pub entity: Entity,
    /// The effect.
    pub asset: VfxAsset,
    /// The event's name (at most 63 bytes).
    pub name: String,
    /// Its time in the effect.
    #[og::unit(s)]
    pub time: f32,
}

/// Where and how og.vfx.spawn plays an effect.
#[og::desc]
pub struct VfxSpawnDesc {
    /// The effect (og.load.vfx).
    pub asset: VfxAsset,
    /// Where: in the world, or in the parent's space with a parent.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its turn, as position.
    pub quaternion: Quaternion,
    /// An entity to follow (a sword's tip, a character's chest): the effect's entity becomes its child, so it moves with it and despawns with it.
    pub parent: Option<Entity>,
    /// Its size (og.Vfx.scale).
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Its tint (og.Vfx.tint).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// The share of its particles born (og.Vfx.emission).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Its hue turn (og.Vfx.hue).
    #[og::unit(rad)]
    pub hue: f32,
    /// Its params' values (og.Vfx.params; at most 4).
    pub params: List<f32>,
    /// Its seed (og.Vfx.seed); 0 takes one from the new entity's id, so each instance differs and a replay repeats it.
    pub seed: u32,
    /// Seconds before it starts (og.Vfx.startTick that many ticks on, rounded up): a chain of blasts spawned at once goes off in turn. 0 starts it this tick.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
    /// Three.js layer mask (og.Vfx.layers).
    #[og::default(1)]
    pub layers: u32,
    /// Draw it in the 2D sprite order at `layer` instead of with the 3D scene (og.Vfx.layered).
    pub layered: bool,
    /// With layered: the sprite layer it is drawn in, before that layer's sprites (og.Vfx.layer).
    pub layer: i32,
}

/// A loaded composed effect.
pub struct VfxInfo {
    /// Its handle.
    pub asset: VfxAsset,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Whether it starts over at its end.
    pub r#loop: bool,
    /// Its events' names in time order, `impact` included.
    pub events: List<String>,
    /// Its impact's time, or -1 without one.
    #[og::unit(s)]
    pub impact: f32,
    /// Its elements' kinds, in file order (emitter, mesh, trail, beam, light, decal, glow, flipbook, shake, sound).
    pub elements: List<String>,
    /// Its `param` lines' names, in file order: og.Vfx.params' order.
    pub params: List<String>,
}

/// Play a composed effect now: a new entity with og.Transform (at the desc's position and rotation, a child of its parent when it has one) and og.Vfx started at this tick (world.tick). A system calling it writes og.Transform, og.Vfx and, with a parent, og.Parent. The entity despawns when the effect ends (og.Vfx.despawn).
#[og::aliases(
    "play effect, spawn particle effect, play vfx, spawn effect at, Unity Instantiate particle prefab, Unreal SpawnSystemAtLocation, SpawnSystemAttached, Godot GPUParticles3D restart, Effekseer play"
)]
#[og::returns(
    "Refused for an asset not loaded in this world, a dead parent or more than 4 params."
)]
pub fn spawn(
    /// The world.
    world: World,
    /// The effect and where.
    desc: VfxSpawnDesc,
) -> Result<Entity> {
}

/// What a loaded composed effect holds.
#[og::returns("Refused for an effect not loaded in this world.")]
pub fn info(
    /// The world.
    world: World,
    /// The effect.
    asset: VfxAsset,
) -> Result<VfxInfo> {
}
