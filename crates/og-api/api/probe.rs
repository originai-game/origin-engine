//! The probe: the current RuntimeProbe contract (origin/packages/contracts/src/probe.ts) served natively, plus the engine's wire members.
//! In a page it is published on globalThis.__runtime_probe__; on native, `og` serves it as JSON-RPC 2.0 over a loopback WebSocket at /probe.
//! A refusal is false or null exactly as the current probe contract; a JSON-RPC error is only for a malformed call or an unknown method.
//! Probe entity ids are entity names; an unnamed entity is `#<index>.<generation>`.
#![og::module(probe, core(PickResult, ProbeTunable, ProbeEntityRef, PROBE_GLOBAL))]

/// The global the page publishes the probe on.
pub const PROBE_GLOBAL: String = "__runtime_probe__";

/// The page query parameter that starts a deterministic replay from a uint32 seed.
pub const REPLAY_SEED_PARAM: String = "replay-seed";

/// The longest playtest one request may advance, in fixed steps.
pub const PLAYTEST_MAX_TICKS: u32 = 3600;

/// The most operations one probe program may carry.
pub const PROBE_PROGRAM_MAX_OPERATIONS: u32 = 256;

/// What a screen point resolved to in the scene.
pub struct PickResult {
    /// The probe id of the entity under the point.
    pub entity: String,
    /// Where the pick landed in world space: two components in the 2D profile, three in 3D; nothing pads a plane with an unmeasured zero.
    pub world: OneOf<Array<f32, 2>, Array<f32, 3>>,
    /// Where a person would change it: the TS scene declaration (`content/scenes/main.ts:12`), or the TypeScript line that spawned it (`src/enemies.ts:42`, SpawnDesc.source; none in a publish build). Computed declarations report the nearest captured source expression.
    pub source: Option<String>,
    /// The box of its visible pixels, in CSS pixels of the play surface.
    pub rect: UiRect,
    /// What draws it: model, mesh, terrain, sprite, tilemap and so on; null when no component says.
    pub kind: Option<String>,
    /// The path of the og.Model asset it shows (`models/knight.glb`); null for none.
    pub asset: Option<String>,
    /// What it belongs to (og.Parent), nearest first, up to its root.
    pub parents: List<PickParent>,
    /// The UI element over the point, as pickUi answers: what the player sees there instead of the entity.
    #[og::optional]
    pub ui: UiPickElement,
}

/// An entity a picked one belongs to.
pub struct PickParent {
    /// Its probe id.
    pub entity: String,
    /// The box of the visible pixels of everything under it, in CSS pixels of the play surface.
    pub rect: UiRect,
}

/// A style rule that dresses a picked element's part.
pub struct UiPickRule {
    /// Its selector, as the style writes it (`Button.base[primary]`).
    pub selector: String,
    /// Its file and line (`styles/mine/pack.json:210`); empty for the engine's default style.
    pub source: String,
}

/// The UI element under a point: the topmost one that shows something or takes input; a layout container that draws nothing lets the point through.
pub struct UiPickElement {
    /// Its id.
    pub id: String,
    /// Its full path, as dump_ui and touch_move_to name it.
    pub path: String,
    /// What made it: label, button, panel, icon, a kit's own kind.
    pub kind: String,
    /// The text it shows; empty for none.
    pub text: String,
    /// Where it shows.
    pub rect: UiRect,
    /// The screen whose layer it is in; null for code-built UI outside one.
    pub layer: Option<String>,
    /// The document line that built it (`ui/shop.tsx:42`); null for code-built UI and in a publish build.
    pub source: Option<String>,
    /// The style part it is drawn as, with its variant and state flags (`Button.base[primary][hover]`); null for one no style dresses.
    pub part: Option<String>,
    /// The most specific rule that dresses it: the last of rules.
    pub rule: Option<UiPickRule>,
    /// Every style rule that dresses its part, in the order they apply; none in a publish build.
    pub rules: List<UiPickRule>,
}

/// A development source-edit target accepted by og set and Stage. Inherited fields resolve to their defining source; computed declarations refuse edits with their location.
pub struct AuthoredTarget {
    /// Canonical scene or prefab content ID.
    pub scene: String,
    /// Expanded entity path accepted by og set within that declaration. Pass it unchanged; it is not a runtime probe ID.
    pub entity: String,
    /// Authored component name.
    pub component: String,
    /// Authored field name.
    pub field: String,
}

/// One published tunable parameter and the range it means something over.
pub struct ProbeTunable {
    /// Where the value lives, as `Health.hp`.
    pub path: String,
    /// Source-edit target; absent for runtime-only or unauthored fields. Discovery does not guarantee the expression is a writable literal.
    #[og::optional]
    pub authoredTarget: AuthoredTarget,
    /// The person-facing name.
    #[og::optional]
    pub label: String,
    /// The smallest meaningful value.
    #[og::optional]
    pub min: f32,
    /// The largest meaningful value.
    #[og::optional]
    pub max: f32,
    /// Tune's increment.
    #[og::optional]
    pub step: f32,
}

/// One entity the probe publishes in state().
pub struct ProbeEntityRef {
    /// Its probe id.
    pub id: String,
    /// A person-facing name.
    #[og::optional]
    pub label: String,
}

/// The fixed timings head of state().
pub struct ProbeTimings {
    /// Time the last tick took.
    #[og::unit(ms)]
    pub step: f32,
    /// Time the last frame's render took; 0 without a renderer.
    #[og::unit(ms)]
    pub render: f32,
    /// step + render.
    #[og::unit(ms)]
    pub frameMs: f32,
    /// The last tick's systems in run order, each with its milliseconds.
    pub systems: List<ProbeTiming>,
    /// The last rendered frame's render passes in the render graph's order, each with its milliseconds of CPU encoding (empty without a renderer).
    pub passes: List<ProbeTiming>,
    /// The render passes of the newest frame the GPU timed (a frame or two behind `passes`), each with its milliseconds alone on the GPU (no other pass in flight: waits and overlap excluded); a pass it could not time is left out; empty without timestamp queries (RenderCapabilities.gpuTimestamps).
    pub gpuPasses: List<ProbeTiming>,
    /// Triangles the last frame's main pass drew (after culling and level of detail); 0 without a renderer. Read from the GPU when asked: natively the frame's own; on the web the call asks for the next frame's, which a later call reports (the GPU-culled part is missing before).
    pub triangles: u32,
}

/// One named span of the last tick or frame.
pub struct ProbeTiming {
    /// A system's name, or a render pass's (`Main`, `Cascade0`, `Bloom`).
    pub name: String,
    /// Its time.
    #[og::unit(ms)]
    pub ms: f32,
}

/// The probe's state(): a fixed head, then the game's own facts.
pub struct ProbeState {
    /// Fixed steps since load.
    pub tick: u32,
    /// Whether the clock is held.
    pub paused: bool,
    /// The seed the world was assembled from.
    pub seed: u32,
    /// The last tick's timings.
    pub timings: ProbeTimings,
    /// The named entities.
    pub entities: List<ProbeEntityRef>,
    /// What GameDesc.facts returned, or null.
    pub facts: WireValue,
}

/// The advance operation's payload.
pub struct AdvanceOperation {
    /// Fixed steps to take.
    pub steps: u32,
}

/// The input operation's payload.
pub struct InputOperation {
    /// The event.
    pub event: InjectedInput,
}

/// The pick operation's payload.
pub struct PickOperation {
    /// Horizontal position in CSS pixels.
    pub x: f32,
    /// Vertical position in CSS pixels.
    pub y: f32,
}

/// The entity operation's payload.
pub struct EntityOperation {
    /// The probe id.
    pub id: String,
}

