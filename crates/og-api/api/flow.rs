//! A game's flow as a Yarn dialogue of segments: film, cutscenes, levels and minigames. A node with an `og-flow: <timeline>` header plays that segment on a deck: footage, a live scene (a `scene` track) or both. Its choices open at `flow.open`, lock at `flow.lock` and are taken at the cut (`flow.cut`, else the end), else the `#default`. A playable segment stops at `flow.hold` until og.flow.advance takes a hidden `#outcome:<name>` choice.
//! og.flow moves the conversation between segments and prepares those it may lead to on its other decks (og.Timeline.preroll). All of it is world state.
#![og::module(flow, split(story, video, timeline), core(Flow, FlowStartDesc, FlowInfo, FlowView))]

/// A flow to start.
#[og::desc]
pub struct FlowStartDesc {
    /// The dialogue (StoryAsset.name), loaded with og.story.load and og.flow.load.
    pub dialogue: String,
    /// The node to start at (empty: the dialogue's start).
    pub node: String,
    /// Decks to play on, 1 to 3 (0: 3). One plays; the others warm what the flow may cut to. 1 warms nothing (one decoder: WeChat on iOS).
    #[og::max(3)]
    pub decks: u32,
    /// Start holding the first segment's first frame, warmed, until og.flow.play (a title screen before the first gesture).
    pub paused: bool,
}

/// What og.flow.load prepared.
pub struct FlowInfo {
    /// The dialogue.
    pub dialogue: String,
    /// Its flow nodes (those with `og-flow`), in file order.
    pub segments: List<String>,
    /// Its chapters' i18n keys (`og-flow-chapter`), in file order.
    pub chapters: List<String>,
    /// Its endings (`og-flow-ending`), in file order.
    pub endings: List<String>,
}

/// A flow og.flow.start made: the conversation it paces and its decks. og.flow writes it; read og.flow.view.
#[og::component]
pub struct Flow {
    /// Its og.story conversation.
    #[og::readonly]
    pub conversation: u32,
    /// Its decks.
    #[og::readonly]
    pub decks: u32,
    /// The deck playing now (an og.FlowDeck).
    #[og::readonly]
    pub current: Entity,
    /// The flow node playing, as its id (a hash of its title; og.flow.view names it); 0 before the first.
    #[og::readonly]
    pub node: u32,
    /// The choice taken in the window (ChoiceView.index); -1: none yet.
    #[og::default(-1)]
    #[og::readonly]
    pub pending: i32,
    /// 0 closed, 1 open (choices shown), 2 locked (past flow.lock: the cut takes pending, else the default).
    #[og::readonly]
    pub window: u32,
    /// Held by og.flow.pause (or FlowStartDesc.paused) until og.flow.play.
    #[og::readonly]
    pub paused: bool,
    /// The node of the last chapter entered (its id, as `node`); 0: none.
    #[og::readonly]
    pub chapter: u32,
    /// The last segment played to its cut and the conversation ended.
    #[og::readonly]
    pub ended: bool,
    /// The segment playing stopped at its `flow.hold` marker: it waits for og.flow.advance (or a choice), its window open without time running out.
    #[og::readonly]
    pub held: bool,
    /// The deck dissolving out (`og-flow-dissolve`), playing on under the current one; 0: none.
    #[og::readonly]
    pub previous: Entity,
    /// The dissolve's length, ticks.
    #[og::readonly]
    pub dissolve: u32,
    /// Ticks left of the dissolve; 0: none.
    #[og::readonly]
    pub dissolveLeft: u32,
    /// Per choice (ChoiceView.index, the first 8): a quick-time event's progress this window, ticks held, presses or timing tick.
    #[og::readonly]
    pub qte: List<u32, 8>,
    /// Per choice (first 8): QTE bitflags and sub-step state (fresh-press latch, sequence step, result grade).
    #[og::readonly]
    pub qteState: List<u32, 8>,
    /// Playback speed set by og.flow.setSpeed (1: normal).
    #[og::default(1)]
    #[og::min(0.25)]
    #[og::max(4)]
    #[og::readonly]
    pub speed: f32,
    /// True while holding inside the segment's `flow.loopStart`..`flow.loopEnd` idle loop.
    #[og::readonly]
    pub looping: bool,
}

/// An entity og.flow plays segments on, with an og.Timeline, an og.VideoPlayer (its `wait` set) and an og.AudioSource. The flow's current deck plays; the others hold a segment it may cut to, paused at its first frame.
#[og::component]
pub struct FlowDeck {
    /// Its flow.
    #[og::readonly]
    pub flow: Entity,
    /// The flow node whose segment it holds (its id, as og.Flow.node); 0: none.
    #[og::readonly]
    pub node: u32,
}

