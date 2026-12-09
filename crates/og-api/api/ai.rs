//! Enemy and NPC AI as checked data: file.behaviour TypeScript declarations compile trees and tick state machines to native fields. Perception checks sight cones against physics occlusion and hears spatial sounds and game noises; each agent has a blackboard.
//! An entity with an og.AiAgent (and an og.Transform) thinks in the og.ai system before the game's systems: perception first, then its tree or machine, whose running action moves it through its og.NavAgent or runs one of the game's commands before the next tick. Deterministic; memories and blackboards are in snapshots.
#![og::module(
    ai,
    split(nav),
    core(AiAgent, Perception, Perceivable, load, get, set, noise)
)]

/// A loaded behaviour tree or state machine.
#[og::handle]
pub struct Behaviour;

/// A Behaviour handle field.
#[og::column(array = Uint32Array, stride = 2, value = Behaviour)]
pub struct Behaviour;

/// AiAgent.status: the tree or state is still running.
pub const AI_RUNNING: u32 = 1;

/// AiAgent.status: the tree succeeded on the last think.
pub const AI_SUCCESS: u32 = 2;

/// AiAgent.status: the tree failed on the last think.
pub const AI_FAILURE: u32 = 3;

/// AiActionStopped.result: the action stopped before the game finished it (another branch won, the state changed, the agent restarted).
pub const AI_INTERRUPTED: u32 = 4;

/// An entity that thinks with a behaviour. Give it an og.NavAgent to move and an og.Perception to see and hear.
#[og::component]
pub struct AiAgent {
    /// The behaviour it runs (og.ai.load); 0 runs nothing.
    pub behaviour: Behaviour,
    /// Thinks while true.
    #[og::default(true)]
    pub active: bool,
    /// Thinks every this many ticks (1: every tick); agents are staggered by their order.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(600)]
    #[og::unit(ticks)]
    pub thinkEveryTicks: u32,
    /// AI_RUNNING, AI_SUCCESS or AI_FAILURE after the last think (0 before the first; written by og.ai).
    #[og::readonly]
    pub status: u32,
    /// The state machine's state, an index into BehaviourInfo.states (written by og.ai).
    #[og::readonly]
    pub state: u32,
    /// The node it ran last, an index into BehaviourInfo.nodes (written by og.ai).
    #[og::readonly]
    pub node: u32,
    /// Times the state or the running node changed (written by og.ai).
    #[og::readonly]
    pub changes: u32,
}

/// What an agent sees and hears. It sees the nearest og.Perceivable of another team within `sight`, inside the `fov` cone around `forward` (or the way it last moved), unless a collider is in the way; it hears a spatial sound that starts (og.SoundStarted) or a game noise (og.ai.noise) within `hearing` times its loudness, except its own: a sound of its entity or of an entity under it (og.Parent), or a noise whose NoiseDesc.source is one of them.
#[og::aliases(
    "line of sight, vision cone, sight, hearing, detection, Unreal AIPerception, stealth awareness"
)]
#[og::component]
pub struct Perception {
    /// How far it sees.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    #[og::tunable]
    pub sight: f32,
    /// The width of its view cone (360: all round).
    #[og::default(120)]
    #[og::min(0)]
    #[og::max(360)]
    #[og::unit(deg)]
    #[og::tunable]
    pub fov: f32,
    /// Its eyes are this far above its position (+y).
    #[og::min(-10)]
    #[og::max(10)]
    #[og::unit(m)]
    pub eyeHeight: f32,
    /// Colliders hide what is behind them.
    #[og::default(true)]
    pub occlude: bool,
    /// Collision layers that block sight (0: every layer).
    pub occluderMask: u32,
    /// How far it hears a sound of loudness 1 (a source's volume).
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(m)]
    #[og::tunable]
    pub hearing: f32,
    /// How long a lost target stays its target.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub memory: f32,
    /// Its team: it perceives og.Perceivable entities of other teams.
    pub team: u32,
    /// Where it looks; zero: the way it last moved (before it moves, the way its Transform faces: +Z in 3D, +X in 2D).
    pub forward: Vector3,
    /// What it sees or remembers seeing (written by og.ai).
    #[og::readonly]
    pub target: Entity,
    /// It sees the target now (written by og.ai).
    #[og::readonly]
    pub sees: bool,
    /// Where it last saw the target (written by og.ai).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub lastSeen: Vector3,
    /// Seconds since it last saw a target (written by og.ai; 1e6 before the first time).
    #[og::default(1000000)]
    #[og::unit(s)]
    #[og::readonly]
    pub sinceSeen: f32,
    /// It heard something this tick (written by og.ai).
    #[og::readonly]
    pub heard: bool,
    /// Where it last heard something (written by og.ai).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub heardAt: Vector3,
    /// Vertical view cone (deg); 0 uses horizontal `fov`.
    #[og::min(0)]
    #[og::max(360)]
    #[og::unit(deg)]
    #[og::tunable]
    pub verticalFov: f32,
    /// Stealth awareness buildup rate (1/s); 0 gives instant detection.
    #[og::min(0)]
    #[og::max(100)]
    #[og::tunable]
    pub awarenessRate: f32,
    /// Hearing loudness multiplier through occluded walls (0..1; 1 ignores walls).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub wallAttenuation: f32,
    /// Current awareness of a spotted target, 0..1 (written by og.ai).
    #[og::readonly]
    pub awareness: f32,
    /// Seconds since it last heard something (written by og.ai; 1e6 before the first time).
    #[og::default(1000000)]
    #[og::unit(s)]
    #[og::readonly]
    pub sinceHeard: f32,
}

