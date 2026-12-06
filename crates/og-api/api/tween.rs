//! Tweens: animate any numeric field of a component (og.Transform.position, a game's own f32) to a target over time with an easing curve, a delay, repeat and yoyo, in sequences or in parallel. Advanced by og.tween after the game's systems, before og.anim and physics, by scaled time unless unscaled.
//! Running tweens are world state (the og.tween state block). og.TweenCompleted reports one that ends on its own. og.tween.squash and og.tween.flash are feel presets.
//! Timelines (og.tween.timeline) are GSAP's, over entity fields, rendered from the playhead; callbacks are names sent as og.TweenEvent.
#![og::module(tween, core(Tween, Ease, TweenDesc, TweenCompleted))]

/// A running tween or group.
#[og::handle]
pub struct Tween;

/// A Tween handle field.
#[og::column(array = Uint32Array, stride = 2, value = Tween)]
pub struct Tween;

/// An easing curve from the start (0) to the end (1). In starts slow, out ends slow, inOut both. back overshoots, elastic rings, bounce bounces at the end.
pub enum Ease {
    /// Gentle ease out: the default for most motion.
    #[og::name("power1.out")]
    Power1Out,
    /// Constant speed: scrolling, timers, colour cycles.
    none,
    /// Gentle ease in.
    #[og::name("power1.in")]
    Power1In,
    /// Gentle in and out.
    #[og::name("power1.inOut")]
    Power1InOut,
    /// Ease in.
    #[og::name("power2.in")]
    Power2In,
    /// Ease out: UI sliding in, things settling.
    #[og::name("power2.out")]
    Power2Out,
    /// In and out: camera moves, deliberate motion.
    #[og::name("power2.inOut")]
    Power2InOut,
    /// Strong ease in.
    #[og::name("power3.in")]
    Power3In,
    /// Strong ease out.
    #[og::name("power3.out")]
    Power3Out,
    /// Strong in and out.
    #[og::name("power3.inOut")]
    Power3InOut,
    /// Exponential ease in: things falling away, warp-outs.
    #[og::name("expo.in")]
    ExpoIn,
    /// Exponential ease out: snappy arrivals.
    #[og::name("expo.out")]
    ExpoOut,
    /// Exponential in and out.
    #[og::name("expo.inOut")]
    ExpoInOut,
    /// Pulls back first, then goes: anticipation.
    #[og::name("back.in")]
    BackIn,
    /// Overshoots, then settles: pops, squash recovery, buttons.
    #[og::name("back.out")]
    BackOut,
    /// Pulls back and overshoots.
    #[og::name("back.inOut")]
    BackInOut,
    /// Rings before leaving.
    #[og::name("elastic.in")]
    ElasticIn,
    /// Rings after arriving: springy, cartoon impacts.
    #[og::name("elastic.out")]
    ElasticOut,
    /// Rings at both ends.
    #[og::name("elastic.inOut")]
    ElasticInOut,
    /// Bounces before leaving.
    #[og::name("bounce.in")]
    BounceIn,
    /// Bounces at the end: drops, landings.
    #[og::name("bounce.out")]
    BounceOut,
    /// Bounces at both ends.
    #[og::name("bounce.inOut")]
    BounceInOut,
    /// Four finite controls x1,y1,x2,y2; x1 and x2 must be in [0,1]. Validated by the shared timing parser.
    #[og::pattern("cubic-bezier(${string})")]
    Pattern0,
    /// Positive integer count and optional start/end/jump-start/jump-end/jump-none/jump-both; jump-none requires count > 1. Discrete jumps, not interpolated ramps.
    #[og::pattern("steps(${string})")]
    Pattern1,
}

/// A shared timing value: a tag and four payload words (20 bytes), hashed and snapshotted with its record. Accepts every named or parameterized Ease string. Raw views contain the canonical tag/payload, not string indices.
#[og::column(array = Uint32Array, stride = 5, value = Ease)]
pub struct Ease;

