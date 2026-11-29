<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineFrameAnswer"></a>

### `EngineFrameAnswer` (struct)

A frame's lifecycle answer. Optional outputs are absent when unchanged.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ok` | `boolean` | `false` | — | — | — | Whether the frame succeeded. |
| `reason` | `string` | `""` | — | — | optional | Refusal or failing system. |
| `tick` | `number` | `0` | — | — | optional | World tick after the frame. |
| `ticks` | `number` | `0` | — | — | optional | Fixed ticks taken by this frame. |
| `rendered` | `boolean` | `false` | — | — | optional | Whether the renderer drew. |
| `paused` | `boolean` | `false` | — | — | optional | The simulation clock was held. |
| `quit` | `boolean` | `false` | — | — | optional | The command channel requested exit. |
| `behind` | `number` | `0` | — | — | optional | Milliseconds held by the fixed-tick accumulator. |
| `stepMs` | `number` | `0` | — | — | optional | Mean tick work in milliseconds. |
| `renderMs` | `number` | `0` | — | — | optional | Last render work in milliseconds. |
| `pending` | `number` | `0` | — | — | optional | Scheduled command steps remaining. |
| `text` | `EngineTextTarget \| null` | `null` | — | — | optional | Focused text control, or null. |
| `copy` | `string` | `""` | — | — | optional | Copied or cut text. |
| `haptics` | `readonly (readonly (readonly number[])[])[]` | `[]` | — | — | optional | Haptic patterns of start, duration, low and high pulses. |
| `rumble` | `readonly (readonly number[])[]` | `[]` | — | — | optional | Pad, low, high and duration requests. |
| `a11y` | `EngineA11yUpdate` | `{ full: false, focus: "", nodes: [] }` | — | — | optional | Reflected accessibility changes; absent when unchanged or not requested. |
| `buffering` | `boolean` | `false` | — | — | optional | A waiting scene or video holds the clock. |
| `pointerLock` | `boolean` | `false` | — | — | optional | The game asks for pointer lock. |
| `cursor` | `string` | `""` | — | — | optional | CSS cursor keyword. |
| `cursorImage` | `EngineCursorImage \| null` | `null` | — | — | optional | Changed cursor image, or null when removed; absent when unchanged. |
| `fullscreen` | `boolean` | `false` | — | — | optional | Player's fullscreen preference. |
| `lowPower` | `boolean` | `false` | — | — | optional | Low-power adapter preference for the next load. |
| `rawMouse` | `boolean` | `false` | — | — | optional | Ask pointer lock for unadjusted movement. |
| `drawn` | `boolean` | `false` | — | — | optional | The presenting host drew this display frame. |
| `nextMs` | `number` | `0` | — | — | optional | Host timestamp when the next capped frame is due. |

```rust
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
```

<sub>Module `game` line 49</sub>