/// The expect operation's payload.
pub struct ExpectOperation {
    /// The expectation, as after `expect:` in a script, such as `state:started==true`.
    pub what: String,
}

/// One operation of a probe program, which runs in one evaluation so a scripted segment costs one round trip.
#[og::union(tag = "op")]
pub enum ProbeOperation {
    /// Take fixed steps; answers the tick.
    advance(AdvanceOperation),
    /// Inject an event; answers true.
    input(InputOperation),
    /// Hold the clock; answers true.
    pause,
    /// Release the clock; answers true.
    resume,
    /// Read the state; answers `{ tick, state }`.
    read,
    /// Pick a point; answers its result or null.
    pick(PickOperation),
    /// Read an entity's parameters; null is a refusal.
    entity(EntityOperation),
    /// Evaluate an expectation; answers its ExpectResult, failed or not (a malformed one is a refusal).
    expect(ExpectOperation),
    /// Describe the frame; answers its Description.
    describe,
    /// The semantic UI tree; answers its UiTreeResult.
    ui(UiOperation),
    /// Act on a UI node; answers its UiActResult. A refused act answers why and stops the program there.
    ui_act(UiActRequest),
}

/// The ui operation's payload.
pub struct UiOperation {
    /// A selector whose subtree alone is listed; absent is the whole tree.
    #[og::optional]
    pub within: String,
}

/// What uiAct may do to a node: each is injected input a screen reader's request, typed text or the wheel is made of, applied at the start of the next frame.
pub enum UiVerb {
    /// Move the focus to it, with the ring.
    focus,
    /// Activate it and focus it. With hold-to-confirm, start its timer; release or moving focus away cancels before completion. Read duration and progress from the node's hold state.
    activate,
    /// Cancel a hold started by semantic activation. Does not release a physical pointer or confirm key.
    release,
    /// Step an adjustable control (a slider, a stepper) up.
    increment,
    /// Step it down.
    decrement,
    /// Give it `value`: its primitive's `set` agent action, else a text field's whole text.
    set,
    /// Focus a text field and type `value` at its caret.
    r#type,
    /// Activate the option inside it whose name is `value` (option, tab, radio, menu item, tree item, grid cell), else call its primitive's `select` agent action (a closed select's items).
    select,
    /// Expand it: its primitive's `expand` agent action, else activate it when it is collapsed; nothing when it is expanded already.
    expand,
    /// Collapse it, as expand.
    collapse,
    /// Scroll it a page `up`, `down` (the default), `left` or `right` with the wheel at its centre.
    scroll,
    /// Pick a draggable node up and put it down on the drop target `to` names, as confirm carries it.
    drag,
    /// Call the agent action `name` its primitive publishes (definePrimitive's `agent.actions`) with `value`.
    act,
}

/// One semantic UI action (uiAct, the run op ui_act, the command channel's `ui:` step). `target` is required; the rest may be left out.
pub struct UiActRequest {
    /// The node: `role/name` (`button/Resume`; exact ignoring case, else the one name containing it), `role` alone, `/name` (any role), `#id` (a primitive root's id) or `@ref` (as ui lists it); a part after ` > ` is inside the one before (`dialog/Settings > slider/Music`).
    pub target: String,
    /// What to do; `focus` when left out.
    #[og::optional]
    #[og::default(focus)]
    pub action: UiVerb,
    /// set's value, type's text, select's option, scroll's direction, act's argument.
    #[og::optional]
    pub value: String,
    /// act's agent action.
    #[og::optional]
    pub name: String,
    /// drag's drop target, a selector.
    #[og::optional]
    pub to: String,
}

/// A node a selector could mean, when it named none or several.
pub struct UiCandidate {
    /// Its ref.
    pub r#ref: String,
    /// Its role.
    pub role: String,
    /// Its name.
    pub name: String,
}

/// A control's hold-to-confirm timing, in UI presentation time.
pub struct UiHoldState {
    /// Seconds needed to confirm.
    pub duration: f32,
    /// Fraction completed, 0 to 1; zero at rest and after release.
    pub progress: f32,
    /// A pointer, confirm key or assistive activation currently holds it.
    pub active: bool,
}

/// One node of the UI's accessibility tree, as ui lists it.
pub struct UiNode {
    /// Its id in the accessibility tree, as `@ref` selects it and an a11y request names it; stable while the node lives.
    pub r#ref: String,
    /// Its parent's ref; empty at the top.
    pub parent: String,
    /// The `id` its primitive's root was given, as `#id` selects it.
    #[og::optional]
    pub id: String,
    /// Its ARIA role (`button`, `slider`, `option`, `text`, `group`).
    pub role: String,
    /// Its accessible name: its label, else the text inside it.
    pub name: String,
    /// Its value as text (a field's text, a select's choice); empty for none.
    pub value: String,
    /// `disabled`, `checked`, `mixed`, `pressed`, `selected`, `expanded`, `collapsed`, `busy`, `invalid`, `modal`, `current`, `focusable` and `focused`.
    pub states: List<String>,
    /// The UiVerb names uiAct takes on it.
    pub actions: List<String>,
    /// The agent actions its primitive publishes, which act calls.
    #[og::optional]
    pub agent: List<String>,
    /// A carried node may be put down on it (drag's `to`).
    #[og::optional]
    pub dropTarget: bool,
    /// A range's least value.
    #[og::optional]
    pub min: f64,
    /// A range's greatest value.
    #[og::optional]
    pub max: f64,
    /// A range's value now.
    #[og::optional]
    pub now: f64,
    /// Present on hold-to-confirm controls. Activate starts the real timer; release cancels an assistive hold. Completion fires once and releases an assistive hold automatically.
    #[og::optional]
    pub hold: UiHoldState,
    /// Its box on the play surface: for a person reading along, never needed to act.
    pub rect: UiRect,
    /// Its element's path, as dump_ui and touch_move_to name it.
    #[og::optional]
    pub path: String,
}

/// The UI's accessibility tree as a screen reader walks it.
pub struct UiTreeResult {
    /// False when the host has no UI or `within` named no node.
    pub ok: bool,
    /// The tick it was read at.
    #[og::optional]
    pub tick: u32,
    /// The focused node's ref; empty for none.
    #[og::optional]
    pub focus: String,
    /// Every node, a parent before its children, siblings in reading order; behind an open modal only the topmost one and what holds it.
    #[og::optional]
    pub nodes: List<UiNode>,
    /// Why, when ok is false.
    #[og::optional]
    pub error: String,
    /// What it could have meant.
    #[og::optional]
    pub candidates: List<UiCandidate>,
}

/// What uiAct did.
pub struct UiActResult {
    /// True when the action's input was injected.
    pub ok: bool,
    /// The node it acted on, as it was before.
    #[og::optional]
    pub node: UiNode,
    /// How many input events it injected (0 when it was so already).
    #[og::optional]
    pub events: u32,
    /// Why it was refused, when ok is false.
    #[og::optional]
    pub error: String,
    /// The nodes the selector could have meant, or the options select found.
    #[og::optional]
    pub candidates: List<UiCandidate>,
}

/// What a program observed: one answer per operation that ran. A false, or entity's null, stops the program and `refused` names its index.
pub struct ProbeProgramResult {
    /// The answers, in order.
    pub results: List<WireValue>,
    /// The index of the refusing operation, or null.
    pub refused: Option<u32>,
    /// The tick after the last operation that ran.
    pub tick: u32,
}

