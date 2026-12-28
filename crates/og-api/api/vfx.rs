//! Composed effects: one effect (a fireball's impact, a heal, a level-up) as a timeline of elements in a `file.vfx` declaration: emitters, meshes, trails, beams, lights, decals, glows, solids, debris, wind, forces, fog, stirred water, contacts with what is in their way, changes to the model it is on, flipbooks, shakes, hit stops, slow motion, screen effects and sounds.
//! The effect itself is a file the game writes, drawn before it is built: `og api show file:vfx` gives the steps.
//! An og.Vfx plays from startTick at its entity's MatrixWorld. Its clock follows global and group scale. Set pauseOnHitStop for pose-bound effects; leave it off for sparks that continue flying. The og.vfx system sends og.VfxEvent for each event, plays shakes and sounds, moves flipbook children and sends og.VfxEnded after the last part expires.
#![og::module(vfx, core(VfxEvent, VfxEnded, VfxHit, spawn, VfxSpawnDesc))]

/// A loaded composed effect (og.load.vfx): its elements and the emitters, effect materials, meshes, textures and sounds they name.
#[og::handle]
pub struct VfxAsset;

/// A VfxAsset handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = VfxAsset)]
pub struct VfxAsset;

/// When a composed effect's hit-stop and slow-motion elements may hold the game's time.
pub enum VfxHitStop {
    /// Outside a lockstep session (og.Lockstep.enabled): one player's blow does not stop the others.
    auto,
    /// In a session too; every peer stops on the same tick.
    always,
    /// Never.
    never,
}

/// A VfxHitStop field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = VfxHitStop)]
pub struct VfxHitStop;