/// A segment's choice window.
pub struct WindowView {
    /// Ticks until it locks (flow.lock).
    pub ticksLeft: u32,
    /// Ticks from flow.open to flow.lock.
    pub ticksTotal: u32,
    /// The ChoiceView.index taken when nothing was chosen (`#default`, else the first enabled).
    pub defaultChoice: u32,
    /// The choice taken so far.
    pub pending: Option<u32>,
    /// Past flow.lock: choosing is over; the cut takes pending, else the default.
    pub locked: bool,
    /// The segment holds (flow.hold) or loops (flow.loopStart..flow.loopEnd): the window never locks, and a choice cuts at once (or breaks the loop).
    pub held: bool,
}

/// A place on the picture: either a choice (`#hotspot:<id>` on the choice, a `track hotspot` key in its segment) while the window is open, or a non-cutting `inspect` hotspot (triggered with og.flow.inspect).
pub struct FlowHotspot {
    /// The ChoiceView.index it takes; null for an `inspect` hotspot, which does not cut.
    pub choice: Option<u32>,
    /// The hotspot's id.
    pub id: String,
    /// `choice` (takes a choice) or `inspect` (non-cutting investigation point, fires og.FlowInspected).
    pub kind: String,
    /// `rect` or `circle`.
    pub shape: String,
    /// Its left edge, a fraction of the video frame from its left.
    #[og::unit(ratio)]
    pub x: f32,
    /// Its top edge, from the frame's top.
    #[og::unit(ratio)]
    pub y: f32,
    /// Its width, a fraction of the frame's.
    #[og::unit(ratio)]
    pub width: f32,
    /// Its height.
    #[og::unit(ratio)]
    pub height: f32,
    /// Its localized label (from the hotspot key's `label` i18n key, or the choice's text).
    pub label: String,
    /// Whether this `inspect` hotspot has already been triggered in this segment.
    pub inspected: bool,
}

/// A choice taken by a quick-time event (`#qte:press:<action>`, `#qte:hold:<action>:<ms>`, `#qte:mash:<action>:<presses>`, `#qte:timing:<action>:<start>-<end>`, `#qte:sequence:<a1>+<a2>+...`, `#qte:swipe:<dir>`, `#qte:drag:<dir>`).
pub struct QteView {
    /// The ChoiceView.index it takes.
    pub choice: u32,
    /// press, hold, mash, timing, sequence, swipe or drag.
    pub kind: String,
    /// The og.input action it reads (or the current step's action for `sequence`; empty for `swipe`/`drag`).
    pub action: String,
    /// Direction for `swipe` or `drag` (`up`, `down`, `left`, `right`); empty otherwise.
    pub direction: String,
    /// 0 to 1: the hold's time, presses, timing cursor, sequence steps or drag progress.
    #[og::unit(ratio)]
    pub progress: f32,
    /// For `timing`: start of the target zone (0 to 1).
    #[og::unit(ratio)]
    pub zoneStart: f32,
    /// For `timing`: end of the target zone (0 to 1).
    #[og::unit(ratio)]
    pub zoneEnd: f32,
    /// Resolved result grade: `perfect`, `good`, `miss`, or empty while active.
    pub grade: String,
    /// Reached: the choice is pending (or resolved with a grade).
    pub done: bool,
}

