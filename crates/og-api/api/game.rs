//! The game entry: what the bundle's default export declares.
#![og::module(game, place = root, core(game, GameDesc))]

/// A callback's result, transported as OGWire on every host.
pub struct DispatchReply {
    /// Whether the callback returned normally.
    pub ok: bool,
    /// Facts, a condition's boolean, or null for a void callback.
    pub value: WireValue,
    /// The thrown error, including its stack when available.
    pub reason: String,
}

/// Host startup options, transported as OGWire on every host.
#[og::strict]
pub struct EngineCreateOptions {
    /// Replay override of the game's seed.
    #[og::optional]
    pub seed: u32,
    /// Project directory or URL base.
    pub root: String,
    /// Content catalogue directory or URL base.
    pub content: String,
    /// The host will provide the content base after startup.
    pub contentLater: bool,
    /// The host will name what carries the rooms after startup (og_room_set_host).
    pub roomsLater: bool,
    /// Checked project startup data.
    #[og::optional]
    pub project: ProjectStartup,
    /// Run start at the first tick boundary after renderer attachment.
    pub deferStart: bool,
    /// Requested locale.
    pub locale: String,
    /// Mirror accessibility changes in frame answers.
    pub a11y: bool,
}

/// A fixed-step answer, including startup readiness. Errors remain values.
pub struct EngineAdvanceAnswer {
    /// Whether the advance succeeded.
    pub ok: bool,
    /// Tick reached.
    #[og::optional]
    pub value: f64,
    /// Startup has finished.
    pub ready: bool,
    /// Refusal or failing system.
    #[og::optional]
    pub reason: String,
}

/// A frame's lifecycle answer. Optional outputs are absent when unchanged.
pub struct EngineFrameAnswer {
    /// Whether the frame succeeded.
    pub ok: bool,
    /// Refusal or failing system.
    #[og::optional]
    pub reason: String,
    /// World tick after the frame.
    #[og::optional]
    pub tick: f64,
    /// Fixed ticks taken by this frame.
    #[og::optional]
    pub ticks: u32,
    /// Whether the renderer drew.
    #[og::optional]
    pub rendered: bool,
    /// The simulation clock was held.
    #[og::optional]
    pub paused: bool,
    /// The loading screen covers the game (og.loading).
    #[og::optional]
    pub loading: bool,
    /// The command channel requested exit.
    #[og::optional]
    pub quit: bool,
    /// Milliseconds held by the fixed-tick accumulator.
    #[og::optional]
    pub behind: f64,
    /// Mean tick work in milliseconds.
    #[og::optional]
    pub stepMs: f64,
    /// Last render work in milliseconds.
    #[og::optional]
    pub renderMs: f64,
    /// The last render was a profiler's serial frame (one in thirty while
    /// perf records, its passes timed alone): its renderMs is not a real
    /// frame's.
    #[og::optional]
    pub serial: bool,
    /// Scheduled command steps remaining.
    #[og::optional]
    pub pending: u32,
    /// Focused text control, or null.
    #[og::optional]
    pub text: Option<EngineTextTarget>,
    /// Copied or cut text.
    #[og::optional]
    pub copy: String,
    /// Haptic patterns of start, duration, low and high pulses.
    #[og::optional]
    pub haptics: List<List<List<f32>>>,
    /// Pad, low, high and duration requests.
    #[og::optional]
    pub rumble: List<List<f64>>,
    /// Reflected accessibility changes; absent when unchanged or not requested.
    #[og::optional]
    pub a11y: EngineA11yUpdate,
    /// A waiting scene or video holds the clock.
    #[og::optional]
    pub buffering: bool,
    /// The game asks for pointer lock.
    #[og::optional]
    pub pointerLock: bool,
    /// CSS cursor keyword.
    #[og::optional]
    pub cursor: String,
    /// Changed cursor image, or null when removed; absent when unchanged.
    #[og::optional]
    pub cursorImage: Option<EngineCursorImage>,
    /// Player's fullscreen preference.
    #[og::optional]
    pub fullscreen: bool,
    /// Low-power adapter preference for the next load.
    #[og::optional]
    pub lowPower: bool,
    /// Ask pointer lock for unadjusted movement.
    #[og::optional]
    pub rawMouse: bool,
    /// The presenting host drew this display frame.
    #[og::optional]
    pub drawn: bool,
    /// Host timestamp when the next capped frame is due.
    #[og::optional]
    pub nextMs: f64,
}

