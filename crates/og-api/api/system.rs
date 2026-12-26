//! Systems: functions the engine calls once per tick with their matched archetypes.
//! A system declares what it reads and writes; a write to an undeclared component is refused at registration with the field name. Its query is every component of its reads and writes (none of `without`). world.query is refused inside one: another archetype is a system of its own, and what crosses between systems goes in a resource. Resources and events it reaches through the world must be declared too: undeclared, they throw in a dev or release build and fail the tick; publish refuses them, logged once per system.
#![og::module(
    system,
    place = top,
    core(SystemDesc, SystemQueryDesc, SystemAccessDesc, defineSystem)
)]

/// When a system bound to a state machine's value runs.
pub enum StateWhen {
    /// Every tick while the state machine holds the value.
    during,
    /// Once, as the tick begins, when the machine enters the value (the first tick, for its initial value).
    enter,
    /// Once, as the tick begins, when the machine leaves the value.
    exit,
}

/// Where in the tick a system runs. Each phase orders its systems by declaration, then `after`/`before`.
pub enum SystemPhase {
    /// Gameplay: after og.input reads the tick's actions and og.ui.begin opens the UI frame, before the engine animates, simulates and steps og.physics. Where other modules say "the game's systems", they mean these.
    update,
    /// After og.physics has stepped the world and moved its character controllers, so the tick's final poses are read: cameras and whatever follows a body. Before og.camera applies rails, zones, virtual cameras and shake, og.ui.end lays out the UI and og.audio runs. What it asks of the engine's earlier systems (animation parameters, forces, damage) takes effect the next tick.
    late,
}

/// A state machine (GameDesc.states): a name and the values it moves between; it holds one at a time, and world.setState moves it as the next tick begins. Its value is world state: saves, the hash and replays carry it.
pub struct StateDesc {
    /// Its unique name.
    pub name: String,
    /// Its values, at least one, each unique.
    pub values: List<String>,
    /// The value it starts in; empty or omitted: the first.
    #[og::optional]
    pub initial: String,
}

/// Whether a system runs this tick: called before its run, after the systems before it, with the system's reads and writes as read-only access. It may not change the world.
#[og::callback]
pub fn RunCondition(
    /// The world, read only.
    world: World,
) -> bool {
}

/// One named query in a decoupled multi-query system (`SystemDesc.queries`):
/// filters archetypes independently of the system's `access` grant.
#[og::desc]
pub struct SystemQueryDesc {
    /// Components a matched entity must have (read-only unless also in `write`).
    pub all: List<AnyComponent>,
    /// Components a matched entity must have and this system writes.
    pub write: List<AnyComponent>,
    /// Components a matched entity must not have.
    pub none: List<AnyComponent>,
    /// Tags a matched entity must carry.
    pub tags: List<String>,
    /// Tags a matched entity must not carry.
    pub withoutTags: List<String>,
    /// Components (required, as `all`) whose value changed since the system last ran.
    pub changed: List<AnyComponent>,
    /// Components (required, as `all`) added since the system last ran.
    pub added: List<AnyComponent>,
}

/// Decoupled access grant for a system (`SystemDesc.access`): declares what the
/// system may read or write via `world.get`/`world.set`/`world.resource` without
/// narrowing its archetype queries.
#[og::desc]
pub struct SystemAccessDesc {
    /// Components the system may read via `world.get` or views.
    pub read: List<AnyComponent>,
    /// Components the system may write via `world.set` or views.
    pub write: List<AnyComponent>,
    /// Resources the system may read via `world.resource`.
    pub resources: List<AnyResource>,
    /// Resources the system may write via `world.resource`.
    pub resourcesWrite: List<AnyResource>,
}