/// One tween of one field.
#[og::desc]
pub struct TweenDesc {
    /// The entity whose component is tweened.
    pub entity: Entity,
    /// The component token (og.Transform, og.Sprite, a game's own); null is og.Transform.
    pub component: Option<AnyComponent>,
    /// The field, or one lane of it: `position`, `position.y`, `scale`, `color.r`, `opacity`. f32, f64, i32 and u32 fields (rounded), vectors, colours and quaternions (as a rotation) tween; bool, enum and handle fields do not.
    pub field: String,
    /// The end value: one number for a scalar or for every lane, or a list, one per lane. Required: a desc without one is refused.
    pub to: Option<OneOf<f32, List<f32>>>,
    /// The start value (a number for every lane, or one per lane), written from the tick the tween is started and held through its delay; null takes the field's value when the tween starts (after its delay).
    pub from: Option<OneOf<f32, List<f32>>>,
    /// `to` is added to the start value.
    pub relative: bool,
    /// Seconds from start to end (one cycle).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// Seconds before it starts.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
    /// The curve.
    pub ease: Ease,
    /// Extra cycles: 0 plays once, n repeats n more times, -1 forever.
    #[og::min(-1)]
    pub repeat: i32,
    /// Every other cycle plays backwards (pulses, bobbing).
    pub yoyo: bool,
    /// Advance by real ticks, ignoring Time.scale and hit stop (UI motion).
    pub unscaled: bool,
    /// A number of yours, carried by og.TweenCompleted.
    pub tag: u32,
}

/// Tween from an explicit value to the field captured when og.tween.from is called, before any delay. The start value is written on the first og.tween tick, not synchronously during the call.
#[og::desc]
pub struct TweenFromDesc {
    /// The entity whose component is tweened.
    pub entity: Entity,
    /// The component token; null is og.Transform.
    pub component: Option<AnyComponent>,
    /// The numeric field or lane, as in TweenDesc.
    pub field: String,
    /// The explicit start value: one number for all lanes, or a list, one per lane. Held through the delay. Required: a desc without one is refused.
    pub from: Option<OneOf<f32, List<f32>>>,
    /// Seconds per cycle.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// Seconds to hold the start value before interpolating.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
    /// The GSAP-named curve.
    pub ease: Ease,
    /// Extra cycles: 0 once, n more, -1 forever.
    #[og::min(-1)]
    pub repeat: i32,
    /// Alternate cycles play backwards.
    pub yoyo: bool,
    /// Ignore Time.scale and hit stop.
    pub unscaled: bool,
    /// Carried by TweenCompleted.
    pub tag: u32,
}

/// How a sequence or parallel group runs.
#[og::desc]
pub struct TweenGroupDesc {
    /// Extra runs of the whole group: 0 once, -1 forever; each run replays the spans its tweens resolved in the first.
    #[og::min(-1)]
    pub repeat: i32,
    /// Advance by real ticks, ignoring Time.scale and hit stop.
    pub unscaled: bool,
    /// A number of yours, carried by og.TweenCompleted.
    pub tag: u32,
}

/// A tween or group ended on its own (read in the tick after).
#[og::event]
pub struct TweenCompleted {
    /// The handle og.tween.to, sequence, parallel, squash or flash answered.
    pub tween: Tween,
    /// The entity of its (first) tween.
    pub entity: Entity,
    /// Its tag.
    pub tag: u32,
}

/// A timeline callback: a call crossed, or a tween or timeline started, updated, completed or repeated (read in the tick after).
#[og::aliases("GSAP onComplete, onStart, onUpdate, onRepeat, timeline call, tween callback")]
#[og::event]
pub struct TweenEvent {
    /// The timeline (TweenTimeline.tween).
    pub tween: Tween,
    /// The tween's target; 0 for the timeline's own callbacks and calls.
    pub entity: Entity,
    /// The name the callback was given (at most 63 bytes).
    pub name: String,
    /// How far through its cycle it is, 0 to 1.
    pub progress: f32,
    /// The timeline's tag.
    pub tag: u32,
}

/// What a timeline's tweens take when they leave it out (GSAP's `defaults`).
#[og::desc]
pub struct TweenDefaults {
    /// The component; null is og.Transform.
    pub component: Option<AnyComponent>,
    /// Seconds per cycle.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The curve.
    pub ease: Ease,
}