/// How far the opening scene is: what the first tick left before the camera or asked for.
pub struct EngineOpening {
    /// The last frame showed all of it, or the game does not leave its loading screen to the engine: the screen may lift.
    pub whole: bool,
    /// The host is to take the first tick now: it has not run yet. No other runs behind the loading screen.
    pub tick: bool,
    /// Parts of it that are ready: pipelines, uploads, textures, terrain tiles and streaming groups. Only goes up.
    pub made: u32,
    /// Parts of it still to come.
    pub left: u32,
}

/// The focused text control's host overlay, in surface CSS pixels.
pub struct EngineTextTarget {
    /// Retained UI node path.
    pub path: String,
    /// Control x, y, width and height.
    pub rect: Array<f64, 4>,
    /// Caret x, y, width and height.
    pub caret: Array<f64, 4>,
    /// The control accepts multiple lines.
    pub multiline: bool,
    /// Selected text; empty when nothing is selected.
    pub selection: String,
    /// An input method is composing.
    pub composing: bool,
    /// HTML input type; absent uses text.
    #[og::optional]
    pub r#type: String,
    /// Virtual keyboard hint.
    #[og::optional]
    pub inputmode: String,
    /// Autofill hint.
    #[og::optional]
    pub autocomplete: String,
    /// Password control; absent means false.
    #[og::optional]
    pub secret: bool,
}

/// A loaded CSS cursor image and its hotspot.
pub struct EngineCursorImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Row-major, straight-alpha sRGB RGBA8 pixels in base64.
    pub rgba: String,
    /// Pointer x and y in image pixels.
    pub hotspot: Array<u32, 2>,
}

/// Changes for the host's accessibility mirror.
pub struct EngineA11yUpdate {
    /// Replace the mirror's entire tree.
    pub full: bool,
    /// Focused node path; empty for none.
    pub focus: String,
    /// Changed nodes, including the canvas root when its children change.
    pub nodes: List<EngineA11yNode>,
}

/// One changed accessibility node, including its ordered children.
pub struct EngineA11yNode {
    /// Retained UI node path; the canvas root is "0".
    pub path: String,
    /// ARIA role.
    pub role: String,
    /// Accessible name.
    pub name: String,
    /// Description or placeholder; empty for none.
    pub description: String,
    /// Textual value.
    pub value: String,
    /// Active ARIA states.
    pub states: List<String>,
    /// Range minimum; null without a range.
    pub valueMin: Option<f64>,
    /// Range maximum; null without a range.
    pub valueMax: Option<f64>,
    /// Numeric value; null without a range.
    pub valueNow: Option<f64>,
    /// Heading level; null for other roles.
    pub level: Option<u32>,
    /// Live announcement setting: polite, assertive, or empty for none.
    pub live: String,
    /// Announce the live region's entire text.
    pub atomic: bool,
    /// Left edge in surface CSS pixels.
    pub x: f64,
    /// Top edge in surface CSS pixels.
    pub y: f64,
    /// Width in surface CSS pixels.
    pub width: f64,
    /// Height in surface CSS pixels.
    pub height: f64,
    /// Child node paths in tree order.
    pub children: List<String>,
}

/// A command-channel file. Binary media is base64; JSON output is a document, not a host protocol.
pub struct EngineCommandOutput {
    /// Tick that produced the output.
    pub tick: f64,
    /// Command action.
    pub action: String,
    /// Destination filename.
    pub file: String,
    /// png, wav, json or text.
    pub kind: String,
    /// Base64 media or document text.
    pub data: String,
}

