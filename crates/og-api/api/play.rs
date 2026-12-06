//! Mechanisms that span domains, as facts. An og.HitVolume (on a bone through og.BoneAttachment, or on any entity) is swept from where it was at the last tick to where it is, so a fast swing meets what it passed through, and strikes each og.HurtVolume of another team, and the colliders on its layers, once a swing: og.HitEvent. og.play.candidates lists what is in range, in a cone and in sight. Damage, prompts and choices are the game's rules.
#![og::module(play, core(HitVolume, HurtVolume, HitEvent, candidates))]

/// A hit or hurt volume's shape: og.HitVolume.shape and og.HurtVolume.shape.
pub enum VolumeShape {
    /// A sphere of `radius` (a circle in 2D).
    sphere,
    /// A capsule along its local y of `radius`, with `height` between the cap centres (three.js CapsuleGeometry).
    capsule,
    /// A box of `size`, its full extents (three.js BoxGeometry).
    r#box,
}

/// A VolumeShape field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = VolumeShape)]
pub struct VolumeShape;

/// What strikes: a shape at its entity's simulation pose (its og.Transform after its parents', a posed bone's frame with og.BoneAttachment; og.motion's drawn pose is never read). While `active` it is swept each tick from its last pose, along the turn and slide between the two, and strikes each og.HurtVolume of another team and owner, and each collider on `colliders`, once per owner's swing (og.HitEvent). Sizes are scaled by the entity's world scale.
#[og::aliases(
    "hitbox, attack box, weapon trace, melee hit detection, sword collider, active frames, Unreal weapon trace, Unity hitbox trigger, Godot Hitbox Area3D"
)]
#[og::component]
pub struct HitVolume {
    /// Its shape.
    pub shape: VolumeShape,
    /// A box's full extents.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: Vector3,
    /// A sphere's or capsule's radius.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// A capsule's distance between its cap centres.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// The shape's centre in its entity's frame.
    #[og::unit(m)]
    pub offset: Vector3,
    /// The shape's rotation in its entity's frame; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Whether it strikes this tick (an attack's active window). Swept from its last pose only when it was active at the last tick too; its first active tick tests where it is.
    pub active: bool,
    /// Its team: it never strikes an og.HurtVolume of the same team (as og.AiAgent.team).
    pub team: u32,
    /// Whose swing it is: a target is struck once per owner and swing, whichever of the owner's volumes meets it, and never the owner's own hurt volumes; 0 is its own entity.
    pub owner: Entity,
    /// Which swing it is part of: change it for the next swing, and each target can be struck again. A swing is forgotten once none of its owner's volumes holds it.
    pub swing: u32,
    /// The collider layers (og.Collider.layers bits) it strikes besides hurt volumes: walls, props; 0 strikes no collider.
    pub colliders: u32,
    /// Written: where its shape's centre was at the last tick.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub lastPosition: Vector3,
    /// Written: its shape's rotation at the last tick.
    #[og::readonly]
    pub lastQuaternion: Quaternion,
    /// Written: whether it was active at the last tick (the sweep starts from the last pose).
    #[og::readonly]
    pub wasActive: bool,
}

/// What can be struck: a shape at its entity's simulation pose, as og.HitVolume's (a bone through og.BoneAttachment). An og.HitVolume of another team and owner strikes its owner once a swing, at the first of the owner's hurt volumes it meets. Sizes are scaled by the entity's world scale.
#[og::aliases("hurtbox, damage box, body hitbox, weak point, Godot Hurtbox")]
#[og::component]
pub struct HurtVolume {
    /// Its shape.
    pub shape: VolumeShape,
    /// A box's full extents.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub size: Vector3,
    /// A sphere's or capsule's radius.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// A capsule's distance between its cap centres.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub height: f32,
    /// The shape's centre in its entity's frame.
    #[og::unit(m)]
    pub offset: Vector3,
    /// The shape's rotation in its entity's frame; a zero quaternion is no rotation.
    pub quaternion: Quaternion,
    /// Its team: an og.HitVolume of the same team never strikes it.
    pub team: u32,
    /// Who is struck (og.HitEvent.target): a body's hurt volumes share their owner, so a swing strikes it once; 0 is its own entity.
    pub owner: Entity,
}

/// A hit volume struck a target for the first time in its owner's swing, sent the tick it met it, in hit volume entity order, then where along its sweep, then target. A fact: what it does (damage, a stagger, a spark) is the game's.
#[og::aliases("hit detected, on hit, attack landed, OnTriggerEnter hitbox")]
#[og::event]
pub struct HitEvent {
    /// The og.HitVolume's entity.
    pub volume: Entity,
    /// Its owner (og.HitVolume.owner, or the volume when that is 0).
    pub owner: Entity,
    /// Its swing.
    pub swing: u32,
    /// Who was struck: the og.HurtVolume's owner, or the collider's entity.
    pub target: Entity,
    /// The og.HurtVolume met first; 0 for a collider.
    pub hurt: Entity,
    /// Where they met, on the target's surface (inside it when the volume's core is).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// The direction from the target towards the volume there: a knockback's, a spark's.
    pub normal: Vector3,
}

/// Where og.play.candidates looks from, how far, in which cone, among which entities and whether it looks for walls in between.
#[og::desc]
pub struct CandidatesDesc {
    /// The point looked from, in world space.
    #[og::unit(m)]
    pub from: Vector3,
    /// The direction angles are measured from; it need not be normalised and must not be zero.
    #[og::default(0, 0, -1)]
    pub forward: Vector3,
    /// How far it looks; 0 finds nothing.
    #[og::min(0)]
    #[og::unit(m)]
    pub range: f32,
    /// The cone's half angle about `forward`; 0, or π and more, takes every direction.
    #[og::min(0)]
    #[og::unit(rad)]
    pub cone: f32,
    /// The component the entities carry (og.Interactable, a game's component), by its name.
    pub with: String,
    /// Cast a ray to each one through `filter`: Candidate.visible is false when a collider stands in between.
    pub sight: bool,
    /// The colliders that block sight (exclude: the looker's own body).
    pub filter: QueryFilter,
}

/// An entity og.play.candidates found.
pub struct Candidate {
    /// The entity.
    pub entity: Entity,
    /// From the point to its world position.
    #[og::unit(m)]
    pub distance: f32,
    /// Between the forward direction and the direction to it, 0 to π.
    #[og::unit(rad)]
    pub angle: f32,
    /// No collider of the filter stands in between (true when sight was not asked).
    pub visible: bool,
}

/// Every entity carrying a component within a range and a cone of a point, nearest first (equal distances in entity order), with its distance, angle and whether it is in sight: what an interaction prompt, a lock-on or an aim assist picks from by its own rule. Inside a system it sees the colliders as castRay does.
#[og::aliases(
    "nearby entities, targets in range, lock-on candidates, interactables in view, find in cone, Unity OverlapSphere then filter"
)]
#[og::returns(
    "The candidates; refused for a zero forward, a range or point that is not finite, or a component that was never declared."
)]
pub fn candidates(
    /// The world.
    world: World,
    /// Where, how far, the cone, the component and sight.
    desc: CandidatesDesc,
) -> Result<List<Candidate>> {
}