/// How a timeline plays (og.tween.timeline).
#[og::desc]
pub struct TimelineDesc {
    /// What its tweens take when they leave it out.
    pub defaults: TweenDefaults,
    /// Extra cycles of the whole timeline: 0 once, -1 forever.
    #[og::min(-1)]
    pub repeat: i32,
    /// Every other cycle plays backwards.
    pub yoyo: bool,
    /// Seconds held between cycles.
    #[og::min(0)]
    #[og::unit(s)]
    pub repeatDelay: f32,
    /// Created paused: play() starts it. Its from() values are still written.
    pub paused: bool,
    /// Playback rate: 2 twice as fast, 0.5 half.
    #[og::default(1)]
    #[og::min(0)]
    pub timeScale: f32,
    /// Removed when it completes, instead of staying to be reversed or restarted.
    pub autoKill: bool,
    /// Advance by real ticks, ignoring Time.scale and hit stop (UI motion).
    pub unscaled: bool,
    /// A number of yours, carried by og.TweenCompleted and og.TweenEvent.
    pub tag: u32,
    /// The og.TweenEvent sent when the playhead leaves the start.
    pub onStart: Option<String>,
    /// The og.TweenEvent sent every run the playhead moves.
    pub onUpdate: Option<String>,
    /// The og.TweenEvent sent when it reaches its end going forward.
    pub onComplete: Option<String>,
    /// The og.TweenEvent sent when a cycle begins again.
    pub onRepeat: Option<String>,
}

/// GSAP's stagger object: each target's start offset by its distance from `from`.
#[og::desc]
pub struct StaggerDesc {
    /// Seconds between neighbours.
    #[og::unit(s)]
    pub each: Option<f32>,
    /// Seconds over all of them (wins over each).
    #[og::unit(s)]
    pub amount: Option<f32>,
    /// `start` (null), `center`, `end`, `edges` (both ends first), `random` (a seeded shuffle), or a target's index.
    pub from: Option<OneOf<String, u32>>,
    /// `[rows, columns]`: distances measured on that grid.
    pub grid: Option<List<u32>>,
    /// Distributes the offsets through a curve.
    #[og::default(none)]
    pub ease: Ease,
}

/// One step of a tween's keyframes: from where the step before ended to `to`.
#[og::desc]
pub struct TweenKeyframe {
    /// The value at the step's end: one number for every lane, or a list, one per lane. Required: a step without one is refused.
    pub to: Option<OneOf<f32, List<f32>>>,
    /// Seconds; null takes the tween's.
    #[og::unit(s)]
    pub duration: Option<f32>,
    /// The curve; null takes the tween's.
    pub ease: Option<Ease>,
    /// Seconds after the step before.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
}

/// One timeline tween of one field of every target (TweenTimeline.to, from, fromTo and set): GSAP's vars, with the field named.
#[og::desc]
pub struct TimelineTweenVars {
    /// The component; null takes the timeline's defaults, else og.Transform.
    pub component: Option<AnyComponent>,
    /// The numeric field or lane, as in TweenDesc.
    pub field: String,
    /// The end value (to, fromTo, set): one number for every lane, or a list, one per lane.
    pub to: Option<OneOf<f32, List<f32>>>,
    /// The start value (from, fromTo): one number for every lane, or a list, one per lane.
    pub from: Option<OneOf<f32, List<f32>>>,
    /// `to` is added to the start value.
    pub relative: bool,
    /// Seconds per cycle; null takes the timeline's defaults.
    #[og::unit(s)]
    pub duration: Option<f32>,
    /// Seconds added to its position.
    #[og::min(0)]
    #[og::unit(s)]
    pub delay: f32,
    /// The curve; null takes the timeline's defaults.
    pub ease: Option<Ease>,
    /// Extra cycles: 0 once, -1 forever.
    #[og::min(-1)]
    pub repeat: i32,
    /// Every other cycle plays backwards.
    pub yoyo: bool,
    /// Seconds held between cycles.
    #[og::min(0)]
    #[og::unit(s)]
    pub repeatDelay: f32,
    /// Several targets start one after another: seconds between them, or a StaggerDesc.
    pub stagger: Option<OneOf<f32, StaggerDesc>>,
    /// Steps played in order instead of `to` (repeat and yoyo then apply to the whole).
    pub keyframes: Option<List<TweenKeyframe>>,
    /// The og.TweenEvent sent when it starts (per target).
    pub onStart: Option<String>,
    /// The og.TweenEvent sent every run it is written.
    pub onUpdate: Option<String>,
    /// The og.TweenEvent sent when it ends.
    pub onComplete: Option<String>,
    /// The og.TweenEvent sent when a cycle begins again.
    pub onRepeat: Option<String>,
}