/// A drained engine log line.
pub struct EngineLogLine {
    /// Tick that produced the line.
    pub tick: f64,
    /// Whether this is a warning.
    pub warning: bool,
    /// Human-readable message.
    pub text: String,
}

/// An inspector control event. Value follows the reflected control's type.
pub struct InspectorPanelEvent {
    /// Event kind.
    pub kind: String,
    /// Control or property name.
    pub name: String,
    /// Shown row key.
    pub row: String,
    /// Reflected control value.
    pub value: WireValue,
}

/// A retained inspector update; values are reflected component and resource data.
pub struct InspectorPanelUpdate {
    /// Values changed since the last take.
    pub changed: bool,
    /// Panel values, or null when closed.
    pub values: WireValue,
}

/// Chrome trace events retain their extensible event arguments.
pub struct EngineTraceBatch {
    /// Engine monotonic clock in milliseconds.
    pub now: f64,
    /// Chrome trace events since the last take.
    pub events: List<EngineTraceEvent>,
}

/// A Chrome trace event with extensible arguments.
pub struct EngineTraceEvent {
    /// Event name.
    pub name: String,
    /// Event category.
    #[og::optional]
    pub cat: String,
    /// Chrome trace phase.
    pub ph: String,
    /// Instant event scope.
    #[og::optional]
    pub s: String,
    /// Process ID.
    pub pid: u32,
    /// Thread ID.
    pub tid: u32,
    /// Timestamp in microseconds.
    #[og::optional]
    pub ts: f64,
    /// Duration in microseconds.
    #[og::optional]
    pub dur: f64,
    /// Event-specific facts.
    pub args: WireValue,
}

/// A performance report: the extensible report document and its readable rendering.
pub struct EnginePerfReport {
    /// Performance report document, or null while not recording.
    pub json: Option<EnginePerfData>,
    /// Human-readable report.
    pub text: String,
}

/// Recorded performance statistics.
pub struct EnginePerfData {
    /// The engine's build: only a release build's times are a game's.
    pub build: BuildProfile,
    /// Display-paced frames since recording started, excluding serial profiling. No samples in an offscreen harness.
    pub displayFrames: f64,
    /// Ticks and intervals for the first 32768 display samples in order. Compare length to displayFrames before accepting a whole run.
    pub displaySamples: List<DisplaySample>,
    /// Frames recorded.
    pub frames: u32,
    /// Ticks recorded.
    pub ticks: f64,
    /// Frame and stage statistics.
    pub lines: List<EnginePerfLine>,
    /// Isolated pass costs.
    pub costs: List<EnginePerfCost>,
    /// Hitch causes.
    pub hitches: List<EnginePerfHitch>,
    /// Scripted frames that waited for the exact pipelines of their picture. A player's frame draws on without, so none of the wait counts as a hitch.
    pub scriptWaits: List<EnginePerfHitch>,
    /// GPU traffic call sites.
    pub sites: List<EnginePerfSite>,
    /// Median draw count, null without a count sample.
    pub draws: Option<f64>,
    /// Median triangle count, null without a count sample.
    pub triangles: Option<f64>,
}

/// Statistics for one performance line.
pub struct EnginePerfLine {
    /// Line name.
    pub line: String,
    /// Mean value.
    pub mean: f64,
    /// Median value.
    pub median: f64,
    /// 95th percentile.
    pub p95: f64,
    /// 99th percentile.
    pub p99: f64,
    /// Maximum value.
    pub max: f64,
    /// Samples counted.
    pub frames: u32,
    /// Share of median frame interval.
    pub share: f64,
    /// Caller-supplied budget.
    pub budget: Option<f64>,
    /// Median exceeds budget.
    pub over: bool,
}

/// Isolated GPU pass cost.
pub struct EnginePerfCost {
    /// Pass name.
    pub pass: String,
    /// Median milliseconds.
    pub median: f64,
    /// Maximum milliseconds.
    pub max: f64,
}