/// Something agents of other teams can see.
#[og::component]
pub struct Perceivable {
    /// Its team (agents of the same team ignore it).
    #[og::default(1)]
    pub team: u32,
    /// Agents look at a point this far above its position (+y).
    #[og::min(-10)]
    #[og::max(10)]
    #[og::unit(m)]
    pub eyeHeight: f32,
}

/// An agent's state or running node changed (systems read it the tick after).
#[og::event]
pub struct AiChanged {
    /// The agent.
    pub entity: Entity,
    /// Its state now.
    pub state: u32,
    /// The node it runs now.
    pub node: u32,
    /// AI_RUNNING, AI_SUCCESS or AI_FAILURE.
    pub status: u32,
}

/// A game action (kind: 'game' in a behaviour) started: play its animation, open its door or speak its dialogue, then call og.ai.finish when it ends; until then the node runs. Read the tick after. Joins the world's types only once a behaviour with a game action is loaded.
#[og::event]
pub struct AiActionStarted {
    /// The agent.
    pub entity: Entity,
    /// The action's node, an index into BehaviourInfo.nodes.
    pub node: u32,
    /// The action's name (at most 63 bytes).
    pub name: String,
    /// Its arguments joined by spaces (at most 255 UTF-8 bytes; longer ones are refused during compilation).
    pub args: String,
}

/// A game action stopped: the game finished it (og.ai.finish), or the behaviour moved on first (stop playing it). Read the tick after.
#[og::event]
pub struct AiActionStopped {
    /// The agent.
    pub entity: Entity,
    /// The action's node.
    pub node: u32,
    /// The action's name (at most 63 bytes).
    pub name: String,
    /// AI_SUCCESS or AI_FAILURE, as og.ai.finish said, or AI_INTERRUPTED.
    pub result: u32,
}

/// A loaded behaviour.
pub struct BehaviourInfo {
    /// What AiAgent.behaviour takes.
    pub behaviour: Behaviour,
    /// Its name.
    pub name: String,
    /// tree or machine.
    pub kind: String,
    /// A machine's states, by index (AiAgent.state).
    pub states: List<String>,
    /// Its nodes' names, by index (AiAgent.node).
    pub nodes: List<String>,
    /// Its declared blackboard keys (its subtrees' too).
    pub keys: List<String>,
    /// Canonical IDs of the behaviours its subtree nodes inline, every one reached, in the order first met.
    pub subtrees: List<String>,
}

/// A noise agents may hear next tick.
#[og::desc]
pub struct NoiseDesc {
    /// Where it is.
    #[og::unit(m)]
    pub position: Vector3,
    /// How loud: heard within Perception.hearing times this.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    pub loudness: f32,
    /// Who makes it (0: nobody): that entity, and the agents it is under (og.Parent), do not hear it.
    pub source: Entity,
    /// Optional game stimulus tag (0: untagged).
    pub tag: u32,
}

/// Top entry of an agent's multi-target threat table.
pub struct ThreatInfo {
    /// Threatening entity.
    pub entity: Entity,
    /// Accumulated threat score.
    pub threat: f32,
    /// Last tick threat was added.
    pub lastTick: u32,
}

/// What an agent is doing.
pub struct AiDescription {
    /// Its behaviour's name.
    pub behaviour: String,
    /// tree or machine.
    pub kind: String,
    /// A machine's state (empty for a tree).
    pub state: String,
    /// The node it ran last, such as `chase`.
    pub node: String,
    /// The path to it from the root, such as `ReactiveFallback > ReactiveSequence chase > chase`.
    pub path: String,
    /// running, success or failure.
    pub status: String,
    /// Its blackboard, keys to numbers, booleans, points and entity handles.
    pub blackboard: WireValue,
    /// It sees its target.
    pub sees: bool,
    /// Its target (0: none).
    pub target: Entity,
}