/// A system's declared access, queries and order.
#[og::desc]
pub struct SystemDesc {
    /// Components, resources and events the system reads (world.events). When `queries` is empty, every component here is also required by its default query.
    pub reads: List<OneOf<AnyReflected, AnyEvent>>,
    /// Components, resources and events the system writes (world.emit). When `queries` is empty, every component here is also required by its default query: one the system writes only on other entities, or inserts, belongs in `access.write`.
    pub writes: List<OneOf<AnyReflected, AnyEvent>>,
    /// Named archetype queries decoupled from `access`: each entry filters its own archetype set without intersecting unrelated components. The system's `q` hands out every entry's archetypes, in name order.
    pub queries: Map<SystemQueryDesc>,
    /// Explicit read/write access grant decoupled from archetype query filters.
    pub access: Option<SystemAccessDesc>,
    /// Whether the system may emit deferred structural commands (spawn/despawn/insert/remove); default true.
    #[og::default(true)]
    pub commands: bool,
    /// Components a matched entity must not have.
    pub without: List<AnyComponent>,
    /// Its phase: update (the default) or late, after og.physics.
    pub phase: SystemPhase,
    /// Names of the game's systems that must run before this one: of its phase, or update ones for a late system.
    pub after: List<String>,
    /// Names of the game's systems that must run after this one: of its phase, or late ones for an update system.
    pub before: List<String>,
    /// Change filters: components (required, as reads) whose value changed since the system last ran, compared after each system and hook for its writes, as each tick begins for those between ticks: counted in system runs, never by a clock, so saves and replays carry it. Passing rows: ArchetypeView.rows.
    pub changed: List<AnyComponent>,
    /// Components (required, as reads) added since this system last ran: spawned with, or inserted into an entity without them.
    pub added: List<AnyComponent>,
    /// Components the entity lost since this system last ran (a despawned entity: world.removed).
    pub removed: List<AnyComponent>,
    /// A state machine (GameDesc.states) the system is bound to; empty: none.
    pub state: String,
    /// The value of `state` it is bound to.
    pub value: String,
    /// When it runs: during the value, or once on entering or leaving it.
    pub when: StateWhen,
    /// A run condition: the system runs only on ticks it answers true. A skipped tick is not a run: the change filters keep reading from the last one.
    pub runIf: Option<RunCondition>,
}

/// What a hook reacts to.
pub enum HookEvent {
    /// The component was added (spawned with, or inserted into an entity without it): the hook runs after it is in place.
    add,
    /// The component is being removed (removed, or its entity despawned): the hook runs before it goes, and reads it.
    remove,
}

/// A hook's event and declared access.
#[og::desc]
pub struct HookDesc {
    /// Add or remove.
    pub on: HookEvent,
    /// What it reads, as a system declares it.
    pub reads: List<OneOf<AnyReflected, AnyEvent>>,
    /// What it writes, as a system declares it.
    pub writes: List<OneOf<AnyReflected, AnyEvent>>,
}

/// A hook's body: called once per entity the component is added to or removed from, wherever the change came from (a system's structural changes as they apply when it returns, or a call between ticks), in the order hooks are listed in GameDesc.hooks. Its own structural changes apply when it returns and may run hooks in turn (16 deep at most). A restore runs none.
#[og::callback]
pub fn HookRun(
    /// The world, as a system's.
    world: World,
    /// The entity.
    entity: Entity,
) {
}

/// A declared hook.
#[og::custom]
pub trait Hook {
    /// The hook's unique name.
    #[og::prop]
    const name: String;
}

/// Declare a hook on a component; list it in GameDesc.hooks.
#[og::custom]
pub fn defineHook<C: AnyComponent>(
    /// The hook's unique name.
    name: String,
    /// The component it reacts to.
    component: C,
    /// Add or remove, and its access.
    desc: HookDesc,
    /// The body.
    run: HookRun,
) -> Hook {
}

/// A system's body. It is called once per tick; loop over `q.archetypes()`, then over rows.
#[og::callback]
pub fn SystemRun(
    /// The archetypes matching the declared components; with SystemDesc.queries, those of every named query, query after query in name order (an archetype two queries match comes once for each: ArchetypeView.has tells them apart).
    q: Query,
    /// The Time resource for this tick.
    time: Time,
    /// The world, for resources, events and structural changes.
    world: World,
) {
}

/// A registered system.
#[og::custom]
pub trait System {
    /// The system's unique name.
    #[og::prop]
    const name: String;
    /// What it reads.
    #[og::prop]
    const reads: List<AnyReflected>;
    /// What it writes.
    #[og::prop]
    const writes: List<AnyReflected>;
}

/// Declare a system: the game's code that runs every tick (movement, AI, scoring), with the components it reads and writes and its order among the other systems. List it in GameDesc.systems.
#[og::aliases("update loop, Update, _process, per-tick logic, ECS system, game loop")]
#[og::custom]
pub fn defineSystem(
    /// The system's unique name, PascalCase.
    name: String,
    /// Reads, writes and order.
    desc: SystemDesc,
    /// The body.
    run: SystemRun,
) -> System {
}