/// What a flow shows now.
pub struct FlowView {
    /// The flow.
    pub flow: Entity,
    /// The dialogue name (`StoryAsset.name`, for og.flow.chart).
    pub dialogue: String,
    /// The flow node playing.
    pub node: String,
    /// Its segment's asset id.
    pub segment: String,
    /// The current deck's picture (its og.VideoPlayer.texture). The main render pipeline composites active flow footage directly before Tonemap and Stylise so the project's look applies to footage and live scenes alike. 0 while its footage plays under the scene (`layer under`).
    pub texture: Texture,
    /// Seconds into the segment.
    #[og::unit(s)]
    pub time: f32,
    /// When it cuts to the next: its flow.cut marker, else its duration.
    #[og::unit(s)]
    pub cut: f32,
    /// Current playback speed (og.flow.setSpeed).
    pub speed: f32,
    /// Current segment's video frame width in texels (0 for a live-only segment), for aspect-exact hotspot mapping.
    pub videoWidth: u32,
    /// Current segment's video frame height in texels (0 for a live-only segment).
    pub videoHeight: u32,
    /// The node's choices while its window is open or locked (og.story's), without its `#outcome` choices, which the game takes.
    pub choices: List<ChoiceView>,
    /// The window, while it is open or locked.
    pub window: Option<WindowView>,
    /// The hotspots active now: enabled choices' hotspots while the window is open, plus active `inspect` hotspots.
    pub hotspots: List<FlowHotspot>,
    /// The quick-time events of its enabled choices while the window is open or locked.
    pub qtes: List<QteView>,
    /// The picture dissolving out (`og-flow-dissolve`); 0: none. Draw it under `texture`, which shows at `mix`.
    pub previous: Texture,
    /// How far the dissolve is: `texture`'s opacity over `previous`, 1 without one.
    #[og::unit(ratio)]
    pub mix: f32,
    /// Held by og.flow.pause.
    pub paused: bool,
    /// Stopped at its flow.hold, waiting for og.flow.advance (og.Flow.held).
    pub held: bool,
    /// Looping inside the segment's `flow.loopStart`..`flow.loopEnd` idle loop.
    pub looping: bool,
    /// Presentation-only: whether the current deck is waiting on stream download or decode.
    pub buffering: bool,
    /// Presentation-only: 0 to 1 download progress for the current stream's next needed chunk.
    #[og::unit(ratio)]
    pub bufferProgress: f32,
    /// Presentation-only: current viewport fit (`cover` or `contain`, from `project.ts` `flow.fit` or `og.flow.setFit`).
    pub fit: BackgroundFit,
    /// The last chapter entered.
    pub chapter: String,
    /// The ending reached, once ended.
    pub ending: String,
    /// It played to its end.
    pub ended: bool,
}

/// One entry in a flow's transcript backlog (og.flow.history): a caption shown or a choice taken.
pub struct FlowTranscriptLine {
    /// Monotonic sequence number within the flow.
    pub seq: u32,
    /// The flow node where it occurred.
    pub node: String,
    /// The speaker name, if any.
    pub speaker: String,
    /// The caption text or chosen option text.
    pub text: String,
    /// Inline style spans over `text`.
    pub spans: List<TextSpan>,
    /// True for a choice the player took; false for a spoken caption.
    pub chosen: bool,
}

/// A deterministic touch or pointer gesture fed into active swipe/drag QTEs (og.flow.gesture).
#[og::desc]
pub struct FlowGestureDesc {
    /// `swipe` or `drag`.
    pub kind: String,
    /// `up`, `down`, `left`, or `right`.
    pub direction: String,
    /// For `drag`: 0 to 1 completion progress (1 completes); ignored for `swipe`.
    #[og::unit(ratio)]
    pub progress: f32,
}

/// Persistent cross-segment background music (og.flow.setMusic or `og-flow-music` header).
#[og::desc]
pub struct FlowMusicDesc {
    /// The sound asset id to play across segments; empty stops persistent flow music.
    pub sound: String,
    /// Target linear volume (0 to 2).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub volume: f32,
    /// Crossfade duration in seconds.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(s)]
    pub fade: f32,
    /// Volume multiplier while a segment plays video audio (0 to 1; 1 disables ducking).
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub duck: f32,
}

/// A lightweight branch-rewind checkpoint: the dialogue, node and story variables (og.flow.checkpoint / og.flow.jump).
pub struct FlowCheckpoint {
    /// The dialogue name.
    pub dialogue: String,
    /// The flow node to resume at.
    pub node: String,
    /// Snapshot of story variables at this node.
    pub vars: WireValue,
}

/// Jump a running flow to another node, optionally restoring story variables from a FlowCheckpoint (og.flow.jump).
#[og::desc]
pub struct FlowJumpDesc {
    /// The flow node title to jump to.
    pub node: String,
    /// Optional story variables to apply before entering `node` (null/omitted keeps current variables).
    pub vars: WireValue,
}

/// A flow node on og.flow.chart's layout.
pub struct FlowChartNode {
    /// Its title.
    pub node: String,
    /// Its display title: `og-flow-title` translated when a string table has it, else as written; `node` without one.
    pub title: String,
    /// Its segment's asset id.
    pub segment: String,
    /// Its segment's first video's poster texture handle (0 for live-only segments).
    pub poster: Texture,
    /// `footage`, `live`, or `both`.
    pub kind: String,
    /// Its `og-flow-chapter`, if any.
    pub chapter: String,
    /// Its `og-flow-ending`, if any.
    pub ending: String,
    /// Its column: the fewest flow nodes from the start before it (unreached nodes after the deepest).
    pub depth: u32,
    /// Its centre across, graph units.
    pub x: f32,
    /// Its centre down.
    pub y: f32,
}

