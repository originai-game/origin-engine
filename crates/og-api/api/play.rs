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
    /// Optional hit-zone identifier (e.g. 0 = body, 1 = head, 2 = limb).
    pub zone: u32,
    /// Damage multiplier for this hurt zone (default 1.0). When a single swing overlaps multiple hurt volumes of the same owner in one step, the highest multiplier wins.
    #[og::default(1)]
    #[og::min(0)]
    pub multiplier: f32,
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
    /// Hit-zone identifier from the struck og.HurtVolume (0 for colliders).
    pub zone: u32,
    /// Damage multiplier from the struck og.HurtVolume (1.0 for colliders).
    pub multiplier: f32,
    /// Surface material tag of the struck og.Collider at `point`, a terrain's its layer's there (0 for hurt volumes).
    pub surfaceTag: u32,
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
    /// Maximum candidates returned (0: unlimited).
    pub limit: u32,
}

/// An entity og.play.candidates found.
pub struct Candidate {
    /// The entity.
    pub entity: Entity,
    /// From the point looked from to the point it is judged by.
    #[og::unit(m)]
    pub distance: f32,
    /// Between the forward direction and the direction to the point it is judged by, 0 to π.
    #[og::unit(rad)]
    pub angle: f32,
    /// No collider of the filter stands in between (true when sight was not asked).
    pub visible: bool,
}

/// Every entity carrying a component within a range and a cone of a point, nearest first (equal distances in entity order), with its distance, angle and whether it is in sight: what an interaction prompt, a lock-on or an aim assist picks from by its own rule. Each entity is judged by one point for range, cone and sight alike: the centre of the world bounds of its own colliders (a door leaf's middle, not its hinge), else its world position. Inside a system it sees the colliders as castRay does.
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

/// Every live entity carrying a component, in entity order (index, then generation), with no fixed entity cap. Inside a system the component must be among its declared reads or writes.
#[og::returns("Entities carrying `component`, sorted in entity order; refused if `component` is unknown or undeclared in the running system.")]
pub fn entitiesWith(
    /// The world.
    world: World,
    /// The component's reflected name (e.g. `"og.Attack"`).
    component: String,
) -> Result<List<Entity>> {
}

// ── Gameplay Tags ────────────────────────────────────────────────────────────

/// Increment the ref-counted hierarchical tag (e.g. `"State.Combat.Stunned"`) on `entity`; returns its new refcount.
pub fn tagAdd(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Dot-delimited tag string (e.g. `"State.Combat.Stunned"`).
    tag: String,
) -> Result<u32> {
}

/// Decrement the ref-counted tag on `entity` (removing at 0); returns its remaining refcount.
pub fn tagRemove(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Dot-delimited tag string.
    tag: String,
) -> Result<u32> {
}

/// Whether `entity` carries any tag matching exact or dot-bounded prefix `tag`.
pub fn tagHas(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Exact tag or dot-bounded prefix.
    tag: String,
) -> bool {
}

/// Whether `entity` carries every tag in `tags`.
pub fn tagHasAll(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Tags or prefixes that must all match.
    tags: List<String>,
) -> bool {
}

/// Whether `entity` carries at least one tag in `tags`.
pub fn tagHasAny(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Tags or prefixes where any match succeeds.
    tags: List<String>,
) -> bool {
}

/// All active tags on `entity`, sorted lexicographically.
pub fn tags(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
) -> List<String> {
}

// ── Attributes & Modifiers ───────────────────────────────────────────────────

/// How an attribute modifier transforms an attribute's base value.
pub enum AttrOp {
    /// Add to base.
    add,
    /// Sum percent modifiers and multiply by `1 + sum`.
    percent,
    /// Multiply sequentially by `1 + amount`.
    multiply,
    /// Override base/add/percent/multiply (highest override wins).
    r#override,
}

/// Parameters for `og.play.attrDefine`.
#[og::desc]
pub struct AttrDesc {
    /// Target entity.
    pub entity: Entity,
    /// Attribute name (e.g. `"stamina"`, `"attackPower"`).
    pub name: String,
    /// Initial base and current pool value.
    pub base: f32,
    /// Lower clamp bound (ignored when `min > max`).
    pub min: f32,
    /// Upper clamp bound (set `max < min` for unbounded).
    #[og::default(1000000)]
    pub max: f32,
}