/// The wire's hello: who is speaking.
pub struct Hello {
    /// Exact source-derived engine build identity (SHA-256); a peer must match it.
    pub engineBuild: String,
    /// Always `origin-engine`.
    pub substrate: String,
    /// `origin-engine <version>`.
    pub engine: String,
    /// The fixed tick rate.
    #[og::unit(hz)]
    pub ticksPerSecond: u32,
    /// The renderer backend (RenderCapabilities.backend), which names the reference frames' directory.
    pub tier: RenderBackend,
    /// The build configuration.
    pub build: BuildProfile,
    /// The probe members this build serves.
    pub members: List<String>,
    /// The engine modules beyond the core, sorted: `destruction`, `motion`, `nav` (with og.ai), `physics`, `story` (with og.flow) and `video`. Every build carries all of them; the web loads each on a game's first call into it.
    pub modules: List<String>,
}

/// The build configuration; publish builds keep only the player-facing probe members.
pub enum BuildProfile {
    /// A development build: every member, the command channel, dumps.
    dev,
    /// An optimised build with every member.
    release,
    /// The engine's own build between edits (build.sh --iterate): optimised, but its CPU times are not a release build's.
    iterate,
    /// A published game: hello, tick, state, pick, entity, input and capture only.
    publish,
}

/// The long side capture, marks and key frames fit an image to unless asked otherwise: a whole frame a model reads in few tokens; a detail is cut at full resolution as its own image (capture's region).
pub const CAPTURE_FIT: u32 = 1280;

/// A captured frame.
pub struct Capture {
    /// The tick the frame shows.
    pub tick: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The PNG's pixels per CSS pixel of the play surface: a point of pick or touch_move_to is (x / scale, y / scale) of the image's pixel, offset by region's corner.
    #[og::default(1)]
    pub scale: f32,
    /// The box of the play surface the PNG shows (CSS px); null for the whole frame.
    pub region: Option<ScreenBox>,
    /// The PNG, base64.
    pub png: String,
}

/// A camera to capture from (captureViews), in world units.
pub struct Viewpoint {
    /// Where the eye is.
    pub position: Vector3,
    /// The point it looks at.
    pub target: Vector3,
    /// Up; `[0, 1, 0]` when absent.
    #[og::optional]
    pub up: Vector3,
    /// Vertical field of view in degrees, for a perspective view.
    #[og::default(50)]
    #[og::unit(deg)]
    pub fov: f32,
    /// An orthographic view's height in world units; null is perspective.
    #[og::optional]
    pub height: Option<f32>,
    /// The near plane; null keeps og.Camera's.
    #[og::optional]
    pub near: Option<f32>,
    /// The far plane; null keeps og.Camera's.
    #[og::optional]
    pub far: Option<f32>,
    /// Omit screen-space overlays and UI for this view only. World-space content stays visible.
    #[og::optional]
    pub hideUi: bool,
}

/// One viewpoint's frame of captureViews.
pub struct ViewFrame {
    /// Its index in the views asked.
    pub view: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// As Capture.scale.
    pub scale: f32,
    /// The PNG, base64.
    pub png: String,
}

/// The frames of one tick from several viewpoints.
pub struct ViewFrames {
    /// The tick every frame shows.
    pub tick: u32,
    /// One per viewpoint, in order.
    pub frames: List<ViewFrame>,
}

/// A mark's box in the PNG's pixels.
pub struct MarkRect {
    /// Left edge.
    #[og::unit(px)]
    pub x: u32,
    /// Top edge.
    #[og::unit(px)]
    pub y: u32,
    /// Width.
    #[og::unit(px)]
    pub width: u32,
    /// Height.
    #[og::unit(px)]
    pub height: u32,
}

/// One numbered box of a marked capture (Set-of-Mark): what it is and where a person would change it.
pub struct Mark {
    /// Its number on the image, from 1.
    pub n: u32,
    /// `ui` for a UI element, `entity` for a scene entity.
    pub kind: String,
    /// The element's id, or the entity's probe id.
    pub id: String,
    /// The element's full path (as dump_ui, pickUi and touch_move_to name it), or the entity's probe id.
    pub path: String,
    /// The element's kind (`button`, `label`, a kit's own), or what draws the entity (describe's labels, comma-separated).
    pub what: String,
    /// The text the element shows, or the entity's name; empty for none.
    pub text: String,
    /// Its box on the image.
    pub rect: MarkRect,
    /// A point of the play surface on it, for pick, pickUi or touch_move_to: the element's centre, or a visible point of the entity (describe's point).
    pub point: ScreenPoint,
    /// Where a person would change it: the document line that built the element (`ui/shop.tsx:42`), the TS scene declaration (`content/scenes/main.ts:12`), or the TypeScript line that spawned it (SpawnDesc.source); null for code-built UI, and for spawned entities in a publish build.
    pub source: Option<String>,
    /// The style part the element is drawn as (`Button.base[primary]`); null for an entity or an element no style dresses.
    pub part: Option<String>,
    /// The most specific style rule that dresses the element; null when none does.
    pub rule: Option<UiPickRule>,
    /// The entity's distance from the camera to its nearest visible point; null for an element.
    #[og::unit(m)]
    pub depth: Option<f32>,
}

/// What marks draws: the capture's size and fit, which kinds it marks and how many.
#[og::desc]
pub struct MarksDesc {
    /// Width in pixels; 0 is the render target's.
    pub width: u32,
    /// Height in pixels; 0 is the render target's.
    pub height: u32,
    /// The longest side the PNG may have; 0 keeps the rendered size.
    #[og::default(1280)]
    pub fit: u32,
    /// Mark the UI elements.
    #[og::default(true)]
    pub ui: bool,
    /// Mark the scene entities.
    #[og::default(true)]
    pub entities: bool,
    /// The most marks drawn; the rest are counted in omitted.
    #[og::default(64)]
    pub max: u32,
}

/// A capture with numbered boxes drawn over its UI elements and entities, and what each number is.
pub struct MarkedCapture {
    /// The tick the frame shows.
    pub tick: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The PNG's pixels per CSS pixel of the play surface.
    pub scale: f32,
    /// The PNG with the marks drawn, base64.
    pub png: String,
    /// Each number on the image: the UI elements first in reading order (top to bottom, then left to right), then the entities nearest first.
    pub marks: List<Mark>,
    /// Marks left out beyond max.
    pub omitted: u32,
}

/// One thing that happened in a run, at its tick.
pub struct RunEvent {
    /// The tick it happened at (og.Time.tick).
    pub tick: u32,
    /// `input` (an event through the probe's input), `step` (a command channel step that ran), `screen` (the UI's screen stack changed), `assertion` (an assertion site's first firing, an each-bucket's first holding or a first violation) or `expect` (an expectation evaluated).
    pub kind: String,
    /// A line a reader skims: `pointer down 320,180`, `tap:Play`, `title > shop`, `violation hp-positive`, `fail state:started==true`.
    pub what: String,
    /// The whole of it: the input event, the step's action and args, the screens before and after, the assertion event, the ExpectResult.
    pub detail: WireValue,
}

/// What happened since the last timeline call, in order.
pub struct RunTimeline {
    /// The tick now.
    pub tick: u32,
    /// The UI's screen stack now, bottom first; empty without screens.
    pub screens: List<String>,
    /// The events, in the order they happened (at most 4,096 between calls).
    pub events: List<RunEvent>,
    /// Events beyond 4,096 between calls, not kept.
    pub dropped: u32,
}

/// What the host's mixer rendered last: the audio up to the current tick.
pub struct Heard {
    /// The tick it ends at.
    pub tick: u32,
    /// Frames per second.
    #[og::unit(hz)]
    pub rate: u32,
    /// Stereo frames in the WAV.
    pub frames: u32,
    /// The largest sample, 0 to 1.
    pub peak: f32,
    /// The root mean square of both channels.
    pub rms: f32,
    /// A 16-bit stereo WAV, base64.
    pub wav: String,
}