/// Plays a composed effect at the entity's MatrixWorld from startTick. Global and group scale multiply; zero pauses cues and particles alike. Hit stops and slow-motion elements hold it only with pauseOnHitStop.
#[og::component]
pub struct Vfx {
    /// The effect (og.load.vfx), a `file.vfx` made for this game (`og api show file:vfx` gives the steps); 0 plays nothing.
    pub asset: VfxAsset,
    /// Its random seed: what `random` values, emitters and sound pitches pick (instances with different seeds differ).
    pub seed: u32,
    /// Who caused the effect (0 for none). Copied to og.VfxEvent even if despawned; does not parent the effect.
    #[og::weak]
    pub source: Entity,
    /// Game surface tag, as on og.Collider (0 if unspecified). Copied to og.VfxEvent.
    pub surfaceTag: u32,
    /// The tick it started: write the tick (`world.tick`) to play it, or to play it again (from its start, even in the tick og.vfx ran it). Its default, never written, waits: an effect spawned ahead of its use plays nothing until a tick is written.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    pub startTick: u32,
    /// The tick it stops (0, or one before startTick: none): from then it starts nothing and sends no events, its emitters stop emitting and its flipbooks, meshes, glows, lights, beams and decals go, while its particles, trails and sounds live out; then it ends (og.VfxEnded). A non-looping effect stops so at its end. Write `world.tick` to stop a looping aura or a channelled beam.
    #[og::unit(tick)]
    pub stopTick: u32,
    /// Its size: offsets, meshes, trails, beams, lights' reach, decals and glows scale with it; its emitters are placed and shaped by the scaled transform.
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Multiplies the colour of everything it draws, its glows and lights included (linear; above 1 brightens). Its emissive looks are as bright at night as by day, and its lights brighten in the dark without burning what they light; one that should be the scene's own light has `exposureWeight: 1` (file:vfx).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// How much of all of it there is, 1 as written; write it each tick to bring an effect up or let it die away. It multiplies every element's own `amount` (file:vfx): the size of meshes, glows, decals and flipbooks, the width of trails and beams, the brightness of lights, the share of particles and debris (up to all of them), how strong its winds, forces, fogs, stirred water, shakes, slow motion and screen elements are, how long a hit stop holds, how loud its sounds are when they start. Contacts land the same.
    #[og::default(1)]
    #[og::min(0)]
    pub amount: f32,
    /// The share of its emitters' particles that are born (0 to 1): 0.5 draws half the sparks and smoke of the same effect, each emitter thinned by its own pick, so a smaller fire or a distant one costs less.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Turns the hue of everything it draws, about the grey axis after its tint: the same fire blue for ice (about 3.1) or green for poison; white, grey and black stay. Trails', beams' and decals' textures keep their colours.
    #[og::unit(rad)]
    pub hue: f32,
    /// Multiplies its sound elements' volume; 0 starts none of them. A pack's gunshot under a weapon that has its own sound, or eight of one effect at once.
    #[og::default(1)]
    #[og::min(0)]
    pub volume: f32,
    /// Multiplies its shake elements' trauma; 0 shakes no camera. A blast seen from a command view, or far from the player.
    #[og::default(1)]
    #[og::min(0)]
    pub shake: f32,
    /// When its hit-stop and slow-motion elements hold the game's time. An enemy's or a distant effect: `never`.
    pub hitStop: VfxHitStop,
    /// The time groups (og.TimeGroup) its hit-stop and slow-motion elements hold; empty, the whole world. The two in a duel freeze while the crowd, the rain and the physics go on.
    pub timeGroups: List<u32, 4>,
    /// Lets its force elements push the game's bodies, and how hard: 1 as the effect was written. 0, the default, pushes nothing, as that changes the game. Its wind needs no leave: it moves what hangs and drifts, and bodies the game gave an airDrag.
    #[og::min(0)]
    pub push: f32,
    /// Multiplies its screen elements (flash, blur, colour); 0 leaves the picture alone. For a photosensitivity setting, or an effect that is not the player's.
    #[og::default(1)]
    #[og::min(0)]
    pub screen: f32,
    /// Its values of the effect's `param` lines, in the order declared (og.vfx.info's params); past the list's length a param's default. Elements read them with `when` and `amount` (file:vfx): one file, a critical hit or a weaker cast.
    pub params: List<f32, 4>,
    /// Despawn the entity, with what it holds, when the effect ends (og.VfxEnded). Off by default, so an og.Vfx added to a character, a weapon or a prop leaves it be; og.vfx.spawn's entity is the effect's own and sets it.
    pub despawn: bool,
    /// Three.js layers, as Mesh.layers: its emitters and effect meshes are drawn by cameras whose masks share a bit with it.
    #[og::default(1)]
    pub layers: u32,
    /// Higher draws first under maxVfx and maxVfxParticles pressure. Equal priorities keep looping effects first, then larger screen coverage bands, then newer effects. Drawing never gates cues.
    pub priority: i32,
    /// How far the effect reaches, scale included. Only over budget, within the same priority and looping class: what covers less of the main camera's view goes first, what is behind it before all. Zero takes 1.5 m times scale; say it for one much larger.
    #[og::min(0)]
    #[og::unit(m)]
    pub significanceRadius: f32,
    /// Freeze this effect's clock during hit stop, including any pending cues and trail history. Defaults to false.
    pub pauseOnHitStop: bool,
    /// Local direction from the trail head across its width. Zero faces the camera; a nonzero axis sweeps the trail's width from its moving socket in 3D.
    pub trailAxis: Vector3,
    /// A second moving socket for 3D trails, instead of trailAxis. Width multiplies the span from the trail head to this entity (1 reaches it). A missing target breaks the strip.
    /// In dump_render, match vfx.sweeps by entity and element to vfx.effects and its layer index. elapsed is effect-local seconds. Save one sweep with at least two poses for `og preview vfx --motion`; sampling false means only the tail remains.
    pub trailTarget: Entity,
    /// End all beam elements at this entity's drawn world position. Zero uses each authored `to`. A missing target hides only the beams.
    pub beamTarget: Entity,
    /// Where its emitters' seeking particles go (an emitter's `seek`, file:vfx): this entity, wherever it moves. Coins to a purse, souls to the caster. Zero, or an entity that is gone: each emitter's own place.
    pub particleTarget: Entity,
    /// The entity whose model its body elements change, with the models attached under it. Zero: the one this entity is on, its own or the nearest above it (spawn it with the character as parent).
    pub body: Entity,
    /// Draw it in the 2D sprite order at `layer` (a hit spark over a tile background) instead of with the 3D scene: its flipbooks become flat sprites, its glows and meshes, trails and sprite-mode emitters draw at that layer. To face it left, turn its entity half round y (quaternion { x: 0, y: 1, z: 0, w: 0 }): all of it is mirrored, drawings too. Spawning one with a light, decal, solid, debris, body, fog, water or a billboard or mesh emitter is refused (og.vfx.spawn), as those have no 2D draw; an og.Vfx written by hand leaves them out and logs a warning for each.
    pub layered: bool,
    /// With layered: the sprite layer it is drawn in, before that layer's sprites.
    pub layer: i32,
    /// Written by og.vfx: the last tick it ran this effect through (its events, shakes and sounds up to there are sent).
    #[og::default(4294967295)]
    #[og::unit(tick)]
    #[og::readonly]
    pub ran: u32,
    /// Written by og.vfx: the startTick it ran from; another startTick plays the effect from its start.
    #[og::default(4294967295)]
    #[og::unit(tick)]
    #[og::readonly]
    pub ranFrom: u32,
    /// Written by og.vfx: the effect's seconds since startTick, on its clock (the global time scale times its og.TimeGroup's).
    #[og::unit(s)]
    #[og::readonly]
    pub elapsed: f64,
    /// Written by og.vfx: its seconds when stopTick stopped it, or -1.
    #[og::default(-1)]
    #[og::unit(s)]
    #[og::readonly]
    pub stoppedAt: f64,
    /// Written by og.vfx: it stopped and what it left lived out (og.VfxEnded was sent); it draws and plays nothing until startTick is written again.
    #[og::readonly]
    pub ended: bool,
}

