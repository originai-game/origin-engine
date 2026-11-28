<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TimelineTweenVars"></a>

### `TimelineTweenVars` (desc struct)

One timeline tween of one field of every target (TweenTimeline.to, from, fromTo and set): GSAP's vars, with the field named.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `component` | `AnyComponent \| null` | `null` | — | — | — | The component; null takes the timeline's defaults, else og.Transform. |
| `field` | `string` | `""` | — | — | — | The numeric field or lane, as in TweenDesc. |
| `to` | `number \| readonly number[] \| null` | `null` | — | — | — | The end value (to, fromTo, set): one number for every lane, or a list, one per lane. |
| `from` | `number \| readonly number[] \| null` | `null` | — | — | — | The start value (from, fromTo): one number for every lane, or a list, one per lane. |
| `relative` | `boolean` | `false` | — | — | — | `to` is added to the start value. |
| `duration` | `number \| null` | `null` | — | `s` | — | Seconds per cycle; null takes the timeline's defaults. |
| `delay` | `number` | `0` | ≥ 0 | `s` | — | Seconds added to its position. |
| `ease` | `Ease \| null` | `null` | — | — | — | The curve; null takes the timeline's defaults. |
| `repeat` | `number` | `0` | ≥ -1 | — | — | Extra cycles: 0 once, -1 forever. |
| `yoyo` | `boolean` | `false` | — | — | — | Every other cycle plays backwards. |
| `repeatDelay` | `number` | `0` | ≥ 0 | `s` | — | Seconds held between cycles. |
| `stagger` | `number \| StaggerDesc \| null` | `null` | — | — | — | Several targets start one after another: seconds between them, or a StaggerDesc. |
| `keyframes` | `readonly TweenKeyframe[] \| null` | `null` | — | — | — | Steps played in order instead of `to` (repeat and yoyo then apply to the whole). |
| `onStart` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent when it starts (per target). |
| `onUpdate` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent every run it is written. |
| `onComplete` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent when it ends. |
| `onRepeat` | `string \| null` | `null` | — | — | — | The og.TweenEvent sent when a cycle begins again. |

```rust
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
```

<sub>Module `tween` line 286</sub>
