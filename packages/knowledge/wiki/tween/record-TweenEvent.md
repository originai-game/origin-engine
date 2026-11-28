<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="record-TweenEvent"></a>

### `og.TweenEvent` (event)

A timeline callback: a call crossed, or a tween or timeline started, updated, completed or repeated (read in the tick after).

Also known as: GSAP onComplete, onStart, onUpdate, onRepeat, timeline call, tween callback

Token `og.TweenEvent`, registered under the schema name `og.TweenEvent`; its value type is `TweenEvent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tween` | `Tween` | `0` | — | — | — | The timeline (TweenTimeline.tween). |
| `entity` | `Entity` | `0` | — | — | — | The tween's target; 0 for the timeline's own callbacks and calls. |
| `name` | `string` | `""` | — | — | — | The name the callback was given (at most 63 bytes). |
| `progress` | `number` | `0` | — | — | — | How far through its cycle it is, 0 to 1. |
| `tag` | `number` | `0` | — | — | — | The timeline's tag. |

```rust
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
```

<sub>Module `tween` line 186</sub>