/// Parameters for `og.play.attrAddModifier`.
#[og::desc]
pub struct AttrModifierDesc {
    /// Target entity.
    pub entity: Entity,
    /// Attribute name.
    pub name: String,
    /// Source entity or non-zero tag id (0 allows stacking anonymous modifiers).
    pub source: Entity,
    /// Modifier operation.
    pub op: AttrOp,
    /// Modifier amount.
    pub amount: f32,
    /// Duration in moving ticks (0 = permanent until removed).
    pub durationTicks: u32,
}

/// Define (or reset) a named attribute on `entity` in the `og.play` store (no entity cap).
pub fn attrDefine(
    /// The world.
    world: World,
    /// Attribute definition.
    desc: AttrDesc,
) -> Result<Void> {
}

/// Effective modified value of `(entity, name)`, or null if undefined.
pub fn attrGet(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name.
    name: String,
) -> Option<f32> {
}

/// Current pool value of `(entity, name)`, or null if undefined.
pub fn attrCurrent(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name.
    name: String,
) -> Option<f32> {
}

/// Base value of `(entity, name)`, or null if undefined.
pub fn attrBase(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name.
    name: String,
) -> Option<f32> {
}

/// Update base value of `(entity, name)` and re-clamp current pool.
pub fn attrSetBase(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name.
    name: String,
    /// New base value.
    base: f32,
) -> Result<bool> {
}

/// Spend `cost` from `(entity, name)`'s current pool if affordable; returns true if spent.
pub fn attrSpend(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name.
    name: String,
    /// Non-negative cost to deduct.
    cost: f32,
) -> Result<bool> {
}

/// Restore `amount` to `(entity, name)`'s current pool up to its effective value; returns actual delta.
pub fn attrRestore(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name.
    name: String,
    /// Non-negative amount to restore.
    amount: f32,
) -> Result<f32> {
}

/// Add (or refresh by `(source, op)`) a modifier on `(entity, name)`.
pub fn attrAddModifier(
    /// The world.
    world: World,
    /// Modifier descriptor.
    desc: AttrModifierDesc,
) -> Result<bool> {
}

/// Remove modifiers from `source` on `(entity, name)` (empty `name` removes across all attributes of `entity`); returns count removed.
pub fn attrRemoveModifier(
    /// The world.
    world: World,
    /// Target entity.
    entity: Entity,
    /// Attribute name, or empty string for all attributes on `entity`.
    name: String,
    /// Modifier source entity/id.
    source: Entity,
) -> Result<u32> {
}

// ── Smart Objects ────────────────────────────────────────────────────────────

/// One interaction/affordance slot on a Smart Object.
#[og::desc]
pub struct SmartSlotDesc {
    /// Local offset from the smart object entity's world position.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Local facing direction at the slot.
    #[og::default(0, 0, 1)]
    pub forward: Vector3,
    /// Tags the claiming user must carry.
    pub requiredTags: List<String>,
    /// Tags that disqualify the claiming user.
    pub blockedTags: List<String>,
}

/// Smart Object registration descriptor.
#[og::desc]
pub struct SmartObjectDesc {
    /// World entity advertising this smart object.
    pub entity: Entity,
    /// Hierarchical affordance tag (e.g. `"Affordance.Forge"`).
    pub tag: String,
    /// Available slots (empty registers one default slot at offset 0).
    pub slots: List<SmartSlotDesc>,
}

/// Query descriptor for `og.play.smartFind`.
#[og::desc]
pub struct SmartFindDesc {
    /// Search centre in world space.
    #[og::unit(m)]
    pub center: Vector3,
    /// Search radius in metres.
    #[og::min(0)]
    #[og::unit(m)]
    pub radius: f32,
    /// Optional tag prefix filter (empty matches any smart object).
    pub tag: String,
    /// Optional user entity whose tags are checked against slot requirements.
    pub user: Entity,
}

/// Available smart-object slot returned by `og.play.smartFind`.
pub struct SmartMatch {
    /// Smart object entity.
    pub object: Entity,
    /// Slot index on `object`.
    pub slot: u32,
    /// Distance from query centre.
    #[og::unit(m)]
    pub distance: f32,
    /// World position of the slot.
    #[og::unit(m)]
    pub position: Vector3,
    /// Facing direction at the slot.
    pub forward: Vector3,
}

/// Register (or replace) a smart object on `desc.entity`.
pub fn smartRegister(
    /// The world.
    world: World,
    /// Smart object descriptor.
    desc: SmartObjectDesc,
) -> Result<Void> {
}