/// An element's bone anchor, or a child of the effect or anchor: a `flipbook` sprite moved and played on the effect's clock (og.Flipbook.playing false, so only the effect's events fire), a `sound` element's spatial og.AudioSource, a `wind`, `force`, `fog` or `water` element's og.WindMotor, og.ForceField, og.FogVolume or og.WaterStir, or a contact's og.VfxContact. og.vfx reclaims sprites, those regions and contacts at the element's end, sounds once played and anchors with the effect.
#[og::component]
pub struct VfxPart {
    /// On a bone anchor, the og.Vfx entity it serves. Zero on what a part plays.
    #[og::readonly]
    #[og::weak]
    pub anchorFor: Entity,
    /// The element's index in the effect (og.vfx.info's elements).
    #[og::readonly]
    pub element: u32,
    /// The og.Vfx.startTick it was played from.
    #[og::unit(tick)]
    #[og::readonly]
    pub run: u32,
    /// The effect's seconds (og.Vfx.elapsed) when it started.
    #[og::unit(s)]
    #[og::readonly]
    pub born: f64,
}

/// What a composed effect's `contact` element, or a beam with a `contact` (file:vfx), meets as of the tick: on an og.VfxPart child og.vfx keeps while the element lasts. Read it to follow where a held beam ends; og.VfxHit says when one lands.
#[og::component]
pub struct VfxContact {
    /// The og.Vfx entity it belongs to.
    #[og::readonly]
    #[og::weak]
    pub effect: Entity,
    /// The element's index in the effect (og.vfx.info's elements).
    #[og::readonly]
    pub element: u32,
    /// The collider it touches; 0 while it touches none.
    #[og::readonly]
    #[og::weak]
    pub other: Entity,
    /// The share of its way it gets before it touches something; 1 is all of it. The beam is drawn so long.
    #[og::default(1)]
    #[og::readonly]
    pub reach: f32,
    /// Where the element was, in the world.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub place: Vector3,
    /// The effect's seconds (og.Vfx.elapsed) when it last landed, or -1.
    #[og::default(-1)]
    #[og::unit(s)]
    #[og::readonly]
    pub struck: f64,
}