/// The engine's allocator, counted (both hosts install a counting global allocator).
pub struct ProbeHeap {
    /// Bytes allocated and not freed.
    #[og::unit(bytes)]
    pub live: f64,
    /// The most bytes live at once since load.
    #[og::unit(bytes)]
    pub peak: f64,
    /// Allocations made since load.
    pub allocations: f64,
}

/// The world's size.
pub struct ProbeWorldMemory {
    /// Entities alive.
    pub entities: u32,
}

/// The streaming memory budget (og.stream.budget): what the admitted groups' assets take.
pub struct ProbeStreamMemory {
    /// The budget.
    #[og::unit(bytes)]
    pub budget: f64,
    /// What the admitted groups take now.
    #[og::unit(bytes)]
    pub used: f64,
    /// The most they took at once.
    #[og::unit(bytes)]
    pub peak: f64,
}

/// What the engine holds, in one shape on both hosts; a figure a host cannot read is null. A publish page, whose probe has no `memory`, answers the same from the engine Worker (`__runtime_probe__.memory()`).
pub struct ProbeMemory {
    /// `web` or `native`.
    pub host: String,
    /// The wasm linear memory's size, which the browser reserved for the engine and never takes back; null natively.
    #[og::unit(bytes)]
    pub linear: Option<f64>,
    /// The process's resident memory (Linux /proc/self/status, macOS task_info); null on the web, where a page cannot read its process's.
    #[og::unit(bytes)]
    pub resident: Option<f64>,
    /// The engine's allocator; null where the host counts nothing.
    pub heap: Option<ProbeHeap>,
    /// The world.
    pub world: ProbeWorldMemory,
    /// The streaming budget.
    pub stream: Option<ProbeStreamMemory>,
    /// The sound bank's samples in memory (decoded sounds and the resident chunks of streamed ones); null without audio.
    #[og::unit(bytes)]
    pub audio: Option<f64>,
    /// The GPU memory the renderer holds (og.render.display's gpu); null without a renderer.
    pub gpu: Option<GpuMemory>,
    /// How many times the GPU device was lost and the renderer made again (og.render.display's deviceLosses): field telemetry reports it beside the GPU memory. Null without a renderer.
    pub deviceLosses: Option<u32>,
}

/// A parameter sweep: for each value, restore the snapshot taken at the call, patch, advance and capture.
#[og::desc]
pub struct SweepDesc {
    /// The probe id of the entity.
    pub id: String,
    /// The parameter, as `Health.hp`.
    pub parameter: String,
    /// The values to try, in order.
    pub values: List<WireValue>,
    /// Fixed steps to advance after each patch.
    pub steps: u32,
    /// Capture width; 0 is the render target's.
    pub width: u32,
    /// Capture height; 0 is the render target's.
    pub height: u32,
}

/// One frame of a sweep.
pub struct SweepFrame {
    /// The value patched in.
    pub value: WireValue,
    /// The tick captured.
    pub tick: u32,
    /// The PNG, base64.
    pub png: String,
}

/// A sweep's frames, one per value.
pub struct SweepResult {
    /// The frames.
    pub frames: List<SweepFrame>,
}

/// What a hot reload did. Components are re-registered by name and migrated field by field through the schema.
pub struct ReloadReport {
    /// The tick the world was restored at.
    pub tick: u32,
    /// From bundle swap to restored world.
    #[og::unit(ms)]
    pub ms: f32,
    /// Fields carried across a layout change, as `Health.hp`.
    pub migrated: List<String>,
    /// Components or fields that no longer exist, dropped with their data.
    pub dropped: List<String>,
    /// Anything else worth reading, each naming the fix.
    pub warnings: List<String>,
}

/// A snapshot of the whole world (components, resources, Rng states, pending events) kept in the running process.
pub struct SnapshotInfo {
    /// The snapshot's id, for restore.
    pub id: String,
    /// The tick it was taken at.
    pub tick: u32,
    /// The world hash at that tick, hex: equal hashes mean equal worlds.
    pub hash: String,
    /// Its size.
    #[og::unit(bytes)]
    pub bytes: u32,
    /// The presentation hash at that tick, hex: of the presentation checkpoint kept beside the world (each particle system's ticks; the renderer's adapted exposure stays on the GPU), outside the world hash. Equal on one host and backend for the same frames; empty without a renderer.
    pub presentation: String,
}

/// What dump() reports.
pub enum DumpKind {
    /// Archetype tables, systems and their matched counts.
    world,
    /// One entity's components and transform.
    entity,
    /// The UI tree with bounds.
    ui,
    /// The first desync of a lockstep session (og.net): its tick, both hashes and the component-level diff of the two peers' snapshots.
    desync,
    /// What the main camera's cull keeps of the frame: every entity with something to draw, whether it is drawn and why.
    drawn,
}

/// What to dump.
#[og::desc]
pub struct DumpDesc {
    /// A DumpKind, `ui:layers`, `ui:motion`, or a registered subsystem dump's name (`physics`, `render`, …; an unknown name's error lists them), answered as a `subsystem` DumpResult. Required: a dump without one is refused.
    pub what: Option<OneOf<DumpKind, String>>,
    /// The probe id, for an entity dump.
    pub id: String,
}

/// One archetype table.
pub struct ArchetypeDump {
    /// Its components, by name.
    pub components: List<String>,
    /// Entities in it.
    pub count: u32,
}

/// One system: declared access, matched count, and timing (ms, totalMs, runs) when the host supplies a clock.
pub struct SystemDump {
    /// Its name.
    pub name: String,
    /// Entities its queries match now; null for a system the host did not declare to the probe.
    pub matched: Option<u32>,
    /// What it declared it reads; null when undeclared.
    pub reads: Option<List<String>>,
    /// What it declared it writes; null when undeclared.
    pub writes: Option<List<String>>,
    /// Time it took on the last tick; null when not measured.
    #[og::unit(ms)]
    pub ms: Option<f32>,
    /// Cumulative milliseconds across timed runs; null when not measured.
    #[og::unit(ms)]
    #[og::optional]
    pub totalMs: Option<f32>,
    /// Number of timed runs accumulated in totalMs.
    #[og::optional]
    pub runs: u32,
    /// For a system that ran but never matched an entity: the smallest set of its required components no entity ever had together (empty when each set existed but its without or timing missed it). Null otherwise. og run and og test warn about each game system with one.
    #[og::optional]
    pub neverMatched: Option<List<String>>,
}

/// The world: tables, systems, resources.
pub struct WorldDump {
    /// The tick.
    pub tick: u32,
    /// The world hash, hex.
    pub hash: String,
    /// Live entities.
    pub entities: u32,
    /// The archetype tables.
    pub archetypes: List<ArchetypeDump>,
    /// The systems in run order.
    pub systems: List<SystemDump>,
    /// The registered resources.
    pub resources: List<String>,
}

/// One entity.
pub struct EntityDump {
    /// Its probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// Each component's field values, by component name.
    pub components: Map<WireValue>,
    /// Renderer-owned state for this entity (mesh/sprite bounds, LOD, active clip); absent without a renderer.
    #[og::optional]
    pub render: WireValue,
    /// Where it came from, for an entity placed from a prefab; absent otherwise.
    #[og::optional]
    pub prefab: EntityPrefab,
    /// Whether the main camera draws it at this tick, and why; absent from a host without a scene view.
    #[og::optional]
    pub visible: Visibility,
}