/// A GSAP timeline (og.tween.timeline): build it with to, from, fromTo, set, call, addLabel and add, each placed by a position and answering the timeline so calls chain; control it with play, pause, reverse, seek, progress, timeScale and kill.
pub trait TweenTimeline {
    /// Its handle: og.TweenCompleted and og.TweenEvent carry it, og.tween.cancel and active take it.
    #[og::prop]
    const tween: Tween;
    /// Why the last refused call added nothing; null when none was refused.
    #[og::prop]
    const error: Option<String>;
    /// Tween a field of every target to `vars.to` (or through `vars.keyframes`), from its value when the tween starts.
    fn to(
        /// An entity or several (staggered by vars.stagger).
        targets: OneOf<Entity, List<Entity>>,
        /// The field, the values and the timing.
        vars: TimelineTweenVars,
        /// Where: seconds or GSAP's position text; null appends.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Tween from `vars.from` to each target's value at this call (read now: a system needs read access to the component). The start value is written on the timeline's first render.
    fn from(
        /// An entity or several.
        targets: OneOf<Entity, List<Entity>>,
        /// The field, the start value and the timing.
        vars: TimelineTweenVars,
        /// Where.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Tween from `vars.from` to `vars.to`; both are required. The start value is written on the timeline's first render.
    fn fromTo(
        /// An entity or several.
        targets: OneOf<Entity, List<Entity>>,
        /// The field, both values and the timing.
        vars: TimelineTweenVars,
        /// Where.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Set a field of every target to `vars.to` when the playhead reaches the position (a tween of no duration; going back before it restores the value it found).
    fn set(
        /// An entity or several.
        targets: OneOf<Entity, List<Entity>>,
        /// The field and the value.
        vars: TimelineTweenVars,
        /// Where.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Send og.TweenEvent `name` when the playhead crosses the position, forwards or backwards (GSAP's call, named instead of a function).
    fn call(
        /// The event's name (at most 63 bytes).
        name: String,
        /// Where.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Name a time, for positions (`"label"`, `"label+=0.5"`) and seek.
    fn addLabel(
        /// The label.
        label: String,
        /// Where; null is the end.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Nest a running tween, sequence, parallel group or timeline (its `tween` handle) at the position: it stops running on its own and plays as part of this one. A string adds a label.
    #[og::custom]
    fn add(
        /// The handle to nest, or a label.
        child: OneOf<Tween, String>,
        /// Where.
        #[og::optional]
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Play forwards, from a time or label when given.
    fn play(
        /// Where to start.
        #[og::optional]
        from: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Hold the playhead, at a time or label when given.
    fn pause(
        /// Where to hold.
        #[og::optional]
        at: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Play on in the direction it had.
    fn resume() -> TweenTimeline;
    /// Play backwards towards the start, from a time or label when given.
    fn reverse(
        /// Where to start.
        #[og::optional]
        from: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// Play forwards from the start (callbacks fire again).
    fn restart() -> TweenTimeline;
    /// Jump the playhead to a time or label without sending callbacks; it keeps playing or holding.
    fn seek(
        /// Seconds or a label.
        position: OneOf<f64, String>,
    ) -> TweenTimeline;
    /// How far through its cycle the playhead is, 0 to 1; given a value, jumps there first (without callbacks).
    fn progress(
        /// The progress to jump to.
        #[og::optional]
        value: f64,
    ) -> f64;
    /// The playhead's time within its cycle, in seconds.
    fn time() -> f64;
    /// One cycle, in seconds: where its last child ends.
    fn duration() -> f64;
    /// The playback rate; given a value, sets it first (2 twice as fast, 0 holds).
    fn timeScale(
        /// The new rate, 0 or more.
        #[og::optional]
        value: f64,
    ) -> f64;
    /// Whether it is running and not paused.
    fn isActive() -> bool;
    /// Stop and remove it where it is (no events); its fields keep their values.
    fn kill() -> bool;
}

/// Squash and stretch: the entity's og.Transform.scale jumps to rest times impact and eases back to rest.
#[og::desc]
pub struct SquashDesc {
    /// The entity.
    pub entity: Entity,
    /// The x, y and z factors at the impact; z 0 (or left out) stays at rest. A component left out takes its default: x 1.25, y 0.8, z 0. ArtMotion.squash scales it under a project's art contract.
    pub impact: Partial<Vector3>,
    /// The scale it recovers to.
    #[og::default(1, 1, 1)]
    pub rest: Vector3,
    /// Seconds to recover.
    #[og::default(0.18)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The recovery curve; back.out overshoots a little, elastic.out wobbles.
    #[og::default(back.out)]
    pub ease: Ease,
}

/// A hit flash: the entity's og.Sprite (else og.Mesh, else og.Model) flashColor set and its flash faded from amount to 0.
#[og::desc]
pub struct FlashDesc {
    /// The entity.
    pub entity: Entity,
    /// The flash colour (white for a hit, red for damage taken).
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How far it starts towards the colour.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub amount: f32,
    /// Seconds to fade.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// The fade's curve; power1.in holds the flash, then drops it.
    #[og::default(power1.in)]
    pub ease: Ease,
}

/// Start a tween. Systems may call it; it first moves in this tick's og.tween run.
#[og::aliases("animate a value, DOTween, Godot Tween, LeanTween, GSAP, lerp over time, ease")]
#[og::returns(
    "Refused for a dead entity, a component it lacks, a field that is not numeric, or values of the wrong length."
)]
pub fn to(
    /// The world.
    world: World,
    /// The field, the values and the timing.
    desc: TweenDesc,
) -> Result<Tween> {
}

/// Animate from desc.from to the field's value captured at this call, before the delay. The first og.tween tick writes from and holds it through the delay. Unlike GSAP immediateRender, the call itself never writes the field. A system must declare read access to the target component for capture. Snapshot/restore retains the captured endpoint; later writes during the delay cannot change it.
#[og::returns("Refused for an unreadable target or invalid values.")]
pub fn from(
    /// The world.
    world: World,
    /// The start value and timing.
    desc: TweenFromDesc,
) -> Result<Tween> {
}

/// Animate from explicit desc.from to desc.to; both are required. The first og.tween tick writes from, including during the delay. No endpoint is captured from the live field.
#[og::returns("Refused when from is missing or the target or values are invalid.")]
pub fn fromTo(
    /// The world.
    world: World,
    /// The explicit start, end and timing.
    desc: TweenDesc,
) -> Result<Tween> {
}

/// Start tweens one after another (each with its own delay, duration and repeat); the time one leaves over goes to the next.
pub fn sequence(
    /// The world.
    world: World,
    /// The tweens, in order.
    steps: List<TweenDesc>,
    /// Repeat, scaling and the tag.
    #[og::optional]
    desc: TweenGroupDesc,
) -> Result<Tween> {
}

/// Start tweens together; the group ends with the last one.
pub fn parallel(
    /// The world.
    world: World,
    /// The tweens.
    tweens: List<TweenDesc>,
    /// Repeat, scaling and the tag.
    #[og::optional]
    desc: TweenGroupDesc,
) -> Result<Tween> {
}

/// A GSAP timeline: tweens, calls, labels and nested timelines placed on its own clock, played, paused, reversed and sought as one. It starts playing in this tick's og.tween run unless paused.
#[og::aliases(
    "gsap.timeline, GSAP timeline, tween sequence, stagger, keyframes, choreography, DOTween Sequence"
)]
#[og::returns("Refused settings are reported in its `error`; it still answers the timeline.")]
pub fn timeline(
    /// The world.
    world: World,
    /// Defaults, repeat, yoyo, paused, callbacks.
    #[og::optional]
    desc: TimelineDesc,
) -> TweenTimeline {
}

/// Stop a tween where it is (no event).
#[og::aliases("stop tween, kill tween")]
#[og::returns("False when it was not running.")]
pub fn cancel(
    /// The world.
    world: World,
    /// The handle.
    tween: Tween,
) -> bool {
}

/// Stop every tween of an entity (no events), say before starting a new reaction. A timeline drops its tweens of the entity and plays on.
#[og::returns("How many stopped.")]
pub fn cancelEntity(
    /// The world.
    world: World,
    /// The entity.
    entity: Entity,
) -> u32 {
}

/// Whether a tween is still running.
pub fn active(
    /// The world.
    world: World,
    /// The handle.
    tween: Tween,
) -> bool {
}

/// Squash and stretch the entity's og.Transform.scale (cancels its earlier squash).
#[og::returns("Refused for an entity without og.Transform.")]
pub fn squash(
    /// The world.
    world: World,
    /// The entity and the impact.
    desc: SquashDesc,
) -> Result<Tween> {
}

/// Flash an entity towards a colour (white by default) and fade it back, the blink of a hit or of damage taken: its og.Sprite, its og.Mesh, or its og.Model (a glTF instance: this instance only, the others sharing its materials stay as they are). Cancels its earlier flash.
#[og::aliases("hit flash, damage flash, blink, white flash, flicker")]
#[og::returns("Refused for an entity with none of og.Sprite, og.Mesh and og.Model.")]
pub fn flash(
    /// The world.
    world: World,
    /// The entity and the flash.
    desc: FlashDesc,
) -> Result<Tween> {
}