/// Where a flow node may lead, through logic nodes.
pub struct FlowChartLink {
    /// The node.
    pub from: String,
    /// The flow node it may lead to.
    pub to: String,
    /// The ChoiceView.index that leads there; null for a node without choices.
    pub choice: Option<u32>,
    /// The choice's i18n text key, or empty.
    pub label: String,
    /// The `#outcome` name if this link is an outcome, else empty.
    pub outcome: String,
    /// True when reaching `to` passes through a Yarn condition or multiple targets.
    pub conditional: bool,
    /// A curve from one to the other as x, y pairs in graph units: a cubic leaving and arriving level, sampled in 16 segments.
    pub points: List<f32>,
}

/// A dialogue's flow nodes laid out as a flowchart, columns by depth from the start with barycenter crossing minimisation: what a flowchart screen of the game's own draws (inside a PanZoom, to drag and zoom it), the game marking what the player has seen. No built-in control draws it.
pub struct FlowChart {
    /// Its flow nodes, in file order.
    pub nodes: List<FlowChartNode>,
    /// Where each leads.
    pub links: List<FlowChartLink>,
    /// Its extent across, graph units (the chart spans `[0, 0, width, height]`).
    pub width: f32,
    /// Its extent down.
    pub height: f32,
}

/// A flow began a node's segment.
#[og::event]
pub struct FlowSegment {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// Its segment's asset id (at most 63 bytes).
    pub segment: String,
}

/// A flow took a choice at its cut (before og.story ran it).
#[og::event]
pub struct FlowChoice {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The ChoiceView.index taken.
    pub index: u32,
    /// Nothing was chosen in the window: the default was taken.
    pub timedOut: bool,
}

/// A flow entered a chapter's node (`og-flow-chapter`): a place to save.
#[og::event]
pub struct FlowChapter {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The chapter's i18n key (at most 63 bytes).
    pub chapter: String,
}

/// A flow's last segment reached its cut with the conversation ended.
#[og::event]
pub struct FlowEnded {
    /// The flow.
    pub flow: Entity,
    /// The last node (at most 63 bytes).
    pub node: String,
    /// Its `og-flow-ending`, empty without one (at most 63 bytes).
    pub ending: String,
}

/// An `inspect` hotspot was triggered without cutting (og.flow.inspect).
#[og::event]
pub struct FlowInspected {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The hotspot's id (at most 63 bytes).
    pub hotspot: String,
}

/// A quick-time event resolved with a grade (`perfect`, `good`, or `miss`).
#[og::event]
pub struct FlowQteResult {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The ChoiceView.index.
    pub choice: u32,
    /// `perfect`, `good`, or `miss` (at most 63 bytes).
    pub grade: String,
}

/// Prepare a loaded dialogue's flow: every segment's timeline (and through it every video, which fetches nothing until it plays) and og.flow's records. Call it in setup, after og.story.load, in every process that restores a flow.
#[og::returns(
    "Refused for a dialogue not loaded, a segment that is not a cooked timeline with footage or a scene, or a node's `#outcome` choices without a `flow.hold`."
)]
pub fn load(
    /// The world.
    world: World,
    /// The dialogue (StoryAsset.name).
    dialogue: String,
) -> Result<FlowInfo> {
}

/// Start a flow: its decks, and its conversation held at the first flow node, whose segment plays from the next tick. Outside a system (setup or a command).
#[og::returns(
    "The flow's entity (og.Flow), or why not: a dialogue og.flow.load has not prepared, an unknown node, or inside a system."
)]
pub fn start(
    /// The world.
    world: World,
    /// The dialogue, and optionally the node, the decks and whether it starts paused.
    desc: FlowStartDesc,
) -> Result<Entity> {
}

/// The flow project.ts's `flow` object started before GameDesc.start (the engine loads its dialogue, prepares it and starts it; the game's UI draws it): what a playable segment's game passes to og.flow.advance.
#[og::aliases("the game's flow, main flow, declared flow, story flow entity")]
#[og::returns("Null without a `flow` line, or once og.flow.stop ended it.")]
pub fn current(
    /// The world.
    world: World,
) -> Option<Entity> {
}

/// What a flow shows now: its picture, segment time, choices and window.
#[og::returns("Null for an entity that is no flow.")]
pub fn view(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Option<FlowView> {
}

/// Take a choice while the window is open: recorded now (FlowView.window.pending; a later call replaces it) and taken at the cut (or immediately when tagged `#immediate`, held, or in a choice loop). Systems may call it; og.flow applies it this tick.
#[og::returns(
    "Refused outside an open window, or for a choice that is hidden, disabled or an `#outcome`."
)]
pub fn choose(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// ChoiceView.index.
    index: u32,
) -> Result<Void> {
}