/// Why the main camera draws an entity or not, the first that holds.
pub enum DrawReason {
    /// A drawable of it survives the camera's cull. What the renderer draws with no cull of its own (terrains, ground cover, a 2D skeleton's mesh, a 2D fluid, a particle system, a composed effect, a rope's strip) is drawn when extracted and on the camera's layers; whether it shows on screen is `expect:entity:<id>:within`.
    drawn,
    /// Its model is drawn by an HLOD proxy in its place.
    hlod,
    /// A component of it that draws has `visible` false; detail names the field.
    hidden,
    /// Its model has not loaded yet, or is held back until its textures arrive; detail names the asset.
    loading,
    /// Every drawable of it is off the camera's layers (og.Camera.layers).
    layer,
    /// Every drawable of it lies outside the camera's view, past near or far included (a tilemap: no chunk of it meets the view).
    outside_view,
    /// A drawable of it is inside the camera's view but behind what the occluders drew (the GPU cull's occlusion test), and none is drawn.
    occluded,
    /// It is fading in (og.render.reveal) and none of it shows yet.
    fading_in,
    /// It has a component that draws and there is no cull record of the frame; detail says why (the run has no renderer, or no frame's GPU readback has landed). Whether it shows is not known.
    no_cull,
    /// It has a component that draws, and the frame drawn holds nothing of it the renderer names it for (lines, text, a wireframe material, a tilemap whose map has not loaded); detail names the component, or `wireframe`. Whether it shows is not known.
    untracked,
    /// It has no component that draws.
    nothing_to_draw,
}

/// One entity's verdict in the main camera's cull of the last frame drawn, as the culls that drew it decided (the GPU's with occlusion, or the CPU's). Natively the frame drawn last; on the web the newest whose GPU readback has landed, a frame or two before.
pub struct Visibility {
    /// Whether the camera draws it: true for drawn and hlod, null for no_cull and untracked.
    pub visible: Option<bool>,
    /// Why.
    pub reason: DrawReason,
    /// What the reason names: the hiding field, the loading asset, why there is no cull record, the untracked component; absent for none.
    #[og::optional]
    pub detail: String,
    /// Its drawables that survived the cull: instances, skinned instances, sprites (a 2D rope's segments among them), tile layers, and what draws with no cull of its own (terrains, 2D skeletons' meshes, fluids, particle systems, composed effects, ropes' strips).
    pub drawn: u32,
    /// Its drawables culled by the layers, the view or the occluders.
    pub culled: u32,
}

/// One entity of dump_drawn.
pub struct DrawnEntity {
    /// Its probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// As Visibility.visible.
    pub visible: Option<bool>,
    /// As Visibility.reason.
    pub reason: DrawReason,
    /// As Visibility.detail.
    #[og::optional]
    pub detail: String,
    /// As Visibility.drawn.
    pub drawn: u32,
    /// As Visibility.culled.
    pub culled: u32,
}

/// What the main camera's cull kept of the last frame drawn (dump_drawn, as Visibility): every entity with something to draw, in entity order.
pub struct DrawnDump {
    /// The tick.
    pub tick: u32,
    /// Entities drawn (drawn or hlod).
    pub drawn: u32,
    /// Entities not drawn (no_cull and untracked ones are neither).
    pub notDrawn: u32,
    /// The entities.
    pub entities: List<DrawnEntity>,
}

/// Where an entity placed from a prefab came from (its og.PrefabLink, resolved) and what its instance overrides.
pub struct EntityPrefab {
    /// The prefab's asset id (the outermost one placed).
    pub prefab: String,
    /// The entity's node path in the prefab: empty for its root, `lid/hinge` for a grandchild.
    pub node: String,
    /// The instance root's probe id.
    pub root: String,
    /// The fields its instance's text overrides on it, `Component.field`, in text order (empty for an instance placed at run time, which no text holds).
    pub overrides: List<String>,
}

/// The instances of one prefab in the world.
pub struct DescribedPrefab {
    /// The prefab's asset id.
    pub prefab: String,
    /// Each instance root's probe id, in entity order.
    pub instances: List<String>,
}

/// One UI element with its bounds.
pub struct UiElement {
    /// Its id, as the command channel targets it (touch, touch_move_to): the `agentId` its component was given (a control's `id`), else its op id.
    pub id: String,
    /// Its parent's id; empty at the root.
    pub parent: String,
    /// What made it: `label`, `button`, `icon`, `image`, `panel` and the other widget names; empty when the UI module does not say.
    pub kind: String,
    /// A disabled control (its text is exempt from contrast rules, as WCAG exempts inactive controls).
    pub disabled: bool,
    /// Only part of it shows: a scroll container or the surface cuts it, and the bounds are the part that shows.
    pub clipped: bool,
    /// The text it shows, if any.
    pub text: String,
    /// Its accessibility role: button, link, text, heading, image, checkbox, radio, switch, slider, spinbutton, textbox, combobox, listbox, option, tab, tablist, radiogroup, progressbar, meter, timer, status, alert, dialog, tooltip, separator, group; empty for a presentational element.
    pub role: String,
    /// Its accessible name: its text, a name the widget gives it (an icon's name, a dialog's title, Decrease and Increase for a stepper's buttons), a control's own text gathered from its children, or else its id.
    pub name: String,
    /// Its value as text: a slider's or stepper's number, a progress's or meter's amount, a field's text, a select's choice; empty for none.
    pub value: String,
    /// Its states: disabled, focused, focusable (keys and pads reach it now, in this order), checked, selected, expanded, collapsed (expandable and closed), pressed, busy, current (`aria-current`).
    pub states: List<String>,
    /// It draws an opaque background over its whole box (its fill's alpha times its opacity is 1), hiding the scene under it.
    pub opaque: bool,
    /// Left edge.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Top edge.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Height.
    #[og::unit(cssPx)]
    pub height: f32,
}

/// The surface UI bounds are laid out on.
pub struct UiSurface {
    /// Its width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Its height.
    #[og::unit(cssPx)]
    pub height: f32,
    /// Device pixels per CSS pixel: a frame of this surface is width × dpr pixels wide.
    #[og::default(1)]
    pub dpr: f32,
}

/// The UI tree, flattened in draw order.
pub struct UiDump {
    /// The tick.
    pub tick: u32,
    /// The surface the bounds are on; null without a UI module.
    pub surface: Option<UiSurface>,
    /// Active UI style pack and theme summary; null without a UI module.
    #[og::optional]
    pub style: WireValue,
    /// The elements.
    pub elements: List<UiElement>,
}

/// The first desync of this peer's lockstep session (og.net), as `dump_desync` writes it.
pub struct DesyncDump {
    /// Whether a desync happened; false lists the ticks compared with each peer so far.
    pub desync: bool,
    /// The first divergent tick: og.Time.tick of the two worlds that differ.
    pub tick: Option<u32>,
    /// This peer: `{ peer, player, hash }`.
    pub local: WireValue,
    /// The other peer: `{ peer, player, hash }`.
    pub remote: WireValue,
    /// What differs: `{ components: [{ entity, component, fields: [{ field, local, remote }] }], entities: { onlyLocal, onlyRemote }, resources, events, blocks, allocator }`, in the local world's entity order; `{ pending }` until the other peer's snapshot arrived.
    pub diff: WireValue,
}

/// The UI layer stack alone.
pub struct LayersDump {
    /// The tick.
    pub tick: u32,
    /// The layer stack; empty without a UI module.
    pub layers: WireValue,
}

/// The UI motion alone: each element in a visual state or animating, with its states, what is moving, what plays and whether it is leaving.
pub struct MotionDump {
    /// The tick.
    pub tick: u32,
    /// The moving elements; empty without a UI module.
    pub motion: WireValue,
}

