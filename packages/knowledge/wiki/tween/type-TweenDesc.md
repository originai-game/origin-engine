<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TweenDesc"></a>

### `TweenDesc` (desc struct)

One tween of one field.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity whose component is tweened. |
| `component` | `AnyComponent \| null` | `null` | — | — | — | The component token (og.Transform, og.Sprite, a game's own); null is og.Transform. |
| `field` | `string` | `""` | — | — | — | The field, or one lane of it: `position`, `position.y`, `scale`, `color.r`, `opacity`. f32, f64, i32 and u32 fields (rounded), vectors, colours and quaternions (as a rotation) tween; bool, enum and handle fields do not. |
| `to` | `number \| readonly number[] \| null` | `null` | — | — | — | The end value: one number for a scalar or for every lane, or a list, one per lane. Required: a desc without one is refused. |
| `from` | `number \| readonly number[] \| null` | `null` | — | — | — | The start value (a number for every lane, or one per lane), written from the tick the tween is started and held through its delay; null takes the field's value when the tween starts (after its delay). |
| `relative` | `boolean` | `false` | — | — | — | `to` is added to the start value. |
| `duration` | `number` | `0.3` | ≥ 0 | `s` | — | Seconds from start to end (one cycle). |
| `delay` | `number` | `0` | ≥ 0 | `s` | — | Seconds before it starts. |
| `ease` | `Ease` | `"power1.out"` | — | — | — | The curve. |
| `repeat` | `number` | `0` | ≥ -1 | — | — | Extra cycles: 0 plays once, n repeats n more times, -1 forever. |
| `yoyo` | `boolean` | `false` | — | — | — | Every other cycle plays backwards (pulses, bobbing). |
| `unscaled` | `boolean` | `false` | — | — | — | Advance by real ticks, ignoring Time.scale and hit stop (UI motion). |
| `tag` | `number` | `0` | — | — | — | A number of yours, carried by og.TweenCompleted. |

```rust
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
```

<sub>Module `tween` line 93</sub>