/// One display-paced frame, excluding the first after a resume.
pub struct DisplaySample {
    /// World tick at the end of the frame.
    pub tick: f64,
    /// Milliseconds between drawn display timestamps, not CPU work or GPU pass duration.
    pub interval: f64,
}

/// A recorded frame hitch.
pub struct EnginePerfHitch {
    /// World tick.
    pub tick: f64,
    /// Interval in milliseconds.
    pub interval: f64,
    /// The engine's work in it, milliseconds: the rest of the interval passed outside the engine's frame.
    pub work: f64,
    /// Ticks taken by the frame.
    pub ticks: u32,
    /// Largest contributing cost or first-use work.
    pub cause: String,
}

/// GPU traffic at one call site.
pub struct EnginePerfSite {
    /// Traffic kind.
    pub kind: String,
    /// Source call site.
    pub site: String,
    /// Calls counted.
    pub count: f64,
    /// Bytes transferred or allocated.
    pub bytes: f64,
    /// Milliseconds taken.
    pub ms: f64,
    /// First frame observed.
    pub firstFrame: f64,
    /// Last frame observed.
    pub lastFrame: f64,
    /// Work continued after the first frames.
    pub late: bool,
}

/// Frame-time histogram drained by field telemetry.
pub struct EnginePerfFrames {
    /// Recorded frame count.
    pub count: u32,
    /// Total rounded milliseconds.
    pub ms: f64,
    /// Histogram upper edges in milliseconds.
    pub bins: List<f64>,
    /// Frame interval counts by bin.
    pub interval: List<u32>,
    /// Frame work counts by bin.
    pub work: List<u32>,
    /// Frames over twice the preceding median interval.
    pub hitches: u32,
    /// Hitches of at least 250 ms.
    pub longHitches: u32,
    /// Longest frame interval in milliseconds.
    pub max: f64,
}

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
    /// No built-in screen ships: the game's UI draws the flow either way.
    engine,
    /// The game's own UI.
    game,
}

/// What the loading screen first shows, from project.ts `publish.loading`.
#[og::strict]
pub struct ProjectStartupLoading {
    /// The image's texture, by its asset id.
    #[og::optional]
    pub image: String,
    /// The image's file, relative to the project: what a desktop window shows before any game code runs.
    #[og::optional]
    pub file: String,
    /// The ground, `#rrggbb`.
    #[og::optional]
    pub color: String,
}

/// The dialogue started before GameDesc.start; no source code or pack metadata.
#[og::strict]
pub struct ProjectStartupFlow {
    /// The dialogue's physical cooked ID, resolved by og inspect project from its checked project ref.
    pub dialogue: String,
    /// Who draws the flow; omitted means engine.
    #[og::optional]
    pub screen: ProjectFlowScreen,
    /// How the flow's video plate fits the viewport (`cover` default, or `contain`).
    #[og::optional]
    pub fit: BackgroundFit,
}

/// Checked project.ts startup data for CreateOptions.project on both hosts. Not project source text or the full manifest. Omitted simulation fields retain GameDesc defaults; conflicting explicit values refuse creation.
#[og::strict]
pub struct ProjectStartup {
    /// Fixed ticks per second, 1 to 240.
    #[og::min(1)]
    #[og::max(240)]
    #[og::optional]
    pub tick: u32,
    /// The project's deterministic seed; CreateOptions.seed is a separate replay override.
    #[og::optional]
    pub seed: u32,
    /// Startup scene names to physical cooked IDs, resolved by og inspect project from checked project refs; no scene contents or pack assembly.
    #[og::optional]
    pub scenes: Map<String>,
    /// Initial scene name.
    #[og::optional]
    pub scene: String,
    /// The look's physical cooked ID, resolved by og inspect project from its checked project ref.
    #[og::optional]
    pub look: String,
    /// The game's save version, at least 1.
    #[og::min(1)]
    #[og::optional]
    pub saveVersion: u32,
    /// The game's name, which the loading screen shows.
    #[og::optional]
    pub name: String,
    /// The loading screen's first look, or who else draws it.
    #[og::optional]
    pub loading: ProjectStartupLoading,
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
) -> WireValue {
}

