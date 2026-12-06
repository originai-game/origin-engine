//! Timelines: cutscenes and sequences as typed file.timeline declarations under content/. Keyed tracks cover camera, transform, animation, audio, captions, events, shots and scenes. og cook builds native tracks; og.load.timeline loads the canonical content ID. See animation and file:timeline.
//! An og.Timeline component plays one on its entity, after the game's systems and tweens, before og.anim and physics. Every value is evaluated at the timeline's time, so seeking to a time and playing to it give the same world. A timeline with a camera track owns og.Camera while it plays or is paused.
#![og::module(
    timeline,
    split(timeline),
    core(Timeline, TimelineMarker, TimelineEnded, play, pause, seek, stop)
)]

/// A loaded timeline: its tracks, paths, sounds and clips.
#[og::handle]
pub struct TimelineAsset;

/// A TimelineAsset handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = TimelineAsset)]
pub struct TimelineAsset;

/// Plays a loaded timeline. Set `playing` (or call og.timeline.play) to run it from `time`; write `time` (or call og.timeline.seek) to jump; og.timeline.stop goes back to 0 and lets go of what it owns.
#[og::component]
pub struct Timeline {
    /// The timeline (og.load.timeline); 0 plays nothing.
    pub asset: TimelineAsset,
    /// Advances while true.
    pub playing: bool,
    /// Where it is, in seconds; written every tick it plays, set it to seek.
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f32,
    /// Playback rate: 1 as authored, 0.5 half speed (0 holds the time while playing).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub speed: f32,
    /// Start over at loopStart past loopEnd (or 0 past the end); otherwise stop playing there, hand the camera back and send og.TimelineEnded.
    pub r#loop: bool,
    /// With `loop`: start of the loop region, in seconds (0: the timeline's start).
    #[og::min(0)]
    #[og::unit(s)]
    pub loopStart: f32,
    /// With `loop`: end of the loop region, in seconds (0: the timeline's duration).
    #[og::min(0)]
    #[og::unit(s)]
    pub loopEnd: f32,
    /// Prepare without showing: while stopped and holding nothing, the timeline is not evaluated; the entity's og.VideoPlayer holds the frame its own video track starts with, paused, its scene tracks' scenes are loaded, and the engine modules it needs are fetched. Playing or seeking evaluates it as always.
    pub preroll: bool,
}

/// A timeline started playing from stopped or ended (not on a resume from pause, nor on a loop).
#[og::event]
pub struct TimelineStarted {
    /// The og.Timeline's entity.
    pub entity: Entity,
    /// The timeline.
    pub asset: TimelineAsset,
}

/// Playback passed a marker key (a seek over one does not send it).
#[og::aliases(
    "cutscene event, cue, Unity Timeline signal, Unreal Sequencer event track, AnimationPlayer method track"
)]
#[og::event]
pub struct TimelineMarker {
    /// The og.Timeline's entity.
    pub entity: Entity,
    /// The timeline.
    pub asset: TimelineAsset,
    /// The marker's name (at most 63 bytes).
    pub name: String,
    /// The marker's time.
    #[og::unit(s)]
    pub time: f32,
}

/// A timeline without loop reached its duration and stopped playing.
#[og::event]
pub struct TimelineEnded {
    /// The og.Timeline's entity.
    pub entity: Entity,
    /// The timeline.
    pub asset: TimelineAsset,
}

/// One track of a loaded timeline.
pub struct TimelineTrackInfo {
    /// camera, transform, animation, audio, music, caption, event, transition, marker, property, light, visibility, post, blendshape, material, timeline, shot, vfx, video, hotspot or scene.
    pub kind: String,
    /// The entity a transform, animation, property, light, visibility, blendshape or material track drives, the path a rail rides, the entity a camera follows; empty otherwise.
    pub target: String,
    /// Its keys.
    pub keys: u32,
}

/// A loaded timeline.
pub struct TimelineInfo {
    /// Its handle.
    pub asset: TimelineAsset,
    /// Its `name`.
    pub name: String,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Its tracks, in file order.
    pub tracks: List<TimelineTrackInfo>,
    /// The paths it declares.
    pub paths: List<String>,
    /// Its markers' names, in time order.
    pub markers: List<String>,
}

/// A caption a playing timeline is saying.
pub struct TimelineCaption {
    /// Stable while it shows: the timeline's entity, its track and its key.
    pub id: String,
    /// Its words, in the player's locale.
    pub text: String,
    /// The speaker name, if authored (WebVTT `<v Speaker>` or caption `speaker` field); empty otherwise.
    pub speaker: String,
    /// Inline style spans (`emphasis`, `strong`, `color`) in Unicode scalar offsets over `text`.
    pub spans: List<TextSpan>,
    /// Placement hint: `bottom` (default) or `top` (`{\an8}` or WebVTT `line:0`).
    pub position: String,
}

/// The captions the world's timelines are saying as of the last tick, in the timelines' order and then their tracks': what a subtitles screen shows (the built-in Subtitles takes them as `captions`). Nothing draws them otherwise.
#[og::returns("Empty when none is showing.")]
pub fn captions(
    /// The world.
    world: World,
) -> List<TimelineCaption> {
}

/// What a loaded timeline holds.
#[og::returns("Refused for a timeline not loaded in this world.")]
pub fn info(
    /// The world.
    world: World,
    /// The timeline.
    asset: TimelineAsset,
) -> Result<TimelineInfo> {
}

/// Play the entity's og.Timeline from its time (0 after a stop or an end); systems may call it, it takes effect at this tick's og.timeline.
#[og::aliases(
    "play cutscene, start sequence, cinematic, Unity PlayableDirector.Play, Unreal Sequencer play, Godot AnimationPlayer.play"
)]
#[og::returns("Refused for an entity without og.Timeline, or one whose asset is not loaded.")]
pub fn play(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
) -> Result<Void> {
}

/// Hold the entity's og.Timeline where it is (it keeps the camera).
#[og::returns("Refused for an entity without og.Timeline.")]
pub fn pause(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
) -> Result<Void> {
}

/// Jump to a time: this tick evaluates every track there exactly as playing to it would, without sending the markers or running the events passed (except `retroactive` ones).
#[og::returns("Refused for an entity without og.Timeline or a time outside 0 to its duration.")]
pub fn seek(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
    /// Seconds, 0 to the duration.
    time: f32,
) -> Result<Void> {
}

/// Stop at 0: the camera is handed back, its sounds and music stop, its caption and cover go.
#[og::aliases("stop cutscene, end sequence, skip cutscene")]
#[og::returns("Refused for an entity without og.Timeline.")]
pub fn stop(
    /// The world.
    world: World,
    /// The entity with the og.Timeline.
    entity: Entity,
) -> Result<Void> {
}
