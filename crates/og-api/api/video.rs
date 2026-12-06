//! Footage authored with file.video in TypeScript, cooked by ffmpeg, loaded with og.load.video and played by og.VideoPlayer. A clip (the default: at most 256 frames) is cooked into a texture array; a stream (`stream: true`: any length) is cooked to AV1 and decoded as it plays. The frame is a Texture; the sound plays on the entity's og.AudioSource in step with it.
//! Playback is simulation, decoding is presentation: og.video advances VideoPlayer.time each tick, so a player's frame on a tick is the same on both hosts and after a restore; nothing the decoder has finished reaches the world.
#![og::module(video, split(video), core(Video, VideoInfo, capabilities, setQuality))]

/// Cooked footage: its frames as a texture array, its sound (og.load.video).
#[og::handle]
pub struct Video;

/// A Video handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Video)]
pub struct Video;

/// What og.load.video loaded.
pub struct VideoInfo {
    /// The video.
    pub video: Video,
    /// The texture that shows the frame its og.VideoPlayer is at (frame 0 until one plays it).
    pub texture: Texture,
    /// Its sound track (og.load.sound's kind of handle, for an og.AudioSource); 0 when it has none or was cooked with `audio: false`.
    pub sound: Sound,
    /// Each frame's width in texels.
    pub width: u32,
    /// Each frame's height in texels.
    pub height: u32,
    /// Frames kept (at most 256).
    pub frames: u32,
    /// Frames per second kept.
    pub fps: u32,
    /// frames / fps.
    #[og::unit(s)]
    pub seconds: f32,
    /// The frames' encoding on the GPU (`rgba8`, `bc7`, `astc4x4`, `etc2`; a stream's texture is `rgba8`).
    pub format: String,
    /// Bytes its frames take on the GPU (a stream: its texture's, one frame).
    #[og::unit(bytes)]
    pub bytes: f64,
    /// Whether it is a stream (`stream: true`: decoded as it plays) rather than a clip of cooked frames.
    pub streamed: bool,
    /// Whether the footage was made by a generative model (`aiGenerated: true` in file.video): a game or store labels AI content from it.
    pub aiGenerated: bool,
    /// Whether its frames carry the source's alpha (`alpha: true` in file.video): keyed footage drawn over the scene through its texture shows the scene where the matte is clear.
    pub alpha: bool,
    /// The codec this host plays a stream in: `av1`, or `hevc` or `h264` where the browser decodes no AV1 and the cook made that rendition; empty for a clip.
    pub codec: String,
    /// A stream's first frame as an ordinary texture, ready as soon as the bundle is (a menu's thumbnail, the picture while the stream is fetched); for a clip, VideoInfo.texture.
    pub poster: Texture,
    /// The quality tiers cooked for this stream, highest first (`high`, `medium`, `low`); empty for a clip.
    pub qualities: List<String>,
    /// Locale tags of alternate audio tracks cooked beside this video (`audioLocale`); empty when only the base track exists.
    pub audioLocales: List<String>,
}

/// The quality tier for streamed video playback (presentation-only: never changes simulation).
pub enum VideoQuality {
    /// Automatic adaptive selection from decoder capabilities and playback stalls.
    auto,
    /// Source / highest cooked rendition.
    high,
    /// 720p rendition when cooked, else highest.
    medium,
    /// The 480p rendition (a stream cooked with `lowRendition true`), else the lowest cooked.
    low,
}

/// Presentation-only buffering status of active video streams.
pub struct VideoBuffering {
    /// Whether any active player with `wait` is currently holding the clock for decode or chunk download.
    pub buffering: bool,
    /// 0 to 1: download progress of the active stream's next needed chunk (1 when ready).
    #[og::unit(ratio)]
    pub progress: f32,
    /// The quality tier currently active for streamed playback.
    pub quality: VideoQuality,
}

