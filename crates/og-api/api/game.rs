//! The game entry: what the bundle's default export declares.
#![og::module(game, place = root, core(game, GameDesc))]

/// The normalized startup profile. A 2.5d creation uses 3d.
pub enum ProjectProfile {
    /// Three-dimensional simulation and rendering.
    #[og::name("3d")]
    V3d,
    /// Two-dimensional simulation and rendering.
    #[og::name("2d")]
    V2d,
}

/// Who draws the project's startup dialogue.
pub enum ProjectFlowScreen {
    /// The built-in FlowScreen.
    engine,
    /// The game's own UI.
    game,
}

/// The dialogue started before GameDesc.start; no source code or pack metadata.
pub struct ProjectStartupFlow {
    /// The dialogue's physical cooked ID, resolved by og project from its checked project ref.
    pub dialogue: String,
    /// Who draws the flow; omitted means engine.
    #[og::optional]
    pub screen: ProjectFlowScreen,
    /// How the flow's video plate fits the viewport (`cover` default, or `contain`).
    #[og::optional]
    pub fit: BackgroundFit,
}

/// og-project.json's `ui`: the UI's pack and seed colours, independent of the look, given to og.ui.configure before GameDesc.start (the game's own og.ui.configure calls merge over them).
pub struct ProjectStartupUi {
    /// The pack's physical cooked ID (`@themes/<slug>`, `@styles/<slug>` or a project pack's), resolved by og project; omitted means the default pack.
    #[og::optional]
    pub pack: String,
    /// The UI's seed colours by seed name (UiSeeds' fields), each sRGB `#rrggbb`, over the pack's own.
    #[og::optional]
    pub seeds: Map<String>,
}

/// Checked project.ts startup data for CreateOptions.project on both hosts. Not project source text or the full manifest. Omitted simulation fields retain GameDesc defaults; conflicting explicit values refuse creation.
pub struct ProjectStartup {
    /// Fixed ticks per second, 1 to 240.
    #[og::min(1)]
    #[og::max(240)]
    #[og::optional]
    pub tick: u32,
    /// The project's deterministic seed; CreateOptions.seed is a separate replay override.
    #[og::optional]
    pub seed: u32,
    /// Startup scene names to physical cooked IDs, resolved by og project from checked project refs; no scene contents or pack assembly.
    #[og::optional]
    pub scenes: Map<String>,
    /// Initial scene name.
    #[og::optional]
    pub scene: String,
    /// The look's physical cooked ID, resolved by og project from its checked project ref.
    #[og::optional]
    pub look: String,
    /// The UI's pack and seeds; omitted means the default pack in its own colours.
    #[og::optional]
    pub ui: ProjectStartupUi,
    /// The game's save version, at least 1.
    #[og::min(1)]
    #[og::optional]
    pub saveVersion: u32,
    /// Who draws the loader; omitted means engine.
    #[og::optional]
    pub loading: LoadingScreen,
    /// Dialogue to start before GameDesc.start.
    #[og::optional]
    pub flow: ProjectStartupFlow,
    /// Normalized profile; omitted means 3d. Tools always emit this field.
    #[og::optional]
    pub profile: ProjectProfile,
}

/// The game's own facts for the probe's state(): a small JSON object, computed from the world without changing it.
#[og::callback]
pub fn FactsFn(
    /// The world, read only.
    world: World,
) -> Json {
}

/// The game's setup: called once before the first tick, after GameDesc.scene has spawned. Spawn, insert, load and set resources here; systems then only read and write their views.
#[og::callback]
pub fn StartFn(
    /// The world.
    world: World,
) {
}

/// Register named presentation stores and mount TSX screens (`mount` from `@origingame/engine/ui`). Called after start and after hot-reload restore, never per tick. World reads may choose initial values; world writes and gameplay side effects are refused. Existing IDs keep values, kept callbacks are replaced, and removed IDs are disposed.
#[og::callback]
pub fn UiSetupFn(
    /// The world, read only during registration.
    world: World,
) {
}