/// A dump a subsystem registered (`physics`, `render`, `audio`, ...), as its `dump_<name>` command writes it.
pub struct SubsystemDump {
    /// The dump's name, as DumpDesc.what named it.
    pub name: String,
    /// What the subsystem reported; its shape is the subsystem's.
    pub data: WireValue,
}

/// A dump, tagged by its kind.
#[og::union(tag = "kind")]
pub enum DumpResult {
    /// The world dump.
    world(WorldDump),
    /// An entity dump.
    entity(EntityDump),
    /// The UI dump.
    ui(UiDump),
    /// The desync dump.
    desync(DesyncDump),
    /// The cull record.
    drawn(DrawnDump),
    /// The UI layer stack (`ui:layers`).
    layers(LayersDump),
    /// The UI motion (`ui:motion`).
    motion(MotionDump),
    /// A registered subsystem dump, by its name.
    subsystem(SubsystemDump),
}

/// A box on the play surface.
pub struct ScreenBox {
    /// Left edge.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Top edge.
    #[og::unit(cssPx)]
    pub y: f32,
    /// Width.
    #[og::unit(cssPx)]
    pub width: f32,
    /// Height.
    #[og::unit(cssPx)]
    pub height: f32,
}

/// A point on the play surface.
pub struct ScreenPoint {
    /// Horizontal position.
    #[og::unit(cssPx)]
    pub x: f32,
    /// Vertical position.
    #[og::unit(cssPx)]
    pub y: f32,
}

/// One entity the frame shows, from the entity-id pass (a CPU rasterisation of the frame's meshes, skinned meshes and world sprites at a quarter of its pixels).
pub struct DescribedEntity {
    /// Its probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// Its depth order: 0 is the nearest.
    pub order: u32,
    /// Its components, by name.
    pub archetype: List<String>,
    /// What draws it: `model` with its asset path, `mesh`, `terrain`, `terrainStamp`, `groundCover`, `skinned`, `sprite`, `skeleton2d`, `tilemap`, `fluid2d`, `rope`, `vfx`, `particles`. A 2D fluid is seen as the disc each particle's blob alone covers; a particle system as a camera-facing square of its emitter's size. A `groundCover` of blades is seen as the ground it grows on lifted half its tallest blade, not per blade.
    pub labels: List<String>,
    /// The box of its visible pixels.
    pub r#box: ScreenBox,
    /// The box of what it covers with nothing in front of it.
    pub drawn: ScreenBox,
    /// A visible point nearest the box's centre: pick answers this entity there.
    pub point: ScreenPoint,
    /// From the camera to its nearest visible point, along the view.
    #[og::unit(m)]
    pub depth: f32,
    /// Its visible share of the surface.
    #[og::unit(ratio)]
    pub coverage: f32,
    /// The share of what it covers alone that something else hides: another object in front, or a UI element drawn opaque over it (DescribedUi.opaque); on a secondary camera's image, objects only.
    #[og::unit(ratio)]
    pub occlusion: f32,
    /// For an entity with og.Skeleton, its skin's joints as this tick poses them, in skin order (describe's `joints` param picks all, the humanoid ones or none); absent for other entities and on a secondary camera's image.
    #[og::optional]
    pub joints: List<DescribedJoint>,
    /// The probe ids of the og.CameraView and og.Mirror entities whose image also shows it, from their own id passes on their own layers; empty when only the main camera does (under DescribedView.entities it is empty).
    pub views: List<String>,
}

/// One joint of a described skeleton, projected from its posed node through the frame's camera.
pub struct DescribedJoint {
    /// Its humanoid role when og.anim.humanoid recognises the rig (VRM names: hips, spine, chest, neck, head, leftUpperArm, leftHand, leftUpperLeg, leftFoot, rightFoot ...), else its node's name.
    pub name: String,
    /// Where it lands on the surface; outside the surface when off screen.
    pub point: ScreenPoint,
    /// From the camera along the view; negative behind it.
    #[og::unit(m)]
    pub depth: f32,
    /// On the surface, in front of the camera, and hidden by nothing else drawn or by opaque UI (its own skeleton's surface never hides it).
    pub visible: bool,
}

/// A secondary camera (og.CameraView, og.Mirror) and what its image shows: its own entity-id pass, from its eye and on its layers, at a quarter of its image's pixels, whatever its `every`. An entity only its layers admit (a layer the main camera leaves out) is listed here and not in Description.entities.
pub struct DescribedView {
    /// The view entity's probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// `camera` (og.CameraView) or `mirror` (og.Mirror).
    pub kind: String,
    /// The pixels its image covers: its render target's, or its viewport's rect of the frame.
    pub size: PassSize,
    /// What it shows, nearest its eye first, boxes and points in its image's pixels.
    pub entities: List<DescribedEntity>,
}

/// One UI element as describe lists it (the tree dump_ui writes).
pub struct DescribedUi {
    /// Its id.
    pub id: String,
    /// Its parent's id.
    pub parent: String,
    /// What made it.
    pub kind: String,
    /// Its accessibility role.
    pub role: String,
    /// The text it shows.
    pub text: String,
    /// Its value as text.
    pub value: String,
    /// Its states.
    pub states: List<String>,
    /// It draws an opaque background over its whole box: the entities under it count it in their occlusion.
    pub opaque: bool,
    /// Its rect.
    pub r#box: ScreenBox,
}

/// The camera as drawn, with its shake.
pub struct DescribedCamera {
    /// Where it is.
    pub position: Array<f32, 3>,
    /// What it looks at.
    pub target: Array<f32, 3>,
    /// Its up.
    pub up: Array<f32, 3>,
    /// `perspective` or `orthographic`.
    pub projection: String,
    /// The vertical field of view (perspective).
    #[og::unit(deg)]
    pub fov: Option<f32>,
    /// The height in view (orthographic).
    #[og::unit(m)]
    pub height: Option<f32>,
    /// The near plane.
    #[og::unit(m)]
    pub near: f32,
    /// The far plane.
    #[og::unit(m)]
    pub far: f32,
}