/// A composed effect's contact landed: it came to touch a collider, or has touched it for another `every` seconds (file:vfx). Read in the tick after, like every event, for what the game makes of a hit: damage, a push, a score. A replay sends the same.
#[og::event]
pub struct VfxHit {
    /// The entity with the og.Vfx.
    pub entity: Entity,
    /// The effect.
    pub asset: VfxAsset,
    /// The element's index in the effect (og.vfx.info's elements).
    pub element: u32,
    /// The effect's source (0 for none).
    pub source: Entity,
    /// The collider it touches.
    pub other: Entity,
    /// The body that collider belongs to: `other` itself, or the ancestor a compound's child is part of.
    pub body: Entity,
    /// Where, in the world.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// Out of the surface there.
    pub normal: Vector3,
    /// The collider's surfaceTag.
    pub surfaceTag: u32,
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
    /// Effective values when the event fired, including defaults, in og.vfx.info's params order.
    pub params: List<f32, 4>,
    /// The effect's seed when the event fired.
    pub seed: u32,
    /// The effect's source when the event fired (0 for none; may have despawned).
    pub source: Entity,
    /// The effect's surfaceTag when the event fired (0 if unspecified).
    pub surfaceTag: u32,
}

/// A composed effect ended: it stopped (og.Vfx.stopTick, or a non-looping effect's end) and its particles, trails and sounds lived out. Read in the tick after; with og.Vfx.despawn its entity is gone by then.
#[og::event]
pub struct VfxEnded {
    /// The entity with the og.Vfx.
    pub entity: Entity,
    /// The effect.
    pub asset: VfxAsset,
}

/// A spatial element to play at a named bone or socket.
pub struct VfxAnchor {
    /// Zero-based index in og.vfx.info's elements, including after og.vfx.select. Must be selected and not a body, shake, hit stop or slow motion.
    pub element: u32,
    /// Name in the parent's og.Skeleton (1 to 64 UTF-8 bytes).
    pub bone: String,
}

/// Where and how og.vfx.spawn plays an effect.
#[og::desc]
pub struct VfxSpawnDesc {
    /// The effect (og.load.vfx).
    pub asset: VfxAsset,
    /// Who caused the effect (og.Vfx.source), independent of parent.
    pub source: Option<Entity>,
    /// Game surface tag (og.Vfx.surfaceTag), e.g. a hit's surfaceTag. Defaults to 0.
    pub surfaceTag: u32,
    /// Where: in the world, or in the parent's space with a parent.
    #[og::unit(m)]
    pub position: Vector3,
    /// Its turn, as position.
    pub quaternion: Quaternion,
    /// An entity to follow (a sword's tip, a character's chest): the effect's entity becomes its child, so it moves with it and despawns with it.
    pub parent: Option<Entity>,
    /// With a parent that has og.Animation: the node it follows (og.BoneAttachment.node: a hand, a muzzle socket), position and quaternion then in the node's space. Mutually exclusive with `bone`.
    pub node: Option<u32>,
    /// With a parent that has og.Animation: the bone or socket name it follows (og.BoneAttachment.bone), position and quaternion then in that bone's space. Mutually exclusive with `node`.
    pub bone: Option<String>,
    /// With parent, instead of bone or node: attach individual elements to that parent's bones. Give each element at most once. Each anchor takes the spawn position and quaternion in its bone's space. Other elements follow the effect entity. All share its seed, clock, events and lifetime.
    pub anchors: List<VfxAnchor>,
    /// Its time group (og.TimeGroup.group, 0 to 15): the effect plays at that group's scale, as its owner does.
    pub timeGroup: Option<u32>,
    /// Its size (og.Vfx.scale).
    #[og::default(1)]
    #[og::min(0)]
    pub scale: f32,
    /// Its tint (og.Vfx.tint).
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// How much of all of it there is (og.Vfx.amount): 1 as written, 0.3 a weak cast, 2 a mighty one.
    #[og::default(1)]
    #[og::min(0)]
    pub amount: f32,
    /// The share of its particles born (og.Vfx.emission).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub emission: f32,
    /// Its hue turn (og.Vfx.hue).
    #[og::unit(rad)]
    pub hue: f32,
    /// Its sounds' volume multiplier (og.Vfx.volume); 0 plays it silent.
    #[og::default(1)]
    #[og::min(0)]
    pub volume: f32,
    /// Its camera shakes' multiplier (og.Vfx.shake); 0 shakes nothing.
    #[og::default(1)]
    #[og::min(0)]
    pub shake: f32,
    /// When its hit-stop and slow-motion elements hold the game's time (og.Vfx.hitStop).
    pub hitStop: VfxHitStop,
    /// The time groups they hold, up to 4 (og.Vfx.timeGroups); empty, the whole world.
    pub timeGroups: List<u32>,
    /// How hard its force elements push the game's bodies (og.Vfx.push): 1 as written, 0 (the default) not at all.
    #[og::min(0)]
    pub push: f32,
    /// Its screen elements' multiplier (og.Vfx.screen); 0 leaves the picture alone.
    #[og::default(1)]
    #[og::min(0)]
    pub screen: f32,
    /// Up to four values by position or name. Omitted names use file defaults. In TypeScript, `solo` and `mute` select `when` switches by name (og.vfx.info's switches); mute wins.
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
    /// Drawing priority under budget pressure (og.Vfx.priority). Higher survives longer.
    pub priority: i32,
    /// How far it reaches, scale included, which ranks it under budget pressure (og.Vfx.significanceRadius). Zero takes 1.5 m times scale.
    #[og::min(0)]
    #[og::unit(m)]
    pub significanceRadius: f32,
    /// Freeze with the animated pose during hit stop (og.Vfx.pauseOnHitStop).
    pub pauseOnHitStop: bool,
    /// Local direction across a 3D trail, from its anchor to its other edge (og.Vfx.trailAxis). Omit for camera-facing trails.
    pub trailAxis: Vector3,
    /// Sweep between the trail head and this entity (og.Vfx.trailTarget). Mutually exclusive with trailAxis.
    pub trailTarget: Option<Entity>,
    /// Follow a moving entity with the beams' far ends (og.Vfx.beamTarget).
    pub beamTarget: Option<Entity>,
    /// Where its emitters' seeking particles go, as it moves (og.Vfx.particleTarget).
    pub particleTarget: Option<Entity>,
    /// The entity whose model its body elements change (og.Vfx.body). Omit for the parent's, or the nearest above it.
    pub body: Option<Entity>,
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
    /// The sustain window [start, end] in seconds, or empty without one.
    pub sustain: List<f32>,
    /// Its events' names in time order, `impact` included.
    pub events: List<String>,
    /// Its impact's time, or -1 without one.
    #[og::unit(s)]
    pub impact: f32,
    /// Its elements' kinds, in file order (emitter, mesh, trail, beam, light, decal, glow, solid, debris, body, wind, force, fog, water, contact, flipbook, shake, hit-stop, slow-motion, screen, sound).
    pub elements: List<String>,
    /// Its `param` lines' names, in file order: og.Vfx.params' order.
    pub params: List<String>,
    /// Values used for omitted parameters, in params order.
    pub defaults: List<f32>,
    /// Names used as element `when` switches, in params order.
    pub switches: List<String>,
}