/// Unregister a smart object from `entity`.
pub fn smartUnregister(
    /// The world.
    world: World,
    /// Smart object entity.
    entity: Entity,
) -> Result<bool> {
}

/// Claim a slot (`slot < 0` picks first compatible free slot) on `object` for `user` for `durationTicks` (0 = until released). Returns claimed slot index or null.
pub fn smartClaim(
    /// The world.
    world: World,
    /// Smart object entity.
    object: Entity,
    /// Claiming user entity.
    user: Entity,
    /// Slot index, or negative to pick the first compatible free slot.
    slot: i32,
    /// Reservation duration in moving ticks (0 = until explicitly released).
    durationTicks: u32,
) -> Result<Option<u32>> {
}

/// Release slots claimed by `user` on `object` (`object == 0` releases across all objects); returns released count.
pub fn smartRelease(
    /// The world.
    world: World,
    /// Smart object entity, or 0 to release across all smart objects.
    object: Entity,
    /// Claiming user entity.
    user: Entity,
) -> Result<u32> {
}

/// Find available compatible smart-object slots near `desc.center`, nearest first.
pub fn smartFind(
    /// The world.
    world: World,
    /// Smart object search descriptor.
    desc: SmartFindDesc,
) -> Result<List<SmartMatch>> {
}

// ── Tactics (EQS & Attack Tickets) ───────────────────────────────────────────

/// Candidate generator shape for `og.play.eqsQuery`.
pub enum EqsMode {
    /// Concentric rings around origin.
    ring,
    /// Square grid around origin.
    grid,
}

/// Descriptor for `og.play.eqsQuery`.
#[og::desc]
pub struct EqsDesc {
    /// Generator origin in world space.
    #[og::unit(m)]
    pub origin: Vector3,
    /// Tactical target position in world space.
    #[og::unit(m)]
    pub target: Vector3,
    /// Target's forward vector for flanking/front scoring.
    #[og::default(0, 0, 1)]
    pub targetForward: Vector3,
    /// Ring or grid generator.
    pub mode: EqsMode,
    /// Ring inner radius (ring mode).
    #[og::default(2)]
    pub innerRadius: f32,
    /// Ring outer radius (ring mode) or half-extent (grid mode).
    #[og::default(6)]
    pub outerRadius: f32,
    /// Number of rings (ring mode).
    #[og::default(2)]
    pub rings: u32,
    /// Points per ring (ring mode).
    #[og::default(12)]
    pub pointsPerRing: u32,
    /// Grid spacing (grid mode).
    #[og::default(1.5)]
    pub spacing: f32,
    /// Ideal distance from target.
    #[og::default(4)]
    pub idealDistance: f32,
    /// Score penalty weight per metre from `idealDistance`.
    #[og::default(1)]
    pub distanceWeight: f32,
    /// Dot-product weight against `targetForward` (negative prefers flanking behind target).
    pub facingWeight: f32,
    /// Filter out points without clear physics LOS to `target`.
    pub requireLos: bool,
    /// Physics LOS filter.
    pub filter: QueryFilter,
    /// Optional navmesh handle to snap/validate points (`0` skips nav test).
    pub navMesh: Navigation,
    /// Maximum returned points (`0` = all passing points).
    #[og::default(8)]
    pub limit: u32,
}

/// Scored tactical candidate point from `og.play.eqsQuery`.
pub struct EqsPoint {
    /// World position.
    #[og::unit(m)]
    pub position: Vector3,
    /// Composite tactical score (higher is better).
    pub score: f32,
    /// Distance to target.
    #[og::unit(m)]
    pub distance: f32,
    /// Line-of-sight status.
    pub visible: bool,
}

/// Run a deterministic EQS spatial query around `desc.origin`.
pub fn eqsQuery(
    /// The world.
    world: World,
    /// EQS query parameters.
    desc: EqsDesc,
) -> Result<List<EqsPoint>> {
}

/// Request an attack ticket against `target` for `attacker` within `budget` (default weight 1, ttl in ticks). Returns true if granted.
pub fn ticketRequest(
    /// The world.
    world: World,
    /// Defending target entity.
    target: Entity,
    /// Attacking entity requesting a slot.
    attacker: Entity,
    /// Maximum simultaneous weight allowed against `target`.
    budget: u32,
    /// Ticket weight (0 treated as 1).
    weight: u32,
    /// Time-to-live in moving ticks (0 = until released).
    ttlTicks: u32,
) -> Result<bool> {
}