/// End the segment playing now, as its cut would: with `outcome`, the node's `#outcome:<name>` choice; without, the choice taken in the window, else the default (or its own way on, for a node without choices). What a playable segment's game calls when the level is won or lost; it stops at its `flow.hold` until then. Systems may call it; og.flow cuts this tick.
#[og::aliases(
    "level complete, finish level, next segment, continue the story, Unreal Level Sequence end, Telltale playable section"
)]
#[og::returns(
    "Refused for an entity that is no flow, one that has ended, an outcome its node has not, or none for a node that ends only by its outcomes."
)]
pub fn advance(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The `#outcome` to take, such as `won`; omitted for a node without outcomes.
    #[og::optional]
    outcome: String,
) -> Result<Void> {
}

/// Play a paused flow from where it is. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn play(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}

/// Hold a flow on its frame (a pause menu); its window's time holds too. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn pause(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}

/// Set playback speed (0.25 to 4.0) for the flow's active segment (fast-forward / slow-motion). Systems may call it.
#[og::returns("Refused for an entity that is no flow, or a speed outside 0.25 to 4.0.")]
pub fn setSpeed(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// Playback speed multiplier (0.25 to 4.0).
    speed: f32,
) -> Result<Void> {
}

/// Presentation-only: set how this flow's video plate fits the viewport (`cover` crops to fill; `contain` letterboxes cleanly). Never affects simulation ticks or world hashes.
#[og::returns("Refused for an entity that is no flow or an unknown fit.")]
pub fn setFit(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// Viewport fit mode (`cover` or `contain`).
    fit: BackgroundFit,
) -> Result<Void> {
}

/// Seek within the current segment (0 to its cut time, e.g., -5s rewind). Systems may call it.
#[og::returns(
    "Refused for an entity that is no flow, one that has ended, or a non-finite/negative time."
)]
pub fn seek(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// Seconds into the segment, clamped to 0..cut.
    time: f32,
) -> Result<Void> {
}

/// Trigger an active `inspect` hotspot by id without cutting: marks it inspected and sends og.FlowInspected. Systems may call it.
#[og::returns("Refused for an entity that is no flow, or an unknown/inactive inspect hotspot.")]
pub fn inspect(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The hotspot's id.
    hotspot: String,
) -> Result<Void> {
}

/// Feed a deterministic swipe or drag gesture into active QTEs (mobile touch support). Systems may call it.
#[og::returns("Refused for an entity that is no flow or an invalid gesture.")]
pub fn gesture(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The gesture kind (`swipe` or `drag`), direction (`up`, `down`, `left`, `right`) and drag progress.
    desc: FlowGestureDesc,
) -> Result<Void> {
}

/// Start, crossfade, or stop persistent cross-segment background music with automatic ducking over segment audio. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn setMusic(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The sound asset id (empty stops), volume, crossfade seconds, and ducking ratio.
    desc: FlowMusicDesc,
) -> Result<Void> {
}

/// Recent captions and player choices recorded by this flow (the `Backlog` control draws them).
#[og::returns("Empty for an entity that is no flow.")]
pub fn history(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> List<FlowTranscriptLine> {
}

/// Capture a lightweight branch-rewind checkpoint: the current dialogue, flow node, and story variables.
#[og::returns("Refused for an entity that is no flow or has no active node.")]
pub fn checkpoint(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<FlowCheckpoint> {
}

/// Jump a running flow directly to another flow node, optionally applying story variables from a FlowCheckpoint. Systems may call it.
#[og::returns("Refused for an entity that is no flow or an unknown node.")]
pub fn jump(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The target node and optional story variables.
    desc: FlowJumpDesc,
) -> Result<Void> {
}

/// Skip ahead in the segment playing: to its window's open (flow.open) when that is ahead, else to its cut, which takes the pending choice, else the default. For a segment the player has seen; what was seen is the game's. Systems may call it.
#[og::returns("Refused for an entity that is no flow, or one that has ended.")]
pub fn skip(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}

/// A prepared dialogue's flow nodes and where each may lead, laid out for a flowchart.
#[og::returns("Refused for a dialogue og.flow.load has not prepared.")]
pub fn chart(
    /// The world.
    world: World,
    /// The dialogue (StoryAsset.name), prepared by og.flow.load.
    dialogue: String,
) -> Result<FlowChart> {
}

/// End a flow: its conversation stops and its decks and entity are despawned this tick. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn stop(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}
