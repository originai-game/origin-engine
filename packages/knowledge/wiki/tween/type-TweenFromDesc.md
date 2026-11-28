<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tween`](../tween.md) · [index](../index.md)

<a id="type-TweenFromDesc"></a>

### `TweenFromDesc` (desc struct)

Tween from an explicit value to the field captured when og.tween.from is called, before any delay. The start value is written on the first og.tween tick, not synchronously during the call.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity whose component is tweened. |
| `component` | `AnyComponent \| null` | `null` | — | — | — | The component token; null is og.Transform. |
| `field` | `string` | `""` | — | — | — | The numeric field or lane, as in TweenDesc. |
| `from` | `number \| readonly number[] \| null` | `null` | — | — | — | The explicit start value: one number for all lanes, or a list, one per lane. Held through the delay. Required: a desc without one is refused. |
| `duration` | `number` | `0.3` | ≥ 0 | `s` | — | Seconds per cycle. |
| `delay` | `number` | `0` | ≥ 0 | `s` | — | Seconds to hold the start value before interpolating. |
| `ease` | `Ease` | `"power1.out"` | — | — | — | The GSAP-named curve. |
| `repeat` | `number` | `0` | ≥ -1 | — | — | Extra cycles: 0 once, n more, -1 forever. |
| `yoyo` | `boolean` | `false` | — | — | — | Alternate cycles play backwards. |
| `unscaled` | `boolean` | `false` | — | — | — | Ignore Time.scale and hit stop. |
| `tag` | `number` | `0` | — | — | — | Carried by TweenCompleted. |

```rust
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
```

<sub>Module `tween` line 130</sub>