/// How this host plays streams. Backend limits are reported here, never by missing members: every host loads and plays a stream through the same API.
pub struct VideoCapabilities {
    /// Whether streams decode here: false only on a host without a renderer (a headless run without a GPU), where a stream's texture shows nothing and its sound plays as usual.
    pub streamed: bool,
    /// The AV1 decoder: `rav1d` (native, a thread per stream), `webcodecs` (the browser's VideoDecoder), `rav1d-wasm` (rav1d in a Worker of its own, where the browser has no AV1 decoder) or `none`.
    pub decoder: String,
    /// Whether the browser reports its decoder as hardware-accelerated (WebCodecs' `prefer-hardware` is supported); false for rav1d.
    pub hardware: bool,
    /// The widest stream this decoder plays in real time at 30 fps; wider ones still play, with frames held where decoding falls behind. rav1d-wasm plays a larger stream's 720p rendition, cooked beside it, instead.
    pub maxWidth: u32,
    /// The tallest, as maxWidth.
    pub maxHeight: u32,
    /// The codecs streams decode in here, preferred first (`av1`, `hevc`, `h264`; AV1 last where only rav1d-wasm decodes it): a stream plays the first it was cooked in (VideoInfo.codec). Empty where nothing streams.
    pub codecs: List<String>,
}

/// How streams play on this host: the decoder, whether it is hardware and its largest real-time size.
pub fn capabilities(
    /// The world asked.
    world: World,
) -> VideoCapabilities {
}

/// Presentation-only: choose the quality tier (`auto`, `high`, `medium`, `low`) for streamed videos. Never affects simulation ticks or world hashes.
#[og::returns("Refused for an unknown quality tier.")]
pub fn setQuality(
    /// The world.
    world: World,
    /// The quality tier.
    quality: VideoQuality,
) -> Result<Void> {
}

/// Presentation-only: whether any player with `wait` is currently buffering, its download progress, and the active quality tier.
pub fn buffering(
    /// The world.
    world: World,
) -> VideoBuffering {
}

/// A request for a player to change at the next tick boundary, sent through the recorded intent path, so playback stays world state. The og.video system applies it to the entity's og.VideoPlayer and og.AudioSource.
#[og::event]
pub struct MediaIntent {
    /// The entity whose player it asks.
    pub player: Entity,
    /// 1 play, 0 pause, -1 as it is.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub playing: i32,
    /// Seconds to seek a video to; negative: no seek.
    #[og::default(-1)]
    pub seek: f64,
    /// Its sound's volume (0 while muted); negative: as it is.
    #[og::default(-1)]
    pub gain: f32,
    /// 1 loop, 0 not, -1 as it is.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub repeat: i32,
}

/// Plays a loaded video: its texture shows its current frame (frame n is the source at n / fps seconds; a stream's once decoded), and when the entity has an og.AudioSource the og.video system sets its sound, playing, pitch, loop and loop region each tick so the sound plays in step; a seek or a restart starts the sound again at the new time on the next tick. Each player has a texture of its own (written to `texture`): the first takes VideoInfo.texture, each further one its own over the same decoded frames.
#[og::aliases(
    "movie, video, cinematic, FMV, intro video, Unity VideoPlayer, Godot VideoStreamPlayer"
)]
#[og::component]
pub struct VideoPlayer {
    /// The video (og.load.video's `video`); 0 plays nothing.
    pub video: Video,
    /// Whether time advances.
    #[og::default(true)]
    pub playing: bool,
    /// Seconds into the video; written every tick, set it to seek. Double precision, as the sound's playhead: summed in f32, an hour at 60 Hz would fall 2.8 s behind its sound.
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f64,
    /// The playback rate: 1 as cooked, 0.5 half speed (the sound's pitch follows).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub speed: f32,
    /// Start again at loopStart past loopEnd (or 0 past the end); otherwise hold the last frame and set finished.
    pub r#loop: bool,
    /// With `loop`: where the loop wraps back to, in seconds (0: the start).
    #[og::min(0)]
    #[og::unit(s)]
    pub loopStart: f64,
    /// With `loop`: where the loop wraps, in seconds (0: the video's end).
    #[og::min(0)]
    #[og::unit(s)]
    pub loopEnd: f64,
    /// A stream on the web: while this player plays and its frame is not decoded yet, the engine's clock holds, so picture and sound never part (the world ticks later). Off: the clock runs on and the last frame stays. Not for a lockstep game.
    pub wait: bool,
    /// Written: the frame shown, floor(time * fps).
    #[og::readonly]
    pub frame: u32,
    /// Written: a player without loop reached the end.
    #[og::readonly]
    pub finished: bool,
    /// Written: this player's texture (VideoInfo.texture for the video's first player, a texture of its own for each further one), for a material, sprite or UI image set up from the player. It keeps it while it lives.
    #[og::readonly]
    pub texture: Texture,
}