/// Who `go:` moves and the actions that move it (GameDesc.go). A car has `steer`, a walker `move`. It goes over the ground of a 3D game; a 2D one writes GameDesc.play.
#[og::desc]
pub struct GoDesc {
    /// The entity's name.
    pub entity: String,
    /// A walker's two-axis action: y is away from the camera, x to its right.
    pub r#move: String,
    /// A car's steering action, an axis: 1 is full right.
    pub steer: String,
    /// A car's throttle action: an axis whose 1 is full ahead, or a button.
    pub throttle: String,
    /// A car's brake action. Empty: it lets the throttle go instead.
    pub brake: String,
}

/// What a PlayFn answers for a tick.
#[og::desc]
pub struct PlayAnswer {
    /// The value of each action it holds this tick, by the action's name: a number, true or `{ x, y }`. One left out is let go.
    pub actions: Map<WireValue>,
    /// The step is done; everything held is let go.
    pub done: bool,
    /// Why it cannot go on: the step fails with this reason.
    pub failed: String,
}

/// Plays the game for a `play:<name>` step, as a player with these actions would: called at the start of each tick until it answers `done` or `failed`. It only reads the world; the engine turns the actions into the keys or the gamepad they are bound to.
#[og::callback]
pub fn PlayFn(
    /// The world, read only.
    world: World,
    /// Ticks since the step began, 0 the first time.
    ticks: u32,
    /// The `:`-separated arguments after the name.
    args: List<String>,
) -> PlayAnswer {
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
    /// Who the script step `go:<where>` moves, and with which actions: `{ entity: "hero", move: "move" }`, or for a car `{ entity: "truck", steer: "steer", throttle: "throttle", brake: "brake" }`. Then `og play "go:door;screenshot:door.png"` walks to the entity `door` as a player would, and a test written so holds when the way there changes.
    pub go: GoDesc,
    /// The game's own ways to play, each run by the script step `play:<name>[:args]`: for what `go` cannot do, such as sailing or a fight: `{ fight: (world, ticks, [foe]) => ({ actions: { attack: ticks % 20 === 0 } }) }`.
    pub play: Map<PlayFn>,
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
    /// Register retained UI (`mount`) after start and after a hot-reload restore; never reruns start. The engine checks world_hash before and after: duplicate IDs, incompatible store types and gameplay writes fail registration. A fresh-process restore runs start, then ui, then restores named presentation values.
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
    /// A cooked asset ID (og.load.look), applied after the first scene spawned, before start; its antialias applies when render leaves it out. Left unset, checked startup look from project.ts (whose art contract the cook reads), else none; conflicting explicit values refuse the engine.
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
    pub values: List<WireValue>,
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

/// Own assets for one run. During this synchronous call only, successful og.anim.graph, og.path.create, og.tilemap.create, og.voxels.create, og.nav.gridFromTilemap, og.nav.fromVoxels, og.traffic.roads, og.town.open and og.audio.createSynthSound calls on this world are released by og.resetWorld unless explicitly destroyed first. Loaded content, named audio cues and assets made outside the scope stay live. Ownership belongs to this session, not a snapshot.
#[og::host(false)]
pub fn runAssets(
    /// The live world.
    world: World,
    /// Make the run's assets and their users, for example `og.runAssets(world, startLevel)`.
    setup: StartFn,
) {
}

/// Fit display text such as a player name into str(capacity). Keeps the longest prefix of complete Unicode scalars before a NUL or the UTF-8 byte limit. Never shorten identifiers this way. Ordinary field writes still refuse overflow.
#[og::host(false)]
pub fn fitText(
    /// Display text from a player or provider.
    text: String,
    /// The field's capacity in bytes, as in str(32).
    capacity: u32,
) -> String {
}

/// Read one type's records from snapshot text without restoring it. Opens and closes the save even if the type is missing. The game decides where to get the text and whether to restore it.
#[og::host(false)]
#[og::returns("Refused for invalid save text or a type the save does not hold.")]
pub fn saveRecords(
    /// The world opening the save.
    world: World,
    /// The snapshot text.
    text: String,
    /// The saved type name.
    name: String,
) -> Result<List<SaveRecord>> {
}

/// Between ticks, despawn every entity, restore the listed game resources to their field defaults, rewind og.Rng to its seed and the wind's gusts to their start (og.WindState), forget this world's named checkpoints and release og.runAssets creations in reverse order. Keeps the tick, time scale, session and platform saves. The game calls its start again when ready.
#[og::aliases("restart game, play again, reset world")]
#[og::host(false)]
#[og::returns(
    "Refused inside a system or hook, for engine resources other than og.PlatformGrants or if a world operation fails. Does not roll back earlier changes."
)]
pub fn resetWorld(
    /// The world.
    world: World,
    /// Game resources to reset, usually GameDesc.resources. Include og.PlatformGrants only when discarding the inventory and reloading its matching grants from the same save before requesting entitlements.
    resources: List<AnyResource>,
) -> Result<Void> {
}