/// Release `attacker`'s attack ticket on `target` (`target == 0` releases on all targets).
pub fn ticketRelease(
    /// The world.
    world: World,
    /// Target entity, or 0 to release across all targets.
    target: Entity,
    /// Attacking entity.
    attacker: Entity,
) -> Result<bool> {
}

// ── Surface Response Matrix ──────────────────────────────────────────────────

/// Surface response entry returned by `og.play.surfaceResolve`.
#[og::desc]
pub struct SurfaceResponse {
    /// VFX asset path or id.
    pub vfx: String,
    /// Sound asset path or id.
    pub sound: String,
    /// Decal asset path or id.
    pub decal: String,
    /// Optional AI noise loudness (0 = silent).
    pub loudness: f32,
}

/// Register a surface response for `(surfaceTag, eventKind)`.
pub fn surfaceDefine(
    /// The world.
    world: World,
    /// Physics collider `surfaceTag` (0 registers the fallback).
    surfaceTag: u32,
    /// Game-defined event kind id (e.g. footstep, slash, impact).
    eventKind: u32,
    /// Response assets and loudness.
    response: SurfaceResponse,
) -> Result<Void> {
}

/// Resolve `(surfaceTag, eventKind)` (falling back to `(0, eventKind)`), or null if undefined.
pub fn surfaceResolve(
    /// The world.
    world: World,
    /// Physics collider `surfaceTag`.
    surfaceTag: u32,
    /// Game-defined event kind id.
    eventKind: u32,
) -> Option<SurfaceResponse> {
}

// ── WorldFacts & Response Rules ──────────────────────────────────────────────

/// Comparison operator for a `FactCriterion`.
pub enum CriterionOp {
    /// Equals value.
    eq,
    /// Does not equal value.
    neq,
    /// Numeric value >= threshold.
    min,
    /// Numeric value <= threshold.
    max,
    /// Key exists in scope or global facts.
    has,
}

/// One condition of a Valve-style specificity response rule.
#[og::desc]
pub struct FactCriterion {
    /// Fact key to test.
    pub key: String,
    /// Comparison operator.
    pub op: CriterionOp,
    /// Expected value (bool, number, string, or `{x,y,z}`).
    pub value: WireValue,
}

/// Specificity-matched response rule for `og.play.ruleAdd`.
#[og::desc]
pub struct ResponseRuleDesc {
    /// Unique rule identifier (re-adding replaces existing).
    pub id: String,
    /// Concept name (e.g. `"bark_hurt"`, `"greet"`).
    pub concept: String,
    /// Tie-breaker priority when two rules match the same number of criteria.
    pub priority: i32,
    /// All criteria that must hold.
    pub criteria: List<FactCriterion>,
    /// Response payload (dialogue node, bark key, or action tag).
    pub response: String,
}

/// Best matching rule returned by `og.play.ruleMatch`.
pub struct ResponseMatch {
    /// Matched rule id.
    pub id: String,
    /// Matched response payload.
    pub response: String,
    /// Number of criteria satisfied (specificity).
    pub specificity: u32,
}

/// Set a typed world fact (`scope == 0` for global, or an entity handle for entity-scoped).
pub fn factSet(
    /// The world.
    world: World,
    /// Scope entity, or 0 for global facts.
    scope: Entity,
    /// Fact key.
    key: String,
    /// Fact value (bool, number, string, or `{x, y, z}`).
    value: WireValue,
) -> Result<Void> {
}

/// Read a world fact (`scope` falls back to global `0`), or null if unset.
pub fn factGet(
    /// The world.
    world: World,
    /// Scope entity, or 0 for global facts.
    scope: Entity,
    /// Fact key.
    key: String,
) -> WireValue {
}

/// Remove a fact from `scope`; returns true if removed.
pub fn factRemove(
    /// The world.
    world: World,
    /// Scope entity, or 0 for global facts.
    scope: Entity,
    /// Fact key.
    key: String,
) -> Result<bool> {
}

/// Register (or update) a response rule for `og.play.ruleMatch`.
pub fn ruleAdd(
    /// The world.
    world: World,
    /// Rule definition.
    desc: ResponseRuleDesc,
) -> Result<Void> {
}

/// Find the most specific matching response rule for `(scope, concept)`, or null.
pub fn ruleMatch(
    /// The world.
    world: World,
    /// Scope entity, or 0 for global facts only.
    scope: Entity,
    /// Concept name to match.
    concept: String,
) -> Option<ResponseMatch> {
}