/// A game: its tick, scenes, systems and commands.
#[og::desc]
pub struct GameDesc {
    /// The fixed tick rate. Left unset, checked project.ts startup data applies (else 60); conflicting explicit values in GameDesc and startup data refuse the engine, naming both.
    #[og::default(60)]
    #[og::min(1)]
    #[og::max(240)]
    #[og::unit(hz)]
    pub tick: u32,
    /// The seed every Rng stream derives from; left unset, checked project.ts startup seed (else 0). CreateOptions.seed overrides it for a replay.
    pub seed: u32,
    /// Scene names to cooked asset IDs, as `{ harbor: "base/scenes/harbor" }`; left unset, checked project.ts startup scenes.
    pub scenes: Map<String>,
    /// The scene loaded first; left unset, checked project.ts startup scene (else main).
    #[og::default("main")]
    pub scene: String,
    /// The systems, in declaration order before `after`/`before` constraints apply.
    pub systems: List<System>,
    /// The hooks (og.defineHook), in the order they run.
    pub hooks: List<Hook>,
    /// The state machines systems bind to (SystemDesc.state).
    pub states: List<StateDesc>,
    /// The game's own resources, created at their defaults.
    pub resources: List<AnyResource>,
    /// Game actions registered into the command channel, by action name.
    pub commands: Map<CommandHandler>,
    /// Each game action's argument form and one sentence, by its name in commands, for `help`: `{ place: { usage: "<x>:<y>", doc: "Move the hero there." } }`. An action without an entry is listed by name alone.
    pub commandHelp: Map<CommandDesc>,
    /// The most ticks one frame may run to catch up with the clock; the accumulator drops the rest.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(60)]
    #[og::unit(ticks)]
    pub maxCatchUpTicks: u32,
    /// The game's own facts for the probe's state().
    pub facts: Option<FactsFn>,
    /// Called once before the first tick, after the first scene spawned. A throw fails the run: no tick runs on the half-built world, `og run`, `og test` and `og dev` exit non-zero naming the error with its stack, and the web shell shows it.
    pub start: Option<StartFn>,
    /// Register retained UI after start and after a hot-reload restore; never reruns start. The engine checks world_hash before and after: duplicate IDs, incompatible store types and gameplay writes fail registration. A fresh-process restore runs start, then ui, then restores named presentation values.
    pub ui: Option<UiSetupFn>,
    /// How the renderer is created: antialiasing and shadow map size. Read once, when the host attaches the renderer.
    pub render: RenderOptions,
    /// The game's save version, written into every save: raise it when a release changes a saved type, and add the step from the old version to GameDesc.migrations. Left unset, checked project.ts startup saveVersion (else 1); conflicting explicit values refuse the engine.
    #[og::default(1)]
    #[og::min(1)]
    pub saveVersion: u32,
    /// The game's explicit save edits: world.restore runs each one whose `from` lies between the save's version and saveVersion, in order. Saves must match the current engine build and og-save: envelope; other builds are refused. Engine records and state are never upgraded.
    pub migrations: List<SaveMigration>,
    /// How `og explore` searches this game's states: what a cell reads and which inputs it presses. Left out, cells come from every field of the game's resources and components and the inputs from its own button actions and none of the intents. Read by the tool only; the engine and the world never see it.
    pub explore: ExploreDesc,
    /// A cooked asset ID (og.load.look), applied after the first scene spawned, before start; its antialias applies when render leaves it out. Left unset, checked startup look from og-project.json (whose art contract the cook reads), else none; conflicting explicit values refuse the engine.
    pub look: String,
}

/// `og explore`'s view of a game (GameDesc.explore): the state its archive of cells abstracts and the inputs it perturbs from them. Every field is optional.
/// A cell counts a named entity's fields by its name, unnamed entities as their number and each field's set of values. Numbers are bucketed (an integer up to 16 by value, a number within -1..1 in eighths, others by power of two, NaN and the infinities apart), bools, strings and enums by value. The time is a cell's too, in 64 slices of the search's horizon, unless `ignore` names `@tick`.
#[og::desc]
pub struct ExploreDesc {
    /// The fields a cell reads, as `Record.field` or a whole `Record` (a resource or a component): what tells two states apart. Empty: every field of the game's own resources and components.
    pub cells: List<String>,
    /// Fields left out of cells (`Record.field` or `Record`): timers, counters and caches that make every state look new; `@tick` for a game whose state does not depend on when things happen.
    pub ignore: List<String>,
    /// The actions it presses, by name. Empty: every button action the game defines (og.input.actions), each by its first key or pad binding.
    pub actions: List<String>,
    /// The intents it sends (og.input.intent's events): the recorded input a UI's controls stand for. None by default.
    pub intents: List<ExploreIntent>,
}

/// An intent `og explore` sends (ExploreDesc.intents).
#[og::desc]
pub struct ExploreIntent {
    /// The event's name.
    pub event: String,
    /// The payloads to send, as objects of its fields. Empty: drawn from its reflection (each enum variant, a ranged integer's values, both bools, a ranged float's min, middle and max; other fields at their defaults).
    pub values: List<Json>,
}

/// A declared game, the bundle's default export.
#[og::custom]
pub trait Game {
    /// GameDesc.tick, or 60 when unset. The engine uses the checked project.ts startup tick when supplied by the host, as og run and og build do.
    #[og::prop]
    const tick: u32;
    /// The systems in declaration order.
    #[og::prop]
    const systems: List<System>;
}

/// Declare the game. The bundle's default export is its result.
#[og::custom]
pub fn game(
    /// Tick, scenes, systems and commands.
    desc: GameDesc,
) -> Game {
}
