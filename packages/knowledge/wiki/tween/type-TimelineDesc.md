<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TimelineDesc"></a>

### `TimelineDesc` (desc struct)

How a timeline plays (og.tween.timeline).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `defaults` | `TweenDefaults` | `{}` | — | — | — | What its tweens take when they leave it out. |
| `repeat` | `number` | `0` | ≥ -1 | — | — | Extra cycles of the whole timeline: 0 once, -1 forever. |
| `yoyo` | `boolean` | `false` | — | — | — | Every other cycle plays backwards. |
| `repeatDelay` | `number` | `0` | ≥ 0 | `s` | — | Seconds held between cycles. |
| `paused` | `boolean` | `false` | — | — | — | Created paused: play() starts it. Its from() values are still written. |
| `timeScale` | `number` | `1` | ≥ 0 | — | — | Playback rate: 2 twice as fast, 0.5 half. |
| `autoKill` | `boolean` | `false` | — | — | — | Removed when it completes, instead of staying to be reversed or restarted. |
| `unscaled` | `boolean` | `false` | — | — | — | Advance by real ticks, ignoring Time.scale and hit stop (UI motion). |
| `tag` | `number` | `0` | — | — | — | A number of yours, carried by og.TweenCompleted and og.TweenEvent. |
| `onStart` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent when the playhead leaves the start. |
| `onUpdate` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent every run the playhead moves. |
| `onComplete` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent when it reaches its end going forward. |
| `onRepeat` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent when a cycle begins again. |

```rust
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
```

<sub>Module `tween` line 216</sub>
