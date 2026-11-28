<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="record-AnimationPlayer"></a>

### `og.AnimationPlayer` (component)

Plays one clip on a skeleton. Alone it poses the skeleton from its rest pose; with an og.AnimationGraph it plays over the graph's result with `weight`. Changing `clip` cross-fades from the previous one over `fade`; a clip change starts the new clip at 0 (or at `time` if the game wrote it in the same tick).

Also known as: play animation, Animator, AnimationPlayer, clip playback

Token `og.AnimationPlayer`, registered under the schema name `og.AnimationPlayer`; its value type is `AnimationPlayer`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `clip` | `ClipAsset` | `0` | — | — | — | The clip asset; 0 plays nothing. |
| `time` | `number` | `0` | ≥ 0 | `s` | — | The playback position; written every tick, set it to seek (no markers fire across a seek). |
| `speed` | `number` | `1` | -10 … 10 | — | tunable | Playback rate (1 = as authored, negative plays backwards). |
| `loop` | `boolean` | `true` | — | — | — | Wrap at the end of the clip; otherwise hold the last frame and set `finished`. |
| `weight` | `number` | `1` | 0 … 1 | — | tunable | How much of the pose this player decides (0 = none, 1 = all). |
| `fade` | `number` | `0.2` | 0 … 10 | `s` | tunable | Cross-fade duration when `clip` changes. |
| `stepFps` | `number` | `0` | 0 … 60 | — | tunable | Stepped playback: each pose is held for 1/stepFps seconds, the clip sampled at its time floored to that step (12 is stop motion "on twos", 8 on threes), the same on every tick rate; 0 samples every tick. `time`, markers and root motion stay continuous; a one-shot still ends on its last frame. |
| `finished` | `boolean` | `false` | — | — | read only | Written: a non-looping clip reached its end. |

```rust
/// Plays one clip on a skeleton. Alone it poses the skeleton from its rest pose; with an og.AnimationGraph it plays over the graph's result with `weight`. Changing `clip` cross-fades from the previous one over `fade`; a clip change starts the new clip at 0 (or at `time` if the game wrote it in the same tick).
#[og::aliases("play animation, Animator, AnimationPlayer, clip playback")]
#[og::component]
pub struct AnimationPlayer {
    /// The clip asset; 0 plays nothing.
    pub clip: ClipAsset,
    /// The playback position; written every tick, set it to seek (no markers fire across a seek).
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f32,
    /// Playback rate (1 = as authored, negative plays backwards).
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Wrap at the end of the clip; otherwise hold the last frame and set `finished`.
    #[og::default(true)]
    pub r#loop: bool,
    /// How much of the pose this player decides (0 = none, 1 = all).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Cross-fade duration when `clip` changes.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    /// Stepped playback: each pose is held for 1/stepFps seconds, the clip sampled at its time floored to that step (12 is stop motion "on twos", 8 on threes), the same on every tick rate; 0 samples every tick. `time`, markers and root motion stay continuous; a one-shot still ends on its last frame.
    #[og::min(0)]
    #[og::max(60)]
    #[og::tunable]
    pub stepFps: f32,
    /// Written: a non-looping clip reached its end.
    #[og::readonly]
    pub finished: bool,
}
```

<sub>Module `anim` line 179</sub>