/// The entity-id pass's size.
pub struct PassSize {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// The frame as data: deterministic, the same JSON on every host and backend for the same world.
pub struct Description {
    /// The tick.
    pub tick: u32,
    /// The play surface.
    pub surface: Option<UiSurface>,
    /// The entity-id pass; null without a scene.
    pub pass: Option<PassSize>,
    /// The camera; null without a scene.
    pub camera: Option<DescribedCamera>,
    /// The entities the main camera shows, nearest first (each names the views that also show it).
    pub entities: List<DescribedEntity>,
    /// The secondary cameras the frame draws, in its view order, each with what it shows.
    pub views: List<DescribedView>,
    /// The UI elements in draw order.
    pub ui: List<DescribedUi>,
    /// The prefab instances in the world, by prefab id; absent in a world without one.
    #[og::optional]
    pub prefabs: List<DescribedPrefab>,
}

/// How an expectation came out.
pub enum ExpectStatus {
    /// It held.
    pass,
    /// It did not: the result carries the tick and the observed value.
    fail,
    /// It reads a frame and the host has no renderer.
    unchecked,
}

/// One evaluated expectation.
pub struct ExpectResult {
    /// The tick it was evaluated at.
    pub tick: u32,
    /// The seconds from its script's start, when a script's step ran it.
    #[og::unit(s)]
    pub at: Option<f32>,
    /// As written after `expect:`.
    pub expect: String,
    /// `entity`, `event`, `ui`, `region`, `frame` or `state`.
    pub kind: String,
    /// The outcome.
    pub status: ExpectStatus,
    /// What was expected.
    pub expected: WireValue,
    /// What was there.
    pub observed: WireValue,
    /// Why it failed or was unchecked; empty on a pass.
    pub reason: String,
}

/// The expectations evaluated since the last call.
pub struct ExpectReport {
    /// Those that held.
    pub passed: u32,
    /// Those that did not.
    pub failed: u32,
    /// Those that needed a renderer.
    pub unchecked: u32,
    /// Each, in order.
    pub results: List<ExpectResult>,
}

/// One probe log or warning entry.
pub struct ProbeLogEntry {
    /// The tick when it was recorded.
    pub tick: u32,
    /// True for a warning or refusal reason.
    pub warning: bool,
    /// The message.
    pub text: String,
}

/// Recent probe logs and warnings (up to 512 entries).
pub struct ProbeLogs {
    /// Entries in chronological order.
    pub entries: List<ProbeLogEntry>,
    /// Older entries evicted before this read.
    pub dropped: u32,
}

/// Outcome of a synchronous probe set call.
pub struct ProbeSetResult {
    /// True when the field was written.
    pub ok: bool,
    /// Why the write was refused, when ok is false.
    #[og::optional]
    pub error: String,
}

/// Outcome of a synchronous probe get call.
pub struct ProbeGetResult {
    /// True when the target was read.
    pub ok: bool,
    /// The read value, when ok is true.
    #[og::optional]
    pub value: WireValue,
    /// Why the read was refused, when ok is false.
    #[og::optional]
    pub error: String,
}

/// the current RuntimeProbe contract, member for member. Every member answers synchronously with JSON-serialisable values.
#[og::publish(false)]
pub trait RuntimeProbe {
    /// Exact source-derived engine build identity (SHA-256), shared by native and web. No layout or protocol revision.
    #[og::prop]
    #[og::publish(true)]
    const engineBuild: String;
    /// Fixed steps the world has taken since load.
    #[og::publish(true)]
    fn tick() -> u32;
    /// A JSON snapshot: the fixed timings head, then the game's own facts.
    #[og::publish(true)]
    fn state() -> ProbeState;
    /// Take whole fixed steps regardless of the wall clock.
    #[og::custom]
    #[og::returns("The tick after the steps.")]
    fn advance(
        /// Fixed steps, at most PLAYTEST_MAX_TICKS.
        steps: u32,
    ) -> u32;
    /// Hold the wall-clock loop; advance still steps.
    fn pause() -> bool;
    /// Release the wall-clock loop.
    fn resume() -> bool;
    /// One event through the input layer's own path.
    #[og::publish(true)]
    #[og::returns("False is a refusal.")]
    fn input(
        /// The event.
        event: InjectedInput,
    ) -> bool;
    /// Page events (keyboard, pointer, wheel) the input layer accepted since load.
    fn accepted() -> u32;
    /// The scene entity under a point of the play surface, and the UI element over it (pickUi's answer). While nothing changes the frame, every point after the first is a lookup: a pointer may ask as it moves over a paused game.
    #[og::publish(true)]
    #[og::returns("Null when nothing is under the point.")]
    fn pick(
        /// Horizontal position in CSS pixels.
        x: f32,
        /// Vertical position in CSS pixels.
        y: f32,
    ) -> Option<PickResult>;
    /// One entity's published parameters: its tunable fields as `Component.field` keys.
    #[og::publish(true)]
    #[og::returns("Null for an unknown entity.")]
    fn entity(
        /// The probe id.
        id: String,
    ) -> Option<Map<WireValue>>;
    /// The ranges and authored source-edit targets of one entity's tunable fields. Targets are development-only; the probe never writes source.
    #[og::returns("Null for an unknown entity.")]
    fn bounds(
        /// The probe id.
        id: String,
    ) -> Option<Map<ProbeTunable>>;
    /// Move one tunable field for this run only; it applies within one frame. The probe never writes project files.
    #[og::returns("False is a refusal.")]
    fn patch(
        /// The probe id.
        id: String,
        /// The field, as `Health.hp`.
        parameter: String,
        /// The new value.
        value: WireValue,
    ) -> bool;
    /// Run a program of the members above in order, stopping at the first refusal.
    #[og::custom]
    fn run(
        /// At most PROBE_PROGRAM_MAX_OPERATIONS operations.
        program: List<ProbeOperation>,
    ) -> ProbeProgramResult;
}

/// The engine's current probe shape and wire members of the loopback WebSocket and the in-page request ring; peers must share the exact engine build identity.
#[og::publish(false)]
pub trait EngineProbe: RuntimeProbe {
    /// Who is speaking: exact engine build identity, engine release, tick rate, renderer tier and build kind.
    #[og::publish(true)]
    fn hello() -> Hello;
    /// The frame of the current tick, rendered offscreen and read back as a PNG; null without a renderer (hello's tier `none`).
    /// Size: width and height both 0 (or absent) is the render target's size; both 1 to 4096 renders that size with the same camera; one zero and one not is malformed. On the web the readback is asynchronous: requested on tick N, answered on N + 1.
    /// Fit: a long side past `fit` (CAPTURE_FIT, 1280, by default; 0 keeps the size) is downscaled by area mean. Region: a box of the surface (CSS px) cut before fitting.
    #[og::aliases("screenshot, take a screenshot, grab the screen, frame capture, crop, zoom")]
    #[og::publish(true)]
    #[og::returns("Null without a renderer, or for a region outside the surface.")]
    fn capture(
        /// Width in pixels; 0 is the render target's.
        #[og::default(0)]
        width: u32,
        /// Height in pixels; 0 is the render target's.
        #[og::default(0)]
        height: u32,
        /// The longest side the PNG may have; 0 keeps the rendered size.
        #[og::default(1280)]
        fit: u32,
        /// A box of the play surface to cut out (CSS px); null is the whole frame.
        #[og::optional]
        region: Option<ScreenBox>,
    ) -> Option<Capture>;
    /// The frame of the current tick from each of several viewpoints (1 to 16), all of the same tick, in one call; og.Camera is never written. What each frame extracts (levels of detail, streaming) is the main camera's. Size and fit as capture's; on the web it waits for each readback as capture does.
    #[og::aliases(
        "multiple viewpoints, several cameras, views, angles, front side top, multi-view capture"
    )]
    #[og::returns("Null without a renderer.")]
    fn captureViews(
        /// The cameras.
        views: List<Viewpoint>,
        /// Width in pixels; 0 is the render target's.
        #[og::default(0)]
        width: u32,
        /// Height in pixels; 0 is the render target's.
        #[og::default(0)]
        height: u32,
        /// The longest side a PNG may have; 0 keeps the rendered size.
        #[og::default(1280)]
        fit: u32,
    ) -> Option<ViewFrames>;
    /// Whether the main camera drew an entity in the last frame drawn and why: a reason code (DrawReason) with what it names, and its drawables drawn and culled, as the frame's own culls decided (occlusion included). Without a cull record (no renderer, or no frame's GPU readback landed yet) what draws answers no_cull, saying which.
    #[og::aliases("why is it not drawn, invisible, not showing, culled, frustum, hidden")]
    #[og::returns("Null for an unknown entity, or a host without a scene view.")]
    fn visible(
        /// The probe id.
        id: String,
    ) -> Option<Visibility>;
    /// The frame of the current tick with a numbered box over each UI element and each scene entity it shows (Set-of-Mark), and what each number is: its path, kind, text, box, a point to pick it at, and the document or scene line that made it.
    /// The elements are those pickUi answers inside the surface, an element and a same-box ancestor marked once (the one that takes input, else the topmost); the entities are describe's, nearest first. Size and fit as capture's, the marks drawn at the fitted size; on the web it waits for its readback as capture does.
    #[og::aliases(
        "set of mark, set-of-mark, som, annotated screenshot, labelled screenshot, numbered boxes"
    )]
    #[og::returns("Null without a renderer.")]
    fn marks(
        /// The size, the fit, what to mark and how many.
        #[og::flatten]
        desc: MarksDesc,
    ) -> Option<MarkedCapture>;
    /// What happened in the run since the last call, each with its tick: inputs, command steps, screen changes, assertion firings and expectations. A tool that records or steps a run reads it to pick the frames where something happened (og render --keyframes) and to sync them to ticks.
    fn timeline() -> RunTimeline;
    /// A filmstrip over one tunable: per value, restore, patch, advance, capture.
    #[og::returns("Null for an unknown entity or parameter, or without a renderer.")]
    fn sweep(
        /// The parameter, values, steps and size.
        #[og::flatten]
        desc: SweepDesc,
    ) -> Option<SweepResult>;
    /// Hot reload: snapshot, swap the game bundle, re-register components by name, restore.
    #[og::returns("Null when the new bundle fails to load; the old one keeps running.")]
    fn reload() -> Option<ReloadReport>;
    /// Snapshot the whole world in the running process.
    #[og::custom]
    fn snapshot() -> Option<SnapshotInfo>;
    /// Restore a snapshot taken by this process.
    #[og::custom]
    #[og::returns("False for an unknown id.")]
    fn restore(
        /// The snapshot id.
        id: String,
    ) -> bool;
    /// A world, entity, UI (`ui`, `ui:layers`, `ui:motion`), drawn, desync, or registered subsystem dump (`physics`, `render`, `audio`, `ai`, `nav`, `flow`, `story`, `motion`, `stream`, `platform`, `pulse`, `lanes`, `room`, `memory`, `determinism`, `inspector`).
    #[og::returns(
        "Null for an unknown entity, or a desync dump without a lockstep session. An unknown name, or a subsystem dump that fails, is an error naming why."
    )]
    fn dump(
        /// What to dump.
        #[og::flatten]
        desc: DumpDesc,
    ) -> Option<DumpResult>;
    /// Run a command script beside the ones that run, as `og run --commands`.
    #[og::returns("Null for a malformed script.")]
    fn commands(
        /// `action[:args];...`.
        script: String,
    ) -> Option<CommandsReport>;
    /// The last seconds of audio the host's mixer rendered (a null sink renders too, into a two-second ring), as a WAV with its peak and RMS: what a person would have heard.
    #[og::returns("Null without audio, or before anything was rendered.")]
    fn listen(
        /// How many seconds, 0 to 2.
        #[og::default(1)]
        seconds: f32,
    ) -> Option<Heard>;
    /// What the engine holds: the wasm linear memory on the web or the process's resident memory natively, the engine's counted heap, the world's entities, the streaming budget and the audio bank, in the same shape on both hosts.
    #[og::returns("Null from a host that gives no figures.")]
    fn memory() -> Option<ProbeMemory>;
    /// The frame of the current tick as data: the visible entities with screen boxes, depth order and occlusion from the entity-id pass, their names, archetypes and labels, and a skeleton's joints; the UI elements with rects and text; the camera. Answers without a renderer too (the pass runs on the CPU).
    fn describe(
        /// Which joints a skeleton lists: `all`, `humanoid` (only those with a humanoid role) or `none`.
        #[og::default("all")]
        joints: String,
    ) -> Description;
    /// Evaluate one expectation now (the forms of the command channel's `expect:`); the result is also kept for expectations().
    #[og::returns("A malformed expectation is a malformed call.")]
    fn expect(
        /// The expectation, such as `entity:crate:within:0,0.4,-1,1,0.6,1`.
        what: String,
    ) -> ExpectResult;
    /// Every expectation evaluated since the last call (scripts' `expect:` steps, programs, expect()), and the counts.
    fn expectations() -> ExpectReport;
    /// The run's assertions (og.assert, the default invariants, `invariant:` steps): every site with whether it fired, each violated one's first violation with its tick, entity, record, field and value, each's buckets, and what never fired. With take, the report is answered and a new one starts: the sites stay listed, unfired, so an independent run (another playtest, a sibling fork) inherits none of this one's violations or coverage.
    fn assertions(
        /// Start a new report after answering this one.
        #[og::default(false)]
        take: bool,
    ) -> AssertReport;
    /// The assertions' stream since the last call: each site's first firing, each each-bucket's first holding and each site's first violation, with its tick, in the order they happened (at most 4,096 between calls; more are counted in dropped). A tool that steps a run reads it after each advance and stops at the first violation, instead of reading the whole report.
    fn assertionEvents() -> AssertEvents;
    /// The game's reflected state as values: each of its resources' fields, and each of its components' fields on up to 256 entities by probe id (`{ tick, resources: { Score: { value } }, components: { Health: { hero: { hp } } } }`). Records names which (engine records too, `og.Transform`); empty is every record the game declared. What a search of the game's states abstracts its cells from (og explore).
    fn observe(
        /// The records to read; null or empty: the game's own.
        #[og::optional]
        records: Option<List<String>>,
        /// Also answer `types`: each of those records' kind (component, resource or event) and fields with their type, min, max and variants, the events among them.
        #[og::default(false)]
        types: bool,
    ) -> WireValue;
    /// The UI element under a point of the play surface: what pick names in the UI, with the document line that built it and the style rules that dress it. A tool asks it first, then pick for the scene.
    #[og::publish(true)]
    #[og::returns(
        "Null when no UI element that shows something or takes input is under the point."
    )]
    fn pickUi(
        /// Horizontal position in CSS pixels.
        x: f32,
        /// Vertical position in CSS pixels.
        y: f32,
    ) -> Option<UiPickElement>;
    /// The UI's accessibility tree as data, without a frame or coordinates: each node's ref, role, name, value, states and the actions uiAct takes on it. An agent reads it, then acts by role and name.
    #[og::aliases(
        "ui tree, accessibility tree, semantic ui, roles and names, what can I press, list buttons"
    )]
    #[og::returns("`{ok: false, error}` without a UI, or when `within` names no node.")]
    fn ui(
        /// A selector whose subtree alone is listed (uiAct's target form).
        #[og::optional]
        within: Option<String>,
    ) -> UiTreeResult;
    /// Act on the UI node a selector names (`button/Resume`, `#loadout`, `dialog/Settings > slider/Music volume`) by role and name, never by coordinates: focus, activate, step, set, type, select, expand, collapse, scroll, drag or a primitive's agent action. It is injected input (a screen reader's requests, typed text, the wheel), recorded and replayed as any; it applies at the start of the next frame, so advance then ui reads what it did.
    #[og::aliases(
        "click button, press by name, semantic action, set slider, choose option, drag item, agent action"
    )]
    fn uiAct(
        /// The target (required), the action (`focus` when left out) and its arguments.
        request: UiActRequest,
    ) -> UiActResult;
    /// Recent probe log and warning entries (including refusal reasons from patch, reload and commands).
    fn logs(
        /// Clear the log ring after answering.
        #[og::default(false)]
        take: bool,
    ) -> ProbeLogs;
    /// Synchronously write any reflected component or resource field (`<entity>.<Component>.<field>` or `<Resource>.<field>`) in memory using an open OGWire value. No source files change; use og set for explicit checked TS literal edits.
    fn set(
        /// Target path (`<entity>.<Component>.<field>` or `<Resource>.<field>`).
        target: String,
        /// New reflected value.
        value: WireValue,
    ) -> ProbeSetResult;
    /// Synchronously read any reflected resource, resource field, entity, component, or component field.
    fn get(
        /// Target path (`<Resource>[.<field>]` or `<entity>[.<Component>[.<field>]]`).
        target: String,
    ) -> ProbeGetResult;
}