/// Play a composed effect now: a new entity with og.Transform (at the desc's position and rotation, a child of its parent when it has one) and og.Vfx started at this tick (world.tick) with despawn set, so the entity despawns when the effect ends. A system calling it writes og.Transform, og.Vfx and, with a parent, og.Parent; with a node, bone or anchors og.BoneAttachment, with a timeGroup og.TimeGroup. With anchors also read og.Skeleton and write og.VfxPart.
#[og::aliases(
    "play effect, spawn particle effect, play vfx, spawn effect at, Unity Instantiate particle prefab, Unreal SpawnSystemAtLocation, SpawnSystemAttached, Godot GPUParticles3D restart, Effekseer play"
)]
#[og::returns(
    "Refused for an asset not loaded in this world, a dead parent, a node without a parent, invalid or duplicate element anchors, or more than 4 params."
)]
pub fn spawn(
    /// The world.
    world: World,
    /// The effect and where.
    desc: VfxSpawnDesc,
) -> Result<Entity> {
}

/// Return a cached asset that plays only the selected elements without changing the original. Keeps element indices, seeds, parameters and the event timeline. og.vfx.info still lists all elements.
#[og::returns(
    "Refused for an unloaded asset, an empty selection or an index outside the asset or current selection."
)]
pub fn select(
    /// The world.
    world: World,
    /// The loaded effect or a previous selection.
    asset: VfxAsset,
    /// Zero-based indices into og.vfx.info's elements, not a camera layer mask. Order and duplicates do not matter.
    layers: List<u32>,
) -> Result<VfxAsset> {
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