/// Load native behaviour fields compiled from a checked file.behaviour declaration. Subtrees are already inlined; loading never reads author files. Loading it again answers the same handle while its bundle is open (a new one once a cook changed it); og.load.release frees it.
#[og::aliases("load a behaviour tree, behaviour tree asset, state machine asset")]
#[og::returns("Refused for a path that is not a cooked behaviour.")]
pub fn load(
    /// The world.
    world: World,
    /// Canonical behaviour content ID, such as 'base/ai/slime'.
    path: String,
) -> Result<BehaviourInfo> {
}

/// Compile a structured behaviour now. Uses file.behaviour's definition shape, except subtree source values are canonical cooked behaviour ID strings rather than author ref tokens. Uses the same native compiler and validation as cook; no text parser.
#[og::returns("Refused for invalid definitions or missing cooked subtrees.")]
pub fn create(
    /// The world.
    world: World,
    /// {name, keys?, routes?, root}; root is {kind:'tree',node} or {kind:'machine',initial,states}. See file:behaviour for the generated definition schema.
    definition: WireValue,
) -> Result<BehaviourInfo> {
}

/// A blackboard value of an agent as of its last think.
#[og::returns(
    "A number, a boolean, a point `{x, y, z}`, an entity handle, or null for an unknown key or an agent that has not thought."
)]
pub fn get(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
    /// The key.
    key: String,
) -> WireValue {
}

/// Set a blackboard value of an agent: a number, a boolean, a point `{x, y, z}` or an entity handle `{entity}`.
#[og::returns(
    "Refused for an agent that has not thought yet, a built-in key or another kind of value."
)]
pub fn set(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
    /// The key; built-in keys are refused.
    key: String,
    /// The value.
    value: WireValue,
) -> Result<Void> {
}

/// Start an agent's behaviour afresh at its next think, as a new behaviour would: a machine in its initial state (its entry actions run again), a tree at its root, every timer and cooldown reset, the blackboard back to the declared keys, wander's centre where it then stands, and what it saw and heard forgotten. Actions without a speed keep the speed it first started with. For a new run or a respawn; an agent that has not thought yet starts afresh anyway.
#[og::returns("Refused for a world without og.ai.")]
pub fn restart(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
) -> Result<Void> {
}

/// End an agent's running game actions (og.AiActionStarted): each answers success or failure at the agent's next think and sends og.AiActionStopped. With `action`, only the running ones of that name. World state, in saves.
#[og::returns("False when it runs no such action.")]
pub fn finish(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
    /// Whether it worked: the node succeeds, or fails.
    success: bool,
    /// The action's name; omitted: every game action it runs.
    #[og::optional]
    action: String,
) -> bool {
}

/// Make a noise agents may hear next tick (a gunshot, a door, a thrown stone).
#[og::returns("Refused for a world without og.ai.")]
pub fn noise(
    /// The world.
    world: World,
    /// Where and how loud.
    desc: NoiseDesc,
) -> Result<Void> {
}

/// What an agent is doing: its state, the node it runs and the path to it, its status, its blackboard and its target.
#[og::returns("Null for an entity that has not thought.")]
pub fn describe(
    /// The world.
    world: World,
    /// The agent.
    entity: Entity,
) -> Option<AiDescription> {
}

/// Add threat for a target on an agent's multi-target threat table.
pub fn threatAdd(
    /// The world.
    world: World,
    /// The agent.
    agent: Entity,
    /// The target entity.
    target: Entity,
    /// Threat amount to add.
    amount: f32,
) -> Result<Void> {
}

/// Read the top threat on an agent's threat table, or null if empty.
pub fn threatTop(
    /// The world.
    world: World,
    /// The agent.
    agent: Entity,
) -> Option<ThreatInfo> {
}

/// Clear an agent's threat table.
pub fn threatClear(
    /// The world.
    world: World,
    /// The agent.
    agent: Entity,
) -> Result<Void> {
}

/// Write a key to a squad's shared blackboard (readable in behaviours as `squad.<key>`).
pub fn squadSet(
    /// The world.
    world: World,
    /// Squad/team id.
    squad: u32,
    /// Key name.
    key: String,
    /// Blackboard value (number, bool, text, {x,y,z}, or {entity}).
    value: WireValue,
) -> Result<Void> {
}

/// Read a key from a squad's shared blackboard.
pub fn squadGet(
    /// The world.
    world: World,
    /// Squad/team id.
    squad: u32,
    /// Key name.
    key: String,
) -> WireValue {
}

/// Clear all keys on a squad's shared blackboard.
pub fn squadClear(
    /// The world.
    world: World,
    /// Squad/team id.
    squad: u32,
) -> Result<Void> {
}