/// One field of a reflected record's packed layout, in byte offsets.
pub struct PackedLayoutField {
    /// Registered field name.
    pub name: String,
    /// Stored field kind.
    pub kind: String,
    /// Byte offset from the start of the packed record.
    pub offset: u32,
    /// Field storage size in bytes.
    pub size: u32,
    /// The host must not write this field.
    pub readonly: bool,
    /// A list's element kind; absent for scalar fields.
    #[og::optional]
    pub element: String,
    /// A list's capacity in elements.
    #[og::optional]
    pub capacity: u32,
    /// Enum cases, in stored index order.
    #[og::optional]
    pub variants: List<String>,
}

/// Packed resource metadata returned to a host's typed resource reader.
pub struct ResourceLayout {
    /// Live layout mutation counter used to invalidate cached views.
    pub epoch: u32,
    /// Packed resource size in bytes.
    pub size: u32,
    /// Stored fields and their byte positions.
    pub fields: List<PackedLayoutField>,
}

/// A packed native resource memory copy and the layout it was read under.
/// The envelope is OGWire; bytes are opaque native storage, not another value format.
pub struct ResourceCopy {
    /// Live layout mutation counter used to refuse stale writes.
    pub epoch: u32,
    /// The resource's write clock as it was read (World::resource_written):
    /// a later read given it answers no bytes while nothing wrote the
    /// resource since. Ignored on a write.
    #[og::optional]
    pub written: f64,
    /// The resource's packed native memory: empty when the read was given
    /// the clock it still holds.
    pub bytes: Uint8Array,
}

/// Packed component metadata returned to a host's typed column reader.
pub struct ComponentLayout {
    /// Live layout mutation counter used to invalidate cached views.
    pub epoch: u32,
    /// This world's registered component id.
    pub id: u32,
    /// Packed component size in bytes per entity.
    pub size: u32,
    /// Fields sorted by name; each offset remains its packed position.
    pub fields: List<PackedLayoutField>,
}

/// One sound frame queued for the web host's decoder Worker.
pub struct WebAudioDecodeJob {
    /// Decode job key, returned with the decoded samples.
    pub key: u32,
    /// Frame index in the sound.
    pub frame: u32,
    /// A one-frame QOA file.
    pub qoa: Uint8Array,
}

/// A streamed video's index handed to the web host's decoder once.
pub struct WebVideoStreamIndex {
    /// Stream key used by subsequent chunk and frame calls.
    pub key: f64,
    /// Frame width in texels.
    pub width: u32,
    /// Frame height in texels.
    pub height: u32,
    /// WebCodecs codec string; empty for AV1.
    pub codec: String,
    /// Codec configuration record; empty for AV1.
    pub config: Uint8Array,
    /// Each frame's offset in its chunk, byte size and key-frame flag.
    pub table: Uint32Array,
    /// Frames per chunk.
    pub chunkFrames: u32,
}
