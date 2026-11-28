<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="record-VideoPlayer"></a>

### `og.VideoPlayer` (component)

Plays a loaded video: its texture shows its current frame (frame n is the source at n / fps seconds; a stream's once decoded), and when the entity has an og.AudioSource the og.video system sets its sound, playing, pitch, loop and loop region each tick so the sound plays in step; a seek or a restart starts the sound again at the new time on the next tick. Each player has a texture of its own (written to `texture`): the first takes VideoInfo.texture, each further one its own over the same decoded frames.

Also known as: movie, video, cinematic, FMV, intro video, Unity VideoPlayer, Godot VideoStreamPlayer

Token `og.VideoPlayer`, registered under the schema name `og.VideoPlayer`; its value type is `VideoPlayer`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `video` | `Video` | `0` | — | — | — | The video (og.load.video's `video`); 0 plays nothing. |
| `playing` | `boolean` | `true` | — | — | — | Whether time advances. |
| `time` | `number` | `0` | ≥ 0 | `s` | — | Seconds into the video; written every tick, set it to seek. Double precision, as the sound's playhead: summed in f32, an hour at 60 Hz would fall 2.8 s behind its sound. |
| `speed` | `number` | `1` | 0 … 4 | — | tunable | The playback rate: 1 as cooked, 0.5 half speed (the sound's pitch follows). |
| `loop` | `boolean` | `false` | — | — | — | Start again at loopStart past loopEnd (or 0 past the end); otherwise hold the last frame and set finished. |
| `loopStart` | `number` | `0` | ≥ 0 | `s` | — | With `loop`: where the loop wraps back to, in seconds (0: the start). |
| `loopEnd` | `number` | `0` | ≥ 0 | `s` | — | With `loop`: where the loop wraps, in seconds (0: the video's end). |
| `wait` | `boolean` | `false` | — | — | — | A stream on the web: while this player plays and its frame is not decoded yet, the engine's clock holds, so picture and sound never part (the world ticks later). Off: the clock runs on and the last frame stays. Not for a lockstep game. |
| `frame` | `number` | `0` | — | — | read only | Written: the frame shown, floor(time * fps). |
| `finished` | `boolean` | `false` | — | — | read only | Written: a player without loop reached the end. |
| `texture` | `Texture` | `0` | — | — | read only | Written: this player's texture (VideoInfo.texture for the video's first player, a texture of its own for each further one), for a material, sprite or UI image set up from the player. It keeps it while it lives. |

```rust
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
```

<sub>Module `video` line 139</sub>
