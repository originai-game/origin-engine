//! AI NPC cognitive bridge: bounded per-entity episodic memory, deterministic
//! world-context assembly, streaming host LLM requests via `og.platform`
//! (`mind.complete`), and affordance/tag-validated action dispatch.
//!
//! Who answers a request: the platform, when it answers `mind.complete`; else the
//! game's own server (project.ts `server.entry`), when its contract declares an
//! action named `mind.complete`, under `og dev`, `og test`, `og run --server` and
//! `og serve` alike. The action calls the model with a key from the server's
//! environment, which no client ever holds:
//!
//! ```ts
//! // server/contract.ts
//! export default defineContract({ actions: { "mind.complete": action({
//!   input: { entity: s.f64(), prompt: s.str({ max: 400 }), context: s.str({ max: 16384 }), extra: s.str({ max: 1024 }) },
//!   output: { text: s.str({ max: 2000 }) },
//! }) } });
//! ```
//!
//! `context` and `extra` arrive as JSON text. They are the client's word, as the
//! prompt is: keep what a character is and knows on the server, and limit how often
//! a player may ask. With neither to answer, `og.platform.supports(world,
//! "mind.complete")` is false and a request is answered `unavailable`: have written
//! lines ready.
#![og::module(
    mind,
    core(remember, recall, context, request, dispatchAction, MindMemory, MindRequestDesc, MindActionDesc, MindActionResult)
)]

/// One episodic memory stored for an entity in `og.mind`.
pub struct MindMemory {
    /// World tick when the memory was recorded.
    pub tick: u32,
    /// Short categorical tag (e.g. `dialogue`, `combat`, `seen`).
    pub tag: String,
    /// Freeform textual summary of the memory.
    pub text: String,
    /// Importance weight (0..10); higher values are retained longer when the entity's ring buffer is full.
    pub importance: f32,
}

/// Parameters for `og.mind.request`.
#[og::desc]
pub struct MindRequestDesc {
    /// Prompt or goal instruction sent alongside the assembled entity context.
    pub prompt: String,
    /// Search radius in metres for nearby entities included in the context snapshot (default 15 m).
    #[og::default(15)]
    #[og::min(0)]
    pub radius: f32,
    /// Maximum episodic memories included in the context snapshot (default 8).
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(32)]
    pub maxMemories: u32,
    /// Optional extra JSON payload forwarded verbatim to the host provider.
    pub extra: WireValue,
}

/// Parameters for `og.mind.dispatchAction`.
#[og::desc]
pub struct MindActionDesc {
    /// Action verb name requested by the cognitive agent (e.g. `interact`, `attack`, `moveTo`).
    pub action: String,
    /// Optional target entity (0 for none).
    pub target: Entity,
    /// Optional `og.play` gameplay tag the acting entity must currently hold.
    pub requiredTag: String,
    /// Optional `og.play` smart-object affordance tag the target (or actor) must expose and have available.
    pub requiredSmartTag: String,
    /// Optional extra JSON parameters for the action.
    pub payload: WireValue,
}

/// Validation outcome returned by `og.mind.dispatchAction`.
pub struct MindActionResult {
    /// True if the action passed all affordance, liveness, and tag guards.
    pub accepted: bool,
    /// Empty when accepted; deterministic explanation when rejected.
    pub reason: String,
}

/// Record an episodic memory for `entity` (bounded ring buffer, saved in the `og.mind` state block).
pub fn remember(
    /// The world.
    world: World,
    /// The entity whose memory is recorded.
    entity: Entity,
    /// Categorical tag (at most 64 bytes).
    tag: String,
    /// Memory description (at most 512 bytes).
    text: String,
    /// Importance score (clamped to 0..10).
    importance: f32,
) -> Result<Void> {
}

/// Recall up to `limit` episodic memories for `entity`, ordered by descending importance then recency.
pub fn recall(
    /// The world.
    world: World,
    /// The entity whose memories are queried.
    entity: Entity,
    /// Maximum memories to return (0 returns all retained, up to 32).
    limit: u32,
) -> List<MindMemory> {
}

/// Clear all episodic memories for `entity`.
pub fn forget(
    /// The world.
    world: World,
    /// The entity whose memories are cleared.
    entity: Entity,
) {
}

/// Assemble a deterministic structured JSON context snapshot for `entity` (tags, attributes, world facts, active quests, nearby entities within `radius`, and top episodic memories).
pub fn context(
    /// The world.
    world: World,
    /// The entity for which context is assembled.
    entity: Entity,
    /// Nearby entity search radius in metres.
    radius: f32,
    /// Maximum episodic memories to include.
    maxMemories: u32,
) -> WireValue {
}

/// Issue an asynchronous `mind.complete` request through `og.platform` carrying `entity`'s assembled context and `desc.prompt`, returning its platform request number.
///
/// The answer is `og.platform.result(world, request)` once og.PlatformAnswered names it: its data is `{ text, actions? }`, each action a `{ action, target?, payload? }` for og.mind.dispatchAction, or its error is `unavailable` (nothing here answers: no platform's mind and no `mind.complete` action in the game's server, og.mind's module page says how to write one), `timeout` (the server took over 20 s), `offline`, `rate_limited` or the code the server refused with. Ask `og.platform.supports(world, "mind.complete")` first and play written lines when it is false.
pub fn request(
    /// The world.
    world: World,
    /// The acting entity.
    entity: Entity,
    /// Prompt, context radius, memory cap, and optional extra payload.
    desc: MindRequestDesc,
) -> Result<u32> {
}

/// Deterministically validate a proposed AI action against entity liveness, `og.play` tags, and smart-object affordances before game code executes it.
pub fn dispatchAction(
    /// The world.
    world: World,
    /// The acting entity.
    entity: Entity,
    /// Action verb, optional target, and required tag/affordance constraints.
    desc: MindActionDesc,
) -> MindActionResult {
}
